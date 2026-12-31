#!/usr/bin/env bash
# Fixes 5 and 6: the receipt has no byte-order mark, and the scripts say what they did not check.
# LENO_BIN and LENO_TARGET try a real command. Otherwise a small script stands in for it. Windows needs the real one.
# shellcheck source=release/tests/lib.sh
source "$(dirname "$0")/lib.sh"
cd "$repo"
version=$(release/version.sh)
if [[ -n ${LENO_BIN:-} ]]; then
  passes "packs the command" release/pack.sh "$LENO_BIN" "$LENO_TARGET" "$work/archives"
else
  mkdir -p "$work/archives" "$work/pack"
  printf '#!/bin/sh\necho "leno %s"\n' "$version" | tee "$work/pack/leno" > "$work/pack/leno.exe"
  chmod +x "$work"/pack/*
  for target in $targets; do tar -czf "$work/archives/leno-$version-$target.tar.gz" -C "$work/pack" leno leno.exe; done
fi
passes "makes a local release" release/tests/local-release.sh "$work/archives" "$work/site"
bash release/tests/try.sh "$work/site"
echo "  after a change to the standby key"
SIGNER=standby passes "makes a local release" release/tests/local-release.sh "$work/archives" "$work/standby"
bash release/tests/try.sh "$work/standby"

for script in install.sh install.ps1; do
  passes "$script says that a first install trusts leno.rs" grep -q 'this trusts leno.rs' "release/$script"
  never "$script goes beyond ASCII" env LC_ALL=C grep -n '[^ -~	]' "release/$script"
done
never "uses a command that writes a byte-order mark" grep -nE '^[^#]*(Set-Content|Out-File)' release/install.ps1
# A download can stop after any line. Only the last one may do something, and it must not wait for the network here.
lines=$(wc -l < release/install.sh)
mkdir "$work/home"
for ((line = 1; line < lines; line++)); do
  head -n "$line" release/install.sh > "$work/cut.sh"
  (cd "$work/home" && HOME=$work/home LENO_SITE=http://127.0.0.1:9 sh "$work/cut.sh") >> "$work/said" 2>/dev/null || true
done
passes "a script that is cut off says nothing" test ! -s "$work/said"
passes "and does nothing" test -z "$(ls -A "$work/home")"
passes "ends with the call" test "$(tail -n 1 release/install.sh) $(tail -n 1 release/install.ps1)" = "main Install-Leno"
never "install.ps1 acts outside its function" grep -nvE '^(#.*|    .*|function Install-Leno \{|\}|Install-Leno|)$' release/install.ps1
