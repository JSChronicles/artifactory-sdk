# Repository setup

Maintainers in [CODEOWNERS](../CODEOWNERS) review changes. Give owners write
access and configure the main branch to require review and a passing Rust check.

Before sharing a new project, enable private vulnerability reporting and
review [Dependabot](../.github/dependabot.yml). It groups monthly Cargo and
GitHub Actions updates. Create the configured dependency labels.

To enable automatic PR labels, create the labels listed in
[labeler.yml](../.github/labeler.yml), then set the Actions repository variable
`ENABLE_PR_LABELER` to `true`. The workflow reads branch names and uses the
base repository configuration.

To distribute this repository as a GitHub template, enable **Template repository**
in the repository's general settings.
