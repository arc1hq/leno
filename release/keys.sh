#!/usr/bin/env bash
# Two public keys live in crates/leno-cli/keys: active.pub signs today, standby.pub takes over after a leak.
# release/keys.sh write    copies them into both install scripts and the cargo-binstall settings
# release/keys.sh check    fails when a copy differs. Passes with a note while there are no keys yet
# release/keys.sh require  the same, but fails without keys. A real release needs this
set -euo pipefail
folder=${KEYS:-crates/leno-cli/keys}
if [[ ! -f $folder/active.pub || ! -f $folder/standby.pub ]]; then
  echo "There are no signing keys in $folder yet. See release/AGENTS.md."
  [[ ${1:-} == check ]]
  exit
fi
key() { tail -n 1 "$folder/$1.pub" | tr -d '\r'; }
active=$(key active) standby=$(key standby)
for key in "$active" "$standby"; do
  [[ $key =~ ^RW[0-9A-Za-z+/=]{50,}$ ]] || { echo "::error::Not an Ed25519 minisign key: $key" >&2; exit 1; }
done
[[ $active != "$standby" ]] || { echo "::error::Both keys are the same" >&2; exit 1; }

# The file as it should be.
want() {
  ACTIVE=$active STANDBY=$standby perl -pe \
    's/^(\s*\$?active_?key ?= ?")[^"]*/$1$ENV{ACTIVE}/i; s/^(\s*\$?standby_?key ?= ?")[^"]*/$1$ENV{STANDBY}/i; s/^(pubkey = ")[^"]*/$1$ENV{ACTIVE}/' "$1"
}
for file in release/install.sh release/install.ps1 crates/leno-cli/Cargo.toml; do
  if want "$file" | cmp -s - "$file"; then continue; fi
  if [[ ${1:-} != write ]]; then echo "::error::$file has another key. Run release/keys.sh write" >&2; exit 1; fi
  new=$(want "$file")
  printf '%s\n' "$new" > "$file"
  echo "Wrote the keys to $file"
done
