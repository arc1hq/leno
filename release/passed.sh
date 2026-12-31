#!/usr/bin/env bash
# Usage: release/passed.sh COMMIT. Waits until check.yml has passed for a commit. Fails when it did not.
set -euo pipefail
commit=$1
for _ in {1..240}; do
  # The newest run counts. A rerun keeps its place.
  run=$(gh run list --workflow check.yml --commit "$commit" --limit 1 --json status,conclusion,url \
    --jq '.[] | "\(.status) \(.conclusion) \(.url)"' || true)
  read -r status conclusion url <<<"$run" || true
  if [[ $status == completed ]]; then
    if [[ $conclusion == success ]]; then echo "Passed: $url"; exit 0; fi
    echo "::error::The checks did not pass: $url. Rerun them, then this job."
    exit 1
  fi
  sleep "${PASSED_WAIT:-10}"
done
echo "::error::The checks of $commit did not finish in time."
exit 1
