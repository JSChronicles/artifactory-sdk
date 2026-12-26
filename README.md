# artifactory-sdk

[![Rust CI](https://github.com/JSChronicles/artifactory-sdk/actions/workflows/rust.yaml/badge.svg)](https://github.com/JSChronicles/artifactory-sdk/actions/workflows/rust.yaml)

Unofficial async Rust client for JFrog Artifactory and Access. Reuse one
client across Tokio tasks to share its connection pool.

## Quick start

Run `cargo add artifactory-sdk` to install the latest release. See
[crates.io](https://crates.io/crates/artifactory-sdk) for available releases
and [docs.rs](https://docs.rs/artifactory-sdk) for the API reference.

```toml
[dependencies]
artifactory-sdk = "0.3.1"
tokio = { version = "1", features = ["macros", "rt", "io-util"] }
```

Set `JFROG_URL` to your platform URL (for example `https://acme.jfrog.io`)
and provide `JFROG_ACCESS_TOKEN` through your secret manager. A trailing
`/artifactory` is optional. Reverse proxy path prefixes are preserved.

```rust
use artifactory_sdk::{ClientConfig, Error};

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Error> {
    let client = ClientConfig::default().from_env()?;
    client.ping().await?;
    for repo in client.repositories().list().await? {
        println!("{}", repo.key);
    }
    Ok(())
}
```

To supply credentials directly, call `config.bearer(url, token)` or
`config.basic(url, username, password_or_token)` on a `ClientConfig`. HTTPS is required
except on localhost and loopback addresses. Redirects return an HTTP error,
including redirects to external artifact storage. Use the direct platform URL.

## Cargo features

The default `full` feature enables all endpoints, file transfers and the CLI.
Tracing is opt-in. To use just the repository and user APIs, select those
features in your dependency declaration.

```toml
[dependencies]
artifactory-sdk = { version = "0.3.1", default-features = false, features = ["repositories", "users"] }
```

With no features, you can still build a `Client`, call `request()` with a
platform-relative path, decode responses and run concurrent requests with
`send_all()`. Enable individual features or combine them using the groups below.

| Feature | What it enables |
| --- | --- |
| `artifactory` | `repositories`, `artifacts`, `builds`, `search` (AQL and dependency search), `system` (ping and version), `legacy-security` (API keys and encrypted passwords) |
| `access` | `users`, `groups`, `permissions`, `tokens` (including `Request::form`), `projects` (including roles) |
| `transfers` | `artifacts` plus file uploads, checksum deployment and verified downloads |
| `cli` | Read-only binary, `system` and `repositories` |
| `xray`, `lifecycle`, `distribution` | Independent features for scan summaries, Release Bundle v2 and Distribution v1 respectively |
| `tracing` | Request attempt and status events |

Use `artifacts` alone for ordinary uploads, downloads, metadata and matrix
properties. Enable `transfers` to add SHA-256 verification and file streaming.
The inventory example requires `repositories` and `users`. The Quick Start also calls `ping()`, which requires `system` when defaults are disabled.

## Read-only CLI

These commands contact your configured instance. Keep configuration output
private. Ping checks availability. Use a protected endpoint to verify access.

```sh
cargo run --locked -- ping
cargo run --locked -- version
cargo run --locked -- repositories
cargo run --locked -- repositories-v3
cargo run --locked --example inventory
```

The [inventory example](examples/inventory.rs) queries repositories and Access
users concurrently. It requires permission to list both.

## API coverage

JFrog versions individual endpoints. Select the method your installation supports.
The SDK does not retry writes or silently switch versions.

| Resource | Operations |
| --- | --- |
| Repositories | `repositories().list().await` returns typed summaries. Use `get_v2(key)` for [configuration](https://docs.jfrog.com/artifactory/reference/getrepositoryconfigurationv2), `list_v3()` or `batch_v3()` for [v3 federation details](https://docs.jfrog.com/artifactory/docs/federated-repository-rest-api-reference-index). Create, update and delete use the standard routes. |
| Access v2 | `users()`, `groups()` and `permissions()` provide list, page, get, create, update and delete. List follows cursors. Update replaces the entire permission target and patches users or groups. |
| Artifacts | List, metadata, statistics, properties, copy, move, deploy, download and delete. Pass unencoded paths like `dir/package.zip`. |
| Search and builds | AQL, dependency search, build runs, publish, promote, compare, rename and delete. |
| Access v1 | Token list, create, refresh, revoke by ID or value, project list and project roles. |
| Administration | User unlock, group memberships, service users with UI access disabled, and legacy API key management. |
| Other JFrog services | Xray v2 artifact summaries, Distribution v1 and Release Bundle v2 version listings. |

Request builders run when you await `send()` for JSON (empty responses become
null), `decode::<T>()` for typed JSON, `text()` for confirmations, or
`response()` for raw data. Use `error.status()` for HTTP failures. For
`Error::Api(details)`, inspect `details.messages()` explicitly. Messages, token
responses and repository configurations can contain secrets.

## Async requests

Create a reusable configuration with `let config = ClientConfig::default();`.
When migrating from the previous API, move any builder settings onto the
configuration and choose how to supply credentials when creating each client.

| Previous API | Replacement |
| --- | --- |
| `Client::from_env()` | `config.from_env()` |
| `Client::new(url, token)` | `config.bearer(url, token)` |
| `Client::with_basic(url, user, password)` | `config.basic(url, user, password)` |
| `Client::builder(url, token).build()` | `config.bearer(url, token)` |
| `Client::builder(url, password).basic_auth(user).build()` | `config.basic(url, user, password)` |

```rust
use artifactory_sdk::{ClientConfig, Error, User};
use std::time::Duration;

async fn inventory(url: &str, token: &str) -> Result<(), Error> {
    let config = ClientConfig::default()
        .connect_timeout(Duration::from_secs(5))
        .timeout(Duration::from_secs(60))
        .min_interval(Duration::from_millis(100))
        .retries(2);
    let client = config.bearer(url, token)?;
    let users = client.users();
    let federated = client.repositories().list_v3().query(&[("federated", true)]);
    let (people, repos) = tokio::try_join!(users.list_as::<User>(), federated.send())?;
    println!("{} users", people.len());
    Ok(())
}
```

Use `proxy(url)` and `root_ca_pem(bytes)` on `ClientConfig` for enterprise
networks. Client clones share the minimum interval between request starts.
The default is no pacing and a 60-second timeout per attempt. Replayable GET
and HEAD requests retry twice on connect failures, timeouts before headers,
and HTTP 408, 429, 500, 502, 503 or 504. Backoff starts at 200 ms and doubles
up to 6.4 seconds. Retry-After accepts seconds or an HTTP date and can extend
the wait to 60 seconds. Longer waits, invalid values or multiple `Retry-After`
headers return the error immediately. Set `retries(0)` to disable retries.
Writes and partially consumed bodies are never replayed.

Use `users.pages()` with `futures_util::TryStreamExt` and `std::pin::pin!`
for one page at a time. `client.send_all(requests, limit).await` takes a
`NonZeroUsize` concurrency limit and returns one JSON result per request
in input order. Enable the optional `tracing` feature to emit attempt and
status events through your application's subscriber.

## Artifact transfers

```rust
use artifactory_sdk::{Client, Error};

async fn verify(client: &Client, expected_sha256: &str) -> Result<(), Error> {
    let files = client.artifacts("libs");
    let mut sink = tokio::io::sink();
    let bytes = files.download_verified("release.zip", &mut sink, expected_sha256).await?;
    println!("Verified {bytes} bytes");
    Ok(())
}
```

Use a temporary file as the writer to keep the download. Only publish it
after verification succeeds. A failed transfer can leave unverified bytes.
For uploads, `files.deploy_file("release.zip", local_path).await?.send().await?`
reads the file twice, first to compute SHA-256 and then to stream the body
with the checksum header. Keep the file unchanged during both passes.
Use `deploy_by_checksum` for an existing binary or add
`with_properties(&[("stage", "test")])` to a deployment request.

For other endpoints, supply individual unencoded platform path segments to
`client.request(artifactory_sdk::Method::GET, &["access", "api", "v2", "users"])`.
Use `query`, `json`, `form` or `body` as needed. The SDK leaves endpoint-specific
JSON fields and validation to your application and JFrog.

## Live checks

With the environment variables above, run the opt-in read-only tests using
`cargo test --locked --test live -- --ignored`. These query ping, version,
repositories, the first repository's v2 configuration if available, Access
users and v3 repositories. They need suitable privileges and server versions.

## Local checks

```sh
cargo fmt --all --check
cargo clippy --locked --all-targets --all-features -- -D warnings
cargo test --locked --no-default-features
cargo test --locked --no-default-features --features transfers --test api
cargo test --locked --all-features
cargo doc --locked --all-features --no-deps
cargo build --locked --release
```

Run `cargo fmt --all` to apply formatting. The [CI workflow](.github/workflows/rust.yaml)
also treats rustdoc warnings as errors. To run formatting and Clippy on each
commit, install [prek](https://github.com/j178/prek) and run these commands
from the repository root. The hooks are defined in [prek.toml](prek.toml).

```sh
prek install
prek run --all-files
```

Run `cargo test --locked --all-features` separately before opening a pull request.

## Conventions

Use `snake_case` for modules and functions, `UpperCamelCase` for types and
`SCREAMING_SNAKE_CASE` for constants. Use `cargo add` to add dependencies
and review both manifest and lockfile changes.

[Contributing](docs/CONTRIBUTING.md) · [Support](docs/SUPPORT.md) · [Changelog](CHANGELOG.md)

## License

artifactory-sdk is licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE) or [https://www.apache.org/licenses/LICENSE-2.0](https://www.apache.org/licenses/LICENSE-2.0))
- MIT license ([LICENSE-MIT](LICENSE-MIT) or [https://opensource.org/licenses/MIT](https://opensource.org/licenses/MIT))

at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted
for inclusion in artifactory-sdk by you, as defined in the Apache-2.0 license,
shall be dually licensed as above, without any additional terms or conditions.
