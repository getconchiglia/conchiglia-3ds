# Third-party components

The source code of Conchiglia 3DS is licensed under the MIT License or the Apache License 2.0.
The packages also contain the components listed below, each under its own terms.

## Components under the GNU General Public License 3.0

These are separate works, distributed alongside the launcher and not compiled into it. The text
of the license is available in [`assets/gpl/COPYING`](assets/gpl/COPYING) and in the packages.

### nds-bootstrap 2.17.0

[nds-bootstrap](https://github.com/DS-Homebrew/nds-bootstrap) runs DS and DSi games. Its source
code is available in the repository of its authors, at tag
[v2.17.0](https://github.com/DS-Homebrew/nds-bootstrap/tree/v2.17.0).

[`assets/bootstrap.sh`](assets/bootstrap.sh) downloads the official release, verifies its
checksum and applies the following modifications before packaging it:

- the paths of its own files, and the way in which the homebrew component receives them;
- the code, category and version in its header, which allow it to be installed as a separate
  title.

The modifications are implemented in [`examples/bootstrap.rs`](examples/bootstrap.rs) and
[`examples/homebrew.rs`](examples/homebrew.rs), and can be reproduced by running the script.

### open_agb_firm beta 2024-12-24

[open_agb_firm](https://github.com/profi200/open_agb_firm) runs GBA games. Its source code is
available in the repository of its authors, at tag
[beta_2024-12-24](https://github.com/profi200/open_agb_firm/tree/beta_2024-12-24). It includes
the [libn3ds](https://github.com/profi200/libn3ds) library, under the same license, at the
commit referenced by the tag.

[`assets/openagb.sh`](assets/openagb.sh) downloads the official release and verifies its
checksum. Two files are packaged without modifications: `open_agb_firm.firm`, the program, and
`gba_db.bin`, a database of the save type of each game. The launcher also uses the database for
games that start without a restart.

open_agb_firm contains two libraries under different terms, which are included in the packages
as `LICENSE_inih.txt` and `LICENSE_FatFs.txt`: [inih](https://github.com/benhoyt/inih),
Copyright 2009 Ben Hoyt, under the New BSD License, and
[FatFs](http://elm-chan.org/fsw/ff/), Copyright ChaN.

### List of game settings

`compat.txt` lists the save size of each game and the games that require specific settings. It is
derived from [TWiLight Menu++](https://github.com/DS-Homebrew/TWiLightMenu) and
[melonDS](https://github.com/melonDS-emu/melonDS), Copyright 2016-2021 Arisotura, as described
in [`assets/gpl/README.md`](assets/gpl/README.md).

## List of covers

[`assets/gba-covers.txt`](assets/gba-covers.txt) has the name of the cover of each GBA game, by
game code. It is derived from [libretro-database](https://github.com/libretro/libretro-database)
2026.11.14, by its contributors, under the
[Creative Commons Attribution-ShareAlike 4.0 International License](https://creativecommons.org/licenses/by-sa/4.0/).
It is the same file as in
[Conchiglia DSi](https://github.com/getconchiglia/conchiglia-dsi), whose `examples/covers.rs`
selects the games that have a code and a cover, with one name for each. It is packaged next to
the launcher and not compiled into it.

The covers themselves are not distributed with Conchiglia 3DS.

## Fonts

| Component | Author | License |
| --- | --- | --- |
| [Console Sans](https://github.com/puzzylpiece/console-sans), used for text and button symbols | PuzzylPiece | [SIL Open Font License 1.1](https://openfontlicense.org), also in [`assets/ConsoleSans-OFL.txt`](assets/ConsoleSans-OFL.txt) |

[`assets/fonts.sh`](assets/fonts.sh) converts the font to the format used by the console.

## Libraries

| Component | License |
| --- | --- |
| [ctru-rs](https://github.com/rust3ds/ctru-rs), libctru and citro2d, for access to the console | Zlib |
| [newlib](https://sourceware.org/newlib/), the C library of devkitPro | BSD and similar |
| [rustls](https://github.com/rustls/rustls), TLS implementation | MIT, Apache 2.0 or ISC |
| [ring](https://github.com/briansmith/ring), cryptographic primitives used by rustls | Apache 2.0 and ISC |
| [webpki-roots](https://github.com/rustls/webpki-roots), certificate authorities trusted by Mozilla | CDLA Permissive 2.0 |

The exact version of each Rust library is recorded in [`Cargo.lock`](Cargo.lock). Source code and
license terms are available on [crates.io](https://crates.io). All Rust libraries have permissive
licenses.
