#!/usr/bin/env bash
# Usage: MINISIGN_KEY=... release/sign.sh FOLDER. Signs every archive and writes SHA256SUMS.
set -euo pipefail
public=$(cd "${KEYS:-crates/leno-cli/keys}" && pwd)/active.pub
minisign=$(release/minisign.sh)
cd "$1"
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

(umask 077; printf '%s\n' "$MINISIGN_KEY" > "$tmp/key")
unset MINISIGN_KEY
for file in *.tar.gz; do
  # The signed comment names the file, so an old archive cannot pass as a new one.
  "$minisign" -S -s "$tmp/key" -m "$file" -x "$file.minisig" -c "leno release" -t "file:$file" >/dev/null
  signed=$("$minisign" -V -Q -p "$public" -m "$file" -x "$file.minisig" 2>/dev/null | tr -d '\r') || signed=
  if [[ $signed != "file:$file" ]]; then echo "::error::The secret key does not belong to $public" >&2; exit 1; fi
  echo "Signed $file"
done
openssl dgst -sha256 -r ./*.tar.gz | sed -E 's#^([0-9a-f]{64}) \*(\./)?#\1  #' > SHA256SUMS
