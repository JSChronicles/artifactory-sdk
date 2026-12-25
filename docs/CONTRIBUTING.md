# Contributing

Branch from main. Use a descriptive prefix such as `feat/`, `fix/` or `docs/`.
Keep unit tests next to the code, CLI tests in `tests/` and runnable public
examples in doc comments. Run the [local checks](../README.md#local-checks).

In your pull request, explain the behavior change and how you verified it.
Include sample output for CLI changes. Report sensitive bugs through the
[security policy](SECURITY.md).

## Releases

Review and merge the original PR into `main`. There is no release PR.
[Python Semantic Release](https://python-semantic-release.readthedocs.io/)
uses Conventional Commits since the latest release tag to update Cargo.toml,
Cargo.lock and CHANGELOG.md. [Downstream Release Sync](../.github/downstream-release-sync.yml)
updates both README dependency examples before packaging. Keep the rules in
sync with the examples. Each must match for the release to proceed.

| Change while the SDK is at 0.x | Result |
| --- | --- |
| `feat:`, `fix:`, `perf:`, `revert:` | Patch |
| `feat!:`, `fix!:` or a `BREAKING CHANGE:` footer | Minor |
| Ordinary `docs:`, `ci:`, `chore:` or `test:` alone | No release |

Keep the Conventional Commit title when squash merging. Configure the
[release parser](../.github/releaserc.toml) for stable feature bumps when
moving to 1.0. Manual workflow runs only validate.

Before tagging, the workflow checks API compatibility, runs the Rust checks
and verifies the package. The `python-release-bot` app uses Contents write
access and its main ruleset bypass to push the tested version commit and
tag together. Configure `PYTHON_RELEASE_BOT_CLIENT_ID` and
`PYTHON_RELEASE_BOT_PRIVATE_KEY` as repository secrets. No PR write access
is needed. If main advances, the push fails and preserves the newer commits.

GitHub creates the release for the tag. The `crates-io` environment publishes
the same commit through Trusted Publishing. If publication fails, confirm
the version is absent from crates.io before re-running failed jobs. Never
move an existing release tag.
