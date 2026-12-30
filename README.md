# Conchiglia 3DS

Conchiglia 3DS is a game launcher for the 3DS family of consoles. It presents DS, DSi and
GBA games stored on the SD card as a grid of covers, starts them on the original hardware,
and manages their saves, settings and cheats.

It is a standalone application. Saves can optionally be shared with other devices through
two companion projects:

| Project | Description |
| --- | --- |
| **Conchiglia 3DS** | Game launcher for the 3DS |
| [Conchiglia](https://github.com/getconchiglia/conchiglia) | Library manager for Windows, macOS and Linux |
| [Conchiglia Cloud](https://github.com/getconchiglia/conchiglia-cloud) | Self-hosted save synchronization server |

## Purpose

Conchiglia 3DS is a free and open source project for people who want to preserve the games
they own, in the same way that others digitize their records and discs. It is designed to be
self-hosted: games and saves remain on devices under the control of their owner, and no
subscription or third-party account is required.

## Features

- Separate DS and GBA libraries, each with its own folder on the SD card.
- Bundled open source loaders: [nds-bootstrap](https://github.com/DS-Homebrew/nds-bootstrap)
  for DS and DSi games, and [open_agb_firm](https://github.com/profi200/open_agb_firm) for
  GBA games. Each is installed on first use, with the user's consent.
- GBA games run natively, without emulation. By default they start without restarting the
  console.
- Automatic creation of save files, with up to ten named save slots per game.
- Per-game settings for language, region, processor speed, button mapping, wide screen and
  cheats (DS and DSi games only).
- Custom covers, with the icon of the game as a fallback. Those of GBA games can be downloaded
  from the launcher.
- Optional save synchronization over HTTP or HTTPS, with a comparison before each game
  starts.
- Updates from the launcher, only when the user asks for them.
- Interface in English, Italian, French, German and Spanish.

## Compatibility

The following table indicates which features have been verified on a console, and which have
only been covered by automated tests.

| Feature | Verified on a console |
| --- | --- |
| Interface | Yes |
| Download of the GBA covers | Yes |
| Connection with a QR code | Not yet |
| Starting DS games | Yes |
| Starting GBA games, with and without a restart | Yes |
| Cheats | Yes |
| Synchronization of DS saves, over HTTP and HTTPS | Yes |
| Save slots and synchronization of GBA saves | Not yet |
| Updates from the launcher | Not yet |
| DSi games from the online shop, homebrew, wide screen | Not yet |

Reports on the remaining features are welcome in the
[issue tracker](https://github.com/getconchiglia/conchiglia-3ds/issues).

## Requirements

- A 3DS, 2DS or New 3DS console with custom firmware.
  [Luma3DS](https://github.com/LumaTeam/Luma3DS) is required for GBA games.
- Game files in `.nds` or `.gba` format on the SD card.
- For the sounds, `3ds/dspfirm.cdc` on the SD card, copied from the same console. See the
  [user guide](docs/GUIDE.md#sounds).

## Installation

Download one of the following files from the
[latest release](https://github.com/getconchiglia/conchiglia-3ds/releases/latest):

| File | Installation |
| --- | --- |
| `conchiglia-3ds.cia` | Recommended. Install it with a title manager. The launcher appears in the HOME Menu |
| `conchiglia-3ds.3dsx` | Copy it to the `3ds` folder of the SD card and open it from the Homebrew Launcher |

`SHA256SUMS` contains the checksums of both files.

## Usage

On first use, press A to choose the folder that contains the games of each library.

| Button | Action |
| --- | --- |
| A | Start the selected game |
| B | Open the settings of the selected game |
| X | Open the launcher settings |
| Y | Sort by title or by last played |
| L, R | Previous or next page |
| SELECT | Delete the selected game, after confirmation |
| Up, from the first row | Reach the tools: libraries, synchronization, save slots, cheats and more |
| START | Quit |

Everything can also be used with the stylus, including the tools above the games and the hints at
the bottom of the lower screen.

The [user guide](docs/GUIDE.md) describes every feature in detail, including
[how GBA games start](docs/GUIDE.md#gba-games) and
[how to uninstall the launcher](docs/GUIDE.md#uninstalling).

## Development

### Prerequisites

- [rustup](https://rustup.rs). The toolchain specified in `rust-toolchain.toml` is installed
  automatically.
- [devkitPro](https://devkitpro.org/wiki/Getting_Started) with the `3ds-dev` package group.
- `libclang`, `curl`, `unzip`, `shasum`, Python 3 and [7-Zip](https://www.7-zip.org) (`7zz`
  or `7z`).
- [makerom](https://github.com/3DSGuy/Project_CTR/releases), in the `PATH` or in
  `build/tools`. Without it, the build only produces a `.3dsx` that cannot start games.

### Building

The library shared with the desktop application, `conchiglia-core`, is part of the
Conchiglia repository, which must be cloned alongside this one:

```sh
git clone https://github.com/getconchiglia/conchiglia.git
git clone https://github.com/getconchiglia/conchiglia-3ds.git
cd conchiglia-3ds
./build.sh
```

The build produces `build/conchiglia-3ds.cia` and `build/conchiglia-3ds.3dsx`.

### Testing

All code that does not depend on the console is tested on the host. Run the following checks
before submitting a change:

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

Two scripts transfer a build to a console on the same network:

| Command | Description |
| --- | --- |
| `./send.sh` | Runs the `.3dsx` once. Press Y in the Homebrew Launcher first |
| `./install.sh CONSOLE-ADDRESS` | Installs the `.cia`. In FBI, select *Remote Install*, then *Receive URLs over the network*, and pass the address shown |

A 3DS emulator can display the interface, but cannot start games.

### Repository layout

| Path | Contents |
| --- | --- |
| `src` | Application logic, which also builds on the host |
| `src/ui` | User interface, which only builds for the console |
| `src/text.rs` | Translations. A new language requires a new `Text` value, and the compiler reports any missing entry |
| `assets` | Fonts, icon, banner and third-party components, with the scripts that generate them |
| `examples` | Tools used by the build |

### Releasing

1. Update the version in `Cargo.toml`.
2. Push a tag with the same version, such as `v1.0.0`.
3. Review and publish the draft release created by the
   [release workflow](.github/workflows/release.yml).

When started manually, the workflow builds the packages without creating a release.

## Use of artificial intelligence

Generative AI tools were used extensively in the development of this project, including its
code, tests, documentation and graphics. The software is provided as is, without warranty of
any kind. Keep a backup of the SD card and of your saves.

## Legal notice

Conchiglia 3DS is an independent project, not affiliated with, endorsed by or sponsored by
any console manufacturer or game publisher. Product names are used solely to describe
compatibility and are the property of their respective owners.

This project does not contain or distribute games, system software or game artwork. Use it
only with copies of games that you own, in accordance with the laws of your country.

## License

Licensed under either the [MIT License](LICENSE-MIT) or the
[Apache License 2.0](LICENSE-APACHE), at your option.

The packages also include nds-bootstrap, open_agb_firm and a list of game settings, which are
separate works licensed under the GNU General Public License 3.0. See
[THIRD-PARTY.md](THIRD-PARTY.md) for details and for the licenses of all other components.
