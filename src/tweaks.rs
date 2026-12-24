//! Settings for single games, in one file in `3ds/conchiglia`.
//!
//! They only change what [`crate::bootstrap`] writes for nds-bootstrap: whatever is
//! left automatic is decided there.

use std::collections::BTreeMap;
use std::fs::File;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use conchiglia_core::store;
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

    /// Gives a button the next function. The button that had it takes the other
    /// one in exchange.
    pub fn cycle(&mut self, key: usize) {
        let now = self.get(key);
        let next = (now + 1) % KEYS.len();
        // Trying one function after the other must not mix all the others up.
        if self.get(now) == key {
            self.0.swap(key, now);
        }
        if let Some(other) = (0..KEYS.len()).find(|k| self.get(*k) == next) {
            self.0.swap(key, other);
        }
    }
}

/// What the user can choose for a game, in the order it is shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Row {
    Language,
    Region,
    DsiMode,
    BoostCpu,
    BoostVram,
    CardReadDma,
    AsyncCardRead,
    SaveSlot,
    /// Has a list of its own.
    Keys,
    Widescreen,
    /// Has a list of its own.
    Cheats,
    /// Makes everything automatic.
    Reset,
}

const ROWS: [Row; 12] = [
    Row::Language,
    Row::Region,
    Row::DsiMode,
    Row::BoostCpu,
    Row::BoostVram,
    Row::CardReadDma,
    Row::AsyncCardRead,
    Row::SaveSlot,
    Row::Keys,
    Row::Widescreen,
    Row::Cheats,
    Row::Reset,
];

/// What can be chosen for a game. Downloadable ones need the DSi mode and have
/// saves of another kind.
pub fn rows(dsiware: bool) -> Vec<Row> {
    let fixed = [Row::DsiMode, Row::BoostCpu, Row::BoostVram, Row::SaveSlot];
    let shown = ROWS.into_iter();
    shown.filter(|r| !dsiware || !fixed.contains(r)).collect()
}

const SAVE_SLOTS: u8 = 10;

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
    /// Moves a setting to its next value, and after the last back to automatic.
    /// `for_dsi` tells whether the game is made for the DSi too: see
    /// [`is_for_dsi`].
    pub fn cycle(&mut self, row: Row, for_dsi: bool) {
        use GameLanguage::*;
        match row {
            Row::Language => {
                let all = [
                    Japanese, English, French, German, Italian, Spanish, Chinese, Korean,
                ];
                self.language = next(self.language, &all);
            }
            Row::Region => {
                self.region = next(self.region, &Region::ALL);
            }
            // Forcing it would only break the dumps that lack the DSi part.
            Row::DsiMode if for_dsi => self.dsi_mode = next(self.dsi_mode, &[DsiMode::Off]),
            Row::DsiMode => {
                self.dsi_mode = next(self.dsi_mode, &[DsiMode::Forced, DsiMode::Off]);
            }
            Row::BoostCpu => self.boost_cpu = next(self.boost_cpu, &[true, false]),
            Row::BoostVram => self.boost_vram = next(self.boost_vram, &[true, false]),
            Row::CardReadDma => self.card_read_dma = next(self.card_read_dma, &[true, false]),
            Row::AsyncCardRead => {
                let all = [AsyncRead::Minimal, AsyncRead::Full, AsyncRead::Off];
                self.async_card_read = next(self.async_card_read, &all);
            }
            Row::SaveSlot => self.save_slot = (self.save_slot + 1) % SAVE_SLOTS,
            Row::Widescreen => self.widescreen = !self.widescreen,
            Row::Keys | Row::Cheats => {}
            Row::Reset => {
                // Those are chosen elsewhere.
                let cheats = std::mem::take(&mut self.cheats);
                *self = Self {
                    cheats,
                    ..Self::default()
                };
            }
        }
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

    /// The save file of the chosen slot, or `None` for the usual one. The names
    /// are those other launchers use, which keep them all in `saves`.
    pub fn slot_file(&self, rom: &Path) -> Option<PathBuf> {
        let slot = self.save_slot.min(SAVE_SLOTS - 1);
        let file = rom.with_extension(format!("sav{slot}"));
        let name = file.file_name().filter(|_| slot > 0)?;
        Some(rom.with_file_name("saves").join(name))
    }
}

fn next<T: Copy + PartialEq>(now: Option<T>, all: &[T]) -> Option<T> {
    let at = now.map_or(0, |now| {
        all.iter()
            .position(|v| *v == now)
            .map_or(all.len(), |i| i + 1)
    });
    all.get(at).copied()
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
        for row in ROWS.into_iter().filter(|r| *r != Row::Reset) {
            tweaks.cycle(row, false);
        }
        tweaks.keys.cycle(0);
        tweaks.cheats = vec![7];
        all.set("ABCD-1234".to_owned(), tweaks.clone());
        all.set("EFGH-5678".to_owned(), Tweaks::default());
        all.save(card.path()).unwrap();
        let read = AllTweaks::load(card.path());
        assert_eq!(read, all);
        assert_eq!(read.0.len(), 1);

        tweaks.cycle(Row::Reset, false);
        assert_eq!(tweaks.cheats, [7]);
        tweaks.cheats.clear();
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
    fn every_setting_comes_back_to_automatic() {
        for (row, for_dsi, values) in [
            (Row::Language, false, 9),
            (Row::Region, false, 8),
            (Row::DsiMode, false, 3),
            (Row::DsiMode, true, 2),
            (Row::BoostCpu, false, 3),
            (Row::BoostVram, false, 3),
            (Row::CardReadDma, false, 3),
            (Row::AsyncCardRead, false, 4),
            (Row::SaveSlot, false, 10),
            (Row::Widescreen, false, 2),
        ] {
            let mut tweaks = Tweaks::default();
            for step in 1..=values {
                tweaks.cycle(row, for_dsi);
                let back = tweaks == Tweaks::default();
                assert_eq!(back, step == values, "{row:?} after {step}");
            }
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

        tweaks.cycle(Row::Reset, false);
        tweaks.keys.cycle(0);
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
            keys.cycle(4);
            assert_eq!(keys.get(4), (4 + step) % KEYS.len());
        }
        assert_eq!(keys, Keys::default());

        for step in 0..500 {
            let key = step * 7 % 11;
            let next = (keys.get(key) + 1) % KEYS.len();
            keys.cycle(key);
            assert_eq!(keys.get(key), next);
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
        assert_eq!(rows(false).len(), 12);
        let rows = rows(true);
        assert_eq!(rows.len(), 8);
        assert!(rows.contains(&Row::Cheats) && !rows.contains(&Row::SaveSlot));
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
