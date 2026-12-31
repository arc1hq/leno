#!/usr/bin/env bash
# Usage: release/tag.sh VERSION COMMIT. Tags the commit on GitHub. A tag that is already there must be on the same commit.
set -euo pipefail
version=$1 commit=$2 repo=repos/$GITHUB_REPOSITORY/git
if gh api "$repo/refs" -f ref="refs/tags/v$version" -f sha="$commit" --silent; then exit; fi
found=$(gh api "$repo/ref/tags/v$version" --jq .object.sha 2>/dev/null || true)
if [[ $found == "$commit" ]]; then echo "v$version is already on this commit."; exit; fi
if [[ $found =~ ^[0-9a-f]{40}$ ]]; then echo "::error::v$version is on another commit: $found"; exit 1; fi
# GitHub may refuse the workflow's token when main has got a changed workflow since. Nothing is public yet.
echo "::error::GitHub refused the tag. Push it yourself, then rerun the failed jobs: git push origin $commit:refs/tags/v$version"
exit 1
