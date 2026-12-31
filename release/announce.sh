#!/usr/bin/env bash
# Usage: release/announce.sh VERSION. Marks it as the latest release, unless it is a candidate or older than that one.
set -euo pipefail
version=$1
say() { echo "$1" | tee -a "${GITHUB_STEP_SUMMARY:-/dev/null}"; }
if [[ $version == *-* ]]; then say "v$version is a release candidate, so it does not become the latest."; exit; fi
latest=$(release/released.sh)
if [[ -n $latest && $latest != "v$version" ]] && ! release/newer.sh "$version" "${latest#v}"; then
  say "$latest is newer than v$version, so it stays the latest."
  exit
fi
gh release edit "v$version" --latest
say "v$version is the latest release. Now run **Site**: until then leno.rs offers the old one."
