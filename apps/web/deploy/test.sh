#!/usr/bin/env bash
# Usage: apps/web/deploy/test.sh [RELEASE]. Runs the built site in Cloudflare's local server and smoke tests it.
# Needs "npm ci --ignore-scripts" in this folder and a site in apps/web/dist/client. Uploads nothing.
set -euo pipefail
cd "$(dirname "$0")/../../.."
copy=$PWD/target/site-check port=${PORT:-8791} server=
export WRANGLER_SEND_METRICS=false CI=true
mkdir -p target
rm -rf "$copy"
trap '[[ -z $server ]] || kill "$server"; rm -rf "$copy"' EXIT
cp -R apps/web/dist/client "$copy"
release/site-files.sh "$copy" "${1:-}"

wrangler=$PWD/apps/web/deploy/node_modules/.bin/wrangler
cd apps/web/deploy
"$wrangler" deploy --dry-run --assets "$copy" --outdir "$copy.bundle"
rm -rf "$copy.bundle"
"$wrangler" dev --assets "$copy" --port "$port" > "$copy.log" 2>&1 &
server=$!
for _ in {1..60}; do
  if curl -fsS -o /dev/null "http://127.0.0.1:$port/version.json" 2>/dev/null; then break; fi
  sleep 0.5
done
./smoke.sh "http://127.0.0.1:$port" "$copy" || { cat "$copy.log"; exit 1; }
