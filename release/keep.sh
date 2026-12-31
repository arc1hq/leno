#!/usr/bin/env bash
# Usage: HASHES='{"<target>":"<sha256>", ...}' release/keep.sh IN OUT
# Copies the four archives whose hashes the build jobs reported from anywhere in IN to OUT. Everything else stays behind.
# Any job of a run can upload an artifact, and a rerun leaves the older ones, but only the build job can set its output.
set -euo pipefail
in=$1 out=$2
version=$(release/version.sh)
want=$(jq -r --arg v "$version" 'to_entries[] | "\(.value)  leno-\($v)-\(.key).tar.gz"' <<<"$HASHES")
if [[ $(grep -cE '^[0-9a-f]{64}  leno-' <<<"$want") != 4 || $(wc -l <<<"$want" | tr -d ' ') != 4 ]]; then
  echo "::error::Expected four hashes: $HASHES" >&2
  exit 1
fi
kept=$(mktemp -d)
trap 'rm -rf "$kept"' EXIT
while read -r hash file; do
  while read -r candidate; do
    if [[ $(openssl dgst -sha256 -r "$candidate" | cut -c1-64) == "$hash" ]]; then cp "$candidate" "$kept/$file"; fi
  done < <(find "$in" -type f -name "$file")
  if [[ ! -f $kept/$file ]]; then echo "::error::$file is not what the build job made" >&2; exit 1; fi
done <<<"$want"
mkdir -p "$out"
cp "$kept"/* "$out/"
echo "Kept $(ls "$out")"
