#!/usr/bin/env bash
# Usage: release/publish.sh 0.2.0. Publishes the crates that are not on crates.io yet, in order.
# check.yml already built each crate from its package, so nothing is compiled next to the token.
set -euo pipefail
version=$1
index=${CRATES_INDEX:-https://index.crates.io}
files=${CRATES_FILES:-https://static.crates.io/crates}
agent="release script (GitHub Actions)"
commit=$(git rev-parse HEAD)
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

while read -r crate <&3; do
  # Every name here has four letters or more, which decides its place in the index.
  code=$(curl -sS --retry 3 -A "$agent" -o "$tmp/index" -w '%{http_code}' "$index/${crate:0:2}/${crate:2:2}/$crate")
  case $code in
    200) found=$(jq -r --arg v "$version" 'select(.vers == $v) | .vers' "$tmp/index") ;;
    404) found= ;;
    *) echo "::error::crates.io answered $code for $crate"; exit 1 ;;
  esac
  if [[ -z $found ]]; then
    cargo publish --locked --no-verify -p "$crate"
    continue
  fi
  # Already there: it must come from this very commit.
  curl -fsS --retry 3 -A "$agent" -o "$tmp/crate" "$files/$crate/$crate-$version.crate"
  from=$(tar -xzOf "$tmp/crate" "$crate-$version/.cargo_vcs_info.json" | jq -r .git.sha1)
  if [[ $from != "$commit" ]]; then echo "::error::$crate $version was published from $from, not $commit"; exit 1; fi
  echo "$crate $version is already published from this commit"
done 3< release/crates.txt
