#!/usr/bin/env bash
# Says what the changes from commit $BEFORE to commit $AFTER may break. Prints
#   rust=false     when all of them are in the site
#   install=false  when none is in the install scripts or their tests
# A version without a tag is about to be released, so its commit is always tested in full.
set -euo pipefail
version=$(release/version.sh)
rust=true install=true
if [[ ${BEFORE:-} =~ ^[0-9a-f]{40}$ && ! $BEFORE =~ ^0+$ ]] &&
  gh api "repos/$GITHUB_REPOSITORY/git/ref/tags/v$version" > /dev/null 2>&1 &&
  files=$(gh api "repos/$GITHUB_REPOSITORY/compare/$BEFORE...$AFTER" --jq '.files[].filename' 2> /dev/null); then
  # GitHub names at most 300 files.
  if [[ $(wc -l <<<"$files") -lt 300 ]]; then
    if ! grep -qvE '^apps/web/|(^|/)AGENTS\.md$' <<<"$files"; then rust=false; fi
    if ! grep -qE '^release/(install|pack|tests/)|^\.github/' <<<"$files"; then install=false; fi
  fi
fi
printf '%s\n' "rust=$rust" "install=$install"
