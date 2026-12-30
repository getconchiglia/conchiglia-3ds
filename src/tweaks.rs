//! Settings for single games, in one file in `3ds/conchiglia`.
//!
//! They only change what [`crate::bootstrap`] writes for nds-bootstrap: whatever is
//! left automatic is decided there.

use std::collections::BTreeMap;
use std::fs::File;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use conchiglia_core::{slots, store};
use serde::{Deserialize, Serialize};

use crate::config::DIR;

/// The language a game is told the console has. The numbers are those of the DS.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum GameLanguage {
    Japanese = 0,
    English = 1,
    French = 2,
    German = 3,
    Italian = 4,
    Spanish = 5,
    Chinese = 6,
    Korean = 7,
}

impl GameLanguage {
    pub const ALL: [Self; 8] = [
        Self::Japanese,
        Self::English,
        Self::French,
        Self::German,
        Self::Italian,
        Self::Spanish,
        Self::Chinese,
        Self::Korean,
    ];
}

/// The region a DSi game is told the console has.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Region {
    /// The real one, rather than that of the game.
    Console = -1,
    Japan = 0,
    Usa = 1,
    Europe = 2,
    Australia = 3,
    China = 4,
    Korea = 5,
}

impl Region {
    const ALL: [Self; 7] = [
        Self::Console,
        Self::Japan,
        Self::Usa,
        Self::Europe,
        Self::Australia,
        Self::China,
        Self::Korea,
    ];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DsiMode {
    Off = 0,
    /// Even for a game made only for the DS. Those made for the DSi already are
    /// in this mode, unless their dump lacks what it takes.
    Forced = 2,
}

/// Reading the game while it goes on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum AsyncRead {
    Off = 0,
    Minimal = 1,
    Full = 2,
}

/// The buttons in the order of nds-bootstrap, as named in its settings.
pub const KEYS: [&str; 12] = [
    "A", "B", "SELECT", "START", "RIGHT", "LEFT", "UP", "DOWN", "R", "L", "X", "Y",
];

/// What each button of the console does in the game. No two do the same, so that
/// every button of the game can always be pressed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "Vec<u8>")]
pub struct Keys([u8; KEYS.len()]);

impl Default for Keys {
    fn default() -> Self {
        Self(std::array::from_fn(|key| key as u8))
    }
}

impl From<Vec<u8>> for Keys {
    /// Anything that would leave a button out is ignored: the file may have been
    /// changed by hand.
    fn from(keys: Vec<u8>) -> Self {
        let complete = (0..KEYS.len()).all(|key| keys.contains(&(key as u8)));
        match keys.try_into() {
            Ok(keys) if complete => Self(keys),
            _ => Self::default(),
        }
    }
}

impl Keys {
    /// The button of the game pressed by one of the console, both in [`KEYS`].
    pub fn get(&self, key: usize) -> usize {
        self.0[key].into()
    }

    /// Gives a button another function. The button that had it takes the other one in
    /// exchange.
    pub fn set(&mut self, key: usize, function: usize) {
        let now = self.get(key);
        // Trying one function after the other must not mix all the others up.
        if self.get(now) == key {
            self.0.swap(key, now);
        }
        if let Some(other) = (0..KEYS.len()).find(|k| self.get(*k) == function) {
            self.0.swap(key, other);
        }
    }
}

/// What the user can choose for a game.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Row {
    /// Opens a page with more of them.
    Open(Part),
    /// Has a list of its own.
    Cheats,
    /// Has a page of its own.
    Keys,
    Language,
    Region,
    DsiMode,
    BoostCpu,
    BoostVram,
    CardReadDma,
    AsyncCardRead,
    Widescreen,
}

/// A page of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    All,
    Languages,
    Speed,
}

/// What can be chosen for a DS game, in the order it is shown. Downloadable ones need the DSi
/// mode. The rest of a GBA game is up to open_agb_firm.
pub fn rows(part: Part, dsiware: bool) -> Vec<Row> {
    let rows: &[Row] = match part {
        Part::All => &[
            Row::Cheats,
            Row::Open(Part::Languages),
            Row::DsiMode,
            Row::Open(Part::Speed),
            Row::Keys,
            Row::Widescreen,
        ],
        Part::Languages => &[Row::Language, Row::Region],
        Part::Speed => &[
            Row::BoostCpu,
            Row::BoostVram,
            Row::CardReadDma,
            Row::AsyncCardRead,
        ],
    };
    let fixed = [Row::DsiMode, Row::BoostCpu, Row::BoostVram];
    let shown = rows.iter().copied();
    shown.filter(|r| !dsiware || !fixed.contains(r)).collect()
}

/// What a setting can be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Value {
    Automatic,
    Switch(bool),
    Language(GameLanguage),
    Region(Region),
    DsiMode(DsiMode),
    Reads(AsyncRead),
}

impl Row {
    /// Everything that it can be. Nothing for those with a page of their own. `for_dsi` tells
    /// whether the game is made for the DSi too: see [`is_for_dsi`].
    pub fn values(self, for_dsi: bool) -> Vec<Value> {
        let switch = [true, false].map(Value::Switch);
        let mut values = vec![Value::Automatic];
        match self {
            Self::Language => values.extend(GameLanguage::ALL.map(Value::Language)),
            Self::Region => values.extend(Region::ALL.map(Value::Region)),
            // Forcing it would only break the dumps that lack the DSi part.
            Self::DsiMode if for_dsi => values.push(Value::DsiMode(DsiMode::Off)),
            Self::DsiMode => {
                values.extend([DsiMode::Forced, DsiMode::Off].map(Value::DsiMode));
            }
            Self::BoostCpu | Self::BoostVram | Self::CardReadDma => values.extend(switch),
            Self::AsyncCardRead => {
                let all = [AsyncRead::Minimal, AsyncRead::Full, AsyncRead::Off];
                values.extend(all.map(Value::Reads));
            }
            Self::Widescreen => return switch.to_vec(),
            Self::Open(_) | Self::Cheats | Self::Keys => return Vec::new(),
        }
        values
    }
}

/// The settings of a game. `None` is automatic.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tweaks {
    #[serde(skip_serializing_if = "is_default")]
    pub language: Option<GameLanguage>,
    #[serde(skip_serializing_if = "is_default")]
    pub region: Option<Region>,
    #[serde(skip_serializing_if = "is_default")]
    pub dsi_mode: Option<DsiMode>,
    #[serde(skip_serializing_if = "is_default")]
    pub boost_cpu: Option<bool>,
    #[serde(skip_serializing_if = "is_default")]
    pub boost_vram: Option<bool>,
    #[serde(skip_serializing_if = "is_default")]
    pub card_read_dma: Option<bool>,
    #[serde(skip_serializing_if = "is_default")]
    pub async_card_read: Option<AsyncRead>,
    /// Which of the save files. The first is 0.
    #[serde(skip_serializing_if = "is_default")]
    pub save_slot: u8,
    #[serde(skip_serializing_if = "is_default")]
    pub keys: Keys,
    /// Does nothing without a patch for the game: see [`crate::widescreen`].
    #[serde(skip_serializing_if = "is_default")]
    pub widescreen: bool,
    /// The cheats in use, by [`crate::cheats::Cheat::id`].
    #[serde(skip_serializing_if = "is_default")]
    pub cheats: Vec<u32>,
}

fn is_default<T: Default + PartialEq>(value: &T) -> bool {
    *value == T::default()
}

impl Tweaks {
    /// What a setting is now. [`Value::Automatic`] for those that have no values.
    pub fn value(&self, row: Row) -> Value {
        let switch = |value: Option<bool>| value.map(Value::Switch);
        let value = match row {
            Row::Language => self.language.map(Value::Language),
            Row::Region => self.region.map(Value::Region),
            Row::DsiMode => self.dsi_mode.map(Value::DsiMode),
            Row::BoostCpu => switch(self.boost_cpu),
            Row::BoostVram => switch(self.boost_vram),
            Row::CardReadDma => switch(self.card_read_dma),
            Row::AsyncCardRead => self.async_card_read.map(Value::Reads),
            Row::Widescreen => Some(Value::Switch(self.widescreen)),
            Row::Open(_) | Row::Cheats | Row::Keys => None,
        };
        value.unwrap_or(Value::Automatic)
    }

    /// Any value that a setting cannot have makes it automatic.
    pub fn set(&mut self, row: Row, value: Value) {
        let switch = match value {
            Value::Switch(on) => Some(on),
            _ => None,
        };
        match row {
            Row::Language => {
                self.language = match value {
                    Value::Language(language) => Some(language),
                    _ => None,
                }
            }
            Row::Region => {
                self.region = match value {
                    Value::Region(region) => Some(region),
                    _ => None,
                }
            }
            Row::DsiMode => {
                self.dsi_mode = match value {
                    Value::DsiMode(mode) => Some(mode),
                    _ => None,
                }
            }
            Row::BoostCpu => self.boost_cpu = switch,
            Row::BoostVram => self.boost_vram = switch,
            Row::CardReadDma => self.card_read_dma = switch,
            Row::AsyncCardRead => {
                self.async_card_read = match value {
                    Value::Reads(read) => Some(read),
                    _ => None,
                }
            }
            Row::Widescreen => self.widescreen = switch.unwrap_or_default(),
            Row::Open(_) | Row::Cheats | Row::Keys => {}
        }
    }

    /// Makes everything automatic again, but for what is chosen elsewhere.
    pub fn reset(&mut self) {
        *self = Self {
            save_slot: self.save_slot,
            cheats: std::mem::take(&mut self.cheats),
            ..Self::default()
        };
    }

    /// Whether there is nothing to [reset](Self::reset).
    pub fn is_automatic(&self) -> bool {
        let mut automatic = self.clone();
        automatic.reset();
        automatic == *self
    }

    /// What to change in the settings of nds-bootstrap. Nothing for what is
    /// automatic, so the values of the last game have to be replaced before: this
    /// includes `REMAPPED_KEY_A` and the others, each with its place in [`KEYS`].
    pub fn overrides(&self) -> Vec<(String, String)> {
        let mut overrides = Vec::new();
        let mut set = |key: &str, value: i32| overrides.push((key.to_owned(), value.to_string()));
        if let Some(language) = self.language {
            set("LANGUAGE", language as i32);
        }
        if let Some(region) = self.region {
            set("REGION", region as i32);
            // Or that of the game would win.
            set("USE_ROM_REGION", 0);
        }
        if let Some(mode) = self.dsi_mode {
            set("DSI_MODE", mode as i32);
        }
        for (key, value) in [
            ("BOOST_CPU", self.boost_cpu),
            ("BOOST_VRAM", self.boost_vram),
            ("CARD_READ_DMA", self.card_read_dma),
        ] {
            if let Some(on) = value {
                set(key, on.into());
            }
        }
        if let Some(read) = self.async_card_read {
            set("ASYNC_CARD_READ", read as i32);
        }
        if !is_default(&self.keys) {
            for (key, name) in KEYS.iter().enumerate() {
                set(&format!("REMAPPED_KEY_{name}"), self.keys.0[key].into());
            }
        }
        overrides
    }

    /// The save file of the chosen slot, or `None` for the usual one.
    pub fn slot_file(&self, rom: &Path) -> Option<PathBuf> {
        slots::file(rom, self.save_slot.min(slots::SLOTS - 1))
    }
}

/// Whether a game is made for the DSi, or for both.
pub fn is_for_dsi(rom: &Path) -> io::Result<bool> {
    let mut header = [0; 0x13];
    File::open(rom)?.read_exact(&mut header)?;
    Ok(header[0x12] & 2 != 0)
}

/// The settings of all games, by [`conchiglia_core::library::Game::key`]. Only of
/// those that have any.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct AllTweaks(BTreeMap<String, Tweaks>);

impl AllTweaks {
    pub fn load(root: &Path) -> Self {
        store::load(&file(root))
    }

    pub fn save(&self, root: &Path) -> io::Result<()> {
        store::save(&file(root), self)
    }

    pub fn get(&self, game: &str) -> Tweaks {
        self.0.get(game).cloned().unwrap_or_default()
    }

    pub fn set(&mut self, game: String, tweaks: Tweaks) {
        if is_default(&tweaks) {
            self.0.remove(&game);
        } else {
            self.0.insert(game, tweaks);
        }
    }
}

fn file(root: &Path) -> PathBuf {
    root.join(DIR).join("tweaks.json")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn remembers_only_what_was_changed() {
        let card = tempfile::tempdir().unwrap();
        let mut all = AllTweaks::load(card.path());
        assert_eq!(all, AllTweaks::default());
        let mut tweaks = all.get("ABCD-1234");
        assert_eq!(tweaks, Tweaks::default());
        assert!(tweaks.is_automatic());
        for part in [Part::All, Part::Languages, Part::Speed] {
            for row in rows(part, false) {
                if let Some(last) = row.values(false).last() {
                    tweaks.set(row, *last);
                }
            }
        }
        tweaks.widescreen = true;
        tweaks.keys.set(0, 1);
        tweaks.cheats = vec![7];
        tweaks.save_slot = 2;
        all.set("ABCD-1234".to_owned(), tweaks.clone());
        all.set("EFGH-5678".to_owned(), Tweaks::default());
        all.save(card.path()).unwrap();
        let read = AllTweaks::load(card.path());
        assert_eq!(read, all);
        assert_eq!(read.0.len(), 1);

        assert!(!tweaks.is_automatic());
        tweaks.reset();
        assert!(tweaks.is_automatic());
        assert_eq!((tweaks.save_slot, &*tweaks.cheats), (2, &[7][..]));
        tweaks.cheats.clear();
        tweaks.save_slot = 0;
        all.set("ABCD-1234".to_owned(), tweaks);
        assert!(all.0.is_empty());

        let one = Tweaks {
            boost_cpu: Some(true),
            ..Tweaks::default()
        };
        assert_eq!(
            serde_json::to_string(&one).unwrap(),
            r#"{"boost_cpu":true}"#
        );
    }

    #[test]
    fn every_setting_keeps_what_was_chosen() {
        for (row, for_dsi, count) in [
            (Row::Language, false, 9),
            (Row::Region, false, 8),
            (Row::DsiMode, false, 3),
            (Row::DsiMode, true, 2),
            (Row::BoostCpu, false, 3),
            (Row::BoostVram, false, 3),
            (Row::CardReadDma, false, 3),
            (Row::AsyncCardRead, false, 4),
            (Row::Widescreen, false, 2),
        ] {
            let values = row.values(for_dsi);
            assert_eq!(values.len(), count, "{row:?}");
            let mut tweaks = Tweaks::default();
            let usual = tweaks.value(row);
            assert!(values.contains(&usual), "{row:?}");
            for value in values {
                tweaks.set(row, value);
                assert_eq!(tweaks.value(row), value, "{row:?}");
                assert_eq!(tweaks == Tweaks::default(), value == usual, "{row:?}");
            }
        }
        for row in [Row::Cheats, Row::Keys, Row::Open(Part::Speed)] {
            assert!(row.values(false).is_empty());
        }
    }

    #[test]
    fn overrides_only_what_was_chosen() {
        assert!(Tweaks::default().overrides().is_empty());
        let mut tweaks = Tweaks {
            language: Some(GameLanguage::Italian),
            region: Some(Region::Console),
            dsi_mode: Some(DsiMode::Forced),
            boost_cpu: Some(false),
            async_card_read: Some(AsyncRead::Full),
            ..Tweaks::default()
        };
        let shown = |tweaks: &Tweaks| -> Vec<String> {
            let overrides = tweaks.overrides().into_iter();
            overrides.map(|(k, v)| format!("{k}={v}")).collect()
        };
        let expected = [
            "LANGUAGE=4",
            "REGION=-1",
            "USE_ROM_REGION=0",
            "DSI_MODE=2",
            "BOOST_CPU=0",
            "ASYNC_CARD_READ=2",
        ];
        assert_eq!(shown(&tweaks), expected);

        tweaks.reset();
        tweaks.keys.set(0, 1);
        let keys = shown(&tweaks);
        assert_eq!(keys.len(), 12);
        assert_eq!(
            keys[..3],
            [
                "REMAPPED_KEY_A=1",
                "REMAPPED_KEY_B=0",
                "REMAPPED_KEY_SELECT=2"
            ]
        );
        assert_eq!(keys[11], "REMAPPED_KEY_Y=11");
    }

    #[test]
    fn no_button_is_lost() {
        let mut keys = Keys::default();
        // Going through all of them leaves the others as they were.
        for step in 1..=KEYS.len() {
            let function = (4 + step) % KEYS.len();
            keys.set(4, function);
            assert_eq!(keys.get(4), function);
        }
        assert_eq!(keys, Keys::default());
        keys.set(4, 4);
        assert_eq!(keys, Keys::default());

        for step in 0..500 {
            let (key, function) = (step * 7 % 11, step * 5 % KEYS.len());
            keys.set(key, function);
            assert_eq!(keys.get(key), function);
            let mut all = keys.0;
            all.sort_unstable();
            assert_eq!(Keys(all), Keys::default(), "after {step}");
        }

        let read = |json| serde_json::from_str::<Keys>(json).unwrap();
        assert_eq!(read("[1,0,2,3,4,5,6,7,8,9,10,11]").get(0), 1);
        for damaged in [
            "[]",
            "[1,1,2,3,4,5,6,7,8,9,10,11]",
            "[0,1,2,3,4,5,6,7,8,9,10,11,0]",
        ] {
            assert_eq!(read(damaged), Keys::default(), "{damaged}");
        }
    }

    #[test]
    fn save_slots_have_their_own_files() {
        let card = tempfile::tempdir().unwrap();
        let root = card.path();
        let rom = root.join("roms/Città.v1.nds");
        let saves = root.join("roms/saves");
        let mut tweaks = Tweaks::default();
        assert_eq!(tweaks.slot_file(&rom), None);
        tweaks.save_slot = 2;
        assert_eq!(tweaks.slot_file(&rom), Some(saves.join("Città.v1.sav2")));
    }

    #[test]
    fn downloadable_games_have_fewer_settings() {
        let count = |dsiware| {
            let parts = [Part::All, Part::Languages, Part::Speed];
            parts.map(|part| rows(part, dsiware).len())
        };
        assert_eq!((count(false), count(true)), ([6, 2, 4], [5, 2, 2]));
        let rows = rows(Part::All, true);
        assert!(rows.contains(&Row::Cheats) && rows.contains(&Row::Keys));
        assert!(!rows.contains(&Row::DsiMode));
    }

    #[test]
    fn recognizes_dsi_games() {
        let card = tempfile::tempdir().unwrap();
        let rom = card.path().join("a.nds");
        for (unit, for_dsi) in [(0, false), (2, true), (3, true)] {
            let mut header = [0; 0x200];
            header[0x12] = unit;
            fs::write(&rom, header).unwrap();
            assert_eq!(is_for_dsi(&rom).unwrap(), for_dsi);
        }
        fs::write(&rom, b"short").unwrap();
        assert!(is_for_dsi(&rom).is_err());
    }
}
