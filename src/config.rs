//! What the launcher remembers, in `3ds/conchiglia` on the SD card.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use conchiglia_core::cloud::Account;
use conchiglia_core::library::SortMode;
use conchiglia_core::nds::Language;
use conchiglia_core::store;
use serde::{Deserialize, Serialize};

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

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// Where the games are, relative to the root of the card. `None` until the
    /// user has chosen.
    pub folder: Option<PathBuf>,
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
}

impl Default for Config {
    fn default() -> Self {
        Self {
            folder: None,
            language: None,
            sort: SortMode::default(),
            sounds: true,
            homebrew: false,
            cheats: None,
            cloud: Account::default(),
            other_server: String::new(),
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

/// The picture of a game, if the user has added one.
pub fn cover_file(root: &Path, game_code: &str) -> PathBuf {
    let covers = root.join(DIR).join("covers");
    covers.join(format!("{game_code}.png"))
}

/// Remembers the games already read.
pub fn index_file(root: &Path) -> PathBuf {
    root.join(DIR).join("index.jsonl")
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn ignores_settings_that_are_gone() {
        let card = tempfile::tempdir().unwrap();
        fs::create_dir_all(card.path().join(DIR)).unwrap();
        let old = r#"{"folder":"roms/nds","starter":"Twilight","sounds":false}"#;
        fs::write(file(card.path()), old).unwrap();
        let config = Config::load(card.path());
        assert_eq!(config.folder, Some("roms/nds".into()));
        assert!(!config.sounds);
    }

    #[test]
    fn round_trips() {
        let card = tempfile::tempdir().unwrap();
        assert_eq!(Config::load(card.path()), Config::default());
        let config = Config {
            folder: Some("roms/nds".into()),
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
        };
        config.save(card.path()).unwrap();
        config.save(card.path()).unwrap();
        assert_eq!(Config::load(card.path()), config);
    }
}
