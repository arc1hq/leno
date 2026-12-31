#!/usr/bin/env bash
# Usage: release/tests/try.sh FOLDER. Installs leno from a folder made by local-release.sh, as a user of this system would.
# shellcheck source=release/tests/lib.sh
source "$(dirname "$0")/lib.sh"
cd "$repo"
version=$(jq -r .version "$1/latest.json" | tr -d '\r')
minisign=$(release/minisign.sh)
signer=$(cd "$(dirname "$minisign")" && pwd)
exe=leno
native() { echo "$1"; }

# The real files, and what someone without the key can do to them.
mkdir "$work/web"
for copy in good changed summed older; do cp -R "$1" "$work/web/$copy"; done
sums() { (cd "$1" && openssl dgst -sha256 -r ./*.tar.gz | sed -E 's#^([0-9a-f]{64}) \*(\./)?#\1  #' > SHA256SUMS); }
for file in "$work"/web/{changed,summed}/v"$version"/*.tar.gz; do echo tampered >> "$file"; done
sums "$work/web/summed/v$version"
for file in "$work"/web/older/v0.0.0/*.tar.gz*; do cp "$file" "$work/web/older/v$version/leno-$version-${file##*/leno-0.0.0-}"; done
sums "$work/web/older/v$version"
serve "$work/web"
from() { export LENO_SITE=$address/$1 LENO_FILES=$address/$1; }

case $(uname -s) in
  Darwin | Linux)
    shells=(sh)
    # Without the folders where minisign may be installed.
    plain=$(dirname "$(command -v node)"):/usr/bin:/bin:/usr/sbin:/sbin
    install_with() { HOME=$home XDG_CONFIG_HOME=$home/config sh "$work/web/good/install.sh"; }
    ;;
  *)
    shells=(powershell pwsh) exe=leno.exe plain=$PATH
    native() { cygpath -w "$1"; }
    install_with() { "$1" -NoProfile -ExecutionPolicy Bypass -File "$(native "$work/web/good/install.ps1")"; }
    ;;
esac

# untouched TEXT MESSAGE. A refused install must leave the installed program, its folder and the receipt as they were.
untouched() {
  local text=$1 message=$2 bin=$home/cargo/bin
  echo mine > "$bin/$exe"
  echo mine > "$home/config/leno/receipt.json"
  refuses "$text" "$message" install_with "$shell"
  passes "and leaves the installed one alone" test "$(ls -A "$bin") $(cat "$bin/$exe" "$home/config/leno/receipt.json" | tr '\n' ' ')" = "$exe mine mine "
}

for shell in "${shells[@]}"; do
  echo "  with $shell"
  home=$work/$shell
  mkdir -p "$home/config"
  CARGO_HOME=$(native "$home/cargo") LOCALAPPDATA=$(native "$home/config")
  export CARGO_HOME LOCALAPPDATA

  from changed
  PATH=$plain refuses "a changed archive as the first install" "does not match" install_with "$shell"
  never "leaves a part of it behind" test -e "$home/cargo"
  from good
  PATH=$plain passes "the newest version" install_with "$shell"
  said "The signature was not checked"
  passes "runs" test "$("$home/cargo/bin/$exe" --version | tr -d '\r')" = "leno $version"
  receipt=$home/config/leno/receipt.json
  # Fix 5: no byte-order mark, or JSON parsers stop at the first byte.
  passes "the receipt starts with {" test "$(head -c 1 "$receipt")" = "{"
  passes "and is JSON" node -e 'const r = JSON.parse(require("fs").readFileSync(process.argv[1], "utf8")); if (r.version !== process.argv[2] || !r.path.includes("leno")) process.exit(1)' "$receipt" "$version"
  PATH=$signer:$plain LENO_VERSION=$version passes "a chosen version, over the old one" install_with "$shell"
  said "The checksum and the signature are right"

  LENO_VERSION=9.9.9 untouched "a version that does not exist" ""
  PATH=$signer:$plain LENO_VERSION=0.0.0 untouched "a program of another version" "does not run here"
  from changed
  PATH=$plain untouched "a changed archive" "does not match"
  from summed
  PATH=$signer:$plain untouched "a changed archive with a new checksum" "is not valid"
  # Really signed, but as another version.
  from older
  PATH=$signer:$plain untouched "an old signed archive under a new name" "signature"
  from good
  echo '"leno-cli 0.1.0 (registry)" = ["leno"]' > "$home/cargo/.crates.toml"
  untouched "a copy that Cargo manages" "Cargo installed leno"
done
