#!/usr/bin/env bash
# Usage: release/state.sh v0.2.0. Prints what GitHub has for a tag: none, draft or published.
# Fails when it cannot know, so a network error never looks like "none".
set -euo pipefail
errors=$(mktemp)
trap 'rm -f "$errors"' EXIT
if draft=$(gh release view "$1" --json isDraft --jq .isDraft 2> "$errors"); then
  case $draft in
    true) echo draft ;;
    false) echo published ;;
    *) echo "::error::GitHub gave an unknown answer about $1: $draft" >&2; exit 1 ;;
  esac
elif grep -q 'release not found' "$errors"; then
  echo none
else
  echo "::error::Could not ask GitHub about $1: $(cat "$errors")" >&2
  exit 1
fi
