#!/usr/bin/env bash
# Usage: release/package.sh. Packages every crate of crates.txt and builds it from its package. Uploads nothing.
set -euo pipefail
crates=()
while read -r crate; do crates+=(-p "$crate"); done < release/crates.txt
# Offline from here on, so nobody asks crates.io for the names of unreleased crates.
cargo fetch --locked
cargo package --locked --offline "$@" "${crates[@]}"
