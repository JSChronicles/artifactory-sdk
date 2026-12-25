#!/usr/bin/env bash
# Run on a clean, disposable checkout of main, without app credentials.
set -euo pipefail
version() { sed -n 's/^version = "\([^"]*\)"$/\1/p' Cargo.toml | head -n 1; }
baseline="v$(version)"
git merge-base --is-ancestor "refs/tags/$baseline" HEAD
if [[ $(git describe --tags --abbrev=0 --match 'v[0-9]*') != "$baseline" ]]; then
  echo "Cargo.toml does not match the latest reachable release tag" >&2
  exit 1
fi
echo "baseline=$baseline" >> "$GITHUB_OUTPUT"

# Semantic Release emits the previous tag even for a no-op. Only expose new tags.
env -u GITHUB_OUTPUT uvx --from python-semantic-release==10.5.3 semantic-release -c .github/releaserc.toml version \
  --no-commit --no-tag --no-push --no-vcs-release --skip-build
tag="v$(version)"
if [[ $tag == "$baseline" ]]; then
  echo "No release for this push"
  exit 0
fi
[[ $tag =~ ^v[0-9]+\.[0-9]+\.[0-9]+$ ]]
cargo update --workspace
git add -- Cargo.toml Cargo.lock CHANGELOG.md
git diff --cached --check
echo "tag=$tag" >> "$GITHUB_OUTPUT"
echo "tree=$(git write-tree)" >> "$GITHUB_OUTPUT"
git diff --cached --binary -- Cargo.toml Cargo.lock CHANGELOG.md | base64 -w0 > "$RUNNER_TEMP/release.patch"
echo "patch=$(cat "$RUNNER_TEMP/release.patch")" >> "$GITHUB_OUTPUT"
