#!/usr/bin/env bash
# Shared by the tests. Each one works in a small fake repo, in a folder that is deleted at the end.
# shellcheck disable=SC2034 # The tests use these variables.
set -euo pipefail
repo=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)
work=$(cd "$(mktemp -d)" && pwd)
server=
trap 'stop; rm -rf "$work"' EXIT
targets="aarch64-apple-darwin x86_64-unknown-linux-musl aarch64-unknown-linux-musl x86_64-pc-windows-msvc"
unset GITHUB_REPOSITORY KEYS LENO_VERSION LENO_INSTALL_DIR LENO_SITE LENO_FILES

stop() { if [[ -n $server ]]; then kill "$server"; wait "$server" 2>/dev/null || true; fi; server=; rm -f "$work/address"; }
passed() { echo "  ok    $1"; }
wrong() { echo "  FAIL  $1"; if [[ -f $work/output ]]; then sed 's/^/        /' "$work/output"; fi; exit 1; }
# passes TEXT COMMAND...
passes() { local text=$1; shift; if "$@" > "$work/output" 2>&1; then passed "$text"; else wrong "$text"; fi; }
# refuses TEXT MESSAGE COMMAND... The command must fail, and say why.
refuses() {
  local text=$1 message=$2
  shift 2
  if "$@" > "$work/output" 2>&1; then wrong "$text (it was accepted)"; fi
  grep -qF -- "$message" "$work/output" || wrong "$text (without saying: $message)"
  passed "refuses $text"
}
# never TEXT COMMAND... The command must fail, whatever it says.
never() { local text=$1; shift; if "$@" > "$work/output" 2>&1; then wrong "$text"; else passed "never $text"; fi; }
said() { grep -qF -- "$1" "$work/output" || wrong "says: $1"; passed "says: $1"; }

git_() { git -c user.name=test -c user.email=test@localhost -c commit.gpgsign=false -c tag.gpgsign=false "$@"; }
save() { git_ add -A && git_ commit -qm "$1"; }

# A repo with the real release scripts and little else. Leaves the test inside it.
fake_repo() {
  mkdir -p "$work/repo" && cd "$work/repo"
  git init -q -b main .
  mkdir -p crates/leno-cli docs apps/web/deploy examples/app
  cp -R "$repo/release" . && cp "$repo"/apps/web/deploy/_* apps/web/deploy/
  printf '%s\n' '[workspace.package]' 'version = "0.2.0"' 'edition = "2024"' '' '[workspace.dependencies]' \
    'leno = { version = "0.2.0", path = "crates/leno" }' 'leno-theme = { version = "=0.2.0", path = "crates/leno-theme" }' \
    'other = { version = "0.2.0" }' > Cargo.toml
  printf '%s\n' '[package.metadata.binstall.signing]' 'pubkey = "RW_ACTIVE_PUBLIC_KEY"' > crates/leno-cli/Cargo.toml
  printf '%s\n' '# Changelog' '' '## Unreleased' '' 'New things.' '' '## 0.2.0 (2027-01-01)' '' 'Second.' '' '## 0.1.0 (2026-12-31)' '' 'First.' > CHANGELOG.md
  echo license | tee LICENSE.md LICENSE-MIT-0 THIRD-PARTY.md crates/leno-cli/LICENSE-phosphor > /dev/null
  echo 'console.log("licenses for " + process.argv[3])' > docs/rust-licenses.mjs
  touch Cargo.lock examples/app/Cargo.lock
  save "Start"
}

# Makes a throwaway key pair, without a password: keys NAME...
keys() {
  local name minisign
  minisign=$("$repo/release/minisign.sh")
  mkdir -p crates/leno-cli/keys
  for name in "$@"; do
    "$minisign" -G -E -W -f -p "crates/leno-cli/keys/$name.pub" -s "$work/$name.key" > /dev/null
  done
}
# Four archives that hold their own names.
archives() { mkdir -p "$1"; for target in $targets; do echo "$target" > "$1/leno-0.2.0-$target.tar.gz"; done; }

# Puts a pretend "gh" in front of the PATH. It keeps its state in files, so the tests can set and read it:
# $FAKE/releases/TAG/{state,files/}  a release: draft or published
# $FAKE/latest                       the tag of the latest release
# $FAKE/tags/TAG                     the commit of a tag on GitHub. The file $FAKE/protected makes it refuse new ones
# $FAKE/run                          the newest run of the checks: "STATUS CONCLUSION URL"
# $FAKE/changed                      the files that a push changed
# $FAKE/down                         exists while GitHub does not answer
# $FAKE/gh.log                       every call, one per line
fake_gh() {
  export FAKE=$work/github GITHUB_REPOSITORY=owner/repo
  mkdir -p "$FAKE/releases" "$FAKE/tags" "$work/bin"
  cat > "$work/bin/gh" <<'GH'
#!/usr/bin/env bash
echo "${*//$'\n'/ }" >> "$FAKE/gh.log"
if [[ -f $FAKE/down ]]; then echo "error connecting to api.github.com" >&2; exit 1; fi
release=$FAKE/releases/${3:-}
known() { if [[ ! -d $release ]]; then echo "release not found" >&2; exit 1; fi; }
case "$1 $2" in
  "run list") cat "$FAKE/run" 2>/dev/null || true ;;
  "api "*/compare/*) cat "$FAKE/changed" ;;
  "release list") cat "$FAKE/latest" 2>/dev/null || true ;;
  "release view") known; if [[ $(cat "$release/state") == draft ]]; then echo true; else echo false; fi ;;
  "release download") known; cp "$release/files/$5" "$7/" ;;
  "release delete") known; rm -r "$release" ;;
  "release edit") known; echo "$3" > "$FAKE/latest" ;;
  "release create")
    if [[ -d $release ]]; then echo "a release with the same tag name already exists: $3" >&2; exit 1; fi
    mkdir -p "$release/files"
    for file in "${@:4}"; do if [[ -f $file ]]; then cp "$file" "$release/files/"; fi; done
    echo published > "$release/state" ;;
  "api "*/git/refs)
    tag=${4#ref=refs/tags/}
    if [[ -f $FAKE/protected || -f $FAKE/tags/$tag ]]; then echo "gh: Validation Failed" >&2; exit 1; fi
    echo "${6#sha=}" > "$FAKE/tags/$tag" ;;
  "api "*/git/ref/tags/*)
    if ! cat "$FAKE/tags/${2##*/}" 2>/dev/null; then echo '{"message":"Not Found"}'; exit 1; fi ;;
  *) echo "The pretend gh does not know: $*" >&2; exit 1 ;;
esac
GH
  chmod +x "$work/bin/gh"
  PATH=$work/bin:$PATH
}
on_github() { mkdir -p "$FAKE/releases/$1/files"; echo "$2" > "$FAKE/releases/$1/state"; } # TAG draft|published

# Serves a folder on this machine and sets $address.
serve() {
  node "$repo/release/tests/serve.mjs" "$1" "$work/address" &
  server=$!
  for _ in {1..50}; do if [[ -s $work/address ]]; then break; fi; sleep 0.1; done
  address=$(cat "$work/address")
}
