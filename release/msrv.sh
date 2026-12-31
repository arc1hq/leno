#!/usr/bin/env bash
# Usage: release/msrv.sh CRATE... Checks each crate with the oldest compiler that its rust-version promises.
# Only the compiler is old: Rune's manifest needs a newer Cargo, and the workspace has one lock file for all crates.
set -euo pipefail
for crate in "$@"; do
  version=$(cargo metadata --locked --no-deps --format-version 1 |
    jq -r --arg crate "$crate" '.packages[] | select(.name == $crate) | .rust_version // empty')
  if [[ -z $version ]]; then echo "::error::$crate has no rust-version" >&2; exit 1; fi
  echo "$crate with Rust $version"
  # A two-part version would mean the newest patch. Users may have the first one.
  if [[ $version != *.*.* ]]; then version=$version.0; fi
  rustup toolchain install "$version" --profile minimal --no-self-update
  RUSTC=$(rustup which rustc --toolchain "$version") cargo check --locked -p "$crate"
done
