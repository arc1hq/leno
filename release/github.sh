#!/usr/bin/env bash
# Usage: release/github.sh VERSION FOLDER. Puts the signed archives into a GitHub release that is not "latest" yet.
# A published release is never changed: a rerun passes only when it holds these very archives.
set -euo pipefail
version=$1 folder=$2 tag=v$1
state=$(release/state.sh "$tag")
if [[ $state == published ]]; then
  tmp=$(mktemp -d)
  trap 'rm -rf "$tmp"' EXIT
  gh release download "$tag" --pattern SHA256SUMS --dir "$tmp"
  if ! cmp -s "$tmp/SHA256SUMS" "$folder/SHA256SUMS"; then
    echo "::error::$tag is already published with other files. Release the next version."
    exit 1
  fi
  echo "$tag is already published with these files."
  exit
fi
if [[ $state == draft ]]; then gh release delete "$tag" --yes; fi
notes=$(release/notes.sh "$version")
kind=--latest=false
if [[ $version == *-* ]]; then kind=--prerelease; fi
# Uploads to a draft and publishes it last, as immutable releases need.
gh release create "$tag" "$folder"/* --verify-tag --title "Leno $version" --notes "$notes" "$kind"
