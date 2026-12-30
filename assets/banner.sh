#!/bin/sh
# Makes icon.png, and banner.bnr, what the HOME menu shows on the upper screen. Needs
# the network and Python 3.12 or later, for pycgfx:
# https://github.com/skyfloogle/pycgfx
# If python3 is older, choose another: PYTHON=python3.14 assets/banner.sh
set -eu
cd "$(dirname "$0")/.."
work=build/banner
commit=6c2e0cd53a5f4c3265b9aa9a1f30806f8291116e
if [ ! -d "$work/pycgfx" ]; then
    git clone -q https://github.com/skyfloogle/pycgfx "$work/pycgfx"
fi
git -C "$work/pycgfx" checkout -q "$commit"
if [ ! -d "$work/venv" ]; then
    "${PYTHON:-python3}" -m venv "$work/venv"
    "$work/venv/bin/pip" install -q --disable-pip-version-check gltflib==1.0.13 pillow
fi

cargo run -q --release --example banner icon 48 assets/icon.png
cargo run -q --release --example banner model "$work"
PYTHONPATH="$work/pycgfx" "$work/venv/bin/python" assets/banner.py \
    "$work/banner.gltf" "$work/banner.cgfx"
cargo run -q --release --example banner pack "$work/banner.cgfx" assets/banner.bnr
