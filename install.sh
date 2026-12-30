#!/bin/sh
# Builds the launcher and installs it over Wi-Fi with FBI. On the 3DS: FBI,
# Remote Install, Receive URLs over the network. Then pass the address it shows:
#   ./install.sh 192.168.1.20
set -eu
cd "$(dirname "$0")"
if [ $# -ne 1 ]; then
    echo "Usage: ./install.sh <address shown by FBI>" >&2
    exit 2
fi
rm -f build/conchiglia-3ds.cia
./build.sh
if [ ! -f build/conchiglia-3ds.cia ]; then
    echo "The .cia was not built: makerom is missing. See README.md." >&2
    exit 1
fi
exec python3 assets/fbi.py "$1" build/conchiglia-3ds.cia
