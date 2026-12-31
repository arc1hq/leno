#!/usr/bin/env bash
# Usage: release/notes.sh 0.2.0. Prints that version's part of CHANGELOG.md, or fails when it has none.
# A release candidate has no part of its own: its notes are still under "Unreleased".
set -euo pipefail
part() { awk -v heading="## $1" '/^## / {inside = $0 == heading || index($0, heading " ") == 1; next} inside' CHANGELOG.md; }
notes=$(part "$1")
if [[ ! $notes =~ [^[:space:]] && $1 == *-rc.* ]]; then notes=$(part Unreleased); fi
[[ $notes =~ [^[:space:]] ]] && printf '%s\n' "$notes"
