#!/usr/bin/env bash
# Prints the path of minisign. Downloads a fixed version, checked by hash, unless the machine has one.
set -euo pipefail
if command -v minisign; then exit; fi
version=2.0.1
case $(uname -s) in
  Linux) file=minisign-$version-linux.tar.gz hash=a6e6f0eb5affcd13b730fcd04acc0537c9260ef03eee0b510af2c35255c4273d path=minisign-linux/$(uname -m)/minisign ;;
  Darwin) file=minisign-$version-macos.zip hash=ee31659a00637be255009ebfe056a3cd99d7fce08bc4e48dfdabf7e89c95aea6 path=minisign ;;
  *) file=minisign-$version-win64.zip hash=c96dba875b7b8ad9c0e5f1341182ee1854f03f8b0315dfd7faa39a9770297bf9 path=minisign-win64/x86_64/minisign.exe ;;
esac
folder=$PWD/target/release-tools/minisign-$version
if [[ ! -x $folder/$path ]]; then
  mkdir -p "$folder"
  curl -fsSL --retry 3 -o "$folder/$file" "https://github.com/jedisct1/minisign/releases/download/$version/$file"
  found=$(openssl dgst -sha256 -r "$folder/$file" | cut -c1-64)
  if [[ $found != "$hash" ]]; then echo "minisign has the wrong hash: $found" >&2; exit 1; fi
  case $file in
    # Git for Windows has no unzip, but the tar of Windows itself reads zip files.
    *win64.zip) (cd "$folder" && "$(cygpath -S)/tar.exe" -xf "$file") ;;
    *.zip) unzip -qo "$folder/$file" -d "$folder" ;;
    *) tar -xzf "$folder/$file" -C "$folder" ;;
  esac
fi
echo "$folder/$path"
