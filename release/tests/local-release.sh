#!/usr/bin/env bash
# Usage: release/tests/local-release.sh ARCHIVES OUT. Makes a folder that looks like the download server and leno.rs.
# Signs with a throwaway key and puts that key into copies of the install scripts. Needs no secret.
# SIGNER=standby signs with the second key, as the first release after a leak does.
set -euo pipefail
archives=$1 out=$2 version=$(release/version.sh)
mkdir -p "$out/v$version"
minisign=$(release/minisign.sh)
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
for name in active standby; do "$minisign" -G -E -W -f -p "$tmp/$name.pub" -s "$tmp/$name.key" > /dev/null; done
cp "$archives"/*.tar.gz "$out/v$version/"
signer=${SIGNER:-active}
mkdir "$tmp/signer" && cp "$tmp/$signer.pub" "$tmp/signer/active.pub"
# Version 0.0.0 has right hashes and signatures, but its program says another version. try.sh passes it off as others.
mkdir -p "$out/v0.0.0"
for file in "$archives"/*.tar.gz; do cp "$file" "$out/v0.0.0/leno-0.0.0-${file##*/leno-"$version"-}"; done
export KEYS=$tmp/signer
for folder in "$out/v$version" "$out/v0.0.0"; do MINISIGN_KEY=$(cat "$tmp/$signer.key") release/sign.sh "$folder"; done

mkdir -p "$tmp/copy/release" "$tmp/copy/crates/leno-cli"
cp release/install.sh release/install.ps1 "$tmp/copy/release/"
cp crates/leno-cli/Cargo.toml "$tmp/copy/crates/leno-cli/"
keys=$PWD/release/keys.sh
(cd "$tmp/copy" && KEYS=$tmp "$keys" write)
cp "$tmp"/copy/release/install.* "$out/"
release/latest.sh "$version" 2027-01-01T00:00:00Z > "$out/latest.json"
