# Changelog

<!-- version list -->

## v0.4.0 (2026-12-26)

### Features

- Make ClientConfig the sole entry point for creating clients
  ([`8545fc1`](https://github.com/JSChronicles/artifactory-sdk/commit/8545fc19d0d0a437aa13725f1707a55324d327ef))

- Replace ClientBuilder with reusable ClientConfig
  ([`309fcf0`](https://github.com/JSChronicles/artifactory-sdk/commit/309fcf0bcc97fbc686525b2aa985297a50a4d79f))

### Breaking Changes

- Replace Client::new, Client::with_basic and Client::from_env with bearer, basic and from_env on a
  ClientConfig instance.


## v0.3.1 (2026-12-26)

### Bug Fixes

- Preserve server errors for invalid or repeated Retry-After headers
  ([`45f8676`](https://github.com/JSChronicles/artifactory-sdk/commit/45f86767d78097f1ca885ba2fc0bb0badd4110a8))


## v0.3.0 (2026-12-25)

### Features

- Make SDK resources and transfers selectable with Cargo features
  ([`b59fb49`](https://github.com/JSChronicles/artifactory-sdk/commit/b59fb496691d5b6b6428efec782f7f4533665afb))

### Breaking Changes

- Consumers using default-features = false must enable full or select the resources they use.


## Unreleased

- Select API families, resources, file transfers and the CLI with Cargo features. Default builds retain the complete API. Consumers disabling defaults must opt into the resources they use.
- Honor HTTP dates in Retry-After headers for replayable reads within the existing 60-second limit.

## [0.2.0](https://github.com/JSChronicles/artifactory-sdk/compare/v0.1.1...v0.2.0) (2026-12-25)


### Features

* expose the SDK version for diagnostics ([4afb944](https://github.com/JSChronicles/artifactory-sdk/commit/4afb9448beb44ac74e7d3447e4adf1a884d3908b))

## [0.1.1](https://github.com/JSChronicles/artifactory-sdk/compare/v0.1.0...v0.1.1) - 2026-12-25

### Other

- use the exact artifactory-sdk repository name in the license section
- automate crate releases through Release-plz pull requests

## [0.1.0] - 2026-12-25

- Add an asynchronous client for JFrog Artifactory and Access with optional tracing.
- Support artifact uploads and downloads, repository and user management, and paginated queries.
- Provide a read-only CLI for connectivity checks, version information and repository listings.
