#!/bin/sh
# Makes build/romfs/bootstrap.cia and homebrew.cia, the two programs of nds-bootstrap
# that the launcher carries and installs: for games and for homebrew. It has its own licence, the GPL 3.0:
# https://github.com/DS-Homebrew/nds-bootstrap
set -eu
cd "$(dirname "$0")/.."
# Raise it whenever the program changes, up to 63: the launcher only replaces an
# installed one with a higher revision.
revision="${REVISION:-1}"
version=v2.17.0
sum=d4ff8d797787c42e820c6ec599f53e738ad9da7d8c3ce6ab9d86101c2e1cfbf8
zip="build/nds-bootstrap-$version.zip"

mkdir -p build/romfs
if [ ! -f "$zip" ]; then
    curl -fL -o "$zip.part" \
        "https://github.com/DS-Homebrew/nds-bootstrap/releases/download/$version/nds-bootstrap.zip"
    mv "$zip.part" "$zip"
fi
echo "$sum  $zip" | shasum -a 256 -c -
unzip -oq "$zip" nds-bootstrap-release.nds nds-bootstrap-hb-release.nds -d build
cargo run -q --example bootstrap -- build/nds-bootstrap-release.nds build/bootstrap.nds "$revision"
cargo run -q --example homebrew -- build/nds-bootstrap-hb-release.nds build/homebrew.nds "$revision"
for name in bootstrap homebrew; do
    makerom -f cia -srl "build/$name.nds" -o "build/romfs/$name.cia"
    ls -l "build/romfs/$name.cia"
done
