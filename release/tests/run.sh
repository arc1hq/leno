#!/usr/bin/env bash
# Usage: release/tests/run.sh [NAME...]. Runs the release scripts against fake services. Uploads nothing.
set -euo pipefail
cd "$(dirname "$0")"
tests=("$@")
if [[ $# == 0 ]]; then for file in *.test.sh; do tests+=("${file%.test.sh}"); done; fi
failed=()
for name in "${tests[@]}"; do
  echo "$name"
  bash "$name.test.sh" || failed+=("$name")
done
if [[ ${#failed[@]} != 0 ]]; then echo "Failed: ${failed[*]}" >&2; exit 1; fi
