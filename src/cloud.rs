//! The save slots of the games, and what it takes to share them with other devices:
//! see [`conchiglia_core::slots`] and [`conchiglia_core::cloud`].

use std::io;
use std::path::{Path, PathBuf};

use conchiglia_core::cloud::sync::{Item, State};
use conchiglia_core::library::Game;
use conchiglia_core::slots::{Names, Slot, Slots};
use conchiglia_core::store::{self, Stats};

use crate::bootstrap::save_file;
use crate::config::{cloud_file, names_file};
use crate::tweaks::{AllTweaks, Tweaks};

/// What we know about the slots, which stays on the card.
#[derive(Default)]
pub struct Shared {
    pub names: Names,
    pub state: State,
    /// As they are on the card.
    kept: (Names, State),
}

impl Shared {
    pub fn load(root: &Path) -> Self {
        let kept: (Names, State) = (
            store::load(&names_file(root)),
            store::load(&cloud_file(root)),
        );
        let (names, state) = kept.clone();
        Self { names, state, kept }
    }

    /// Writes what has changed.
    pub fn save(&mut self, root: &Path) -> io::Result<()> {
        if self.names != self.kept.0 {
            store::save(&names_file(root), &self.names)?;
            self.kept.0 = self.names.clone();
        }
        if self.state != self.kept.1 {
            store::save(&cloud_file(root), &self.state)?;
            self.kept.1 = self.state.clone();
        }
        Ok(())
    }

    /// The slots of a game, for the user to choose.
    pub fn slots(&self, game: &Game, chosen: u8, stats: &Stats) -> Vec<Slot> {
        let known = Slots {
            names: &self.names,
            state: &self.state,
            stats,
        };
        known.list(game, &first(game), chosen)
    }
}

/// The save of the first slot.
fn first(game: &Game) -> PathBuf {
    save_file(&game.path, &Tweaks::default())
}

/// The saves to share. None for homebrew. Those of downloadable games have other names,
/// and stay here.
pub fn items(known: Slots, game: &Game, tweaks: &AllTweaks) -> Vec<Item> {
    if !game.info.is_game() {
        return Vec::new();
    }
    known.items(game, &first(game), tweaks.get(&game.key()).save_slot)
}

#[cfg(test)]
mod tests {
    use super::*;
    use conchiglia_core::cloud::key;
    use conchiglia_core::nds::synthetic_rom;
    use conchiglia_core::slots;
    use std::fs;

    #[test]
    fn shares_every_slot() {
        let card = tempfile::tempdir().unwrap();
        let rom = card.path().join("a.nds");
        fs::write(&rom, synthetic_rom("T", "AMCE", "A", 0)).unwrap();
        let mut game = Game::load(rom).unwrap();
        let (mut tweaks, stats) = (AllTweaks::default(), Stats::default());
        let saves = card.path().join("saves");
        let mut shared = Shared::load(card.path());
        let shown = |shared: &Shared, game: &Game, tweaks: &AllTweaks| -> Vec<_> {
            let known = Slots {
                names: &shared.names,
                state: &shared.state,
                stats: &stats,
            };
            let items = items(known, game, tweaks).into_iter();
            items.map(|i| (i.key, i.path)).collect()
        };
        let slot = |n| (slots::key(&key(&game), n), saves.join(format!("a.sav{n}")));
        let first = (key(&game), saves.join("a.sav"));
        let (chosen, other) = (slot(3), slot(5));
        assert_eq!(shown(&shared, &game, &tweaks), vec![first.clone()]);
        let tweak = Tweaks {
            save_slot: 3,
            ..Default::default()
        };
        tweaks.set(game.key(), tweak);
        fs::create_dir(&saves).unwrap();
        fs::write(&other.1, "x").unwrap();
        game.refresh_saves();
        assert_eq!(shown(&shared, &game, &tweaks), [first, chosen, other]);

        // The names stay on the card.
        let second = &shared.slots(&game, 3, &stats)[1];
        shared.names.set(&second.key, "Second");
        shared.save(card.path()).unwrap();
        let read = Shared::load(card.path());
        assert_eq!(
            read.slots(&game, 3, &stats)[1].name.as_deref(),
            Some("Second")
        );
        assert!(!cloud_file(card.path()).exists(), "nothing has changed");
    }
}
