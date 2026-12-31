#!/usr/bin/env bash
# Usage, on GitHub only: release/rust.sh [RUSTUP OPTIONS]. Installs the Rust named in release/rust-version and
# uses it in every later step. Checks and releases share that one file, so a new Rust arrives in a pull request.
set -euo pipefail
version=$(cat "$(dirname "$0")/rust-version")
rustup toolchain install "$version" --profile minimal --no-self-update "$@"
# Wins over apps/web/rust-toolchain.toml too.
echo "RUSTUP_TOOLCHAIN=$version" >> "${GITHUB_ENV:?is only set on GitHub}"
