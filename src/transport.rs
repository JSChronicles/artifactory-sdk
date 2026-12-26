use super::{Client, Error, StatusCode};
use reqwest::{Certificate, Proxy, RequestBuilder, Response};
use std::{fmt, time::Duration};
use tokio::{
    sync::Mutex,
    time::{Instant, sleep, sleep_until},
};

/// A server error. Messages may contain sensitive server data.
pub struct ApiError {
    /// HTTP response status.
    pub status: StatusCode,
    messages: Vec<String>,
}

impl ApiError {
    /// Raw server messages for explicit inspection. Avoid logging them.
    pub fn messages(&self) -> &[String] {
        &self.messages
    }
}

impl fmt::Debug for ApiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ApiError")
            .field("status", &self.status)
            .finish_non_exhaustive()
    }
}

impl Error {
    /// HTTP status for both structured and plain error responses.
    pub fn status(&self) -> Option<StatusCode> {
        match self {
            Self::Http(s) => Some(*s),
            Self::Api(e) => Some(e.status),
            _ => None,
        }
    }
}

async fn server_error(mut response: Response) -> Error {
    let status = response.status();
    let mut bytes = Vec::new();
    while let Ok(Some(chunk)) = response.chunk().await {
        if bytes.len() + chunk.len() > 65536 {
            return Error::Http(status);
        }
        bytes.extend_from_slice(&chunk);
    }
    let Ok(body) = serde_json::from_slice::<serde_json::Value>(&bytes) else {
        return Error::Http(status);
    };
    let mut messages: Vec<_> = body["errors"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|e| e["message"].as_str().or_else(|| e.as_str()))
        .map(str::to_owned)
        .collect();
    if messages.is_empty() {
        if let Some(message) = ["error_description", "message", "error"]
            .iter()
            .find_map(|key| body[key].as_str())
        {
            messages.push(message.to_owned());
        } else {
            return Error::Http(status);
        }
    }
    Error::Api(ApiError { status, messages })
}

/// Client settings. Credentials and proxy URLs are excluded from Debug output.
#[must_use]
pub struct ClientBuilder {
    url: String,
    secret: String,
    username: Option<String>,
    http: reqwest::ClientBuilder,
    policy: Policy,
    invalid: Option<&'static str>,
}

impl fmt::Debug for ClientBuilder {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ClientBuilder").finish_non_exhaustive()
    }
}

impl ClientBuilder {
    pub(super) fn new(url: &str, secret: &str) -> Self {
        Self {
            url: url.into(),
            secret: secret.into(),
            username: None,
            http: reqwest::Client::builder()
                .timeout(Duration::from_secs(60))
                .redirect(reqwest::redirect::Policy::none())
                .retry(reqwest::retry::never())
                .user_agent(concat!("artifactory-sdk/", env!("CARGO_PKG_VERSION"))),
            policy: Policy {
                retries: 2,
                ..Default::default()
            },
            invalid: None,
        }
    }
    /// Interpret the supplied secret as a Basic password for this user.
    pub fn basic_auth(mut self, username: &str) -> Self {
        self.username = Some(username.into());
        self
    }
    /// Maximum time per HTTP attempt including reading the body.
    pub fn timeout(mut self, duration: Duration) -> Self {
        self.http = self.http.timeout(duration);
        self
    }
    /// Maximum time to establish a connection.
    pub fn connect_timeout(mut self, duration: Duration) -> Self {
        self.http = self.http.connect_timeout(duration);
        self
    }
    /// Number of additional attempts for replayable GET and HEAD requests.
    pub fn retries(mut self, count: u8) -> Self {
        self.policy.retries = count;
        self
    }
    /// Minimum interval between request starts across client clones, including retries.
    pub fn min_interval(mut self, interval: Duration) -> Self {
        self.policy.interval = interval;
        self
    }
    /// Configure a proxy for all requests.
    pub fn proxy(mut self, url: &str) -> Self {
        match Proxy::all(url) {
            Ok(proxy) => self.http = self.http.proxy(proxy),
            Err(_) => self.invalid = Some("invalid proxy URL"),
        }
        self
    }
    /// Add trusted PEM certificates alongside the system trust store.
    pub fn root_ca_pem(mut self, pem: &[u8]) -> Self {
        match Certificate::from_pem_bundle(pem) {
            Ok(certs) if !certs.is_empty() => self.http = self.http.tls_certs_merge(certs),
            _ => self.invalid = Some("invalid CA certificate bundle"),
        }
        self
    }
    /// Validate settings and construct the connection pool.
    pub fn build(self) -> Result<Client, Error> {
        if let Some(message) = self.invalid {
            return Err(Error::Configuration(message));
        }
        Client::connect(
            &self.url,
            self.username,
            &self.secret,
            self.http.build()?,
            self.policy,
        )
    }
}

#[derive(Default)]
pub(super) struct Policy {
    retries: u8,
    interval: Duration,
    last: Mutex<Option<Instant>>,
}

impl Policy {
    async fn pace(&self) {
        if self.interval.is_zero() {
            return;
        }
        // Serialize start times only. Network I/O runs outside this lock.
        let mut last = self.last.lock().await;
        if let Some(at) = *last {
            sleep_until(at + self.interval).await
        }
        *last = Some(Instant::now());
    }

    pub(super) async fn execute(
        &self,
        mut request: RequestBuilder,
        read: bool,
    ) -> Result<Response, Error> {
        let mut attempt = 0;
        loop {
            let next = if read && attempt < self.retries {
                request.try_clone()
            } else {
                None
            };
            self.pace().await;
            let result = request.send().await;
            #[cfg(feature = "tracing")]
            tracing::debug!(attempt,status=?result.as_ref().ok().map(Response::status),"JFrog request");
            let mut delay = Duration::from_millis(200u64 << attempt.min(5));
            match result {
                Ok(r) if r.status().is_success() => return Ok(r),
                Ok(r) => {
                    if next.is_none()
                        || !matches!(r.status().as_u16(), 408 | 429 | 500 | 502 | 503 | 504)
                    {
                        return Err(server_error(r).await);
                    }
                    let mut headers = r.headers().get_all("retry-after").iter();
                    if let Some(header) = headers.next() {
                        if headers.next().is_some() {
                            return Err(server_error(r).await);
                        }
                        let Some(wait) = header
                            .to_str()
                            .ok()
                            .and_then(|value| retry_after(value, std::time::SystemTime::now()))
                        else {
                            return Err(server_error(r).await);
                        };
                        delay = delay.max(wait);
                    }
                }
                Err(e) if next.is_none() || !(e.is_connect() || e.is_timeout()) => {
                    return Err(e.into());
                }
                Err(_) => {}
            }
            request = next.expect("non-replayable requests return above");
            attempt += 1;
            sleep(delay).await;
        }
    }
}

// Leave malformed or excessive waits to the caller instead of retrying early.
fn retry_after(value: &str, now: std::time::SystemTime) -> Option<Duration> {
    let wait = if value.bytes().all(|b| b.is_ascii_digit()) {
        Duration::from_secs(value.parse().ok()?)
    } else {
        httpdate::parse_http_date(value)
            .ok()?
            .duration_since(now)
            .unwrap_or_default()
    };
    (wait <= Duration::from_secs(60)).then_some(wait)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::UNIX_EPOCH;

    #[test]
    fn retry_after_respects_the_wait_limit() {
        let now = UNIX_EPOCH + Duration::from_secs(100);
        let date = |seconds| httpdate::fmt_http_date(UNIX_EPOCH + Duration::from_secs(seconds));
        assert_eq!(retry_after(&date(99), now), Some(Duration::ZERO));
        for value in ["60", &date(160)] {
            assert_eq!(retry_after(value, now), Some(Duration::from_secs(60)));
        }
        for value in ["61", &date(161), "invalid"] {
            assert_eq!(retry_after(value, now), None);
        }
    }
}
