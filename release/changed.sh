#!/usr/bin/env bash
# Prints rust=false when the changes from commit $BEFORE to commit $AFTER are all in the site, and rust=true otherwise.
# A version without a tag is about to be released, so its commit is always tested in full.
set -euo pipefail
version=$(release/version.sh)
rust=true
if [[ ${BEFORE:-} =~ ^[0-9a-f]{40}$ && ! $BEFORE =~ ^0+$ ]] &&
  gh api "repos/$GITHUB_REPOSITORY/git/ref/tags/v$version" > /dev/null 2>&1 &&
  files=$(gh api "repos/$GITHUB_REPOSITORY/compare/$BEFORE...$AFTER" --jq '.files[].filename' 2> /dev/null); then
  # GitHub names at most 300 files.
  if [[ $(wc -l <<<"$files") -lt 300 ]] && ! grep -qvE '^apps/web/|(^|/)AGENTS\.md$' <<<"$files"; then rust=false; fi
fi
echo "rust=$rust"
