//! Which GBA games are ready to start as titles of the console, and whose save is in one of
//! them.
//!
//! Making the title of a game takes as long as copying it, so the last ones stay. Their saves
//! do not: a game gets that of the slot in use when it starts, and as soon as the launcher is
//! back, the file of that slot gets what the game has saved. So there is always one save only,
//! however the game is started.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use conchiglia_core::index::{Index, Stamp};
use conchiglia_core::store::{self, free_backup, write_atomic};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::config::DIR;
use crate::gba_save::{fit, is_blank, merge};
use crate::gba_title::{Prints, SaveKind};

/// How many games stay ready. Each takes as much of the card as its file.
pub const READY: usize = 3;

/// A game that has its title.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Ready {
    path: PathBuf,
    stamp: Stamp,
    pub title: u64,
    pub save: SaveKind,
    /// The larger, the later it was started.
    used: u64,
}

/// The save of a slot, while it is in the title of its game.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Lent {
    pub title: u64,
    /// The file of the slot.
    home: PathBuf,
    /// What the title got.
    put: [u8; 32],
    /// What was in the file then, if there was one.
    file: Option<[u8; 32]>,
}

#[derive(Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct State {
    ready: Vec<Ready>,
    lent: Option<Lent>,
}

/// All of this, as it is on the card.
#[derive(Debug)]
pub struct Titles {
    file: PathBuf,
    state: State,
}

impl Titles {
    pub fn load(root: &Path) -> Self {
        let file = root.join(DIR).join("gba-titles.json");
        let state = store::load(&file);
        Self { file, state }
    }

    /// Nothing changes if it cannot be written.
    fn change(&mut self, change: impl FnOnce(&mut State)) -> io::Result<()> {
        let mut state = State {
            ready: self.state.ready.clone(),
            lent: self.state.lent.clone(),
        };
        change(&mut state);
        store::save(&self.file, &state)?;
        self.state = state;
        Ok(())
    }

    /// The title of a game, if it is ready and its file is still the same.
    pub fn find(&self, rom: &Path) -> Option<&Ready> {
        let ready = self.state.ready.iter().find(|r| r.path == rom)?;
        (Stamp::dated(rom).ok()? == ready.stamp).then_some(ready)
    }

    /// The same, even if the file is not there any more.
    pub fn of(&self, rom: &Path) -> Option<u64> {
        let ready = self.state.ready.iter().find(|r| r.path == rom)?;
        Some(ready.title)
    }

    pub fn is_known(&self, title: u64) -> bool {
        self.state.ready.iter().any(|r| r.title == title)
    }

    /// Whose titles have to go before this game gets one: its old one, and that of the game
    /// not played for longest.
    pub fn to_remove(&self, rom: &Path) -> Vec<u64> {
        let (mut old, mut others): (Vec<_>, Vec<_>) =
            self.state.ready.iter().partition(|r| r.path == rom);
        others.sort_by_key(|r| r.used);
        old.extend(others.iter().take((others.len() + 1).saturating_sub(READY)));
        old.iter().map(|r| r.title).collect()
    }

    pub fn add(&mut self, rom: &Path, prints: &Prints) -> io::Result<()> {
        let stamp = Stamp::dated(rom)?;
        self.change(|state| {
            state.ready.retain(|r| r.title != prints.title);
            state.ready.push(Ready {
                path: rom.to_owned(),
                stamp,
                title: prints.title,
                save: prints.save,
                used: 0,
            });
        })
    }

    /// Call it when a title is not there any more.
    pub fn remove(&mut self, title: u64) -> io::Result<()> {
        self.change(|state| state.ready.retain(|r| r.title != title))
    }

    /// Takes note that a game starts with the save of `home`, which its title already has.
    /// `file` is what was in there. The game must not start if this fails.
    pub fn start(
        &mut self,
        title: u64,
        home: &Path,
        save: &[u8],
        file: Option<&[u8]>,
    ) -> io::Result<()> {
        let last = self.state.ready.iter().map(|r| r.used).max();
        let lent = Lent {
            title,
            home: home.to_owned(),
            put: sha(save),
            file: file.map(sha),
        };
        self.change(|state| {
            for ready in state.ready.iter_mut().filter(|r| r.title == title) {
                ready.used = last.unwrap_or(0) + 1;
            }
            state.lent = (!save.is_empty()).then_some(lent);
        })
    }

    /// The save that has to come back before anything else is done.
    pub fn lent(&self) -> Option<&Lent> {
        self.state.lent.as_ref()
    }

    /// The save is back, or there is nothing to take it from.
    pub fn settle(&mut self) -> io::Result<()> {
        self.change(|state| state.lent = None)
    }
}

impl Lent {
    /// Puts what the game has saved in the file of its slot. Returns the file if it is
    /// another now.
    pub fn give_back(&self, save: &[u8]) -> io::Result<Option<PathBuf>> {
        if sha(save) == self.put {
            return Ok(None);
        }
        let now = read(&self.home)?;
        if now.is_none() && is_blank(save) {
            return Ok(None);
        }
        let new = merge(save, now.as_deref());
        if now.as_ref() == Some(&new) {
            return Ok(None);
        }
        // It may be the only copy of what somebody has put there meanwhile. And a game that
        // has just lost everything may not have meant to.
        let is_other = now.as_deref().map(sha) != self.file;
        if let Some(now) = now.filter(|_| is_other || is_blank(save)) {
            write(&free_backup(&self.home)?, &now)?;
        }
        write(&self.home, &new)?;
        Ok(Some(self.home.clone()))
    }

    /// Keeps a save that the console would not accept beside the file, which stays as it is.
    pub fn set_aside(&self, save: &[u8]) -> io::Result<PathBuf> {
        let file = free_backup(&self.home)?;
        write(&file, save)?;
        Ok(file)
    }
}

/// What a game starts with, and what is in the file of its slot.
pub fn save_for(home: &Path, kind: SaveKind) -> io::Result<(Vec<u8>, Option<Vec<u8>>)> {
    let file = read(home)?;
    Ok((fit(file.clone(), kind.len()), file))
}

/// Keeps the save of a title that nobody knows anything about.
pub fn rescue(root: &Path, title: u64, save: &[u8]) -> io::Result<()> {
    if is_blank(save) {
        return Ok(());
    }
    let folder = root.join(DIR).join("rescued");
    write(&folder.join(format!("{title:016x}.sav")), save)
}

fn read(file: &Path) -> io::Result<Option<Vec<u8>>> {
    match fs::read(file) {
        Ok(content) => Ok(Some(content)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

/// Reads it again too, since what is in the title is about to go.
fn write(file: &Path, content: &[u8]) -> io::Result<()> {
    write_atomic(file, content)?;
    if fs::read(file)? == content {
        return Ok(());
    }
    Err(io::Error::other("damaged by the SD card"))
}

fn sha(content: &[u8]) -> [u8; 32] {
    Sha256::digest(content).into()
}

/// What was found by reading each game: see [`Prints`].
pub fn prints(root: &Path) -> Index<Prints> {
    Index::load(root.join(DIR).join("gba-prints.jsonl"))
}

/// How long it takes to make the title of a game. Reading and writing are not equally fast,
/// so the time left depends on how the console does compared to one that was measured.
#[derive(Clone, Copy, Debug)]
pub struct Forecast {
    /// In seconds, on that console.
    read: f32,
    write: f32,
}

impl Forecast {
    /// For each MiB. A game is read twice.
    const READ: f32 = 0.52;
    const WRITE: f32 = 0.47;
    const END: f32 = 1.2;

    /// `to_read` is how much of the reading is left, up to 1.
    pub fn new(len: u64, to_read: f32) -> Self {
        let size = len as f32 / (1 << 20) as f32;
        Self {
            read: size * Self::READ * to_read,
            write: size * Self::WRITE + Self::END,
        }
    }

    /// How much of everything is done, up to 1. Both parts go up to 1 too.
    pub fn done(&self, read: f32, written: f32) -> f32 {
        (self.read * read + self.write * written) / (self.read + self.write)
    }

    /// `None` as long as it is too early to tell.
    pub fn left(&self, done: f32, spent: Duration) -> Option<Duration> {
        let usual = (self.read + self.write) * done;
        if spent < Duration::from_millis(700) || done <= 0.0 {
            return None;
        }
        let pace = (spent.as_secs_f32() / usual).clamp(0.1, 10.0);
        let left = (self.read + self.write) * (1.0 - done) * pace;
        Some(Duration::from_secs_f32(left.max(0.0)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn prints(title: u64, save: u8) -> Prints {
        let zeros = vec![0; 32];
        let value = serde_json::json!({
            "title": title, "save": save, "kit": [0, 0, 0, 0, 0, 0, 0, 0],
            "code": [48, 48, 48, 48], "program": zeros, "content": zeros,
        });
        serde_json::from_value(value).unwrap()
    }

    #[test]
    fn keeps_the_last_games() {
        let card = tempfile::tempdir().unwrap();
        let root = card.path();
        let rom = |name: &str| root.join(name);
        let mut titles = Titles::load(root);
        for (title, name) in [(1, "a"), (2, "b"), (3, "c")] {
            fs::write(rom(name), "x").unwrap();
            assert!(titles.to_remove(&rom(name)).is_empty());
            titles.add(&rom(name), &prints(title, 0)).unwrap();
            titles.start(title, &rom("s"), &[1], None).unwrap();
        }
        titles.start(1, &rom("s"), &[1], None).unwrap();
        // It is all on the card.
        let mut titles = Titles::load(root);
        assert_eq!(titles.find(&rom("a")).unwrap().title, 1);
        assert_eq!(titles.to_remove(&rom("d")), [2]);
        assert_eq!(titles.to_remove(&rom("c")), [3]);
        // Another game with the same name.
        fs::write(rom("c"), "other").unwrap();
        assert_eq!(titles.find(&rom("c")), None);
        assert_eq!(titles.of(&rom("c")), Some(3));
        assert!(titles.is_known(3));
        titles.remove(3).unwrap();
        assert!(!titles.is_known(3) && titles.is_known(2));
        assert!(titles.to_remove(&rom("c")).is_empty());
        assert_eq!(titles.find(&rom("gone")), None);
    }

    /// A slot, whose game starts with what is in `file`.
    fn lend(root: &Path, file: Option<&[u8]>) -> (Titles, PathBuf) {
        let home = root.join("saves/a.sav");
        fs::create_dir_all(home.parent().unwrap()).unwrap();
        if let Some(file) = file {
            fs::write(&home, file).unwrap();
        }
        let mut titles = Titles::load(root);
        let save = fit(file.map(<[u8]>::to_vec), 4);
        titles.start(7, &home, &save, file).unwrap();
        (Titles::load(root), home)
    }

    fn files(home: &Path) -> Vec<Vec<u8>> {
        let mut files: Vec<_> = fs::read_dir(home.parent().unwrap())
            .unwrap()
            .map(|e| e.unwrap().path())
            .collect();
        files.sort();
        files.iter().map(|f| fs::read(f).unwrap()).collect()
    }

    #[test]
    fn saves_come_back() {
        let give = |file: Option<&[u8]>, save: &[u8]| {
            let card = tempfile::tempdir().unwrap();
            let (titles, home) = lend(card.path(), file);
            let changed = titles.lent().unwrap().give_back(save).unwrap();
            assert!(changed.is_none_or(|c| c == home));
            files(&home)
        };
        let old: Option<&[u8]> = Some(b"old!");
        assert_eq!(give(old, b"new!"), [b"new!"]);
        assert_eq!(give(old, b"old!"), [b"old!"]);
        // What comes after the save stays.
        assert_eq!(give(Some(b"old!clock"), b"new!"), [b"new!clock"]);
        assert_eq!(give(Some(b"ol"), b"new!"), [b"new!"]);
        assert_eq!(give(Some(b"ol"), b"ol\xFF\xFF"), [b"ol"]);
        // The first save of a slot.
        assert_eq!(give(None, b"new!"), [b"new!"]);
        assert!(give(None, &[0xFF; 4]).is_empty() && give(None, &[0; 4]).is_empty());
        // Everything was lost, but not for good.
        assert_eq!(give(old, &[0xFF; 4]), [vec![0xFF; 4], b"old!".to_vec()]);
    }

    #[test]
    fn a_file_that_changed_meanwhile_is_kept() {
        let card = tempfile::tempdir().unwrap();
        let (mut titles, home) = lend(card.path(), Some(b"old!"));
        fs::write(&home, b"mine").unwrap();
        let lent = titles.lent().unwrap().clone();
        // The game has not saved, so nothing is to be done.
        assert_eq!(lent.give_back(b"old!").unwrap(), None);
        assert_eq!(files(&home), [b"mine"]);
        assert_eq!(lent.give_back(b"new!").unwrap(), Some(home.clone()));
        assert_eq!(files(&home), [b"new!", b"mine"]);
        // As when the note could not be removed.
        assert_eq!(lent.give_back(b"new!").unwrap(), None);
        titles.settle().unwrap();
        assert_eq!(Titles::load(card.path()).lent(), None);
        // Or the file is gone.
        fs::remove_file(&home).unwrap();
        assert_eq!(lent.give_back(b"new!").unwrap(), Some(home.clone()));
        let aside = lent.set_aside(b"odd!").unwrap();
        assert_eq!(fs::read(aside).unwrap(), b"odd!");
        assert_eq!(fs::read(&home).unwrap(), b"new!");
    }

    #[test]
    fn games_without_saves_lend_nothing() {
        let card = tempfile::tempdir().unwrap();
        let mut titles = Titles::load(card.path());
        titles
            .start(7, &card.path().join("a.sav"), &[], None)
            .unwrap();
        assert_eq!(titles.lent(), None);
        // Nor does one that cannot be written down.
        fs::remove_dir_all(card.path().join("3ds")).unwrap();
        fs::write(card.path().join("3ds"), "in the way").unwrap();
        let home = card.path().join("a.sav");
        assert!(titles.start(7, &home, b"save", None).is_err());
        assert_eq!(titles.lent(), None);
    }

    #[test]
    fn rescues_only_what_was_saved() {
        let card = tempfile::tempdir().unwrap();
        rescue(card.path(), 0xAB, &[0xFF; 9]).unwrap();
        assert!(!card.path().join(DIR).exists());
        rescue(card.path(), 0xAB, b"save").unwrap();
        let file = card.path().join(DIR).join("rescued/00000000000000ab.sav");
        assert_eq!(fs::read(file).unwrap(), b"save");
    }

    #[test]
    fn tells_how_long_it_takes() {
        let seconds = |s: f32| Duration::from_secs_f32(s);
        let all = Forecast::new(32 << 20, 1.0);
        assert_eq!(all.left(0.1, seconds(0.5)), None);
        assert_eq!((all.done(0.0, 0.0), all.done(1.0, 1.0)), (0.0, 1.0));
        // As the console that was measured, and one twice as fast.
        let done = all.done(1.0, 0.0);
        let left = |spent| all.left(done, seconds(spent)).unwrap().as_secs_f32();
        assert!((left(16.6) - 16.2).abs() < 0.3, "{}", left(16.6));
        assert!((left(8.3) - 8.1).abs() < 0.2, "{}", left(8.3));
        assert_eq!(all.left(1.0, seconds(30.0)), Some(Duration::ZERO));
        // Nothing to read.
        let rest = Forecast::new(8 << 20, 0.0);
        assert_eq!(rest.done(1.0, 0.5), 0.5);
    }
}
