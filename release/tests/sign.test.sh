#!/usr/bin/env bash
# Fix 1: only the archives the build jobs made are signed. And both keys work from the first release.
# shellcheck source=release/tests/lib.sh
source "$(dirname "$0")/lib.sh"
fake_repo
keys active standby
hash() { openssl dgst -sha256 -r "$1" | cut -c1-64; }
fresh() { rm -rf in out; archives in; }
fresh
HASHES=$(for target in $targets; do echo "$target $(hash "in/leno-0.2.0-$target.tar.gz")"; done | jq -Rn '[inputs | split(" ") | {(.[0]): .[1]}] | add')
export HASHES

echo planted > in/leno-99.0.0-aarch64-apple-darwin.tar.gz
passes "the four archives of the build jobs" release/keep.sh in out
passes "a planted archive stays behind" test "$(find out -type f | wc -l | tr -d ' ')" = 4
fresh; mkdir in/first in/second && mv in/*.tar.gz in/second/ && echo older > in/first/leno-0.2.0-x86_64-unknown-linux-musl.tar.gz
passes "the right ones when an earlier attempt left others" release/keep.sh in out
passes "takes those" diff -r in/second out
fresh; echo swapped > in/leno-0.2.0-x86_64-unknown-linux-musl.tar.gz
refuses "a swapped archive" "is not what the build job made" release/keep.sh in out
never "keeps a part of them" ls out/*.tar.gz
fresh; rm in/leno-0.2.0-x86_64-pc-windows-msvc.tar.gz
refuses "a missing archive" "is not what the build job made" release/keep.sh in out
HASHES='{"aarch64-apple-darwin":""}' refuses "missing hashes" "Expected four hashes" release/keep.sh in out

passes "writes both keys" release/keys.sh write
passes "to the shell script" grep -qF "STANDBY_KEY=\"$(tail -n 1 crates/leno-cli/keys/standby.pub)\"" release/install.sh
passes "to the PowerShell script" grep -qF "standbyKey = \"$(tail -n 1 crates/leno-cli/keys/standby.pub)\"" release/install.ps1
passes "to cargo-binstall" grep -qF "pubkey = \"$(tail -n 1 crates/leno-cli/keys/active.pub)\"" crates/leno-cli/Cargo.toml
passes "finds equal keys" release/keys.sh require
fresh; mkdir out; mv in/* out/
MINISIGN_KEY=$(cat "$work/active.key") passes "signs" release/sign.sh out
passes "lists the hashes" test "$(cut -c1-66 out/SHA256SUMS | sort)" = "$(for file in out/*.tar.gz; do echo "$(hash "$file")  "; done | sort)"
MINISIGN_KEY=$(cat "$work/standby.key") refuses "a secret that does not match the public key" "does not belong" release/sign.sh out
cp crates/leno-cli/keys/standby.pub crates/leno-cli/keys/active.pub
refuses "copies that differ" "Both keys are the same" release/keys.sh check
keys standby
refuses "an old key in a script" "has another key" release/keys.sh check
rm -r crates/leno-cli/keys
passes "a repo without keys" release/keys.sh check
refuses "a release without keys" "no signing keys" release/keys.sh require

printf '#!/bin/sh\necho "leno 0.2.0"\n' > leno && chmod +x leno
passes "packs" release/pack.sh ./leno x86_64-unknown-linux-musl packed
passes "with every license" test "$(tar -tzf packed/*.tar.gz | sort | tr '\n' ' ')" = "$(printf '%s\n' LICENSE-MIT-0 LICENSE-phosphor LICENSE.md RUST-LICENSES.txt THIRD-PARTY.md leno | sort | tr '\n' ' ')"
sed 's/0.2.0/0.1.0/' leno > old && chmod +x old
refuses "a binary of another version" "not 'leno 0.2.0'" release/pack.sh ./old x86_64-unknown-linux-musl packed
