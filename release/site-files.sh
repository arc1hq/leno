#!/usr/bin/env bash
# Usage: release/site-files.sh DIST [RELEASE]. Puts the reviewed files over those of a built site.
# The build runs code from npm, so nothing here is taken from DIST. Install scripts come from the release tag.
# The API docs hold the source, so they are removed unless PRIVATE=false.
set -euo pipefail
dist=$1 release=${2:-}
[[ -z $(find "$dist" -type l -print -quit) ]] || { echo "::error::The site holds a link"; exit 1; }
rm -f "${dist:?}"/{install.sh,install.ps1,latest.json,version.json,.assetsignore,_worker.js}
if [[ ${PRIVATE:-true} != false ]]; then rm -rf "${dist:?}/api"; fi
cp apps/web/deploy/_headers "$dist/"
# Without the API docs, a redirect to them would only lead to a missing page.
if [[ -d $dist/api ]]; then cat apps/web/deploy/_redirects; else grep -v '^/api' apps/web/deploy/_redirects; fi > "$dist/_redirects"

if [[ -n $release ]]; then
  git show "refs/tags/$release:release/install.sh" > "$dist/install.sh"
  git show "refs/tags/$release:release/install.ps1" > "$dist/install.ps1"
fi
# Installed copies of leno and the install scripts read this. A release candidate has none.
if [[ -n $release && $release != *-* ]]; then
  date=$(TZ=UTC git log -1 --date=format-local:%Y-%m-%dT%H:%M:%SZ --format=%cd "refs/tags/$release")
  release/latest.sh "${release#v}" "$date" > "$dist/latest.json"
fi

# Cloudflare refuses files over 25 MiB. Fail while there is still room.
large=$(find "$dist" -type f -size +23M)
[[ -z $large ]] || { echo "::error::Over 23 MiB: $large"; exit 1; }

# smoke.sh compares the live site with this.
(cd "$dist" && find . -name '*.wasm' | sed 's#^\.##' | sort) |
  jq -Rn --arg release "$release" --arg commit "$(git rev-parse HEAD)" \
    '{release: $release, commit: $commit, wasm: [inputs]}' > "$dist/version.json"
