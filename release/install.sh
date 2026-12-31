#!/bin/sh
# Installs the leno command:  curl -fsSL https://leno.rs/install.sh | sh
# LENO_VERSION=0.2.0       install this version instead of the newest
# LENO_INSTALL_DIR=~/bin   install here instead of Cargo's bin folder
# Uses no sudo and does not edit your shell profile.
#
# Running this trusts leno.rs: the keys below come from the same place as the script.
# For independent proof, check the archive with "gh attestation verify".
set -eu

ACTIVE_KEY="RWT9R6MJZJS6mWoVdTqy2g0Se77XpdLVl897amWz4edMOkhSrlJNCs3l"
STANDBY_KEY="RWSIeavcsMtOdqP+5J4dtCJBMdmtdnGkvZ/Iitdu4iUcxNoJE45njOWe"
SITE="${LENO_SITE:-https://leno.rs}"
FILES="${LENO_FILES:-https://github.com/arc1hq/leno/releases/download}"

say() { printf '%s\n' "$*"; }
fail() { printf 'error: %s\n' "$*" >&2; exit 1; }
need() { command -v "$1" >/dev/null 2>&1 || fail "$1 is required"; }
get() { curl -fsSL --proto-redir '=https' --retry 3 -o "$2" "$1" || fail "could not download $1"; }

find_target() {
  arch=$(uname -m)
  case "$(uname -s)" in
    Darwin)
      # A shell under Rosetta calls an Apple silicon Mac x86_64.
      if [ "$(sysctl -n hw.optional.arm64 2>/dev/null)" = 1 ]; then arch=arm64; fi
      case "$arch" in arm64) target=aarch64-apple-darwin; return ;; esac ;;
    Linux)
      case "$arch" in
        x86_64 | amd64) target=x86_64-unknown-linux-musl; return ;;
        aarch64 | arm64) target=aarch64-unknown-linux-musl; return ;;
      esac ;;
  esac
  fail "there is no prebuilt leno for $(uname -s) $arch. Run: cargo install leno-cli --locked"
}

sha256() {
  if command -v sha256sum >/dev/null 2>&1; then sha256sum "$1"; else shasum -a 256 "$1"; fi | cut -d ' ' -f 1
}

check_signature() {
  if ! command -v minisign >/dev/null 2>&1; then
    say "The checksum is right. The signature was not checked, because minisign is not installed"
    return
  fi
  get "$url.minisig" "$tmp/$archive.minisig"
  for key in "$ACTIVE_KEY" "$STANDBY_KEY"; do
    if signed=$(minisign -V -Q -P "$key" -m "$tmp/$archive" -x "$tmp/$archive.minisig" 2>/dev/null); then
      [ "$signed" = "file:$archive" ] || fail "the signature belongs to another file"
      say "The checksum and the signature are right"
      return
    fi
  done
  fail "the signature of $archive is not valid"
}

main() {
  need curl
  need tar
  find_target
  cargo_home="${CARGO_HOME:-$HOME/.cargo}"
  dir="${LENO_INSTALL_DIR:-$cargo_home/bin}"

  # Leave a copy that another tool manages alone.
  if [ "$dir" = "$cargo_home/bin" ] && grep -q '^"leno-cli ' "$cargo_home/.crates.toml" 2>/dev/null; then
    fail "Cargo installed leno. Update it with: cargo install leno-cli --locked"
  fi

  tmp=$(mktemp -d)
  trap 'rm -rf "$tmp"' EXIT

  version="${LENO_VERSION:-}"
  if [ -z "$version" ]; then
    get "$SITE/latest.json" "$tmp/latest.json"
    version=$(sed -n 's/.*"version": *"\([^"]*\)".*/\1/p' "$tmp/latest.json")
  fi
  case "$version" in "" | *[!0-9A-Za-z.-]*) fail "not a version: '$version'" ;; esac

  archive="leno-$version-$target.tar.gz"
  url="$FILES/v$version/$archive"
  say "Downloading leno $version for $target"
  get "$url" "$tmp/$archive"
  get "$FILES/v$version/SHA256SUMS" "$tmp/SHA256SUMS"
  want=$(sed -n "s/^\([0-9a-f]*\)  $archive\$/\1/p" "$tmp/SHA256SUMS")
  if [ -z "$want" ] || [ "$(sha256 "$tmp/$archive")" != "$want" ]; then fail "the checksum of $archive does not match"; fi
  check_signature

  tar -xzf "$tmp/$archive" -C "$tmp" leno
  [ "$("$tmp/leno" --version)" = "leno $version" ] || fail "the downloaded leno does not run here"
  mkdir -p "$dir"
  # Renaming inside one folder is atomic, so a running or half-written leno is never left behind.
  cp "$tmp/leno" "$dir/.leno-new"
  chmod 755 "$dir/.leno-new"
  mv -f "$dir/.leno-new" "$dir/leno"

  # Tells a later "leno self update" that it may replace exactly this file.
  config="${XDG_CONFIG_HOME:-$HOME/.config}/leno"
  mkdir -p "$config"
  path=$(printf '%s' "$dir/leno" | sed 's/[\\"]/\\&/g')
  printf '{"schema":1,"path":"%s","version":"%s"}\n' "$path" "$version" > "$config/receipt.json"

  say "Installed $dir/leno"
  case ":$PATH:" in *":$dir:"*) ;; *) say "Add $dir to your PATH to run it as leno" ;; esac
}

# On the last line, so a download that is cut off runs nothing.
main
