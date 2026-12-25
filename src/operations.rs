use super::{Artifacts, Client, Error, Method, Repositories, Request};
use futures_util::{StreamExt, stream};
use serde::Serialize;
use serde_json::json;
use std::num::NonZeroUsize;

impl Client {
    /// Execute at most limit requests concurrently. Results retain input order.
    pub async fn send_all(
        &self,
        requests: impl IntoIterator<Item = Request>,
        limit: NonZeroUsize,
    ) -> Vec<Result<serde_json::Value, Error>> {
        stream::iter(requests)
            .map(Request::send)
            .buffered(limit.get())
            .collect()
            .await
    }
    /// List runs for a build.
    pub fn build_runs(&self, name: &str) -> Request {
        self.request(Method::GET, &["artifactory", "api", "build", name])
    }
    /// Publish build info. An existing run may be overwritten.
    pub fn publish_build(&self, body: &impl Serialize) -> Request {
        self.request(Method::PUT, &["artifactory", "api", "build"])
            .json(body)
    }
    /// Promote a specific run.
    pub fn promote_build(&self, name: &str, number: &str, body: &impl Serialize) -> Request {
        self.request(
            Method::POST,
            &["artifactory", "api", "build", "promote", name, number],
        )
        .json(body)
    }
    /// Delete builds according to the supplied JFrog deletion payload.
    pub fn delete_builds(&self, body: &impl Serialize) -> Request {
        self.request(Method::POST, &["artifactory", "api", "build", "delete"])
            .json(body)
    }
    /// Rename a build.
    pub fn rename_build(&self, name: &str, to: &str) -> Request {
        self.request(
            Method::POST,
            &["artifactory", "api", "build", "rename", name],
        )
        .query(&[("to", to)])
    }
    /// Compare a run with an older run.
    pub fn build_diff(&self, name: &str, number: &str, older: &str) -> Request {
        self.build(name, number).query(&[("diff", older)])
    }
    /// Find builds that depend on an artifact identified by SHA-1.
    pub fn dependency_builds(&self, sha1: &str) -> Request {
        if sha1.len() != 40 || !sha1.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Request::invalid(Error::Configuration("invalid SHA-1"));
        }
        self.request(Method::GET, &["artifactory", "api", "search", "dependency"])
            .query(&[("sha1", sha1.to_ascii_lowercase())])
    }
    /// List Access tokens visible to the caller.
    pub fn tokens(&self) -> Request {
        self.request(Method::GET, &["access", "api", "v1", "tokens"])
    }
    /// Refresh a token. Treat the response as sensitive.
    pub fn refresh_token(&self, refresh: &str) -> Request {
        self.create_token(&[("grant_type", "refresh_token"), ("refresh_token", refresh)])
    }
    /// Revoke an Access token by ID.
    pub fn revoke_token(&self, id: &str) -> Request {
        self.request(Method::DELETE, &["access", "api", "v1", "tokens", id])
    }
    /// Revoke a token by its secret value.
    pub fn revoke_token_value(&self, value: &str) -> Request {
        self.request(Method::DELETE, &["access", "api", "v1", "tokens", "revoke"])
            .json(&json!({"token":value}))
    }
    /// Unlock an Access user.
    pub fn unlock_user(&self, name: &str) -> Request {
        self.request(
            Method::POST,
            &["access", "api", "v2", "users", name, "unlock"],
        )
    }
    /// Add or remove group memberships using an Access v2 patch.
    pub fn user_groups(&self, name: &str, body: &impl Serialize) -> Request {
        self.request(
            Method::PATCH,
            &["access", "api", "v2", "users", name, "groups"],
        )
        .json(body)
    }
    /// Add or remove members using an Access v2 patch.
    pub fn group_members(&self, name: &str, body: &impl Serialize) -> Request {
        self.request(
            Method::PATCH,
            &["access", "api", "v2", "groups", name, "members"],
        )
        .json(body)
    }
    /// List projects.
    pub fn projects(&self) -> Request {
        self.request(Method::GET, &["access", "api", "v1", "projects"])
    }
    /// List roles for a project.
    pub fn project_roles(&self, key: &str) -> Request {
        self.request(
            Method::GET,
            &["access", "api", "v1", "projects", key, "roles"],
        )
    }
    /// Query Xray v2 scan summaries by paths or checksums.
    pub fn xray_summary(&self, body: &impl Serialize) -> Request {
        self.request(Method::POST, &["xray", "api", "v2", "summary", "artifact"])
            .json(body)
    }
    /// List Release Bundle v2 versions.
    pub fn release_versions(&self, name: &str) -> Request {
        self.request(
            Method::GET,
            &["lifecycle", "api", "v2", "release_bundle", "records", name],
        )
    }
    /// Get Distribution Release Bundle v1 versions by name.
    pub fn distribution_versions(&self, name: &str) -> Request {
        self.request(
            Method::GET,
            &["distribution", "api", "v1", "release_bundle", name],
        )
    }
    /// Retrieve the encrypted password on legacy installations. Keep output private.
    pub fn encrypted_password(&self) -> Request {
        self.request(
            Method::GET,
            &["artifactory", "api", "security", "encryptedPassword"],
        )
    }
    /// Legacy API key management. POST creates, GET reads, PUT regenerates and DELETE revokes.
    pub fn api_key(&self, method: Method) -> Request {
        self.request(method, &["artifactory", "api", "security", "apiKey"])
    }
    /// Revoke a named user's legacy API key.
    pub fn revoke_user_api_key(&self, name: &str) -> Request {
        self.request(
            Method::DELETE,
            &["artifactory", "api", "security", "apiKey", name],
        )
    }
}

impl Repositories<'_> {
    /// Get standard repository configuration.
    pub fn get(&self, key: &str) -> Request {
        self.0
            .request(Method::GET, &["artifactory", "api", "repositories", key])
    }
}

impl Artifacts<'_> {
    /// List a folder. Use an empty path for the repository root.
    pub fn list(&self, path: &str, recursive: bool, folders: bool) -> Request {
        let request = if path.is_empty() {
            self.0
                .request(Method::GET, &["artifactory", "api", "storage", self.1])
        } else {
            self.info(path)
        };
        request.query(&[("list", "")]).query(&[
            ("deep", u8::from(recursive)),
            ("listFolders", u8::from(folders)),
        ])
    }
    /// Fetch download statistics.
    pub fn stats(&self, path: &str) -> Request {
        self.info(path).query(&[("stats", "")])
    }
    /// Get all properties.
    pub fn properties(&self, path: &str) -> Request {
        self.info(path).query(&[("properties", "")])
    }
    /// Set properties using JFrog's key=value;key=value syntax.
    pub fn set_properties(&self, path: &str, properties: &str, recursive: bool) -> Request {
        self.request(Method::PUT, path, true)
            .query(&[("properties", properties)])
            .query(&[("recursive", u8::from(recursive))])
    }
    /// Patch metadata with a property map. A null value deletes the property.
    pub fn update_properties(
        &self,
        path: &str,
        props: &impl Serialize,
        recursive: bool,
    ) -> Request {
        #[derive(Serialize)]
        struct Patch<'a, T> {
            props: &'a T,
        }
        self.action(Method::PATCH, "metadata", path)
            .query(&[("recursiveProperties", u8::from(recursive))])
            .json(&Patch { props })
    }
    fn action(&self, method: Method, op: &str, path: &str) -> Request {
        let mut parts = vec!["artifactory", "api", op, self.1];
        parts.extend(path.split('/'));
        self.0.request(method, &parts)
    }
    fn relocate(&self, op: &str, path: &str, to: &str, dry_run: bool) -> Request {
        if !to.contains('/')
            || to
                .split('/')
                .any(|s| matches!(s, "" | "." | "..") || s.contains('\\'))
        {
            return Request::invalid(Error::InvalidPath);
        }
        self.action(Method::POST, op, path)
            .query(&[("to", format!("/{to}"))])
            .query(&[("dry", u8::from(dry_run))])
    }
    /// Copy to a repository-qualified destination such as libs/new/file.zip.
    pub fn copy(&self, path: &str, to: &str, dry_run: bool) -> Request {
        self.relocate("copy", path, to, dry_run)
    }
    /// Move to a repository-qualified destination such as libs/new/file.zip.
    pub fn move_to(&self, path: &str, to: &str, dry_run: bool) -> Request {
        self.relocate("move", path, to, dry_run)
    }
}

impl Client {
    /// Create an Access user for automation with UI access disabled and no admin privileges.
    pub fn create_service_user(&self, username: &str, email: &str, password: &str) -> Request {
        self.users().create(&json!({"username":username,"email":email,"password":password,"admin":false,"disable_ui_access":true}))
    }
}
