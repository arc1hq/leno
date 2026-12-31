#!/usr/bin/env bash
# Usage: release/live.sh RELEASE [COMMIT]. Fails unless leno.rs may show COMMIT and offer RELEASE.
# RELEASE must be made from main and be GitHub's latest release. Before the first one, a published candidate will do.
# Released code must not have changed since. Text may.
set -euo pipefail
release=$1 commit=${2:-HEAD}
fail() { echo "::error::$*"; exit 1; }
[[ $release =~ ^v[0-9]+\.[0-9]+\.[0-9]+(-rc\.[0-9]+)?$ ]] || fail "'$release' is not a release tag"
git merge-base --is-ancestor "refs/tags/$release" "$commit" || fail "$release was not made from main"

latest=$(release/released.sh)
if [[ $release == *-* ]]; then
  # The site of a candidate has no latest.json, and without that file nobody can install.
  [[ -z $latest ]] || fail "$latest is out, so leno.rs cannot go back to a candidate. Leave the release empty"
  [[ $(release/state.sh "$release") == published ]] || fail "$release has no published GitHub release"
else
  [[ $release == "$latest" ]] || fail "$release is not the latest GitHub release. That is: ${latest:-none}"
fi

changed=$(git diff --name-only "refs/tags/$release" "$commit" -- crates examples Cargo.toml Cargo.lock ':(exclude)*.md')
[[ -z $changed ]] || fail "Code changed since $release, so the docs may describe things nobody can install yet. Release first. Changed: ${changed//$'\n'/, }"
echo "$commit may go live on top of $release"
