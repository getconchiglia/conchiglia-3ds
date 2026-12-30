//! Finds the games of a console in the folder that the user has chosen for them.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use conchiglia_core::gba;
use conchiglia_core::index::{Index, Stamp};
use conchiglia_core::library::{self, Game, Listing, SortMode, arrange, stem};
use conchiglia_core::nds::{Console, Language, RomInfo};
use conchiglia_core::saves::Format;
use conchiglia_core::slots::{self, Place};
use conchiglia_core::store::Stats;

use crate::bootstrap::save_file;
use crate::gba::Saves;
use crate::tweaks::Tweaks;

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
    /// Where those of the GBA are.
    gba_saves: Saves,
    /// How many of them have the same name, and so the same save.
    gba_names: HashMap<String, usize>,
}

impl Library {
    /// Reads every game for `console` in `folder` and the folders inside it. `root` is the SD
    /// card.
    /// `progress` gets the number of files read, their total, and the game just found.
    /// Programs that are not games only count with `homebrew`.
    pub fn load(
        root: &Path,
        folder: &Path,
        console: Console,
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
            match console {
                Console::Ds => {
                    roms.extend(listing.roms.into_iter().filter(|r| !is_named(r, BOOT)));
                }
                Console::Gba => roms.extend(listing.gba),
            }
        }
        roms.sort();

        if console == Console::Gba {
            library.gba_saves = Saves::find(root);
            for path in &roms {
                *library.gba_names.entry(name(path)).or_default() += 1;
            }
            if let Some(folder) = library.gba_saves.folder() {
                // Those beside the games are of others.
                saves.clear();
                let slots = Listing::read(&folder.join("saves")).unwrap_or_default();
                for path in slots.sidecars {
                    saves.entry(game_of(&path)).or_default().push(path);
                }
            }
        }
        let total = roms.len();
        for (done, path) in roms.into_iter().enumerate() {
            let mut found = None;
            match read(&path, index) {
                Ok((size, info)) if homebrew || info.is_game() => {
                    let saves = match console {
                        Console::Ds => saves.remove(&game_of(&path)).unwrap_or_default(),
                        Console::Gba => {
                            let first = library.gba_saves.of(&path);
                            let near = saves.remove(&first.with_extension(""));
                            let near = near.unwrap_or_default();
                            gba_files(first, near)
                        }
                    };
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
        let game = self.games.remove(index);
        if let Some(count) = self.gba_names.get_mut(&name(&game.path)) {
            *count -= 1;
        }
        Ok(())
    }

    /// Where the saves of a game are. `None` for homebrew for the DS, whose keys mean little,
    /// and for GBA games that share a save with another one. Those of downloadable games have
    /// other names, but it takes a look at the file to tell which they are.
    pub fn place(&self, game: &Game) -> Option<Place> {
        if !game.is_gba() {
            return game.info.is_game().then(|| Place {
                first: save_file(&game.path, &Tweaks::default()),
                format: Format::Plain,
            });
        }
        let is_shared = match self.gba_saves.folder() {
            Some(_) => self.gba_names.get(&name(&game.path)) > Some(&1),
            None => library::has_twin(game),
        };
        (!is_shared).then(|| Place {
            first: self.gba_saves.of(&game.path),
            format: Format::Hardware,
        })
    }

    /// The save of the first slot of a GBA game, even if another one shares it.
    pub fn first_save(&self, game: &Game) -> PathBuf {
        self.gba_saves.of(&game.path)
    }

    /// Looks for the saves of some games again: those with one of these, or of these slots.
    pub fn refresh_saves<'a>(&mut self, changed: impl IntoIterator<Item = &'a PathBuf>) {
        let changed: HashSet<_> = changed.into_iter().collect();
        let games: HashSet<_> = changed.iter().map(|save| game_of(save)).collect();
        for game in &mut self.games {
            if !game.is_gba() {
                if games.contains(&game_of(&game.path)) {
                    game.refresh_saves();
                }
                continue;
            }
            let first = self.gba_saves.of(&game.path);
            if changed.contains(&first) || games.contains(&first.with_extension("")) {
                let near = library::sidecars(&first);
                game.set_sidecars(gba_files(first, near));
            }
        }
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
}

fn read(path: &Path, index: &mut Index<RomInfo>) -> io::Result<(u64, RomInfo)> {
    let stamp = Stamp::of(&fs::metadata(path)?);
    if let Some(info) = index.get(path, stamp) {
        return Ok((stamp.size, info));
    }
    let info = if path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("gba"))
    {
        gba::read(path)?
    } else {
        RomInfo::read(path)?
    };
    index.insert(path.to_owned(), stamp, info.clone());
    Ok((stamp.size, info))
}

/// The saves of a GBA game: the one that open_agb_firm uses, and those of our other slots.
fn gba_files(first: PathBuf, near: Vec<PathBuf>) -> Vec<PathBuf> {
    let slots = near.into_iter().filter(|p| slots::number(p).is_some());
    let first = Some(first).filter(|save| save.is_file());
    first.into_iter().chain(slots).collect()
}

/// The name of a file as the card sees it, where small and capital letters are the same.
fn name(path: &Path) -> String {
    stem(path).to_lowercase()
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
        let mut library = Library::load(
            card.path(),
            card.path(),
            Console::Ds,
            false,
            &mut index,
            |_, _, _| {},
        )
        .unwrap();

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
    fn finds_the_slots_of_gba_games() {
        let card = tempfile::tempdir().unwrap();
        let root = card.path();
        let write = |file: &str, content: &[u8]| {
            let path = root.join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, content).unwrap();
            path
        };
        for rom in ["a/One.gba", "a/Two.gba", "b/two.GBA", "a/Three.gba"] {
            write(&format!("roms/{rom}"), &gba::synthetic_rom("T", "ABCE"));
        }
        write("roms/a/Two.nds", &synthetic_rom("T", "ABCE", "Two", 0));
        // Those beside the games are not for open_agb_firm.
        write("roms/a/saves/One.sav3", b"x");
        let saves = "3ds/open_agb_firm/saves";
        let second = write(&format!("{saves}/saves/One.sav2"), b"x");
        write(&format!("{saves}/One.ss1"), b"x");
        let load = || {
            let mut index = Index::load(root.join("index.jsonl"));
            let folder = root.join("roms");
            Library::load(root, &folder, Console::Gba, false, &mut index, |_, _, _| {}).unwrap()
        };
        let mut library = load();
        let at = |library: &Library, name: &str| {
            let mut names = library.games.iter().map(|g| g.stem());
            names.position(|stem| stem == name).unwrap()
        };
        let one = at(&library, "One");
        assert_eq!(library.games[one].sidecars, std::slice::from_ref(&second));
        let first = write(&format!("{saves}/One.sav"), b"x");
        assert_eq!(load().games[one].sidecars, [first.clone(), second.clone()]);
        // The same without reading everything again.
        library.refresh_saves([&first]);
        assert_eq!(library.games[one].sidecars, [first.clone(), second.clone()]);
        fs::remove_file(&second).unwrap();
        library.refresh_saves([&second]);
        assert_eq!(library.games[one].sidecars, std::slice::from_ref(&first));
        let place = library.place(&library.games[one]).unwrap();
        assert_eq!((&place.first, place.format), (&first, Format::Hardware));
        assert_eq!(place.file(&library.games[one].path, 2), second);

        // These have a single save, until one of them is gone.
        for name in ["Two", "two"] {
            let game = &library.games[at(&library, name)];
            assert_eq!(library.place(game), None);
        }
        library.delete(at(&library, "two")).unwrap();
        assert!(library.place(&library.games[at(&library, "Two")]).is_some());

        // With the saves beside the games, that is where the one for the DS has its own.
        let settings = "[general]\nuseSavesFolder=false\n";
        write("3ds/open_agb_firm/config.ini", settings.as_bytes());
        let library = load();
        let place = |name| library.place(&library.games[at(&library, name)]);
        assert_eq!(place("Two"), None);
        let one = place("One").unwrap().first;
        assert_eq!(one, root.join("roms/a/One.sav"));
        let sidecars = &library.games[at(&library, "One")].sidecars;
        assert_eq!(*sidecars, [root.join("roms/a/saves/One.sav3")]);
    }

    #[test]
    fn lists_the_games_of_one_console() {
        let card = tempfile::tempdir().unwrap();
        let root = card.path();
        let game = gba::synthetic_rom("T", "ABCE");
        // A modified game has the header of the original.
        for (file, content) in [
            ("roms/Same.gba", &*game),
            ("roms/Hack.GBA", &game),
            ("roms/tool.gba", &gba::synthetic_rom("TOOL", "")),
            ("roms/short.gba", b"x"),
            ("roms/Same.nds", &synthetic_rom("T", "ABCE", "Other", 0)),
            ("roms/Same.sav", b"of the one for the DS"),
            ("roms/short.nds", b"x"),
            ("3ds/open_agb_firm/saves/Hack.sav", b"x"),
        ] {
            let path = root.join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, content).unwrap();
        }
        let file = root.join("index.jsonl");
        let save = |file: &str| vec![root.join(file)];
        let hack = save("3ds/open_agb_firm/saves/Hack.sav");
        // Both from the same folder, which is allowed, and with the same index.
        for round in ["reading", "remembering"] {
            for (console, expected, short) in [
                (
                    Console::Ds,
                    vec![("Other".to_owned(), save("roms/Same.sav"))],
                    "roms/short.nds",
                ),
                (
                    Console::Gba,
                    vec![
                        ("Hack".to_owned(), hack.clone()),
                        ("Same".to_owned(), vec![]),
                    ],
                    "roms/short.gba",
                ),
            ] {
                let mut index = Index::load(file.clone());
                let folder = root.join("roms");
                let mut library =
                    Library::load(root, &folder, console, false, &mut index, |_, _, _| {}).unwrap();
                library.sort(SortMode::Title, &Stats::default(), Language::English, 0);
                let games = library.games.iter();
                let found: Vec<_> = games
                    .map(|g| (g.title(Language::English), g.sidecars.clone()))
                    .collect();
                assert_eq!(found, expected, "{round}");
                assert!(library.games.iter().all(|g| g.info.console == console));
                assert_eq!(library.unreadable, [root.join(short)]);
                let mut keys: Vec<_> = library.games.iter().map(Game::key).collect();
                keys.dedup();
                assert_eq!(keys.len(), expected.len(), "each has its own: {keys:?}");
            }
        }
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
                Library::load(root, root, Console::Ds, false, &mut index, |n, of, _| {
                    seen = (n, of)
                })
                .unwrap();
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
        let mut library =
            Library::load(root, root, Console::Ds, false, &mut index, |_, _, _| {}).unwrap();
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

        let all = Library::load(root, root, Console::Ds, true, &mut index, |_, _, _| {}).unwrap();
        let tool = |g: &&Game| !g.info.is_game();
        let tools: Vec<_> = all.games.iter().filter(tool).map(|g| &g.path).collect();
        assert_eq!(tools, [&root.join("tool.nds")]);

        assert!(
            Library::load(
                root,
                &root.join("gone"),
                Console::Ds,
                false,
                &mut index,
                |_, _, _| {}
            )
            .is_err()
        );
    }
}
