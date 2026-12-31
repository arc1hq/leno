#!/usr/bin/env bash
# Prints the one version of the workspace.
set -euo pipefail
awk -F'"' '/^\[/ {inside = $0 == "[workspace.package]"} inside && /^version = / {print $2}' Cargo.toml
