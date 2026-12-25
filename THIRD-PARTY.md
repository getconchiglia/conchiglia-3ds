# Third-party components

The source code of Conchiglia 3DS is under the MIT License or the Apache License 2.0. The
packages also contain what follows, each under its own terms.

## Under the GNU General Public License 3.0

These are separate works, packed beside the launcher and not compiled into it. The text of
the license is in [`assets/gpl/COPYING`](assets/gpl/COPYING), and in the packages.

### nds-bootstrap 2.17.0

[nds-bootstrap](https://github.com/DS-Homebrew/nds-bootstrap), by its authors, is the program
that runs the games. Its source is in the repository of its authors, at the tag
[v2.17.0](https://github.com/DS-Homebrew/nds-bootstrap/tree/v2.17.0).

[`assets/bootstrap.sh`](assets/bootstrap.sh) downloads the official program, checks it, and
changes it before packing it. Only these parts change:

- the paths where it looks for its own files, and how the program for homebrew gets them;
- the code, the category and the version in its header, so that it can be installed as a
  title of its own.

The changes are in [`examples/bootstrap.rs`](examples/bootstrap.rs) and
[`examples/homebrew.rs`](examples/homebrew.rs), and running the script makes the same files
again.

### List of game settings

`compat.txt` tells the size of the save of each game, and which games need special settings.
It was made from files of [TWiLight Menu++](https://github.com/DS-Homebrew/TWiLightMenu) and
[melonDS](https://github.com/melonDS-emu/melonDS), Copyright 2016-2021 Arisotura. The
[notes beside it](assets/gpl/README.md) describe how.

## Fonts

| Component | Author | License |
| --- | --- | --- |
| [Console Sans](https://github.com/puzzylpiece/console-sans), used for text and button symbols | PuzzylPiece | [SIL Open Font License 1.1](https://openfontlicense.org), also in [`assets/ConsoleSans-OFL.txt`](assets/ConsoleSans-OFL.txt) |

[`assets/fonts.sh`](assets/fonts.sh) converts it to the format of the console.

## Libraries

| Component | License |
| --- | --- |
| [ctru-rs](https://github.com/rust3ds/ctru-rs), libctru and citro2d, which give access to the console | Zlib |
| [newlib](https://sourceware.org/newlib/), the C library of devkitPro | BSD and similar |
| [rustls](https://github.com/rustls/rustls), for HTTPS | MIT, Apache 2.0 or ISC |
| [ring](https://github.com/briansmith/ring), the cryptography it uses | Apache 2.0 and ISC |
| [webpki-roots](https://github.com/rustls/webpki-roots), the certificate authorities that Mozilla trusts | CDLA Permissive 2.0 |

The exact version of each Rust library is in [`Cargo.lock`](Cargo.lock), and its source and
license are on [crates.io](https://crates.io). All have permissive licenses.
