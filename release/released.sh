#!/usr/bin/env bash
# Prints the tag GitHub calls the latest release, or nothing. This one pointer decides what is live.
set -euo pipefail
gh release list --repo "$GITHUB_REPOSITORY" --exclude-drafts --exclude-pre-releases --limit 100 \
  --json tagName,isLatest --jq '.[] | select(.isLatest) | .tagName'
