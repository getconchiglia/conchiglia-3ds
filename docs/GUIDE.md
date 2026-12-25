# User guide

- [Games](#games)
- [Settings of a game](#settings-of-a-game)
- [Saves](#saves)
- [Covers](#covers)
- [Cheats](#cheats)
- [Wide screen](#wide-screen)
- [Save sync](#save-sync)
- [What is written on the console](#what-is-written-on-the-console)
- [Removing the launcher](#removing-the-launcher)

## Games

The launcher looks for `.nds` files in the folder you choose, and in every folder inside it.
Touching a game selects it, and A starts it.

A 3DS only runs DS programs that are installed. So, before starting the first game, the
launcher asks for permission to install nds-bootstrap in the memory of the console. It does
not appear in the HOME menu. A second program, for homebrew, is installed the first time
you start a program that is not a commercial game. Those are hidden unless you turn them on
in the settings.

Hold L to see what else the buttons do. The hints that change light up on both screens. In
long lists too, L with up and down goes to the first and the last row, and L with R goes back
a page.

When you leave a game, the console goes to the HOME menu and not back to the launcher.

To delete a game, press SELECT and hold X. Its save stays on the card.

"Read all games again", in the settings, helps if files changed and the launcher did not
notice.

## Settings of a game

Press B on a game. Everything is automatic unless changed. If a game does not start, or
stops while playing, try turning off "Card reads by DMA", "Asynchronous reads" and "DSi
mode", one at a time.

"Faster processor" can make some games smoother, but others do not work with it. The games
known not to work with it, or with DMA, ignore those settings.

## Saves

Saves are next to their game, or in a folder called `saves` beside it. New ones are created
there, with the size the game needs, or 512 KB if it is not known. A save that is too small
is made larger, and the original stays beside it as `.sav.bak`.

### Save slots

A game can have up to ten saves, so that it can be started over without losing any. Press B
on a game and choose "Save slot" to see them, with the date of the progress in each:

| Button | Action |
| --- | --- |
| A | Use the slot, or create a new one |
| X | Give it a name |
| SELECT | Delete it. Hold X to confirm |

If more than one slot is in use, the launcher asks which one to play every time the game
starts. The last one is already selected, so pressing A again is enough. With only one in
use the game starts at once: hold L and press A to choose, or to begin a new slot.

The first slot is the usual save. The others are in the folder `saves`, named `.sav1`,
`.sav2` and so on. A deleted save stays beside the others as `.bak`.

## Covers

Covers are PNG files in `3ds/conchiglia/covers` on the SD card, named after the code of the
game, such as `ABCE.png`. Without a cover, the launcher shows the icon of the game.

## Cheats

Choose the cheats in the settings of a game, or hold L and press B on it. Only cheats for
that exact version of the game are shown. They come from the first of these that has some:

1. **A database on the SD card**, a file in the `usrcheat.dat` format. The launcher finds it in
   `3ds/conchiglia`, and where Universal-Updater used to put it. For any other place, choose
   the file under **Cheats** in the settings. X goes back to the automatic search.
2. **Conchiglia Cloud**, if [save sync](#save-sync) is set up. The console only downloads the
   cheats of that game, usually a few KB, and keeps them, so they also work offline later.
   Press Y in the list to ask the server for newer ones.

The database of the server can be replaced on its web page, under **Account**.

The upper screen shows the description of the selected cheat, when the database has one, and
the buttons to press during the game. Those are read from the codes, so they are there even
when the description does not mention them. A cheat with several combinations usually turns on
with one and off with another.

## Wide screen

Some games can fill the whole upper screen. It takes three things, which are not included:

- [Luma3DS](https://github.com/LumaTeam/Luma3DS) as the custom firmware, with its option to
  load external FIRMs and modules turned on;
- a module `Widescreen.cxi`, made for your console with TWPatch;
- a patch for the game, as a single file or in a `widescreen.pck`.

The last two go in `3ds/conchiglia/widescreen`. Then turn on the wide screen in the settings
of the game.

After such a game, everything that runs in DS mode is stretched, cartridges included, until
you open the launcher again. It then puts the original module back.

## Save sync

Saves can be shared with other consoles and with
[Conchiglia](https://github.com/getconchiglia/conchiglia) on a computer, through a
[Conchiglia Cloud](https://github.com/getconchiglia/conchiglia-cloud) server of your own.

1. On the web page of the server, add a console.
2. On the console, press X, open "Shared saves", and choose "Scan the QR code".
3. Point the outer camera at the page.

The server, the user and the token can also be typed.

**Connection**, in the same place, chooses between two ways to reach the server. The QR code
already sets the right one, and A changes it:

| Connection | When to use it |
| --- | --- |
| HTTP | It is faster, and right for a server in the same home. On the way the saves can be read, but not changed |
| HTTPS | It is safer, but slower. Nobody can read the saves on the way either. The certificate of the server has to come from a public authority, and the date of the console has to be right |

The launcher remembers the address used with each of the two. Without a port, it uses 8766 for
HTTP and 443 for HTTPS. If a proxy in front of the server answers over HTTP too, its port is
usually 80, to write as in `saves.example.com:80`.

All saves are synchronized when the launcher opens. The console does not come back here
after a game, so **open the launcher after playing** to send the new save. "Synchronize this
game", in the settings of a game, does it for that game only, and so do L and X together on
the game.

Before a game starts, its save is compared with the one on the server. If they differ, the
launcher shows when each was made, marks the one that would stay, and asks what to do:

- **Synchronize**, and then play;
- **Continue** with the save on the console;
- go back.

When only one of the two has changed, that one stays. When both have, the most recent stays,
and the other is kept: on the server, or beside the save as `.sav.bak`.

Slots are shared with their names. Deleting one deletes it on the other devices too, unless
one of them has gone on with it.

Without a connection, press A twice to play anyway. If the server and the launcher are too
far apart in version, or if something else answers at that address, a message tells what to
update or correct. The saves of DSi games from the online shop are not shared.

## What is written on the console

| Place | Content |
| --- | --- |
| `3ds/conchiglia` on the SD card | Settings, statistics, covers, cheats, and what was read from the games |
| `_nds` on the SD card | Settings of nds-bootstrap |
| `luma/sysmodules/TwlBg.cxi` on the SD card | The wide screen module, only while it is in use |
| Memory of the console | nds-bootstrap, as one or two system titles |

## Removing the launcher

1. If you have used the wide screen, open the launcher once, so that it puts the original
   module back.
2. Delete the launcher from the system settings, or its `.3dsx` from the SD card.
3. With a title manager such as FBI, delete the titles `000480054B425345` and
   `000480054B424845`, if present. **Do not touch the others that begin with `00048005`**:
   they belong to the system.
4. Delete the folder `3ds/conchiglia` from the SD card. Saves are beside the games, and stay.
