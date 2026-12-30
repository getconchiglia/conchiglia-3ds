#!/bin/sh
# Builds the launcher and sends it over Wi-Fi to a 3DS waiting in the Homebrew
# Launcher (press Y there). Pass the address it shows if it is not found:
#   ./send.sh 192.168.1.20
set -eu
cd "$(dirname "$0")"
./build.sh
link="${DEVKITPRO:-/opt/devkitpro}/tools/bin/3dslink"
echo "On the 3DS: Homebrew Launcher, then Y."
exec "$link" --retries 60 ${1:+--address "$1"} build/conchiglia-3ds.3dsx
