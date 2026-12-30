#!/bin/sh
# Puts in build/romfs the title that the launcher fills with a GBA game, so that the console
# starts it by itself: see src/gba_title.rs. There is no game in it, and nothing of others.
# Needs the program of the launcher, already built, and makerom.
set -eu
cd "$(dirname "$0")/.."
elf=$1
work=build/gba-title
mkdir -p "$work/romfs" build/romfs
printf '0000000000000000' >"$work/romfs/empty"

# Any program will do, since only what is around it matters.
makerom -f ncch -target t -rsf assets/gba-title.rsf -o "$work/program.cxi" -elf "$elf"
python3 assets/gba-title.py begin "$work"
makerom -f ncch -target t -rsf assets/gba-title.rsf -exefslogo -o "$work/title.cxi" \
    -code "$work/code.bin" -exheader "$work/exheader.bin"
python3 assets/gba-title.py end "$work"
makerom -f cia -target t -ignoresign -o build/romfs/gba-title.cia -content "$work/title.cxi:0:0"
