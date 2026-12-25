//! Asynchronous JFrog Artifactory and Access client.
//!
//! ```no_run
//! # #[cfg(all(feature = "repositories", feature = "users"))]
//! # async fn example() -> Result<(), artifactory_sdk::Error> {
//! let client = artifactory_sdk::Client::from_env()?;
//! let repos = client.repositories().list_v3().send().await?;
//! let users = client.users().list().await?;
//! # Ok(())
//! # }
//! ```

pub use reqwest::{Method, StatusCode};
use reqwest::{Url, header::CONTENT_TYPE};
#[cfg(feature = "repositories")]
use serde::Deserialize;
use serde::Serialize;
use serde_json::Value;
#[cfg(any(feature = "users", feature = "groups", feature = "permissions"))]
use std::collections::HashSet;
use std::{env, fmt, time::Duration};

#[cfg(any(
    feature = "users",
    feature = "groups",
    feature = "permissions",
    feature = "repositories",
    feature = "artifacts",
    feature = "builds",
    feature = "search",
    feature = "projects",
    feature = "tokens",
    feature = "system"
))]
mod models;
mod operations;
#[cfg(feature = "transfers")]
mod transfers;
mod transport;
#[cfg(any(feature = "users", feature = "groups", feature = "permissions"))]
use futures_util::{Stream, TryStreamExt};
#[cfg(any(
    feature = "users",
    feature = "groups",
    feature = "permissions",
    feature = "repositories",
    feature = "artifacts",
    feature = "builds",
    feature = "search",
    feature = "projects",
    feature = "tokens",
    feature = "system"
))]
pub use models::*;
use serde::de::DeserializeOwned;
use transport::Policy;
pub use transport::{ApiError, ClientBuilder};

/// The version of this SDK, as declared in its Cargo manifest.
///
/// ```
/// use artifactory_sdk::SDK_VERSION;
///
/// println!("SDK version: {SDK_VERSION}");
/// # assert_eq!(SDK_VERSION, env!("CARGO_PKG_VERSION"));
/// ```
pub const SDK_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Failures omit credentials, URLs and response bodies from diagnostics.
#[derive(Debug)]
#[non_exhaustive]
pub enum Error {
    /// Missing environment setting or invalid client option.
    Configuration(&'static str),
    /// Empty, relative or ambiguous path component.
    InvalidPath,
    /// Request construction, network or response transfer failed.
    Transport(reqwest::Error),
    /// JFrog returned a non-success status.
    Http(StatusCode),
    /// Structured JFrog error with an explicit accessor for sensitive details.
    Api(ApiError),
    /// Local file or output writer failed.
    Io(std::io::Error),
    /// A transfer checksum differed from the expected SHA-256.
    ChecksumMismatch,
    /// The response did not match the expected format.
    InvalidResponse,
    /// Access returned a previously visited page cursor.
    RepeatedCursor,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Configuration(message) => f.write_str(message),
            Self::InvalidPath => f.write_str("invalid JFrog path component"),
            Self::Transport(e) => write!(f, "JFrog request failed ({e})"),
            Self::Http(status) => write!(f, "JFrog returned HTTP {status}"),
            Self::Api(e) => write!(f, "JFrog returned HTTP {}", e.status),
            Self::Io(e) => write!(f, "artifact I/O failed ({})", e.kind()),
            Self::ChecksumMismatch => f.write_str("artifact SHA-256 mismatch"),
            Self::InvalidResponse => f.write_str("unexpected JFrog response"),
            Self::RepeatedCursor => f.write_str("JFrog repeated a pagination cursor"),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Transport(e) => Some(e),
            Self::Io(e) => Some(e),
            _ => None,
        }
    }
}

impl From<reqwest::Error> for Error {
    fn from(e: reqwest::Error) -> Self {
        Self::Transport(e.without_url())
    }
}

/// Reusable connection pool scoped to one JFrog Platform installation.
#[derive(Clone)]
pub struct Client {
    http: reqwest::Client,
    policy: std::sync::Arc<Policy>,
    base: Url,
    username: Option<String>,
    secret: String,
}

impl fmt::Debug for Client {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Client").finish_non_exhaustive()
    }
}

impl Client {
    /// Read JFROG_URL and JFROG_ACCESS_TOKEN.
    pub fn from_env() -> Result<Self, Error> {
        Self::new(
            &env::var("JFROG_URL").map_err(|_| Error::Configuration("set JFROG_URL"))?,
            &env::var("JFROG_ACCESS_TOKEN")
                .map_err(|_| Error::Configuration("set JFROG_ACCESS_TOKEN"))?,
        )
    }

    /// Use a bearer token with an HTTPS platform URL, optionally ending in /artifactory.
    pub fn new(url: &str, token: &str) -> Result<Self, Error> {
        Self::builder(url, token).build()
    }

    /// Use HTTP Basic authentication with a username and password or token.
    pub fn with_basic(url: &str, username: &str, password: &str) -> Result<Self, Error> {
        Self::builder(url, password).basic_auth(username).build()
    }

    /// Configure a bearer client before building it.
    pub fn builder(url: &str, token: &str) -> ClientBuilder {
        ClientBuilder::new(url, token)
    }

    fn connect(
        url: &str,
        username: Option<String>,
        secret: &str,
        http: reqwest::Client,
        policy: Policy,
    ) -> Result<Self, Error> {
        if username
            .as_ref()
            .is_some_and(|s| s.trim().is_empty() || s.contains(':'))
        {
            return Err(Error::Configuration("invalid JFrog username"));
        }
        let invalid = || {
            Error::Configuration(
                "expected a JFrog HTTPS URL without credentials, query or fragment",
            )
        };
        let mut base = Url::parse(url.trim_end_matches('/')).map_err(|_| invalid())?;
        let local = base.scheme() == "http"
            && matches!(base.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"));
        if !(base.scheme() == "https" || local)
            || !base.username().is_empty()
            || base.password().is_some()
            || base.query().is_some()
            || base.fragment().is_some()
        {
            return Err(invalid());
        }
        if base.path().ends_with("/artifactory") {
            base.path_segments_mut().map_err(|_| invalid())?.pop();
        }
        if secret.trim().is_empty()
            || (username.is_none() && !secret.bytes().all(|c| c.is_ascii_graphic()))
        {
            return Err(Error::Configuration("invalid JFrog credentials"));
        }
        Ok(Self {
            policy: std::sync::Arc::new(policy),
            http,
            base,
            username,
            secret: secret.into(),
        })
    }

    /// Build a platform-relative request from unencoded path segments.
    /// Each segment is encoded independently. Errors surface on send.
    pub fn request(&self, method: Method, segments: &[&str]) -> Request {
        let mut url = self.base.clone();
        if segments.is_empty()
            || segments.iter().any(|s| {
                matches!(*s, "" | "." | "..")
                    || s.contains(['/', '\\'])
                    || s.chars().any(char::is_control)
            })
        {
            return Request::invalid(Error::InvalidPath);
        }
        url.path_segments_mut()
            .expect("HTTP URLs support path segments")
            .pop_if_empty()
            .extend(segments);
        // Artifactory interprets literal semicolons as matrix properties.
        if url.path().contains(';') {
            url.set_path(&url.path().replace(';', "%3B"));
        }
        let read = matches!(method, Method::GET | Method::HEAD);
        let builder = self.http.request(method, url);
        Request {
            policy: self.policy.clone(),
            read,
            inner: Ok(match &self.username {
                Some(name) => builder.basic_auth(name, Some(&self.secret)),
                None => builder.bearer_auth(&self.secret),
            }),
        }
    }

    #[cfg(feature = "system")]
    /// Check Artifactory availability.
    pub async fn ping(&self) -> Result<(), Error> {
        if self
            .request(Method::GET, &["artifactory", "api", "system", "ping"])
            .text()
            .await?
            .trim()
            == "OK"
        {
            Ok(())
        } else {
            Err(Error::InvalidResponse)
        }
    }

    #[cfg(feature = "system")]
    /// Get Artifactory version information.
    pub fn version(&self) -> Request {
        self.request(Method::GET, &["artifactory", "api", "system", "version"])
    }
    #[cfg(feature = "repositories")]
    /// Repository management.
    pub fn repositories(&self) -> Repositories<'_> {
        Repositories(self)
    }
    #[cfg(feature = "users")]
    /// Access v2 users.
    pub fn users(&self) -> Access<'_> {
        Access(self, "users")
    }
    #[cfg(feature = "groups")]
    /// Access v2 groups.
    pub fn groups(&self) -> Access<'_> {
        Access(self, "groups")
    }
    #[cfg(feature = "permissions")]
    /// Access v2 permission targets.
    pub fn permissions(&self) -> Access<'_> {
        Access(self, "permissions")
    }
    #[cfg(feature = "artifacts")]
    /// Artifact operations within a repository.
    pub fn artifacts<'a>(&'a self, repo: &'a str) -> Artifacts<'a> {
        Artifacts(self, repo)
    }
    #[cfg(feature = "search")]
    /// Execute Artifactory Query Language text.
    pub fn aql(&self, query: &str) -> Request {
        self.request(Method::POST, &["artifactory", "api", "search", "aql"])
            .body("text/plain", query.to_owned())
    }
    #[cfg(feature = "builds")]
    /// List build names.
    pub fn builds(&self) -> Request {
        self.request(Method::GET, &["artifactory", "api", "build"])
    }
    #[cfg(feature = "builds")]
    /// Get a specific build run.
    pub fn build(&self, name: &str, number: &str) -> Request {
        self.request(Method::GET, &["artifactory", "api", "build", name, number])
    }
    #[cfg(feature = "tokens")]
    /// Create an Access v1 token. Treat the response as a secret.
    pub fn create_token(&self, fields: &impl Serialize) -> Request {
        self.request(Method::POST, &["access", "api", "v1", "tokens"])
            .form(fields)
    }
}

/// Pending request. No network I/O takes place until awaited through a send method.
#[must_use]
pub struct Request {
    inner: Result<reqwest::RequestBuilder, Error>,
    policy: std::sync::Arc<Policy>,
    read: bool,
}

impl fmt::Debug for Request {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Request").finish_non_exhaustive()
    }
}

impl Request {
    fn invalid(error: Error) -> Self {
        Self {
            inner: Err(error),
            policy: Default::default(),
            read: false,
        }
    }
    fn map(mut self, f: impl FnOnce(reqwest::RequestBuilder) -> reqwest::RequestBuilder) -> Self {
        self.inner = self.inner.map(f);
        self
    }
    /// Deserialize JSON directly into a response model.
    pub async fn decode<T: DeserializeOwned>(self) -> Result<T, Error> {
        let bytes = self.response().await?.bytes().await?;
        serde_json::from_slice(&bytes).map_err(|_| Error::InvalidResponse)
    }
    /// Append query parameters.
    pub fn query(self, params: &impl Serialize) -> Self {
        self.map(|b| b.query(params))
    }
    /// Set a JSON body.
    pub fn json(self, value: &impl Serialize) -> Self {
        self.map(|b| b.json(value))
    }
    #[cfg(feature = "tokens")]
    /// Set a form body.
    pub fn form(self, value: &impl Serialize) -> Self {
        self.map(|b| b.form(value))
    }
    /// Set a raw or streaming body.
    pub fn body(self, media_type: &str, data: impl Into<reqwest::Body>) -> Self {
        self.map(|b| b.header(CONTENT_TYPE, media_type).body(data))
    }
    /// Override the default 60-second request timeout.
    pub fn timeout(self, duration: Duration) -> Self {
        self.map(|b| b.timeout(duration))
    }
    /// Return a successful response for incremental reading with Response::chunk.
    pub async fn response(self) -> Result<reqwest::Response, Error> {
        self.policy.execute(self.inner?, self.read).await
    }
    /// Read a UTF-8 response.
    pub async fn text(self) -> Result<String, Error> {
        String::from_utf8(self.response().await?.bytes().await?.to_vec())
            .map_err(|_| Error::InvalidResponse)
    }
    /// Read JSON, mapping empty successful responses to null.
    pub async fn send(self) -> Result<Value, Error> {
        let bytes = self.response().await?.bytes().await?;
        if bytes.is_empty() {
            return Ok(Value::Null);
        }
        serde_json::from_slice(&bytes).map_err(|_| Error::InvalidResponse)
    }
}

#[cfg(feature = "repositories")]
/// Artifactory repository endpoints.
#[derive(Debug)]
pub struct Repositories<'a>(&'a Client);

#[cfg(feature = "repositories")]
/// Fields common to standard repository listings.
#[derive(Debug, Deserialize)]
pub struct Repository {
    /// Repository identifier.
    pub key: String,
    /// Local, remote, virtual or federated.
    #[serde(rename = "type")]
    pub kind: Option<String>,
    /// Package format.
    #[serde(rename = "packageType")]
    pub package_type: Option<String>,
}

#[cfg(feature = "repositories")]
impl Repositories<'_> {
    /// List repositories using the standard endpoint.
    pub async fn list(&self) -> Result<Vec<Repository>, Error> {
        self.0
            .request(Method::GET, &["artifactory", "api", "repositories"])
            .decode()
            .await
    }
    /// List repository configurations including federation status.
    pub fn list_v3(&self) -> Request {
        self.0
            .request(Method::GET, &["artifactory", "api", "v3", "repositories"])
    }
    /// Request v3 batch repository configurations.
    pub fn batch_v3(&self) -> Request {
        self.0.request(
            Method::GET,
            &["artifactory", "api", "v3", "repositories", "batch"],
        )
    }
    /// Read package-specific v2 configuration.
    pub fn get_v2(&self, key: &str) -> Request {
        self.0.request(
            Method::GET,
            &["artifactory", "api", "v2", "repositories", key],
        )
    }
    /// Create a repository. Read the confirmation with text().
    pub fn create(&self, key: &str, config: &impl Serialize) -> Request {
        self.0
            .request(Method::PUT, &["artifactory", "api", "repositories", key])
            .json(config)
    }
    /// Update configuration. Read the confirmation with text().
    pub fn update(&self, key: &str, config: &impl Serialize) -> Request {
        self.0
            .request(Method::POST, &["artifactory", "api", "repositories", key])
            .json(config)
    }
    /// Delete a repository and its contents.
    pub fn delete(&self, key: &str) -> Request {
        self.0
            .request(Method::DELETE, &["artifactory", "api", "repositories", key])
    }
}

#[cfg(any(feature = "users", feature = "groups", feature = "permissions"))]
/// Access v2 collection of users, groups or permissions.
#[derive(Debug)]
pub struct Access<'a>(&'a Client, &'static str);

#[cfg(any(feature = "users", feature = "groups", feature = "permissions"))]
impl Access<'_> {
    /// Request one page with optional query filters.
    pub fn page(&self) -> Request {
        self.0
            .request(Method::GET, &["access", "api", "v2", self.1])
    }
    /// Stream one page at a time. Dropping the stream stops pagination.
    pub fn pages(&self) -> impl Stream<Item = Result<Vec<Value>, Error>> + '_ {
        futures_util::stream::try_unfold(
            (HashSet::new(), Some(String::new())),
            move |(mut seen, cursor)| async move {
                let Some(cursor) = cursor else {
                    return Ok(None);
                };
                let mut request = self.page().query(&[("limit", 1000)]);
                if !cursor.is_empty() {
                    request = request.query(&[("cursor", cursor)]);
                }
                let mut page = request.send().await?;
                let items = page
                    .get_mut(self.1)
                    .and_then(Value::as_array_mut)
                    .map(std::mem::take)
                    .ok_or(Error::InvalidResponse)?;
                let next = match page.get("cursor") {
                    None | Some(Value::Null) => None,
                    Some(Value::String(s)) if s.is_empty() => None,
                    Some(Value::String(s)) if seen.insert(s.clone()) => Some(s.clone()),
                    Some(Value::String(_)) => return Err(Error::RepeatedCursor),
                    _ => return Err(Error::InvalidResponse),
                };
                Ok(Some((items, (seen, next))))
            },
        )
    }
    /// Collect every page, rejecting malformed responses and cursor cycles.
    pub async fn list(&self) -> Result<Vec<Value>, Error> {
        self.pages().try_concat().await
    }
    /// Deserialize each item while collecting paginated results.
    pub async fn list_as<T: DeserializeOwned>(&self) -> Result<Vec<T>, Error> {
        self.pages()
            .map_ok(|page| {
                futures_util::stream::iter(
                    page.into_iter()
                        .map(|v| serde_json::from_value(v).map_err(|_| Error::InvalidResponse)),
                )
            })
            .try_flatten()
            .try_collect()
            .await
    }
    /// Fetch one resource by name.
    pub fn get(&self, name: &str) -> Request {
        self.0
            .request(Method::GET, &["access", "api", "v2", self.1, name])
    }
    /// Create a resource with a JSON payload.
    pub fn create(&self, data: &impl Serialize) -> Request {
        self.0
            .request(Method::POST, &["access", "api", "v2", self.1])
            .json(data)
    }
    /// Patch a user or group, or replace a permission target in full.
    pub fn update(&self, name: &str, data: &impl Serialize) -> Request {
        let method = if self.1 == "permissions" {
            Method::PUT
        } else {
            Method::PATCH
        };
        self.0
            .request(method, &["access", "api", "v2", self.1, name])
            .json(data)
    }
    /// Delete one resource.
    pub fn delete(&self, name: &str) -> Request {
        self.0
            .request(Method::DELETE, &["access", "api", "v2", self.1, name])
    }
}

#[cfg(feature = "artifacts")]
/// Artifact paths use slash-separated, unencoded names relative to the repository.
#[derive(Debug)]
pub struct Artifacts<'a>(&'a Client, &'a str);

#[cfg(feature = "artifacts")]
impl Artifacts<'_> {
    fn request(&self, method: Method, path: &str, storage: bool) -> Request {
        let mut parts = vec!["artifactory"];
        if storage {
            parts.extend(["api", "storage"]);
        }
        parts.push(self.1);
        parts.extend(path.split('/'));
        self.0.request(method, &parts)
    }
    /// Read storage metadata.
    pub fn info(&self, path: &str) -> Request {
        self.request(Method::GET, path, true)
    }
    /// Retrieve binary content using response().await and read chunks as needed.
    pub fn download(&self, path: &str) -> Request {
        self.request(Method::GET, path, false)
    }
    /// Deploy or overwrite an artifact.
    pub fn deploy(&self, path: &str, data: impl Into<reqwest::Body>) -> Request {
        self.request(Method::PUT, path, false)
            .body("application/octet-stream", data)
    }
    /// Delete an artifact or folder.
    pub fn delete(&self, path: &str) -> Request {
        self.request(Method::DELETE, path, false)
    }
}
