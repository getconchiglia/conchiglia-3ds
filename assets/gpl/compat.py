#!/usr/bin/env python3
"""Makes compat.txt from the sources of TWiLight Menu++:

    python3 -I assets/gpl/compat.py <folder of TWiLightMenu> > assets/gpl/compat.txt
"""

import re
import struct
import subprocess
import sys
from pathlib import Path

PER_LINE = 14
UNKNOWN = 0xFFFFFFFF


def show(key, codes):
    codes = sorted(codes)
    for at in range(0, len(codes), PER_LINE):
        print(key, *codes[at : at + PER_LINE])


def games(include, name):
    """The first three characters of the codes in one of the lists."""
    text = (include / name).read_text()
    found = re.findall(r'^\s*"(\w{3})",', text, re.M)
    assert found and len(found) == text.count('"') // 2, name
    return found


def main():
    source = Path(sys.argv[1])
    include = source / "universal/include"
    commit = subprocess.check_output(
        ["git", "-C", source, "rev-parse", "HEAD"], text=True
    ).strip()

    # sramlen[]: products, separated by commas.
    text = (include / "saveMap.h").read_text()
    body = re.search(r"sramlen\[\] =\s*\{(.*?)\}", text, re.S)[1]
    sizes = []
    for entry in body.split(","):
        size = 1
        for factor in entry.split("*"):
            size *= int(factor)
        sizes.append(size)

    text = (include / "ROMList.h").read_text()
    entries = re.findall(r"\{0x([0-9A-F]{8}), 0x([0-9A-F]{8})\}", text)
    assert len(entries) == text.count("{0x")
    saves = {}
    for code, kind in entries:
        if int(kind, 16) != UNKNOWN:
            code = struct.pack("<I", int(code, 16)).decode("ascii")
            assert code.isalnum(), code
            saves.setdefault(sizes[int(kind, 16)], []).append(code)

    print("# What some DS games need. Made by compat.py, do not edit.")
    print("# From TWiLight Menu++ (GPL 3.0), commit", commit)
    print("# Save sizes: Copyright 2016-2021 Arisotura, from melonDS (GPL 3.0 or later).")
    print("# This file is under the GPL 3.0: see COPYING.")
    for size in sorted(saves):
        show(f"save {size}", saves[size])
    show("slow-clock", games(include, "twlClockExcludeMap.h"))
    show("no-card-dma", games(include, "dmaExcludeMap.h"))


main()
