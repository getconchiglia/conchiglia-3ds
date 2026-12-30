# Data under the GNU GPL 3.0

Unlike the rest of the launcher, the contents of this folder are licensed under the GNU
General Public License 3.0 ([COPYING](COPYING)). They are not compiled into the program:
`build.sh` includes `compat.txt` in the package, and the launcher reads it at run time.

`compat.txt` contains three lists:

| List | Contents | Source |
| --- | --- | --- |
| `save` | Size of the save memory in bytes, by game code. 0 indicates no save memory | `ROMList.h`, from [melonDS](https://github.com/melonDS-emu/melonDS), Copyright 2016-2021 Arisotura, and `saveMap.h` |
| `slow-clock` | Games incompatible with the DSi processor speed, by the first three characters of the game code | `twlClockExcludeMap.h` |
| `no-card-dma` | Games incompatible with card reads through DMA | `dmaExcludeMap.h` |

All source files are located in `universal/include` in the
[TWiLight Menu++](https://github.com/DS-Homebrew/TWiLightMenu) repository, at the commit
specified in `compat.txt`. Run `compat.py` to regenerate the file.
