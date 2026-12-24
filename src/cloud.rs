//! Which saves are shared with other devices: see [`conchiglia_core::cloud`].

use conchiglia_core::cloud::key;
use conchiglia_core::cloud::sync::Item;
use conchiglia_core::library::Game;
use conchiglia_core::nds::Language;
use conchiglia_core::store::Stats;

use crate::bootstrap::save_file;
use crate::tweaks::{AllTweaks, Tweaks};

/// The first save of a game and the one in use, if that is another. nds-bootstrap
/// does not change their dates, so it matters when the game was started.
///
/// None for homebrew. The saves of downloadable games have other names, and stay
/// here.
pub fn items(game: &Game, tweaks: &AllTweaks, stats: &Stats) -> Vec<Item> {
    if !game.info.is_game() {
        return Vec::new();
    }
    let key = key(game);
    let played = stats.get(&game.key()).map(|s| s.last_played);
    let chosen = tweaks.get(&game.key());
    let mut items = vec![Item {
        key: key.clone(),
        title: game.title(Language::English),
        path: save_file(&game.path, &Tweaks::default()),
        played,
    }];
    if let Some(path) = chosen.slot_file(&game.path) {
        items.push(Item {
            // A computer only knows the first one, which has the plain key.
            key: format!("{key}.{}", chosen.save_slot),
            title: game.title(Language::English),
            path,
            played,
        });
    }
    items
}

#[cfg(test)]
mod tests {
    use super::*;
    use conchiglia_core::nds::synthetic_rom;
    use std::fs;
    use std::time::Duration;

    #[test]
    fn shares_the_first_save_and_the_chosen_one() {
        let card = tempfile::tempdir().unwrap();
        let rom = card.path().join("a.nds");
        fs::write(&rom, synthetic_rom("T", "AMCE", "A", 0)).unwrap();
        let game = Game::load(rom).unwrap();
        let (mut tweaks, mut stats) = (AllTweaks::default(), Stats::default());
        let saves = card.path().join("saves");

        let only = items(&game, &tweaks, &stats);
        assert_eq!(only.len(), 1);
        assert_eq!(
            (only[0].key.as_str(), only[0].played),
            (key(&game).as_str(), None)
        );
        assert_eq!(only[0].path, saves.join("a.sav"));

        let slot = Tweaks {
            save_slot: 3,
            ..Default::default()
        };
        tweaks.set(game.key(), slot);
        stats.record(&game.key(), 7, Duration::ZERO);
        let both = items(&game, &tweaks, &stats);
        assert_eq!(both.len(), 2);
        assert_eq!(both[1].key, format!("{}.3", key(&game)));
        assert_eq!(both[1].path, saves.join("a.sav3"));
        assert_eq!(both[1].played, Some(7));
    }
}
