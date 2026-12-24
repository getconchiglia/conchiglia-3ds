# Data under the GPL

Unlike the rest of the launcher, what is in this folder is under the GNU GPL 3.0
([COPYING](COPYING)). It is not compiled into the program: `build.sh` puts
`compat.txt` beside it in the package, and the launcher reads it when it starts a
game.

`compat.txt` has what some games need:

- `save`: the size of the memory for saves, in bytes, by game code. 0 is none. From
  `ROMList.h`, which is part of [melonDS](https://github.com/melonDS-emu/melonDS),
  Copyright 2016-2021 Arisotura, and `saveMap.h`.
- `slow-clock`: the games that do not bear the processor of the DSi, by the first
  three characters of their code. From `twlClockExcludeMap.h`.
- `no-card-dma`: those that do not bear reading the card through DMA. From
  `dmaExcludeMap.h`.

All of them are in `universal/include` in
[TWiLight Menu++](https://github.com/DS-Homebrew/TWiLightMenu), at the commit named
in the file. `compat.py` makes it again.
