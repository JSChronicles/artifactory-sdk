# Contributing

Branch from main. Use a descriptive prefix such as `feat/`, `fix/` or `docs/`.
Keep unit tests next to the code, CLI tests in `tests/` and runnable public
examples in doc comments. Run the [local checks](../README.md#local-checks).

In your pull request, explain the behavior change and how you verified it.
Include sample output for CLI changes. Report sensitive bugs through the
[security policy](SECURITY.md).

## Releases

Push changes to `main` using Conventional Commits. For a change to packaged
files, Release-plz opens or updates a release PR with the proposed version,
lockfile and changelog. While the SDK is at 0.x, use `fix:` for a patch and
`feat:` for a minor version.

Review the release PR and merge it when ready. The Release workflow checks
the merged code, publishes through crates.io Trusted Publishing, tags the
version and creates a GitHub Release. Leave the PR open to collect more
changes. Running the workflow manually only validates the package.
