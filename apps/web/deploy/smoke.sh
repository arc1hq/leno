#!/usr/bin/env bash
# Usage: apps/web/deploy/smoke.sh ADDRESS FOLDER. Checks a deployed site from the outside against the folder it came from.
# Every request has a time limit, and is tried again before one bad moment of the network counts as a broken site.
set -euo pipefail
base=${1%/} dist=$2
release=$(jq -r .release "$dist/version.json") commit=$(jq -r .commit "$dist/version.json")
page=$(mktemp)
trap 'rm -f "$page"' EXIT
fail() { echo "::error::$*"; exit 1; }
once() { curl -sS --connect-timeout 10 --max-time "${SMOKE_TIME:-20}" "$@"; }
get() { once --retry 3 --retry-delay 1 --retry-all-errors "$@"; }
status() { get -o "$page" -w '%{http_code}' "$base$1" || true; }
header() { get -o "$page" -D - "${@:3}" "$base$1" | tr -d '\r' | awk -v n="$2:" 'tolower($1) == n {sub(/^[^:]*: */, ""); print}'; }
live() { once -f "$base/version.json" 2>/dev/null | jq -r .commit 2>/dev/null || true; }

# A deployment takes a few seconds to reach every location, and until then old and new answers take turns.
# So the new one has to answer several times in a row.
row=0
for _ in {1..60}; do
  if [[ $(live) == "$commit" ]]; then row=$((row + 1)); else row=0; fi
  if ((row == 5)); then break; fi
  sleep "${SMOKE_WAIT:-1}"
done
((row == 5)) || fail "version.json does not name commit $commit"

# Every page in the sitemap answers 200 on its own address and carries its text without JavaScript.
pages=$(get -f "$base/sitemap.xml" | grep -o '<loc>[^<]*' | sed -E 's#<loc>https?://[^/]*##')
while read -r path; do
  code=$(status "$path")
  [[ $code == 200 ]] || fail "$path answered $code"
  grep -qE '<h1[^>]*>' "$page" || fail "$path has no heading in its HTML"
done <<<"$pages"

[[ $(status /no-such-page) == 404 ]] || fail "missing pages must answer 404"
[[ $(header /components/ location) == */components/rune ]] || fail "/components/ must redirect"
[[ -n $(header / content-security-policy) ]] || fail "no Content-Security-Policy"
if [[ ! -d $dist/api ]]; then
  [[ $(status /api/leno/) == 404 ]] || fail "the API docs are public, and they hold the source"
fi

# What coding agents read. An upload can leave out a folder whose name starts with a dot.
for file in llms.txt .well-known/agent-skills/index.json .well-known/agent-skills/leno/SKILL.md; do
  [[ $(status "/$file") == 200 ]] || fail "$file is missing"
  cmp -s "$page" "$dist/$file" || fail "$file is not the one that was built"
done

# The scripts people pipe into a shell are byte for byte the reviewed ones.
for file in install.sh install.ps1 latest.json; do
  code=$(status "/$file")
  if [[ -f $dist/$file ]]; then
    cmp -s "$page" "$dist/$file" || fail "$file is not the reviewed file"
  else
    [[ $code == 404 ]] || fail "$file must not exist without a release"
  fi
done
if [[ -n $release ]]; then
  [[ $(header /install.sh content-type) == text/plain* ]] || fail "install.sh must be plain text"
fi

# Everything an installed leno or an install script will ask for. One byte of each is enough.
if [[ -f $dist/latest.json ]]; then
  files=$(jq -r '.files[] | .url, .signature' "$dist/latest.json")
  files+=$'\n'$(sed -n 1p <<<"$files" | sed 's#[^/]*$#SHA256SUMS#')
  while read -r file; do
    get -fL -r 0-0 -o "$page" "$file" || fail "latest.json leads to a file nobody can download: $file"
  done <<<"$files"
fi

for wasm in $(jq -r '.wasm[]' "$dist/version.json"); do
  [[ $(header "$wasm" content-type) == application/wasm ]] || fail "$wasm has the wrong type"
  if [[ $wasm == /assets/* ]]; then
    [[ $(header "$wasm" cache-control) == *max-age=3600* ]] || fail "$wasm must be cached for one hour"
  fi
  # Slow, but not wrong, so it is no reason to roll back.
  [[ -n $(header "$wasm" content-encoding -H 'Accept-Encoding: gzip, br, zstd') ]] || echo "::warning::$wasm is not compressed"
done
echo "OK: $(wc -l <<<"$pages" | tr -d ' ') pages"
