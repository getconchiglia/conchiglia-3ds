//! Starts a game with nds-bootstrap.
//!
//! nds-bootstrap is a DS program that runs the games on the SD card. The launcher
//! carries it (see `assets/bootstrap.sh`) and installs it as a title of its own,
//! since a 3DS only runs DS programs that are installed. It reads which game
//! to run from its settings file, and applies the fixes the game needs. The rest
//! is up to us: writing those settings, creating the save file and clearing what
//! was meant for another game.

use std::fs::{self, File};
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use conchiglia_core::library::Game;
use conchiglia_core::nds::Language;
use conchiglia_core::store::write_atomic;

use crate::card::{ds_path, set_ini};
use crate::compat::Compat;
use crate::config::DIR;
use crate::tweaks::Tweaks;
use crate::{dsiware, saves};

/// The one that the launcher carries.
pub const VERSION: &str = "2.17.0";

/// nds-bootstrap once installed. It is a system application, like the DS half of
/// Download Play, and those are not in the HOME menu.
pub const TITLE_ID: u64 = 0x0004_8005_4B42_5345;

/// A program the launcher carries and installs.
pub struct Title {
    pub id: u64,
    /// In the header of the program.
    pub code: &'static [u8; 4],
    /// The name of its package.
    pub package: &'static str,
}

pub const TITLE: Title = Title {
    id: TITLE_ID,
    code: b"KBSE",
    package: "bootstrap.cia",
};

const SETTINGS: &str = "_nds/nds-bootstrap.ini";
/// Written when a game restarts itself, so that it starts again.
const RESTART: &str = "_nds/nds-bootstrap/softResetParams.bin";
const RESTART_LEN: usize = 0x50;
const RESET_TITLE: &str = "_nds/nds-bootstrap/srBackendId.bin";
const QUIT_TITLE: &str = "_nds/nds-bootstrap/srFrontendId.bin";
const CHEATS: [&str; 2] = [
    "_nds/nds-bootstrap/cheatData.bin",
    "_nds/nds-bootstrap/wideCheatData.bin",
];

/// Settings for every game, including all that other launchers may have left from
/// another one. The donors stay: they are the same for every game.
const DEFAULTS: [(&str, &str); 38] = [
    ("CONSOLE_MODEL", "2"), // A 3DS.
    ("DSI_MODE", "1"),
    // The language and region of the console, or those of the game.
    ("LANGUAGE", "-1"),
    ("REGION", "-1"),
    ("USE_ROM_REGION", "1"),
    ("BOOST_CPU", "0"),
    ("BOOST_VRAM", "0"),
    // Not -1, which should choose by game: nds-bootstrap 2.17 then finds the game
    // in its list, and ignores the result.
    ("CARD_READ_DMA", "1"),
    ("ASYNC_CARD_READ", "1"),
    ("QUIT_PATH", ""),
    ("AP_FIX_PATH", ""),
    ("MANUAL_PATH", ""),
    ("B4DS_MODE", "0"),
    ("DONOR_SDK_VER", "0"),
    ("PATCH_MPU_REGION", "0"),
    ("PATCH_MPU_SIZE", "0"),
    ("FORCE_SLEEP_PATCH", "0"),
    ("PHAT_COLORS", "0"),
    ("SAVE_RELOCATION", "1"),
    // For downloadable games.
    ("APP_PATH", ""),
    ("PRV_PATH", ""),
    ("BNR_PATH", ""),
    ("DSIWARE_SLOT1_MODE", "0"),
    // Not read by 2.17. This is what its own settings file has.
    ("GAME_SOFT_RESET", "1"),
    // For homebrew.
    ("HOMEBREW_ARG", ""),
    ("RAM_DRIVE_PATH", ""),
    // Every button is itself.
    ("REMAPPED_KEY_A", "0"),
    ("REMAPPED_KEY_B", "1"),
    ("REMAPPED_KEY_SELECT", "2"),
    ("REMAPPED_KEY_START", "3"),
    ("REMAPPED_KEY_RIGHT", "4"),
    ("REMAPPED_KEY_LEFT", "5"),
    ("REMAPPED_KEY_UP", "6"),
    ("REMAPPED_KEY_DOWN", "7"),
    ("REMAPPED_KEY_R", "8"),
    ("REMAPPED_KEY_L", "9"),
    ("REMAPPED_KEY_X", "10"),
    ("REMAPPED_KEY_Y", "11"),
];

/// A CIA with one of our programs.
pub struct Package<'a> {
    pub version: u16,
    /// The DS program inside.
    pub program: &'a [u8],
}

impl<'a> Package<'a> {
    /// `None` if this is anything but the program of `title`, whole.
    pub fn read(cia: &'a [u8], title: &Title) -> Option<Self> {
        const HEADER: usize = 0x2020;
        let number = |at: usize| -> Option<usize> {
            let bytes = cia.get(at..at + 4)?.try_into().ok()?;
            Some(u32::from_le_bytes(bytes) as usize)
        };
        if number(0)? != HEADER {
            return None;
        }
        // Certificates, ticket, description and content, each aligned.
        let mut at = HEADER.next_multiple_of(64);
        for section in [0x08, 0x0C] {
            at = at.checked_add(number(section)?.checked_next_multiple_of(64)?)?;
        }
        let description = cia.get(at..)?.get(..number(0x10)?)?;
        let id = description.get(0x18C..0x194)?;
        if id != title.id.to_be_bytes() {
            return None;
        }
        let version = description.get(0x1DC..0x1DE)?.try_into().ok()?;
        at = at.checked_add(description.len().next_multiple_of(64))?;
        let program = cia.get(at..)?.get(..number(0x18)?)?;
        (program.get(0x0C..0x10)? == title.code).then_some(Self {
            version: u16::from_be_bytes(version),
            program,
        })
    }
}

/// Makes nds-bootstrap run `game` when it opens. `root` is the SD card, and
/// `program` the same nds-bootstrap that is installed: it reads parts of itself
/// from the card.
///
/// Each of these wins over the ones before:
/// 1. The defaults, the same for every game.
/// 2. `tweaks`, what the user has chosen for this game.
/// 3. What the game cannot do without: the lists of games that fail in `compat`, no
///    DSi mode if the code for it is missing, and the paths. To let the user
///    ignore the lists, pass [`Compat::without_exclusions`].
/// 4. For downloadable games, what [`dsiware::settings`] asks. `short` is for them.
///
/// Cheats of the game before are removed. Those for this game have to be written
/// after this.
pub fn prepare(
    root: &Path,
    game: &Game,
    language: Language,
    program: &[u8],
    compat: Compat,
    tweaks: &Tweaks,
    short: impl Fn(&Path) -> io::Result<String>,
) -> io::Result<()> {
    remove_cheats(root)?;
    let rom_path = ds_path(root, &game.path)?;
    let save = save_file(&game.path, tweaks);
    let save_path = ds_path(root, &save)?;
    let lacks_dsi_code = lacks_dsi_code(&game.path)?;

    let copy = root.join(DIR).join("bootstrap.nds");
    if !fs::read(&copy).is_ok_and(|now| now == program) {
        write_atomic(&copy, program)?;
    }
    // Those have other kinds of saves.
    let dsiware = if is_dsiware(&game.path)? {
        dsiware::settings(root, &game.path, short)?
    } else {
        saves::prepare(&save, compat.save_len)?;
        Vec::new()
    };
    // Or the game would take it for a restart of its own.
    forget_restart(root)?;
    choose_reset_titles(root)?;

    let settings = root.join(SETTINGS);
    let before = match fs::read_to_string(&settings) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => String::new(),
        read => read?,
    };
    let mut values = DEFAULTS.to_vec();
    values.push(("GUI_LANGUAGE", gui_language(language)));
    let overrides = tweaks.overrides();
    values.extend(overrides.iter().map(|(k, v)| (k.as_str(), v.as_str())));
    if compat.slow_clock {
        values.extend([("BOOST_CPU", "0"), ("DSI_MODE", "0")]);
    }
    if compat.no_card_dma {
        values.push(("CARD_READ_DMA", "0"));
    }
    if lacks_dsi_code {
        values.push(("DSI_MODE", "0"));
    }
    values.extend([("NDS_PATH", &*rom_path), ("SAV_PATH", &*save_path)]);
    values.extend(dsiware.iter().map(|(k, v)| (k.as_str(), v.as_str())));
    // The last of the same key is the one that stays.
    let after = set_ini(&before, "NDS-BOOTSTRAP", &values);
    if after != before {
        write_atomic(&settings, after.as_bytes())?;
    }
    Ok(())
}

/// Removes the cheats and the widescreen patch. nds-bootstrap applies them to
/// whatever game it runs, even if they were made for another.
pub fn remove_cheats(root: &Path) -> io::Result<()> {
    CHEATS.iter().try_for_each(|file| remove(&root.join(file)))
}

/// Withdraws the request of a game to start again. If it was never carried out, it
/// must not start that game later.
pub fn forget_restart(root: &Path) -> io::Result<()> {
    let note = root.join(RESTART);
    if !note.exists() {
        return Ok(());
    }
    let mut blank = [0; RESTART_LEN];
    blank[..4].fill(0xFF);
    fs::write(note, blank)
}

/// Tells nds-bootstrap which title to open when the console restarts.
fn choose_reset_titles(root: &Path) -> io::Result<()> {
    // Some games restart the console to start over. That must come back to our
    // nds-bootstrap, not to another launcher that has left its own title here.
    let title = root.join(RESET_TITLE);
    if let Some(folder) = title.parent() {
        fs::create_dir_all(folder)?;
    }
    fs::write(title, dsi_title(TITLE_ID))?;
    // Without a title to open after quitting, nds-bootstrap restarts the console
    // and asks for nothing, which should lead to the HOME menu.
    remove(&root.join(QUIT_TITLE))
}

/// A title as DS programs call it: the low half first, and another number for the
/// family of the console.
fn dsi_title(id: u64) -> [u8; 8] {
    let category = (id >> 32) & 0x7FFF;
    (0x0003_0000_0000_0000 | category << 32 | id & 0xFFFF_FFFF).to_le_bytes()
}

fn remove(file: &Path) -> io::Result<()> {
    match fs::remove_file(file) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        done => done,
    }
}

/// Whether this is a downloadable DSi game. Those have other kinds of saves: see
/// [`dsiware`].
pub fn is_dsiware(rom: &Path) -> io::Result<bool> {
    let mut header = [0; 0x238];
    File::open(rom)?.read_exact(&mut header)?;
    Ok(header[0x12] & 2 != 0 && header[0x234..0x238] == [4, 0, 3, 0])
}

/// The save a game uses, whether it exists or not. Other launchers keep them in
/// `saves`, so that comes first: all must go on with the same one.
pub fn save_file(rom: &Path, tweaks: &Tweaks) -> PathBuf {
    if let Some(slot) = tweaks.slot_file(rom) {
        return slot;
    }
    let beside = rom.with_extension("sav");
    let name = beside.file_name().unwrap_or_default();
    let in_folder = rom.with_file_name("saves").join(name);
    if !in_folder.exists() && beside.exists() {
        beside
    } else {
        in_folder
    }
}

/// Whether the game is made for the DSi too, but its dump lacks that part. It
/// only works as on a DS then.
fn lacks_dsi_code(rom: &Path) -> io::Result<bool> {
    let mut file = File::open(rom)?;
    let mut header = [0; 0x1D0];
    file.read_exact(&mut header)?;
    if header[0x12] & 2 == 0 {
        return Ok(false);
    }
    let [a, b, c, d] = [0x1C0, 0x1C1, 0x1C2, 0x1C3].map(|i| header[i]);
    file.seek(SeekFrom::Start(u32::from_le_bytes([a, b, c, d]).into()))?;
    let mut code = Vec::new();
    file.take(16).read_to_end(&mut code)?;
    Ok(code.len() < 16
        || [0, 0xFF]
            .iter()
            .any(|blank| code.iter().all(|b| b == blank)))
}

fn gui_language(language: Language) -> &'static str {
    match language {
        Language::Italian => "it",
        Language::French => "fr",
        Language::German => "de",
        Language::Spanish => "es",
        Language::Japanese => "ja",
        Language::English => "en",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tweaks::{AsyncRead, DsiMode};
    use conchiglia_core::nds::synthetic_rom;

    #[test]
    fn the_version_shown_is_the_one_in_the_package() {
        let script = include_str!("../assets/bootstrap.sh");
        assert!(script.contains(&format!("\nversion=v{VERSION}\n")));
    }

    /// On a computer nothing has short names, but these are enough.
    fn start(
        root: &Path,
        game: &Game,
        language: Language,
        program: &[u8],
        compat: Compat,
        tweaks: &Tweaks,
    ) -> io::Result<()> {
        let short = |path: &Path| {
            let name = path.file_name().unwrap().to_str().unwrap();
            Ok(name.replace("Città.v1", "CITT~1"))
        };
        prepare(root, game, language, program, compat, tweaks, short)
    }

    fn game(root: &Path) -> Game {
        let rom = root.join("roms/nds/Città.v1.nds");
        fs::create_dir_all(rom.parent().unwrap()).unwrap();
        fs::write(&rom, synthetic_rom("T", "ABCD", "Title", 0)).unwrap();
        Game::load(rom).unwrap()
    }

    #[test]
    fn prepares_everything() {
        let card = tempfile::tempdir().unwrap();
        let root = card.path();
        let game = game(root);
        let (plain, usual) = (Compat::default(), Tweaks::default());
        start(root, &game, Language::Italian, b"program", plain, &usual).unwrap();
        let settings = fs::read_to_string(root.join(SETTINGS)).unwrap();
        assert!(settings.contains("NDS_PATH = sd:/roms/nds/Città.v1.nds\n"));
        assert!(settings.contains("SAV_PATH = sd:/roms/nds/saves/Città.v1.sav\n"));
        assert!(settings.contains("GUI_LANGUAGE = it\n"));
        let save = root.join("roms/nds/saves/Città.v1.sav");
        assert_eq!(fs::read(&save).unwrap(), vec![0xFF; 512 * 1024]);
        let copy = root.join("3ds/conchiglia/bootstrap.nds");
        assert_eq!(fs::read(&copy).unwrap(), b"program");

        // A save of unknown size is never touched again. An older program is
        // replaced, and settings we do not know stay.
        fs::write(&save, b"progress").unwrap();
        fs::write(root.join(SETTINGS), format!("{settings}HOTKEY = 1\n")).unwrap();
        start(root, &game, Language::English, b"newer", plain, &usual).unwrap();
        assert_eq!(fs::read(&save).unwrap(), b"progress");
        assert_eq!(fs::read(&copy).unwrap(), b"newer");
        let settings = fs::read_to_string(root.join(SETTINGS)).unwrap();
        assert!(settings.contains("HOTKEY = 1\n"));
        assert_eq!(settings.matches("GUI_LANGUAGE").count(), 1);
    }

    #[test]
    fn clears_what_was_for_another_game() {
        let card = tempfile::tempdir().unwrap();
        let root = card.path();
        let game = game(root);
        let folder = root.join("_nds/nds-bootstrap");
        fs::create_dir_all(&folder).unwrap();
        for file in ["cheatData.bin", "wideCheatData.bin", "srFrontendId.bin"] {
            fs::write(folder.join(file), "ALRS").unwrap();
        }
        let old = "[NDS-BOOTSTRAP]\nREMAPPED_KEY_A = 5\nAPP_PATH = sd:/x.app\n\
                   DONOR_SDK_VER = 5\nDONORTWL_NDS_PATH = sd:/donor.nds\n";
        fs::write(root.join(SETTINGS), old).unwrap();
        let (plain, usual) = (Compat::default(), Tweaks::default());
        start(root, &game, Language::English, b"", plain, &usual).unwrap();

        let settings = fs::read_to_string(root.join(SETTINGS)).unwrap();
        for line in [
            "REMAPPED_KEY_A = 0\n",
            "APP_PATH = \n",
            "DONOR_SDK_VER = 0\n",
            "DONORTWL_NDS_PATH = sd:/donor.nds\n",
        ] {
            assert!(settings.contains(line), "{line}");
        }
        let left: Vec<_> = fs::read_dir(&folder)
            .unwrap()
            .map(|f| f.unwrap().file_name())
            .collect();
        assert_eq!(left, ["srBackendId.bin"]);
        let title = fs::read(root.join(RESET_TITLE)).unwrap();
        assert_eq!(title, *b"ESBK\x05\0\x03\0");
    }

    #[test]
    fn forgets_a_restart() {
        let card = tempfile::tempdir().unwrap();
        let root = card.path();
        let note = root.join(RESTART);
        forget_restart(root).unwrap();
        assert!(!note.exists());
        fs::create_dir_all(note.parent().unwrap()).unwrap();
        fs::write(&note, [0; RESTART_LEN]).unwrap();
        forget_restart(root).unwrap();
        let blank = fs::read(&note).unwrap();
        assert_eq!(blank[..5], [255, 255, 255, 255, 0]);
        assert_eq!(blank.len(), RESTART_LEN);
    }

    #[test]
    fn settings_win_in_order() {
        let card = tempfile::tempdir().unwrap();
        let root = card.path();
        let game = game(root);
        let usual = Tweaks::default();
        let chosen = Tweaks {
            boost_cpu: Some(true),
            dsi_mode: Some(DsiMode::Forced),
            card_read_dma: Some(true),
            async_card_read: Some(AsyncRead::Full),
            save_slot: 2,
            ..Tweaks::default()
        };
        let keys = ["BOOST_CPU", "DSI_MODE", "CARD_READ_DMA", "ASYNC_CARD_READ"];
        let values = |compat, tweaks: &Tweaks| {
            start(root, &game, Language::English, b"", compat, tweaks).unwrap();
            let settings = fs::read_to_string(root.join(SETTINGS)).unwrap();
            let name = if tweaks.save_slot == 2 { "sav2" } else { "sav" };
            let save = format!("roms/nds/saves/Città.v1.{name}");
            assert!(settings.contains(&format!("SAV_PATH = sd:/{save}\n")));
            assert!(root.join(save).exists());
            keys.map(|key| {
                let mut found = settings
                    .lines()
                    .filter_map(|l| l.strip_prefix(key)?.strip_prefix(" = "));
                let value = found.next().unwrap().to_owned();
                assert_eq!(found.next(), None);
                value
            })
        };
        let fails = Compat {
            save_len: Some(512),
            slow_clock: true,
            no_card_dma: true,
        };
        assert_eq!(values(Compat::default(), &usual), ["0", "1", "1", "1"]);
        assert_eq!(values(Compat::default(), &chosen), ["1", "2", "1", "2"]);
        assert_eq!(values(fails, &usual), ["0", "0", "0", "1"]);
        assert_eq!(values(fails, &chosen), ["0", "0", "0", "2"]);
        let free = fails.without_exclusions();
        assert_eq!(values(free, &chosen), ["1", "2", "1", "2"]);

        // DSi mode cannot work without its code, whatever anyone says.
        let mut rom = fs::read(&game.path).unwrap();
        rom[0x12] = 2;
        rom.resize(0x1D0.max(rom.len()), 0);
        rom[0x1C0..0x1C4].fill(0xFF);
        fs::write(&game.path, rom).unwrap();
        assert_eq!(values(free, &chosen), ["1", "0", "1", "2"]);
    }

    #[test]
    fn downloadable_games_have_their_own_saves() {
        let card = tempfile::tempdir().unwrap();
        let root = card.path();
        let game = game(root);
        let mut rom = fs::read(&game.path).unwrap();
        rom.resize(0x1000.max(rom.len()), 1);
        rom[0x12] = 3;
        rom[0x1BF] = 0;
        rom[0x210..0x214].copy_from_slice(&0x10_0000_u32.to_le_bytes());
        rom[0x234..0x238].copy_from_slice(&[4, 0, 3, 0]);
        rom[0x238..0x23C].copy_from_slice(&0x8000_u32.to_le_bytes());
        rom[0x23C..0x240].fill(0);
        fs::write(&game.path, rom).unwrap();
        let tweaks = Tweaks {
            save_slot: 3,
            boost_cpu: Some(false),
            ..Tweaks::default()
        };
        let plain = Compat::default();
        start(root, &game, Language::English, b"", plain, &tweaks).unwrap();
        let settings = fs::read_to_string(root.join(SETTINGS)).unwrap();
        for line in [
            "APP_PATH = sd:/roms/nds/CITT~1.nds\n",
            "SAV_PATH = sd:/roms/nds/saves/CITT~1.pub\n",
            "PRV_PATH = \n",
            "BOOST_CPU = 1\n",
            "DONOR_SDK_VER = 5\n",
        ] {
            assert!(settings.contains(line), "{line}");
        }
        let saves: Vec<_> = fs::read_dir(root.join("roms/nds/saves"))
            .unwrap()
            .map(|f| f.unwrap().file_name())
            .collect();
        assert_eq!(saves, ["Città.v1.pub"]);
    }

    #[test]
    fn reads_its_package() {
        let mut cia = vec![0; 0x2040];
        cia[0..4].copy_from_slice(&0x2020_u32.to_le_bytes());
        for (at, len) in [
            (0x08, 0xA00_u32),
            (0x0C, 0x350),
            (0x10, 0xB34),
            (0x18, 0x200),
        ] {
            cia[at..at + 4].copy_from_slice(&len.to_le_bytes());
        }
        let description = cia.len() + 0xA00 + 0x380;
        cia.resize(description + 0xB40 + 0x200, 0);
        cia[description + 0x18C..][..8].copy_from_slice(&TITLE_ID.to_be_bytes());
        cia[description + 0x1DC..][..2].copy_from_slice(&[8, 0x7A]);
        cia[description + 0xB40 + 0x0C..][..4].copy_from_slice(b"KBSE");
        let package = Package::read(&cia, &TITLE).unwrap();
        assert_eq!((package.version, package.program.len()), (0x87A, 0x200));

        assert!(
            Package::read(&cia[..cia.len() - 1], &TITLE).is_none(),
            "cut short"
        );
        assert!(Package::read(&[], &TITLE).is_none());
        assert!(Package::read(&cia, &crate::homebrew::TITLE).is_none());
        cia[description + 0x18C + 3] = 4;
        assert!(Package::read(&cia, &TITLE).is_none(), "another title");
    }

    #[test]
    fn finds_the_save_in_use() {
        let card = tempfile::tempdir().unwrap();
        let rom = game(card.path()).path;
        let folder = rom.with_file_name("saves");
        let beside = rom.with_extension("sav");
        assert_eq!(
            save_file(&rom, &Tweaks::default()),
            folder.join("Città.v1.sav")
        );
        fs::write(&beside, "").unwrap();
        assert_eq!(save_file(&rom, &Tweaks::default()), beside);
        fs::create_dir(&folder).unwrap();
        fs::write(folder.join("Città.v1.sav"), "").unwrap();
        assert_eq!(
            save_file(&rom, &Tweaks::default()),
            folder.join("Città.v1.sav")
        );
    }

    #[test]
    fn notices_missing_dsi_code() {
        let card = tempfile::tempdir().unwrap();
        let rom = card.path().join("a.nds");
        let mut data = vec![0; 0x300];
        fs::write(&rom, &data).unwrap();
        assert!(!lacks_dsi_code(&rom).unwrap(), "a DS game");
        data[0x12] = 2;
        data[0x1C1] = 2;
        fs::write(&rom, &data).unwrap();
        assert!(lacks_dsi_code(&rom).unwrap());
        data[0x208] = 1;
        fs::write(&rom, &data).unwrap();
        assert!(!lacks_dsi_code(&rom).unwrap());
        data[0x1C3] = 1;
        fs::write(&rom, &data).unwrap();
        assert!(lacks_dsi_code(&rom).unwrap(), "beyond the end");

        assert!(!is_dsiware(&rom).unwrap());
        data[0x234..0x238].copy_from_slice(&0x0003_0004_u32.to_le_bytes());
        fs::write(&rom, &data).unwrap();
        assert!(is_dsiware(&rom).unwrap());
    }
}
