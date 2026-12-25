# Conchiglia 3DS

Conchiglia 3DS is a launcher for DS and DSi games on the 3DS family of consoles. It shows
the games on the SD card as a grid on the lower screen, for the stylus or the buttons, with
the selected one on the upper screen, and starts them directly.

It works on its own, and can share saves with other devices through two companion
projects:

| Project | Purpose |
| --- | --- |
| **Conchiglia 3DS** | Game launcher for the 3DS |
| [Conchiglia](https://github.com/getconchiglia/conchiglia) | Library manager for Windows, macOS and Linux |
| [Conchiglia Cloud](https://github.com/getconchiglia/conchiglia-cloud) | Self-hosted server that keeps saves in sync |

## Features

- **Self-contained**: it includes [nds-bootstrap](https://github.com/DS-Homebrew/nds-bootstrap),
  the open source program that runs the games, and installs it when it is first needed.
- **Saves**: created with the size each game needs. A game can have up to ten save slots,
  with names of your choice, and the launcher asks which one to play.
- **Settings for each game**: language, region, speed, buttons, wide screen and cheats.
- **Covers** from the SD card, or the icon of the game.
- **Save sync**: optional, through a server you run yourself. Before a game starts, its save
  is compared with the one on the server, and you choose what to do if they differ.
- **Languages**: English, Italian, French, German and Spanish.

## Status

The project is young. Starting DS games and save sync, over both HTTP and HTTPS, have been
tried on a console. These features have only been tested on a computer so far, and reports
are welcome: DSi games from the online shop, homebrew, cheats, and wide screen.

## Installation

You need a 3DS, 2DS or New 3DS with custom firmware, and your own games as `.nds` files on
its SD card.

Download one of these files from the
[releases page](https://github.com/getconchiglia/conchiglia-3ds/releases/latest):

| File | How to use it |
| --- | --- |
| `conchiglia-3ds.cia` | Install it with a title installer. The launcher then appears in the HOME menu. Recommended |
| `conchiglia-3ds.3dsx` | Copy it to the `3ds` folder of the SD card, and open it from the Homebrew Launcher |

`SHA256SUMS` has the checksums of both.

The first time, the launcher asks for the folder with the games, and for permission to
install the program that runs them.

| Button | Action |
| --- | --- |
| A | Play |
| Y | Sort by title or by last played |
| X | Settings |
| B | Settings of the selected game |
| SELECT | Delete the selected game, after a confirmation |
| R | Next page |
| START | Quit |

Hold L for more. The buttons on the screen light up and show what they do meanwhile:

| Button | Action |
| --- | --- |
| L + A | Play, after choosing the save slot |
| L + X | Synchronize the saves of the selected game |
| L + B | Cheats of the selected game |
| L + Up, L + Down | First or last game |
| L + Left, L + Right | Previous or next letter, when sorted by title |
| L + R | Previous page |

The [user guide](docs/GUIDE.md) covers saves, covers, cheats, wide screen, save sync, and how
to remove everything.

## Local development

Requirements:

- [rustup](https://rustup.rs). The toolchain in `rust-toolchain.toml` is installed on first
  use.
- [devkitPro](https://devkitpro.org/wiki/Getting_Started) with the `3ds-dev` group.
- `libclang`, `curl`, `unzip`, `shasum` and Python 3.
- [makerom](https://github.com/3DSGuy/Project_CTR/releases), in the `PATH` or in
  `build/tools`. Without it, only a `.3dsx` that cannot start games is built.

The library shared with the desktop app is in its repository, which has to be cloned
beside this one:

```sh
git clone https://github.com/getconchiglia/conchiglia.git
git clone https://github.com/getconchiglia/conchiglia-3ds.git
cd conchiglia-3ds
./build.sh
```

The results are `build/conchiglia-3ds.cia` and `build/conchiglia-3ds.3dsx`.

Everything that does not need a console is tested on the computer. Before proposing a
change, run:

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

To try a build on a console in the same network, without moving the SD card:

| Command | On the console |
| --- | --- |
| `./send.sh` | Opens the `.3dsx` once. Press Y in the Homebrew Launcher first |
| `./install.sh CONSOLE-ADDRESS` | Installs the `.cia`. Choose to receive URLs over the network in the title installer first, and pass the address it shows |

A 3DS emulator shows the interface, but cannot start games.

| Path | Content |
| --- | --- |
| `src` | The logic, which also builds on a computer |
| `src/ui` | The interface, which only builds for the console |
| `src/text.rs` | Every sentence, in each language. To add a language, add a `Text`: the compiler lists what is missing |
| `assets` | Fonts, icon and banner, with the scripts that make them |
| `examples` | Tools used while building |

### Releases

Raise the version in `Cargo.toml`, and push a tag with the same number, such as `v0.2.0`.
The [release workflow](.github/workflows/release.yml) builds both files and attaches them to
a draft release, to be checked and published by hand. Started by hand, the same workflow
builds the files without preparing a release.

## Use of artificial intelligence

This project is developed with extensive use of generative AI tools, which contributed to
the code, the tests, the documentation and the graphics. The software is provided as is,
without warranty of any kind. Keep a backup of your SD card and of your saves, and report
anything that does not work as described in the
[issues](https://github.com/getconchiglia/conchiglia-3ds/issues).

## Legal notice

Conchiglia 3DS is an independent project. It is not affiliated with, endorsed by or
sponsored by any manufacturer of consoles or publisher of games. Product names are used
only to describe compatibility, and belong to their respective owners.

The project contains no games, no system software and no game artwork, and does not help to
obtain them. Use it only with copies of games you own, as the laws of your country allow.

## License

The source code is licensed under either the [MIT License](LICENSE-MIT) or the
[Apache License 2.0](LICENSE-APACHE), at your option.

The packages also contain nds-bootstrap and a list of game settings, which are separate
works under the GNU General Public License 3.0. [THIRD-PARTY.md](THIRD-PARTY.md) has the
details, and the licenses of the other components.
