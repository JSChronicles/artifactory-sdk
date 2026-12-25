//! Common response fields. Use Request::send to retain additional fields.
use serde::Deserialize;
use serde_json::Value;
use std::collections::BTreeMap;
use std::fmt;

/// Access user or user summary.
#[derive(Debug, Deserialize)]
pub struct User {
    /// Username.
    pub username: String,
    /// Email.
    pub email: Option<String>,
    /// Whether the user has administrator privileges.
    pub admin: Option<bool>,
    /// Whether interactive login is disabled.
    pub disable_ui_access: Option<bool>,
    /// Groups.
    pub groups: Option<Vec<String>>,
    /// Resource URI.
    pub uri: Option<String>,
}

/// Access group or group summary.
#[derive(Debug, Deserialize)]
pub struct Group {
    /// Name.
    #[serde(alias = "group_name")]
    pub name: String,
    /// Description.
    pub description: Option<String>,
    /// Members.
    pub members: Option<Vec<String>>,
    /// Resource URI.
    pub uri: Option<String>,
}

/// Access permission or permission summary.
#[derive(Debug, Deserialize)]
pub struct Permission {
    /// Name.
    pub name: String,
    /// Description.
    pub description: Option<String>,
    /// Resources.
    pub resources: Option<BTreeMap<String, PermissionResource>>,
    /// Resource URI.
    pub uri: Option<String>,
}

/// Permission rules for one resource type.
#[derive(Debug, Deserialize)]
pub struct PermissionResource {
    /// Granted actions.
    pub actions: Option<Actions>,
    /// Targets.
    pub targets: Option<BTreeMap<String, Value>>,
}

/// User and group action grants.
#[derive(Debug, Deserialize)]
pub struct Actions {
    /// Users.
    pub users: Option<BTreeMap<String, Vec<String>>>,
    /// Groups.
    pub groups: Option<BTreeMap<String, Vec<String>>>,
}

/// Common fields of a repository configuration.
#[derive(Debug, Deserialize)]
pub struct RepositoryConfig {
    /// Key.
    pub key: String,
    /// Repository class, such as local or remote.
    pub rclass: Option<String>,
    /// Package type.
    #[serde(alias = "packageType")]
    pub package_type: Option<String>,
    /// Federated.
    pub federated: Option<bool>,
    /// Members.
    pub members: Option<Vec<FederationMember>>,
}

/// Federation member endpoint.
#[derive(Debug, Deserialize)]
pub struct FederationMember {
    /// Member URL.
    pub url: String,
    /// Server-reported flag, either a boolean or a string.
    pub enabled: Option<Value>,
}

/// Artifact storage metadata.
#[derive(Debug, Deserialize)]
pub struct ArtifactInfo {
    /// Repo.
    pub repo: String,
    /// Path.
    pub path: String,
    /// Size in bytes.
    #[serde(default, deserialize_with = "size_bytes")]
    pub size: Option<u64>,
    /// Checksums.
    pub checksums: Option<Checksums>,
}

/// Artifact checksum values.
#[derive(Debug, Deserialize)]
pub struct Checksums {
    /// SHA-256 in hexadecimal.
    pub sha256: Option<String>,
    /// SHA-1 in hexadecimal.
    pub sha1: Option<String>,
    /// MD5 in hexadecimal.
    pub md5: Option<String>,
}

/// Storage file listing.
#[derive(Debug, Deserialize)]
pub struct ArtifactList {
    /// Files.
    pub files: Vec<ArtifactEntry>,
}

/// File or folder within a listing.
#[derive(Debug, Deserialize)]
pub struct ArtifactEntry {
    /// Resource URI.
    pub uri: String,
    /// Whether this entry is a folder.
    pub folder: bool,
    /// Size in bytes.
    #[serde(default, deserialize_with = "size_bytes")]
    pub size: Option<u64>,
}

/// Artifact download statistics.
#[derive(Debug, Deserialize)]
pub struct ArtifactStats {
    /// Download count.
    #[serde(alias = "downloadCount")]
    pub download_count: u64,
    /// Last download time in milliseconds since the Unix epoch.
    #[serde(alias = "lastDownloaded")]
    pub last_downloaded: Option<i64>,
}

/// Properties attached to one artifact.
#[derive(Debug, Deserialize)]
pub struct ArtifactProperties {
    /// Properties.
    pub properties: BTreeMap<String, Vec<String>>,
}

/// Build names returned by Artifactory.
#[derive(Debug, Deserialize)]
pub struct BuildList {
    /// Builds.
    pub builds: Option<Vec<BuildEntry>>,
}

/// Build or run reference.
#[derive(Debug, Deserialize)]
pub struct BuildEntry {
    /// Resource URI.
    pub uri: String,
    /// Started.
    pub started: Option<String>,
    /// Timestamp of the latest run.
    #[serde(alias = "lastStarted")]
    pub last_started: Option<String>,
}

/// Runs of a named build.
#[derive(Debug, Deserialize)]
pub struct BuildRuns {
    /// Run references for this build.
    #[serde(alias = "buildsNumbers")]
    pub builds_numbers: Option<Vec<BuildEntry>>,
}

/// Build info response.
#[derive(Debug, Deserialize)]
pub struct Build {
    /// Build info.
    #[serde(alias = "buildInfo")]
    pub build_info: BuildInfo,
}

/// Build run metadata.
#[derive(Debug, Deserialize)]
pub struct BuildInfo {
    /// Name.
    pub name: String,
    /// Number.
    pub number: String,
    /// Started.
    pub started: Option<String>,
}

/// AQL result rows.
#[derive(Debug, Deserialize)]
pub struct SearchResults {
    /// Results.
    pub results: Vec<Value>,
    /// Range.
    pub range: Option<Value>,
}

/// JFrog project.
#[derive(Debug, Deserialize)]
pub struct Project {
    /// Project key.
    pub project_key: String,
    /// Display name.
    pub display_name: Option<String>,
    /// Description.
    pub description: Option<String>,
}

/// Project role.
#[derive(Debug, Deserialize)]
pub struct Role {
    /// Name.
    pub name: String,
    /// Description.
    pub description: Option<String>,
    /// Granted actions.
    pub actions: Option<Vec<String>>,
}

/// Access token inventory.
#[derive(Debug, Deserialize)]
pub struct TokenList {
    /// Tokens.
    pub tokens: Vec<TokenInfo>,
}

/// Token metadata.
#[derive(Debug, Deserialize)]
pub struct TokenInfo {
    /// Token identifier.
    pub token_id: String,
    /// Subject.
    pub subject: Option<String>,
    /// Expiration time in seconds since the Unix epoch.
    pub expiry: Option<i64>,
}

/// Artifactory version.
#[derive(Debug, Deserialize)]
pub struct Version {
    /// Version.
    pub version: String,
    /// Revision.
    pub revision: Option<String>,
}
/// Newly created credentials. Debug omits the token values.
#[derive(Deserialize)]
pub struct AccessToken {
    /// Bearer credential.
    pub access_token: String,
    /// Refresh credential if requested.
    pub refresh_token: Option<String>,
    /// Lifetime in seconds.
    pub expires_in: Option<u64>,
    /// Token identifier.
    pub token_id: Option<String>,
}
impl fmt::Debug for AccessToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AccessToken").finish_non_exhaustive()
    }
}

// Artifactory may serialize byte counts as decimal strings in storage metadata.
fn size_bytes<'de, D: serde::Deserializer<'de>>(de: D) -> Result<Option<u64>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Size {
        Number(u64),
        Text(String),
    }
    match Option::<Size>::deserialize(de)? {
        Some(Size::Number(n)) => Ok(Some(n)),
        Some(Size::Text(s)) => s.parse().map(Some).map_err(serde::de::Error::custom),
        None => Ok(None),
    }
}
