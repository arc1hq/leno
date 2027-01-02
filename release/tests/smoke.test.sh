#!/usr/bin/env bash
# The check after a deployment: what makes it fail, and so rolls leno.rs back.
# shellcheck source=release/tests/lib.sh
source "$(dirname "$0")/lib.sh"
fake_repo
git_ tag v0.2.0
smoke=$repo/apps/web/deploy/smoke.sh
export SMOKE_WAIT=0

# The site's own local server. "$work/moods" can make it misbehave: a line "PATH silent" never answers that path,
# and "PATH 503" answers it with 503 the first time. After 20 silent seconds it stops, so a test cannot hang.
mkdir live
node --input-type=module -e '
  import { readFileSync, writeFileSync } from "node:fs"
  import { createServer, request as ask } from "node:http"
  const [file, module, root, moods] = process.argv.slice(1)
  const { serve } = await import(module)
  const port = (await serve(0, root)).address().port
  const seen = new Set()
  const front = createServer((request, response) => {
    let text = ""
    try { text = readFileSync(moods, "utf8") } catch {}
    const mood = text.split("\n").map(line => line.split(" ")).find(([path]) => path === request.url)?.[1]
    if (mood === "silent") return setTimeout(() => process.exit(), 20000)
    if (mood && !seen.has(request.url)) return seen.add(request.url), response.writeHead(Number(mood)).end()
    ask({ port, host: "127.0.0.1", path: request.url, method: request.method, headers: request.headers }, answer =>
      answer.pipe(response.writeHead(answer.statusCode, answer.headers))).end()
  })
  front.listen(0, "127.0.0.1", () => writeFileSync(file, "http://127.0.0.1:" + front.address().port))
' "$work/address" "$repo/apps/web/serve.mjs" "$work/repo/live" "$work/moods" &
server=$!
for _ in {1..50}; do if [[ -s $work/address ]]; then break; fi; sleep 0.1; done
address=$(cat "$work/address")

mkdir -p dist/components dist/assets dist/files/v0.2.0
echo '<h1>Leno</h1>' | tee dist/index.html dist/404.html > dist/components/rune.html
echo '<loc>https://leno.rs/</loc><loc>https://leno.rs/components/rune</loc>' > dist/sitemap.xml
skills=.well-known/agent-skills
mkdir -p "dist/$skills/leno"
echo '# Leno' | tee dist/llms.txt "dist/$skills/leno/SKILL.md" > "dist/$skills/index.json"
echo wasm > dist/assets/leno.wasm
# The downloads, on this machine too: the tests ask nobody else.
archives dist/files/v0.2.0
for file in dist/files/v0.2.0/*.tar.gz; do echo signature > "$file.minisig"; done
echo sums > dist/files/v0.2.0/SHA256SUMS
LENO_FILES=$address/files release/site-files.sh dist v0.2.0
reset() { rm -rf live/* && cp -R dist/. live/; }
reset

passes "a good site" "$smoke" "$address" dist
said "is not compressed"
broken() { local text=$1 message=$2 change=$3; bash -c "$change"; refuses "$text" "$message" "$smoke" "$address" dist; reset; }
broken "another install script" "install.sh is not the reviewed file" "echo evil >> live/install.sh"
broken "a page without text" "has no heading" "echo '<div></div>' > live/components/rune.html"
broken "a missing page" "answered 404" "rm live/components/rune.html"
broken "an older deployment" "does not name commit" "echo '{}' > live/version.json"
broken "an upload without hidden folders" "agent-skills/index.json is missing" "rm -rf live/.well-known"
broken "an old llms.txt" "llms.txt is not the one that was built" "echo old > live/llms.txt"
broken "public API docs of a private repo" "the API docs are public" "mkdir -p live/api/leno; echo hi > live/api/leno/index.html"
broken "files that a missing one can hide for a year" "must be cached for one hour" "sed -i.bak 's/max-age=3600/max-age=31536000, immutable/' live/_headers"
for file in leno-0.2.0-x86_64-pc-windows-msvc.tar.gz leno-0.2.0-aarch64-apple-darwin.tar.gz.minisig SHA256SUMS; do
  broken "a release without $file" "nobody can download: $address/files/v0.2.0/$file" "rm live/files/v0.2.0/$file"
done

printf '%s\n' "/components/rune 503" "/files/v0.2.0/SHA256SUMS 503" > "$work/moods"
passes "a site with one bad moment" "$smoke" "$address" dist
echo "/components/rune silent" > "$work/moods"
start=$SECONDS
SMOKE_TIME=1 refuses "a page that never answers" "/components/rune answered 000" "$smoke" "$address" dist
passes "within its time limit" test $((SECONDS - start)) -lt 15
