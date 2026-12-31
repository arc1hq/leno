#!/usr/bin/env bash
# Usage: release/tests/run.sh [NAME...]. Runs the release scripts against fake services. Uploads nothing.
set -euo pipefail
cd "$(dirname "$0")"
tests=("$@")
if [[ $# == 0 ]]; then for file in *.test.sh; do tests+=("${file%.test.sh}"); done; fi
# All at once: each has a folder and a server of its own.
logs=$(mktemp -d)
trap 'rm -rf "$logs"' EXIT
jobs=()
for name in "${tests[@]}"; do bash "$name.test.sh" > "$logs/$name" 2>&1 & jobs+=($!); done
failed=()
for index in "${!tests[@]}"; do
  name=${tests[index]}
  wait "${jobs[index]}" || failed+=("$name")
  echo "$name"
  cat "$logs/$name"
done
if [[ ${#failed[@]} != 0 ]]; then echo "Failed: ${failed[*]}" >&2; exit 1; fi
