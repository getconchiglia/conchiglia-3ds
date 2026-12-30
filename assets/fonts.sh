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
# The buttons, in the filled variant that the font only offers as a stylistic set:
# A, B, X, Y, then up, down, left and right, then L and R.
buttons="E0A0 E0A1 E0A2 E0A3 E0B9 E0BA E0BB E0BC E0C0 E0C1"
python3 - ConsoleSansExt.otf "$work/keys.otf" $buttons <<'PY'
import sys
from fontTools.ttLib import TTFont
font = TTFont(sys.argv[1])
filled = {}
for lookup in font["GSUB"].table.LookupList.Lookup:
    for table in lookup.SubTable:
        filled.update(getattr(getattr(table, "ExtSubTable", table), "mapping", {}))
for table in font["cmap"].tables:
    for code in (int(button, 16) for button in sys.argv[3:]):
        if code in table.cmap:
            table.cmap[code] = filled["uni%04X" % code]
font.save(sys.argv[2])
PY
printf '0x%s\n' $buttons > "$work/buttons"
mkbcfnt -s 12.75 -w "$work/buttons" -o keys.bcfnt "$work/keys.otf"
