#!/usr/bin/env bash
# Usage: release/items.sh rune|gpui [FOLDER]. Compiles every component alone, as an app would after "leno add":
# natively with strict lints, and for the browser. All of them share one build of the dependencies.
set -euo pipefail
kit=$1 folder=${2:-}
if [[ -z $folder ]]; then
  folder=$(mktemp -d)
  trap 'rm -rf "$folder"' EXIT
fi
export CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-$PWD/target}
cargo registry apps "$folder"
cd "$folder/$kit"
# Drops what the apps do not need from the copied lock file. Changes no version.
cargo metadata --format-version 1 > /dev/null
cargo clippy --locked -- -D warnings
cargo check --locked --target wasm32-unknown-unknown
