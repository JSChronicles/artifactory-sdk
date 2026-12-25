# Contributing

Branch from main. Use a descriptive prefix such as `feat/`, `fix/` or `docs/`.
Keep unit tests next to the code, CLI tests in `tests/` and runnable public
examples in doc comments. Run the [local checks](../README.md#local-checks).

In your pull request, explain the behavior change and how you verified it.
Include sample output for CLI changes. Report sensitive bugs through the
[security policy](SECURITY.md).

## Releases

Google Release Please updates a release PR on pushes to `main`. It manages
Cargo.toml, Cargo.lock, CHANGELOG.md and the version in
`.release-please-manifest.json`. Keep these versions in sync.

| Conventional Commit | Before 1.0 | From 1.0 |
| --- | --- | --- |
| `fix:`, `perf:`, `revert:` | Patch | Patch |
| `feat:` | Patch | Minor |
| `feat!:` or a `BREAKING CHANGE:` footer | Minor | Major |

Ordinary `docs:`, `chore:`, `ci:` and `test:` commits alone do not trigger a
release. Review the full change history and mark breaking changes explicitly.
The workflow checks proposed versions against the previous tag with
`cargo-semver-checks`. A compatibility failure blocks the release. Correct
the PR before merging. GitHub may require approval to run bot PR checks.

Merge the reviewed release PR to create the GitHub Release and tag after
validation. Only a newly created release can publish its tagged commit
through crates.io Trusted Publishing. Manual runs only validate.

If the upload fails after tagging, verify the version is absent on crates.io
and use **Re-run failed jobs** on that run to retry the publish job with
the original outputs. Do not move the tag or rerun the entire workflow.
