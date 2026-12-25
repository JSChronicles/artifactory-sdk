use super::{Artifacts, Error, Method, Request};
use sha2::{Digest, Sha256};
use std::path::Path;
use tokio::{
    fs::File,
    io::{AsyncReadExt, AsyncSeekExt, AsyncWrite, AsyncWriteExt},
};
use tokio_util::io::ReaderStream;

impl From<std::io::Error> for Error {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error)
    }
}

fn checksum(value: &str) -> Result<[u8; 32], Error> {
    let mut bytes = [0; 32];
    hex::decode_to_slice(value, &mut bytes)
        .map_err(|_| Error::Configuration("expected a 64-digit SHA-256"))?;
    Ok(bytes)
}

impl Artifacts<'_> {
    /// Ask Artifactory to deploy an existing binary without uploading its bytes.
    pub fn deploy_by_checksum(&self, path: &str, sha256: &str) -> Request {
        if let Err(error) = checksum(sha256) {
            return Request::invalid(error);
        }
        self.request(Method::PUT, path, false).map(|r| {
            r.header("X-Checksum-Deploy", "true")
                .header("X-Checksum-Sha256", sha256)
        })
    }

    /// Hash a local file, then stream it with a checksum for server-side validation.
    /// Keep the file unchanged until the returned request has completed.
    pub async fn deploy_file(
        &self,
        path: &str,
        source: impl AsRef<Path>,
    ) -> Result<Request, Error> {
        let mut file = File::open(source).await?;
        let mut hash = Sha256::new();
        let mut buf = vec![0; 65536];
        loop {
            let n = file.read(&mut buf).await?;
            if n == 0 {
                break;
            }
            hash.update(&buf[..n]);
        }
        let length = file.stream_position().await?;
        file.rewind().await?;
        let digest = hex::encode(hash.finalize());
        Ok(self
            .deploy(path, reqwest::Body::wrap_stream(ReaderStream::new(file)))
            .map(|r| {
                r.header("X-Checksum-Sha256", digest)
                    .header("Content-Length", length)
            }))
    }

    /// Stream to a writer and verify against an independently supplied SHA-256.
    /// Discard any written bytes on error, including a late checksum mismatch.
    pub async fn download_verified(
        &self,
        path: &str,
        writer: &mut (impl AsyncWrite + Unpin),
        sha256: &str,
    ) -> Result<u64, Error> {
        let expected = checksum(sha256)?;
        let mut response = self.download(path).response().await?;
        let mut hash = Sha256::new();
        let mut count = 0;
        while let Some(chunk) = response.chunk().await? {
            writer.write_all(&chunk).await?;
            hash.update(&chunk);
            count += chunk.len() as u64;
        }
        writer.flush().await?;
        if hash.finalize()[..] != expected {
            return Err(Error::ChecksumMismatch);
        }
        Ok(count)
    }
}

impl Request {
    /// Attach matrix properties to an artifact deployment. Repeat keys for multiple values.
    pub fn with_properties(mut self, properties: &[(&str, &str)]) -> Self {
        use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};
        self.inner = self.inner.and_then(|builder| {
            let (client, request) = builder.build_split();
            let mut request = request?;
            let mut path = request.url().path().to_owned();
            for &(key, value) in properties {
                if key.is_empty() {
                    return Err(Error::Configuration("empty property key"));
                }
                path.push(';');
                path.extend(utf8_percent_encode(key, NON_ALPHANUMERIC));
                path.push('=');
                path.extend(utf8_percent_encode(value, NON_ALPHANUMERIC));
            }
            request.url_mut().set_path(&path);
            Ok(reqwest::RequestBuilder::from_parts(client, request))
        });
        self
    }
}
