//! What the launcher remembers, in `3ds/conchiglia` on the SD card.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use conchiglia_core::cloud::Account;
use conchiglia_core::library::{Game, SortMode};
use conchiglia_core::nds::{Console, Language};
use conchiglia_core::store;
use serde::{Deserialize, Serialize};

use crate::update::Updates;

pub(crate) const DIR: &str = "3ds/conchiglia";
/// From when the launcher was called romman-3ds.
const OLD_DIR: &str = "3ds/romman-3ds";

/// Takes over what the launcher left under its old name. Call it before anything else
/// reads or writes there.
pub fn adopt(root: &Path) -> io::Result<()> {
    let (old, new) = (root.join(OLD_DIR), root.join(DIR));
    if new.exists() || !old.is_dir() {
        return Ok(());
    }
    fs::rename(old, new)
}

/// How the console runs a GBA game.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum GbaStart {
    /// As a title of its own: see [`crate::gba_title`].
    #[default]
    Title,
    /// With open_agb_firm, after a restart: see [`crate::gba`].
    Restart,
}

impl GbaStart {
    pub const ALL: [Self; 2] = [Self::Title, Self::Restart];

    pub fn name(self) -> &'static str {
        match self {
            Self::Title => "Virtual Console",
            Self::Restart => "open_agb_firm",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// Where the DS games are, relative to the root of the card. `None` until the
    /// user has chosen.
    pub folder: Option<PathBuf>,
    /// The same for the GBA games.
    pub gba_folder: Option<PathBuf>,
    pub gba_start: GbaStart,
    /// Whose games were opened the last time.
    pub console: Console,
    /// `None` follows the console.
    pub language: Option<Language>,
    pub sort: SortMode,
    pub sounds: bool,
    /// Shows the programs that are not commercial games too.
    pub homebrew: bool,
    /// The database of cheats, relative to the root of the card. `None` looks for it in
    /// the usual places.
    pub cheats: Option<PathBuf>,
    /// Where the saves are shared with other devices.
    pub cloud: Account,
    /// The address of the same server with HTTPS if that one has HTTP, or the other way
    /// round: see [`crate::address`].
    pub other_server: String,
    /// New versions of the launcher.
    pub updates: Updates,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            folder: None,
            gba_folder: None,
            gba_start: GbaStart::default(),
            console: Console::default(),
            language: None,
            sort: SortMode::default(),
            sounds: true,
            homebrew: false,
            cheats: None,
            cloud: Account::default(),
            other_server: String::new(),
            updates: Updates::default(),
        }
    }
}

impl Config {
    pub fn load(root: &Path) -> Self {
        store::load(&file(root))
    }

    pub fn save(&self, root: &Path) -> io::Result<()> {
        store::save(&file(root), self)
    }

    /// Where the games of a console are, once the user has chosen.
    pub fn folder_of(&self, console: Console) -> Option<&Path> {
        match console {
            Console::Ds => self.folder.as_deref(),
            Console::Gba => self.gba_folder.as_deref(),
        }
    }

    pub fn set_folder(&mut self, console: Console, folder: PathBuf) {
        match console {
            Console::Ds => self.folder = Some(folder),
            Console::Gba => self.gba_folder = Some(folder),
        }
    }

    /// Where to begin choosing that folder. The first time, that is around the one of the
    /// other console, since the two are often side by side.
    pub fn folder_to_open(&self, console: Console) -> Option<&Path> {
        let other = match console {
            Console::Ds => Console::Gba,
            Console::Gba => Console::Ds,
        };
        let around = || self.folder_of(other).and_then(Path::parent);
        self.folder_of(console).or_else(around)
    }
}

fn file(root: &Path) -> PathBuf {
    root.join(DIR).join("config.json")
}

/// When each game was started.
pub fn stats_file(root: &Path) -> PathBuf {
    root.join(DIR).join("stats.json")
}

/// What was shared with the server the last time.
pub fn cloud_file(root: &Path) -> PathBuf {
    root.join(DIR).join("cloud.json")
}

/// Copies of the saves that are on the server, so that only what changes has to travel.
pub fn copies_folder(root: &Path) -> PathBuf {
    root.join(DIR).join("cloud")
}

/// What the user calls the save slots.
pub fn names_file(root: &Path) -> PathBuf {
    root.join(DIR).join("slots.json")
}

/// The picture of a game, if the user has added one. `None` if the game has no code. Those
/// of the GBA are apart, since its games have codes like those of the DS.
pub fn cover_file(root: &Path, game: &Game) -> Option<PathBuf> {
    let code = Some(&game.info.game_code).filter(|code| !code.is_empty())?;
    let mut covers = root.join(DIR).join("covers");
    if game.is_gba() {
        covers.push("gba");
    }
    Some(covers.join(format!("{code}.png")))
}

/// The same picture at the size of the screen: see [`crate::covers`].
pub fn small_cover_file(root: &Path, game: &Game) -> Option<PathBuf> {
    let cover = cover_file(root, game)?;
    let name = cover.with_extension("img");
    Some(cover.with_file_name("cache").join(name.file_name()?))
}

/// The keys of the GBA games on the server, since each game has to be read whole for that.
pub fn keys_file(root: &Path) -> PathBuf {
    root.join(DIR).join("gba-keys.jsonl")
}

/// Which saves are not in their places, because their games are played.
pub fn playing_file(root: &Path) -> PathBuf {
    root.join(DIR).join("playing.json")
}

/// Remembers the games already read.
pub fn index_file(root: &Path) -> PathBuf {
    root.join(DIR).join("index.jsonl")
}

#[cfg(test)]
mod tests {
    use super::*;
    use conchiglia_core::gba;
    use conchiglia_core::nds::{self, RomInfo};

    #[test]
    fn takes_over_the_old_folder_once() {
        let card = tempfile::tempdir().unwrap();
        let (old, new) = (card.path().join(OLD_DIR), card.path().join(DIR));
        adopt(card.path()).unwrap();
        assert!(!new.exists());
        fs::create_dir_all(old.join("covers")).unwrap();
        fs::write(old.join("covers/A.png"), "1").unwrap();
        adopt(card.path()).unwrap();
        assert!(new.join("covers/A.png").exists() && !old.exists());
        fs::create_dir_all(&old).unwrap();
        adopt(card.path()).unwrap();
        assert!(new.join("covers/A.png").exists() && old.exists());
    }

    #[test]
    fn covers_of_each_console_are_apart() {
        let card = tempfile::tempdir().unwrap();
        let root = card.path();
        let cover = |file: &str, rom: Vec<u8>| {
            let rom_file = root.join(file);
            fs::write(&rom_file, rom).unwrap();
            let info = if file.ends_with("gba") {
                gba::read(&rom_file)
            } else {
                RomInfo::read(&rom_file)
            };
            let cover = cover_file(root, &Game::new(rom_file, 1, info.unwrap(), Vec::new()))?;
            Some(cover.strip_prefix(root.join(DIR)).unwrap().to_owned())
        };
        let ds = nds::synthetic_rom("T", "ABCE", "A", 0);
        assert_eq!(cover("a.nds", ds), Some("covers/ABCE.png".into()));
        let gba = gba::synthetic_rom("T", "ABCE");
        assert_eq!(cover("a.gba", gba), Some("covers/gba/ABCE.png".into()));
        assert_eq!(cover("b.gba", gba::synthetic_rom("T", "")), None);
    }

    #[test]
    fn ignores_settings_that_are_gone() {
        let card = tempfile::tempdir().unwrap();
        fs::create_dir_all(card.path().join(DIR)).unwrap();
        let old = r#"{"folder":"roms/nds","starter":"Twilight","sounds":false}"#;
        fs::write(file(card.path()), old).unwrap();
        let config = Config::load(card.path());
        assert_eq!(config.folder, Some("roms/nds".into()));
        assert!(!config.sounds);
        // It was the only one, and is still that of the DS games.
        assert_eq!(config.folder_of(Console::Gba), None);
        assert_eq!(config.gba_start, GbaStart::Title);
    }

    #[test]
    fn each_console_has_its_folder() {
        let (ds, gba) = (Console::Ds, Console::Gba);
        let mut config = Config::default();
        assert_eq!(config.folder_to_open(gba), None);
        config.set_folder(ds, "roms/nds".into());
        assert_eq!(config.folder_of(gba), None);
        assert_eq!(config.folder_to_open(gba), Some(Path::new("roms")));
        config.set_folder(gba, "advance".into());
        assert_eq!(config.folder_of(ds), Some(Path::new("roms/nds")));
        assert_eq!(config.folder_of(gba), Some(Path::new("advance")));
        assert_eq!(config.folder_to_open(gba), Some(Path::new("advance")));
        // The card itself has nothing around it.
        config = Config::default();
        config.set_folder(gba, PathBuf::new());
        assert_eq!(config.folder_to_open(ds), None);
    }

    #[test]
    fn round_trips() {
        let card = tempfile::tempdir().unwrap();
        assert_eq!(Config::load(card.path()), Config::default());
        let config = Config {
            folder: Some("roms/nds".into()),
            gba_folder: Some("roms/gba".into()),
            gba_start: GbaStart::Restart,
            console: Console::Gba,
            language: Some(Language::Italian),
            sort: SortMode::Recent,
            sounds: false,
            homebrew: true,
            cheats: Some("cheats/usrcheat.dat".into()),
            cloud: Account {
                enabled: true,
                server: "192.168.1.5".into(),
                user: "ada".into(),
                token: "abcd".into(),
            },
            other_server: "https://192.168.1.5".into(),
            updates: Updates {
                automatic: true,
                checked: 1_700_000_000,
                latest: "1.2.3".into(),
            },
        };
        config.save(card.path()).unwrap();
        config.save(card.path()).unwrap();
        assert_eq!(Config::load(card.path()), config);
    }
}
