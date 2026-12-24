//! Finds the games in the folder chosen by the user.

use std::collections::HashMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use conchiglia_core::index::{Index, Stamp};
use conchiglia_core::library::{Game, Listing, SortMode, arrange, searchable, stem};
use conchiglia_core::nds::{Language, RomInfo};
use conchiglia_core::store::Stats;

/// Folders that never hold games: the applications of the console, which are
/// thousands of encrypted files, and the programs of nds-bootstrap and of other
/// launchers.
const SKIPPED: [&str; 2] = ["Nintendo 3DS", "_nds"];
/// The menu that flash cards start. Not a game either.
const BOOT: &str = "boot.nds";

#[derive(Default)]
pub struct Library {
    pub games: Vec<Game>,
    /// Files and folders that could not be read.
    pub unreadable: Vec<PathBuf>,
}

impl Library {
    /// Reads every game in `folder` and the folders inside it. `progress` gets
    /// the number of files read, their total, and the game just found. Programs
    /// that are not games only count with `homebrew`.
    pub fn load(
        folder: &Path,
        homebrew: bool,
        index: &mut Index<RomInfo>,
        mut progress: impl FnMut(usize, usize, Option<&Game>),
    ) -> io::Result<Self> {
        let mut library = Self::default();
        let mut roms = Vec::new();
        let mut saves: HashMap<PathBuf, Vec<PathBuf>> = HashMap::new();
        let mut pending = vec![Listing::read(folder)?];
        while let Some(listing) = pending.pop() {
            for path in listing.folders {
                if SKIPPED.iter().any(|s| is_named(&path, s)) {
                    continue;
                }
                match Listing::read(&path) {
                    Ok(inside) => pending.push(inside),
                    Err(_) => library.unreadable.push(path),
                }
            }
            for path in listing.sidecars {
                saves.entry(game_of(&path)).or_default().push(path);
            }
            roms.extend(listing.roms.into_iter().filter(|r| !is_named(r, BOOT)));
        }
        roms.sort();

        let total = roms.len();
        for (done, path) in roms.into_iter().enumerate() {
            let mut found = None;
            match read(&path, index) {
                Ok((size, info)) if homebrew || info.is_game() => {
                    let saves = saves.remove(&game_of(&path)).unwrap_or_default();
                    library.games.push(Game::new(path, size, info, saves));
                    found = library.games.last();
                }
                Ok(_) => {}
                Err(_) => library.unreadable.push(path),
            }
            progress(done + 1, total, found);
        }
        Ok(library)
    }

    /// Deletes a game from the card, for good. Its saves stay.
    pub fn delete(&mut self, index: usize) -> io::Result<()> {
        let game = &self.games[index];
        // Not if another file has taken its place since it was read.
        let file = fs::symlink_metadata(&game.path)?;
        if !file.is_file() || file.len() != game.size {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "file changed"));
        }
        fs::remove_file(&game.path)?;
        self.games.remove(index);
        Ok(())
    }

    /// Puts the games in order and returns the new position of `selected`.
    pub fn sort(
        &mut self,
        sort: SortMode,
        stats: &Stats,
        language: Language,
        selected: usize,
    ) -> usize {
        let order = arrange(&self.games, stats, sort, language, "");
        let mut games: Vec<_> = std::mem::take(&mut self.games)
            .into_iter()
            .map(Some)
            .collect();
        self.games = order.iter().filter_map(|i| games[*i].take()).collect();
        order.iter().position(|i| *i == selected).unwrap_or(0)
    }

    /// Where the games with the next initial begin, or those with the one before. That is
    /// the initial of `selected` itself, unless it is the first of them. They have to be in
    /// order of title.
    pub fn letter(&self, language: Language, selected: usize, after: bool) -> usize {
        let initial = |at: usize| initial(&self.games[at].title(language));
        if after {
            let mut others = selected + 1..self.games.len();
            let other = others.find(|i| initial(*i) != initial(selected));
            return other.unwrap_or(selected);
        }
        let Some(before) = selected.checked_sub(1) else {
            return 0;
        };
        let wanted = initial(before);
        let same = (0..before).rev().take_while(|i| initial(*i) == wanted);
        same.last().unwrap_or(before)
    }
}

/// What comes before the letters is all the same, such as digits.
fn initial(title: &str) -> Option<char> {
    let first = searchable(title).chars().next();
    first.filter(|c| c.is_alphabetic())
}

fn read(path: &Path, index: &mut Index<RomInfo>) -> io::Result<(u64, RomInfo)> {
    let stamp = Stamp::of(&fs::metadata(path)?);
    if let Some(info) = index.get(path, stamp) {
        return Ok((stamp.size, info));
    }
    let info = RomInfo::read(path)?;
    index.insert(path.to_owned(), stamp, info.clone());
    Ok((stamp.size, info))
}

/// What a game and its saves have in common: the folder and the name. Saves may
/// also be in a folder of their own, `saves`.
fn game_of(path: &Path) -> PathBuf {
    let mut folder = path.parent().unwrap_or(Path::new(""));
    if is_named(folder, "saves")
        && !path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("nds"))
    {
        folder = folder.parent().unwrap_or(folder);
    }
    folder.join(stem(path))
}

fn is_named(path: &Path, name: &str) -> bool {
    path.file_name()
        .is_some_and(|n| n.eq_ignore_ascii_case(name))
}

#[cfg(test)]
mod tests {
    use super::*;
    use conchiglia_core::nds::synthetic_rom;

    #[test]
    fn deletes_only_the_game_itself() {
        let card = tempfile::tempdir().unwrap();
        let file = |name: &str| card.path().join(name);
        for name in ["a", "b", "c"] {
            let rom = synthetic_rom("T", "AAAE", name, 0);
            fs::write(file(&format!("{name}.nds")), rom).unwrap();
            fs::write(file(&format!("{name}.sav")), "x").unwrap();
        }
        let mut index = Index::load(file("index.jsonl"));
        let mut library = Library::load(card.path(), false, &mut index, |_, _, _| {}).unwrap();

        library.delete(1).unwrap();
        let left: Vec<_> = library.games.iter().map(|g| g.path.clone()).collect();
        assert_eq!(left, [file("a.nds"), file("c.nds")]);
        assert!(!file("b.nds").exists() && file("b.sav").exists());

        fs::write(file("c.nds"), "something else").unwrap();
        assert!(library.delete(1).is_err());
        assert!(file("c.nds").exists());
        fs::remove_file(file("a.nds")).unwrap();
        assert!(library.delete(0).is_err());
        assert_eq!(library.games.len(), 2);
    }

    #[test]
    fn jumps_from_letter_to_letter() {
        let card = tempfile::tempdir().unwrap();
        for (i, title) in ["1", "2 b", "Alba", "Età", "éclair", "Zoo"]
            .iter()
            .enumerate()
        {
            let rom = synthetic_rom("T", "AAAE", title, 0);
            fs::write(card.path().join(format!("{i}.nds")), rom).unwrap();
        }
        let mut index = Index::load(card.path().join("index.jsonl"));
        let mut library = Library::load(card.path(), false, &mut index, |_, _, _| {}).unwrap();
        let language = Language::English;
        library.sort(SortMode::Title, &Stats::default(), language, 0);
        let jump = |after| [0, 1, 2, 3, 4, 5].map(|i| library.letter(language, i, after));
        assert_eq!(jump(true), [2, 2, 3, 5, 5, 5]);
        assert_eq!(jump(false), [0, 0, 0, 2, 3, 3]);
        assert_eq!(Library::default().letter(language, 0, true), 0);
        assert_eq!(Library::default().letter(language, 0, false), 0);
    }

    #[test]
    fn lists_games_in_every_folder_with_their_saves() {
        let card = tempfile::tempdir().unwrap();
        let root = card.path();
        for (file, code, title) in [
            ("b.nds", "BBBE", "Éclair"),
            ("sub/deep/a.nds", "AAAE", "Zoo"),
            ("sub/b.nds", "CCCE", "Moon"),
            ("tool.nds", "####", "Tool"),
            ("BOOT.NDS", "SRLA", "Menu"),
            ("_nds/x.nds", "XXXE", "Skipped"),
        ] {
            let path = root.join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, synthetic_rom("T", code, title, 0)).unwrap();
        }
        fs::write(root.join("short.nds"), "x").unwrap();
        fs::create_dir(root.join("sub/deep/Saves")).unwrap();
        fs::write(root.join("sub/deep/Saves/a.sav"), "x").unwrap();
        fs::write(root.join("sub/b.sav"), "x").unwrap();

        let file = root.join("index.jsonl");
        for round in ["reading", "remembering"] {
            let mut index = Index::load(file.clone());
            let mut seen = (0, 0);
            let mut library =
                Library::load(root, false, &mut index, |n, of, _| seen = (n, of)).unwrap();
            library.sort(SortMode::Title, &Stats::default(), Language::English, 0);
            let found: Vec<_> = library
                .games
                .iter()
                .map(|g| (g.title(Language::English), g.save.is_some()))
                .collect();
            let expected = [("Éclair", false), ("Moon", true), ("Zoo", true)];
            assert_eq!(found, expected.map(|(t, s)| (t.to_owned(), s)), "{round}");
            assert_eq!(library.unreadable, [root.join("short.nds")]);
            assert_eq!(seen, (5, 5));
        }
        let mut index = Index::load(file);
        let mut library = Library::load(root, false, &mut index, |_, _, _| {}).unwrap();
        let zoo = |l: &Library| l.games.iter().position(|g| g.info.game_code == "AAAE");
        let before = zoo(&library).unwrap();
        let mut stats = Stats::default();
        stats.record(
            &library.games[before].key(),
            9_999_999_999,
            Default::default(),
        );
        let after = library.sort(SortMode::Recent, &stats, Language::English, before);
        assert_eq!((after, zoo(&library)), (0, Some(0)));

        let all = Library::load(root, true, &mut index, |_, _, _| {}).unwrap();
        let tool = |g: &&Game| !g.info.is_game();
        let tools: Vec<_> = all.games.iter().filter(tool).map(|g| &g.path).collect();
        assert_eq!(tools, [&root.join("tool.nds")]);

        assert!(Library::load(&root.join("gone"), false, &mut index, |_, _, _| {}).is_err());
    }
}
