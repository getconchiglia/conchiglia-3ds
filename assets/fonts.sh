#!/bin/sh
# Makes the .bcfnt fonts from Console Sans. Needs fonttools and devkitPro.
# They are drawn at their own size, so there is one for each size of text,
# in points: a pixel is three quarters of one.
set -eu
cd "$(dirname "$0")"
source=ConsoleSans.ttf
work=$(mktemp -d)
python3 - "$work/characters" <<'PY'
import sys
codes = [*range(0x20, 0x7F), *range(0xA0, 0x180), *map(ord, "–—‘’“”„…™€")]
open(sys.argv[1], "w").write("\n".join(map(hex, codes)))
PY
for font in small:550:8.1 body:600:9.9 title:750:14.4; do
    name=${font%%:*} rest=${font#*:}
    fonttools varLib.instancer "$source" "wght=${rest%:*}" -o "$work/$name.ttf" -q
    mkbcfnt -s "${rest#*:}" -w "$work/characters" -o "$name.bcfnt" "$work/$name.ttf"
done
# The buttons, in the filled variant that the font only offers as a stylistic set.
python3 - ConsoleSansExt.otf "$work/keys.otf" <<'PY'
import sys
from fontTools.ttLib import TTFont
font = TTFont(sys.argv[1])
filled = {}
for lookup in font["GSUB"].table.LookupList.Lookup:
    for table in lookup.SubTable:
        filled.update(getattr(getattr(table, "ExtSubTable", table), "mapping", {}))
for table in font["cmap"].tables:
    for code in range(0xE0A0, 0xE0A4):
        if code in table.cmap:
            table.cmap[code] = filled["uni%04X" % code]
font.save(sys.argv[2])
PY
printf '%s\n' 0xE0A0 0xE0A1 0xE0A2 0xE0A3 > "$work/buttons"
mkbcfnt -s 12.75 -w "$work/buttons" -o keys.bcfnt "$work/keys.otf"
