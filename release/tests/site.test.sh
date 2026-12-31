#!/usr/bin/env bash
# Fix 2: leno.rs gets the reviewed install scripts, not those of the build. Fix 3: only release tags on main count.
# shellcheck source=release/tests/lib.sh
source "$(dirname "$0")/lib.sh"
fake_repo
git_ tag v0.2.0
echo "# newer" >> release/install.sh
echo "text" > crates/leno-cli/README.md && save "Docs"
echo "bundle" > apps/web/page.js && save "Site"

fake_gh
on_github v0.2.0 published && echo v0.2.0 > "$FAKE/latest"
passes "text after a release" release/live.sh v0.2.0 HEAD

refuses "a branch name" "is not a release tag" release/live.sh main HEAD
for tag in v0.2.0-beta.1 v0.2.0-rc.1.2 v0.2 xv0.2.0 v0.2.0x; do
  git_ tag "$tag" && on_github "$tag" published
  refuses "the tag $tag" "is not a release tag" release/live.sh "$tag" HEAD
done
git_ tag v0.4.0
refuses "a tag without a GitHub release" "is not the latest GitHub release" release/live.sh v0.4.0 HEAD
on_github v0.4.0 draft
refuses "a tag with only a draft" "is not the latest GitHub release" release/live.sh v0.4.0 HEAD

git_ tag v0.3.0-rc.1
on_github v0.3.0-rc.1 published
refuses "a candidate after a stable release" "cannot go back to a candidate" release/live.sh v0.3.0-rc.1 HEAD
rm "$FAKE/latest"
passes "a candidate before the first release" release/live.sh v0.3.0-rc.1 HEAD
on_github v0.3.0-rc.1 draft
refuses "a candidate that is only a draft" "has no published GitHub release" release/live.sh v0.3.0-rc.1 HEAD
rm -r "$FAKE/releases/v0.3.0-rc.1"
refuses "a candidate without a GitHub release" "has no published GitHub release" release/live.sh v0.3.0-rc.1 HEAD
touch "$FAKE/down"
never "accepts anything while GitHub does not answer" release/live.sh v0.2.0 HEAD
rm "$FAKE/down" && echo v0.2.0 > "$FAKE/latest"

git_ checkout -q -b stray && git_ commit -q --allow-empty -m "Unreviewed"
git_ tag v9.9.9 && git_ checkout -q main
refuses "a tag that is not on main" "was not made from main" release/live.sh v9.9.9 HEAD
for file in Cargo.toml Cargo.lock crates/leno-cli/new.rs examples/app/main.rs; do
  git_ checkout -q -b change
  echo "# changed" >> "$file" && save "Change"
  refuses "a release before a change of $file" "Changed: $file" release/live.sh v0.2.0 HEAD
  git_ checkout -q main && git_ branch -q -D change
done

dist() {
  rm -rf dist && mkdir -p dist/api dist/assets
  for file in install.sh install.ps1 latest.json version.json _headers _redirects _worker.js .assetsignore; do echo planted > "dist/$file"; done
  touch dist/assets/leno.wasm dist/api/index.html
}
dist
passes "a public site" env PRIVATE=false release/site-files.sh dist v0.2.0
never "keeps a planted file" grep -rl planted dist
passes "the install script of the release" test "$(cat dist/install.sh)" = "$(git show v0.2.0:release/install.sh)"
passes "full download addresses" test "$(jq -r '.files["aarch64-apple-darwin"].url' dist/latest.json)" = \
  https://github.com/arc1hq/leno/releases/download/v0.2.0/leno-0.2.0-aarch64-apple-darwin.tar.gz
passes "a signature for each" jq -e '.files | length == 4 and all(.[]; .signature == .url + ".minisig")' dist/latest.json
passes "API docs stay" test -f dist/api/index.html
passes "with the redirects to them" cmp dist/_redirects apps/web/deploy/_redirects
never "keeps a program that would answer for the site" test -e dist/_worker.js
never "keeps a list of files to leave out" test -e dist/.assetsignore
# shellcheck disable=SC2016
passes "names the commit and the runtimes" jq -e --arg c "$(git rev-parse HEAD)" '.commit == $c and .wasm == ["/assets/leno.wasm"]' dist/version.json
dist
passes "a private site before the first release" release/site-files.sh dist
never "shows the API docs of a private repo" ls dist/api
never "redirects to API docs that are not there" grep api dist/_redirects
passes "keeps the other redirects" grep -q '^/components/ ' dist/_redirects
never "has the install script without a release" test -e dist/install.sh
never "has latest.json without a release" test -e dist/latest.json
dist
passes "the site of a candidate" release/site-files.sh dist v0.3.0-rc.1
passes "has the install script" test -f dist/install.sh
never "offers the candidate to everyone" test -e dist/latest.json
dist && dd if=/dev/zero of=dist/assets/large.wasm bs=1048576 count=24 2>/dev/null
refuses "a file that Cloudflare would refuse soon" "Over 23 MiB: dist/assets/large.wasm" release/site-files.sh dist
dist && ln -s /etc/hosts dist/link
refuses "a link in the site" "holds a link" release/site-files.sh dist
