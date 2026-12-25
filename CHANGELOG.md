# Changelog

<!-- version list -->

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
