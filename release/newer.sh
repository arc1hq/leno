#!/usr/bin/env bash
# Usage: release/newer.sh A B. Succeeds when version A comes after B. A release comes after its candidates.
set -euo pipefail
[[ $(printf '%s\n' "$1" "$2" | awk -F'[.-]' '
  {rank = NF > 3 ? 0 : 1; key = sprintf("%06d%06d%06d%d%06d", $1, $2, $3, rank, $5)}
  NR == 1 {a = key} NR == 2 {print (a > key ? "yes" : "no")}') == yes ]]
