//! The save slots of the games, and what it takes to share them with other devices:
//! see [`conchiglia_core::slots`] and [`conchiglia_core::cloud`].

use std::io;
use std::path::Path;

use conchiglia_core::cloud::sync::State;
use conchiglia_core::library::Game;
use conchiglia_core::slots::{Names, Place, Slot, Slots};
use conchiglia_core::store::{self, Stats};

use crate::config::{cloud_file, names_file};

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
    pub fn slots(&self, game: &Game, place: &Place, chosen: u8, stats: &Stats) -> Vec<Slot> {
        let known = Slots {
            names: &self.names,
            state: &self.state,
            stats,
        };
        known.list(game, place, chosen)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use conchiglia_core::index::Index;
    use conchiglia_core::nds::{Console, synthetic_rom};
    use std::fs;

    use crate::library::Library;

    #[test]
    fn the_names_of_slots_stay_on_the_card() {
        let card = tempfile::tempdir().unwrap();
        let root = card.path();
        fs::write(root.join("a.nds"), synthetic_rom("T", "AMCE", "A", 0)).unwrap();
        fs::create_dir(root.join("saves")).unwrap();
        fs::write(root.join("saves/a.sav5"), "x").unwrap();
        let mut index = Index::load(root.join("index.jsonl"));
        let library = Library::load(root, root, Console::Ds, false, &mut index, |_, _, _| {});
        let library = library.unwrap();
        let game = &library.games[0];
        let place = library.place(game).unwrap();
        let slots = |shared: &Shared| shared.slots(game, &place, 3, &Stats::default());

        let mut shared = Shared::load(root);
        let found = slots(&shared);
        let numbers: Vec<_> = found.iter().map(|s| s.number).collect();
        assert_eq!(numbers, [0, 3, 5]);
        assert_eq!(found[0].path, root.join("saves/a.sav"));
        assert_eq!(found[2].path, root.join("saves/a.sav5"));
        shared.names.set(&found[1].key, "Second");
        shared.save(root).unwrap();
        let name = slots(&Shared::load(root))[1].name.clone();
        assert_eq!(name.as_deref(), Some("Second"));
        assert!(!cloud_file(root).exists(), "nothing has changed");
    }
}
