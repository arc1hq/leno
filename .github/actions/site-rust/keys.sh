#!/usr/bin/env bash
# Names the caches of what the site takes from the Rust code, after everything that goes into it.
# A path that is missing here would leave something old online.
set -euo pipefail
version=$(release/version.sh)
key() { git hash-object --stdin; }
workspace=(.cargo/config.toml release/rust-version crates/*/Cargo.toml)
{
  # The previews do not show the version, so a release keeps them.
  sed "s/\"$version\"/\"\"/g" Cargo.toml Cargo.lock
  git ls-files -s -- "${workspace[@]}" 'crates/*/src/*' 'crates/leno-cli/kits/*.rs' ':!crates/leno-cli/src' \
    'apps/web/*/Cargo.toml' 'apps/web/*.rs' apps/web/scripts/previews.ts docs/rust-licenses.mjs
} | echo "previews=previews-$(key)"
{
  git ls-files -s -- Cargo.toml Cargo.lock "${workspace[@]}" crates apps/web/scripts/api.ts
} | echo "api=api-$(key)"
