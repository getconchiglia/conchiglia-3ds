# User guide

- [Getting started](#getting-started)
- [GBA games](#gba-games)
- [Sounds](#sounds)
- [Game settings](#game-settings)
- [Saves](#saves)
- [Save slots](#save-slots)
- [Save synchronization](#save-synchronization)
- [Covers](#covers)
- [Cheats](#cheats)
- [Wide screen](#wide-screen)
- [Updating](#updating)
- [Files on the console](#files-on-the-console)
- [Uninstalling](#uninstalling)

## Getting started

The launcher has a library for DS and DSi games, and one for GBA games. The two consoles at
the top left of the lower screen open them. The library used last opens by itself the next time.

Each library has its own folder. Press A to choose it the first time. It can be changed later in
the settings (X). Subfolders are included. The DS library lists `.nds` files, and the GBA library
lists `.gba` files.

The lower screen shows the games, on pages side by side. Touch a game to select it, and press A
to start it. Drag to the left or to the right to change page, or touch one of the marks below
the games. The upper screen shows the selected game. The hints at the bottom of the lower screen
are also buttons. When a game is closed, the console returns to the HOME Menu.

| Button | Action |
| --- | --- |
| A | Start the selected game |
| B | Open the settings of the selected game, for the DS |
| X | Open the launcher settings |
| Y | Sort by title or by last played |
| L, R | Previous or next page |
| SELECT | Delete the selected game, after confirmation |
| START | Quit |

### Tools

The round tools above the games can be touched. With the buttons, press Up from the first row of
games to reach them, then Left and Right to move, A to use one, and Down or B to return to the
games. The name of the selected tool is shown below it, with the button that does the same, if
there is one.

| Tool | Action |
| --- | --- |
| The two consoles | Open the library of the DS or of the GBA. The one on screen is full of its color |
| Clock, or lines | Sort by last played, or by title |
| Cloud | Synchronize the saves of the selected game |
| Disk | Choose a save slot, then start the game |
| Star | Cheats of the selected game, for the DS |
| Sliders | Settings of the selected game, for the DS |
| Bin | Delete the selected game, after confirmation |
| Gear | Settings of the launcher |

### Settings

The settings of the launcher (X) and those of a game (B) open on a page of tiles. Each tile
either changes one setting or opens a page with a few related ones. The upper screen shows the
current value of the selected setting, and what it does.

| Symbol | Behavior |
| --- | --- |
| Switch | Turned on or off with A, or by touching the row |
| Arrow pointing down | Opens a window with all the possible values. The one in use has a check mark |
| Arrow pointing right | Opens another page |

In the window, select a value and press A, or touch it. B, or a touch outside the window, closes
it without changes.

| Tile of the launcher settings | Content |
| --- | --- |
| Games | The folders of the games, homebrew, and reading all games again |
| Game Boy Advance | How GBA games start, their covers, and the ones that are ready |
| Shared saves | [Save synchronization](#save-synchronization) |
| Cheats | The [database of cheats](#cheats) |
| Language and sounds | The language of the launcher, and its [sounds](#sounds) |
| About | The versions and licenses of the programs in the package, and [updates](#updating) |

### Installing nds-bootstrap

DS games require nds-bootstrap, which the launcher installs in the system memory of the
console after asking for permission. It does not appear in the HOME Menu. A second component
is installed when a homebrew application is started for the first time. Homebrew is hidden
unless **Show homebrew** is enabled in the settings, under **Games**.

### Deleting games

Press SELECT or touch the bin, then hold X to confirm. The save file is kept.

### Refreshing the library

New and changed files are detected automatically. If a change is not detected, select **Read
all games again** in the settings, under **Games**.

## GBA games

GBA files contain neither a full title nor an icon. The launcher therefore displays the file
name, on a cartridge with the initials of the game or on its [cover](#covers).

Games run natively on the console, without emulation. The **GBA games start** setting selects
one of two methods, which share the same saves:

| Method | Restart | Preparation |
| --- | --- | --- |
| Virtual Console (default) | None | Required the first time a game is started |
| open_agb_firm | Before and after each game | None |

Both methods require Luma3DS.

### Virtual Console

The launcher converts the game to the format that the system uses for GBA titles, then starts
it. On models that precede the New 3DS, preparation takes about 11 seconds for an 8 MB game and
about 35 seconds for a 32 MB game. The remaining time is shown on screen, and holding B cancels
the operation. Reading begins in the background shortly after a game is selected, which reduces
the wait.

To stop playing:

1. Save in the game.
2. Press HOME. The game is closed, since the system cannot suspend GBA titles.
3. Open the launcher again. **The save is only copied to its slot, and synchronized, at this
   point.**

The last three games played remain ready and start immediately. They occupy as much space on
the SD card as the original files and do not appear in the HOME Menu. To remove them, select
**GBA games ready** in the settings, under **Game Boy Advance**. Games and saves are not affected.

If a game does not start with this method, use open_agb_firm. Compatibility with modified
games and with games that use a real-time clock has not been fully verified.

### open_agb_firm

open_agb_firm replaces the system while a game is running, and is started by holding a button
while the console turns on. The launcher asks for permission to copy it to the SD card the
first time.

1. Hold X, then press A while still holding X.
2. Keep holding X until the game starts. The screens remain dark for a few seconds.
3. To stop playing, save in the game, then hold POWER. **The save is written to the SD card
   while the console turns off.** Do not remove the card or the battery before then.
4. Turn the console on again to return to the HOME Menu.

Until the launcher is opened again, holding X while the console turns on starts the same game.

If X is already assigned to another payload, the launcher uses Y. If both are assigned, one of
them must be freed in `luma/payloads`. An existing copy of open_agb_firm assigned to either
button is used without changes.

If the console opens the HOME Menu instead of the game, X was not held or was released too
early. The same happens when Luma3DS starts from the system memory of the console: copy its
`boot.firm` file to the root of the SD card.

During a game, X + Up and X + Down change the brightness until the console turns off. This is
not possible with Virtual Console. The initial brightness and the other display settings, such
as color, are stored in `3ds/open_agb_firm/config.ini`, which is created on first use.

### GBA saves

With both methods, saves are stored in `3ds/open_agb_firm/saves` and are named after the game
file. When renaming a game, rename its save as well. The `useSavesFolder` and `saveSlot`
options of open_agb_firm are respected, including those set for a single game.

[Save slots](#save-slots) and [synchronization](#save-synchronization) are supported, with the
following differences from DS games:

- The entire game file is read the first time its saves are needed, because modified games
  often have the same header as the original. This takes up to 5 seconds per game. Progress is
  shown on screen, and holding B stops the operation without losing what has already been read.
- Games in different folders that have the same file name would share one save. Slots and
  synchronization are disabled for them until one of the files is renamed.
- Additional slots are stored in `3ds/open_agb_firm/saves/saves`.
- After playing, do not move or edit the saves until the launcher has been opened again. If a
  save file has changed in the meantime, it is kept as a `.bak` file next to the new one.
- The saves of some games use the byte order of the hardware, and other programs may not be
  able to read them. Synchronization converts them to the format used by emulators.

## Sounds

The sounds of the launcher need `dspfirm.cdc`, the firmware of the audio processor of the
console. It belongs to Nintendo and is not distributed with the launcher: it must be copied from
the console itself. Luma3DS does it, and the file also works for other homebrew programs.

1. Press L + Down + SELECT to open the menu of Luma3DS. This can be done with the launcher open.
2. Choose *Miscellaneous options*, then *Dump DSP firmware*. The file is saved as
   `3ds/dspfirm.cdc` on the SD card.
3. Close the menu, open the settings of the launcher (X) and turn *Sounds* on, under *Language
   and sounds*.

Without the file everything else works, and the settings show that it is missing. The sound of
the launcher in the HOME Menu does not need it.

## Game settings

Press B or touch the sliders to open the settings of a DS game. The default values are suitable
for most games. Once something has been changed, Y restores all of them. Cheats and the save slot
are not affected.

If a game does not start or stops responding, disable **Card reads by DMA**, **Asynchronous
reads** and **DSi mode**, one at a time. The first two are under **Performance**.

**Buttons** shows what each button of the console does in the game. Select one and choose its new
function: the button that had it takes the previous one in exchange, so that no function is lost.

**Faster processor** improves the performance of some games and prevents others from working.
This setting and **Card reads by DMA** are ignored for games that are known to be incompatible
with them.

## Saves

The saves of DS games are stored next to the game file, or in a `saves` folder in the same
location if there is one. A new save is created with the size required by the game, or with
512 KB if the size is not known. A save that is too small is enlarged, and the original is
kept as `.sav.bak`.

For GBA games, see [GBA saves](#gba-saves).

## Save slots

Each game can have up to ten saves. To manage them, touch the disk above the games. The list
shows the date of the progress in each slot.

| Button | Action |
| --- | --- |
| A | Start the game with the selected slot, or create a new one |
| X | Rename the slot |
| Y | Delete the slot. Hold X to confirm |

When a game has more than one slot, the launcher asks which one to use each time the game
starts, with the last one already selected. When a game has a single slot, it starts
immediately: use the disk to create another one.

The first slot is the standard save file. For DS games, additional slots are stored in the
`saves` folder with the extensions `.sav1`, `.sav2` and so on. Deleted slots are kept as `.bak`
files.

## Save synchronization

Saves can be shared with other consoles, and with computers that run
[Conchiglia](https://github.com/getconchiglia/conchiglia), through a self-hosted
[Conchiglia Cloud](https://github.com/getconchiglia/conchiglia-cloud) server.

### Setup

1. On the web page of the server, add a console.
2. In the launcher, press X, open **Shared saves** and select **Scan the QR code**.
3. Point the outer camera at the QR code on the page.

The server, user and token can also be entered manually, under **Connection details**.

### Connection

The QR code selects the appropriate connection type, which can be changed under
**Connection details**:

| Connection | Default port | Description |
| --- | --- | --- |
| HTTP | 8766 | Faster, and suitable for a server on the home network. Saves can be read in transit, but not altered |
| HTTPS | 443 | Slower, but encrypted. Requires a certificate from a public authority and the correct date on the console |

The launcher remembers a separate address for each type. To use a different port, add it to
the address: for example, `saves.example.com:80` for a reverse proxy that also accepts HTTP.

### When saves are synchronized

- When a library is opened for the first time after starting the launcher. **After playing,
  open the library again to upload the new save.**
- When **Synchronize now** is selected under **Shared saves**, for both libraries.
- When the cloud above the games is touched, for the selected game only.

### Before a game starts

The local save is compared with the one on the server. If they differ, the launcher shows the
date of each, indicates which one would be kept, and offers the following options:

- **Synchronize**, then start the game.
- **Continue** with the save on the console.
- **Back**, without starting the game.

If the server cannot be reached, press A again to play with the local save.

### Conflicts

If only one of the two saves has changed since the last synchronization, that one is kept. If
both have changed, the most recent is kept, and the other is preserved on the server or as a
`.sav.bak` file.

For GBA games, the date of the local save is the time at which the game was last started from
the launcher, because open_agb_firm does not set the date of its files.

Slots are shared together with their names. Deleting a slot also deletes it from the other
devices, unless one of them contains newer progress.

### Limitations

The saves of DSi games from the online shop and of homebrew applications are not synchronized.
If the launcher and the server are not compatible, a message indicates which of the two to
update.

## Covers

Covers are PNG files named after the game code, which is displayed below the title on the
upper screen. For example, `ABCE.png`.

| Library | Folder on the SD card |
| --- | --- |
| DS | `3ds/conchiglia/covers` |
| GBA | `3ds/conchiglia/covers/gba` |

The covers of GBA games are also shown in the list of the games.

The first time that a cover is shown, the launcher puts a small copy of it in the `cache` folder
beside it, which is much faster to read. The copy is replaced when the cover changes, and can be
deleted at any time.

### Downloading the covers of GBA games

Press X and select **Download GBA covers**. The console must be connected to the Internet. The
launcher looks for the games that do not have a cover, and shows the progress and the time left.
Holding B stops the download after the current cover, and those already received are kept. A
cover on the card is never replaced: to download it again, delete its file.

Games are recognized by their code, so the name of the file does not matter. If the cover of a
version is missing, that of another region is used. Modified games and homebrew often have no
code of their own, and may get the cover of the original game or none.

Covers come from [Libretro Thumbnails](https://thumbnails.libretro.com), over HTTPS. The
launcher only contacts that server when the download is started, and only sends it the names of
the covers, with its own name and version. Covers are not part of Conchiglia 3DS and remain the
property of the publishers of the games.

## Cheats

Cheats are available for DS games. To open them, touch the star above the games, or press B and
select **Cheats**, which also shows how many are enabled. Only cheats for the exact version of
the game are listed, from the first of these sources that contains any:

1. A database in `usrcheat.dat` format on the SD card. The launcher searches
   `3ds/conchiglia` and the location used by Universal-Updater. To use a different file, select
   **Cheats** in the settings. Press X to restore the automatic search.
2. Conchiglia Cloud, if [synchronization](#save-synchronization) is configured. Only the cheats
   of the selected game are downloaded, and they remain available offline. Press Y in the list
   to update them. The database used by the server can be replaced on its web page, under
   **Account**.

The upper screen shows the description of the selected cheat, if available, and the button
combination that activates it. The combination is obtained from the cheat code. If a cheat has
several combinations, one usually enables it and another disables it.

## Wide screen

Some DS games can use the full width of the upper screen. This feature requires the following
components, which are not included:

- Luma3DS, with the option *Enable loading external FIRMs and modules* turned on.
- A `Widescreen.cxi` module generated for your console with TWPatch.
- A patch for the game, as a single file or in a `widescreen.pck` archive.

Copy the module and the patch to `3ds/conchiglia/widescreen`, then enable **Wide screen** in
the settings of the game.

After playing a game with this option, all software that runs in DS mode is stretched,
including cartridges, until the launcher is opened again and restores the original module.

## Updating

The launcher can update itself. In the settings (X), open **About**, then **Updates**:

- **Check now** looks for a new version on the project page on GitHub. If there is one, the
  launcher shows its size and asks whether to download it. The file is checked before it is
  installed, and until then the version in use stays in place. The installed launcher then opens
  again by itself. The `.3dsx` file is replaced, and the new version is used from the next start.
- **Check every day** does the same when the launcher opens, at most once a day. It is disabled by
  default. A red dot on the gear indicates that a new version is available.

Hold B to stop a download. Settings, saves, covers and prepared games are kept. Nothing is sent
apart from the name and the version of the program.

To update by hand, install the new `.cia` over the old one, or replace the `.3dsx` file.

## Files on the console

| Location | Contents |
| --- | --- |
| `3ds/conchiglia` | Settings, statistics, covers, cheats and the library index. `playing.json` and `gba-titles.json` record the GBA save slot in use. The `rescued` folder contains GBA saves that could not be associated with a game, if any |
| `3ds/open_agb_firm` | Settings and saves of GBA games. `autoboot.txt` is temporary, and exists only between starting a game and opening the launcher again |
| `luma/payloads/x_open_agb_firm.firm`, or `y_` | open_agb_firm, if installed |
| `luma/sysmodules/TwlBg.cxi` | Wide screen module, only while in use |
| `3ds/dspfirm.cdc` | Firmware of the audio processor, copied by the owner of the console. The launcher only reads it |
| `_nds` | Settings of nds-bootstrap |
| Titles on the SD card | Up to three GBA games prepared for Virtual Console, hidden from the HOME Menu |
| System memory | nds-bootstrap, as one or two hidden titles |

All paths refer to the SD card.

## Uninstalling

1. Open the launcher once, so that it can restore the wide screen module and collect the last
   GBA save.
2. If **GBA games ready** is present in the settings, use it to remove the prepared games. They
   are not listed in the System Settings of the console.
3. Delete the launcher from the System Settings, or delete its `.3dsx` file.
4. With a title manager such as FBI, delete the titles `000480054B425345` and
   `000480054B424845`, if present. **Do not delete other titles that begin with `00048005`**,
   which belong to the system.
5. Delete `x_open_agb_firm.firm` or `y_open_agb_firm.firm` from `luma/payloads`, and
   `3ds/open_agb_firm/autoboot.txt`, if present.
6. Delete the `3ds/conchiglia` folder.

Saves are not removed. Those of DS games are stored next to the games, and those of GBA games
in `3ds/open_agb_firm/saves`.
