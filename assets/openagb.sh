#!/bin/sh
# Puts in build/romfs open_agb_firm, the program that the launcher carries to run GBA games,
# exactly as its authors release it. It has its own licence, the GPL 3.0:
# https://github.com/profi200/open_agb_firm
set -eu
cd "$(dirname "$0")/.."
version=beta_2024-12-24
name=open_agb_firm_beta_20241224.7z
archive="build/$name"
out=build/open_agb_firm

# Another tool, bsdtar, silently damages the program while it extracts it.
for zip in 7zz 7z ''; do
    if command -v "$zip" >/dev/null; then break; fi
done
[ -n "$zip" ] || { echo "7-Zip is missing (7zz or 7z)" >&2; exit 1; }

mkdir -p build/romfs
if [ ! -f "$archive" ]; then
    curl -fL -o "$archive.part" \
        "https://github.com/profi200/open_agb_firm/releases/download/$version/$name"
    mv "$archive.part" "$archive"
fi
echo "d8105ed0ac877bac99618b2664a656f19ab7ce67a55a696e5598ceeae6fa0cd9  $archive" |
    shasum -a 256 -c -
"$zip" x -y "-o$out" "$archive" >/dev/null
shasum -a 256 -c - <<SUMS
640c00a727413801433ec38e31df5779e50555df4ad9e609d52021a83c1edcf5  $out/open_agb_firm.firm
08c9240387cca8fe7bd2329ac609ba6fb398716f05e4fc226fe475924473856b  $out/3ds/open_agb_firm/gba_db.bin
SUMS
cp "$out/open_agb_firm.firm" "$out/3ds/open_agb_firm/gba_db.bin" \
    "$out/LICENSE_inih.txt" "$out/LICENSE_FatFs.txt" build/romfs/
