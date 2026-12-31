#!/usr/bin/env bash
# Usage: release/pack.sh BINARY TARGET OUT. Packs the leno command with every license that belongs to it.
set -euo pipefail
binary=$1 target=$2 out=$3
version=$(release/version.sh)
found=$("$binary" --version | tr -d '\r')
[[ $found == "leno $version" ]] || { echo "::error::The binary says '$found', not 'leno $version'" >&2; exit 1; }

folder=$(mktemp -d)
trap 'rm -rf "$folder"' EXIT
cp "$binary" LICENSE* THIRD-PARTY.md "$folder/"
# On its own: some are the same files, and GNU cp refuses one name twice in a single call.
cp crates/leno-cli/LICENSE-* "$folder/"
node docs/rust-licenses.mjs --target "$target" leno-cli > "$folder/RUST-LICENSES.txt"
mkdir -p "$out"
archive=$out/leno-$version-$target.tar.gz
# No "./" before the names: the install scripts take the program out by its name.
(cd "$folder" && COPYFILE_DISABLE=1 tar -czf - -- *) > "$archive"
echo "$archive"
