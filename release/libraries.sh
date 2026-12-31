#!/usr/bin/env bash
# Usage, on GitHub only: release/libraries.sh. Installs what a window needs on Linux.
# Keeps the packages in ~/libraries, because asking for them takes half a minute.
set -euo pipefail
folder=~/libraries
names=(libfontconfig-dev libwayland-dev libx11-xcb-dev libxkbcommon-dev libxkbcommon-x11-dev)
# Indexing the manuals takes longer than the libraries.
sudo rm -f /var/lib/man-db/auto-update
if compgen -G "$folder/*.deb" > /dev/null && sudo dpkg --install "$folder"/*.deb > /dev/null; then exit 0; fi
# Nothing kept, or the machine has moved on.
sudo apt-get update -qq
sudo apt-get install -y -qq --fix-broken --no-install-recommends -o APT::Keep-Downloaded-Packages=true "${names[@]}"
mkdir -p "$folder"
cp /var/cache/apt/archives/*.deb "$folder/"
