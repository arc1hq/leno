#!/usr/bin/env bash
# Usage: release/latest.sh 0.2.0 2027-02-01T10:00:00Z. Prints latest.json. Its shape is in latest.schema.json.
# It holds full addresses, so files can move later without breaking an installed leno.
set -euo pipefail
repo=https://github.com/arc1hq/leno
jq -n --arg version "$1" --arg date "$2" --arg notes "$repo/releases/tag/v$1" \
  --arg files "${LENO_FILES:-$repo/releases/download}/v$1/leno-$1-" '
  {schema: 1, version: $version, date: $date, notes: $notes, files: (
    ["aarch64-apple-darwin", "x86_64-unknown-linux-musl", "aarch64-unknown-linux-musl", "x86_64-pc-windows-msvc"]
    | map({key: ., value: {url: "\($files)\(.).tar.gz", signature: "\($files)\(.).tar.gz.minisig"}}) | from_entries)}'
