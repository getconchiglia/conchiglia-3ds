"""What makerom cannot do for assets/gba-title.sh: gba-title.py <begin|end> <folder>."""
import hashlib
import pathlib
import struct
import sys

step, folder = sys.argv[1], pathlib.Path(sys.argv[2])
HEADER = slice(0x200, 0xA00)

if step == "begin":
    # The console does not run the game as a program, so it has no sections in memory.
    header = bytearray((folder / "program.cxi").read_bytes()[HEADER])
    header[0x10:0x40] = bytes(0x30)
    struct.pack_into("<I", header, 0x1C, 0x8000)
    (folder / "exheader.bin").write_bytes(header)
    # In place of the game.
    (folder / "code.bin").write_bytes(b"conchiglia".ljust(0x200, b"\0"))
else:
    title = bytearray((folder / "title.cxi").read_bytes())
    assert title[0x100:0x104] == b"NCCH" and title[0x18F] == 5, "unknown makerom"
    # As in the titles of the shop: without the permissions for applications on the card.
    title[0x18F] = 4
    title[0x200 + 0x3F1] = 0
    title[0x160:0x180] = hashlib.sha256(title[0x200:0x600]).digest()
    (folder / "title.cxi").write_bytes(title)
