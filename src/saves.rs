//! Creates the save files of the games, and makes them as large as they must be.
//!
//! nds-bootstrap wraps every position in a save around the size of its file. A
//! file that is too small makes the game write over its own data.

use std::ffi::OsString;
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

/// Enough for nearly every game.
pub const USUAL_LEN: u64 = 512 * 1024;
/// Some saves are larger than what we want to keep in memory.
const PIECE: usize = 64 * 1024;

/// Makes `save` ready for a game that needs `len` bytes: 0 is none, and `None` is
/// unknown.
///
/// - A missing or empty save is created as an erased memory.
/// - A smaller one grows, and the original stays beside it as `.bak`. Not if the
///   size is unknown, since it may be right.
/// - A larger one is left alone: whatever the lists say, it may hold progress.
pub fn prepare(save: &Path, len: Option<u64>) -> io::Result<()> {
    let wanted = len.unwrap_or(USUAL_LEN);
    let now = match fs::metadata(save) {
        Ok(file) => Some(file.len()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => None,
        Err(error) => return Err(error),
    };
    if now.unwrap_or(0) >= wanted || (now > Some(0) && len.is_none()) {
        return Ok(());
    }
    if let Some(folder) = save.parent() {
        fs::create_dir_all(folder)?;
    }
    let new = beside(save, ".new");
    // `grow` was interrupted between its last two steps. The progress is in there.
    let finished = now.is_none() && fs::metadata(&new).is_ok_and(|f| f.len() == wanted);
    if !finished && let Err(error) = write(&new, save, now.unwrap_or(0), wanted) {
        let _ = fs::remove_file(&new);
        return Err(error);
    }
    match now {
        None => fs::rename(new, save),
        Some(0) => {
            // The 3DS refuses to rename over an existing file.
            fs::remove_file(save)?;
            fs::rename(new, save)
        }
        Some(_) => replace(save, &new),
    }
}

/// Writes the first `len` bytes of `save` to `new`, and fills it up to `wanted`.
fn write(new: &Path, save: &Path, len: u64, wanted: u64) -> io::Result<()> {
    let mut file = File::create(new)?;
    if len > 0 {
        let copied = io::copy(&mut File::open(save)?.take(len), &mut file)?;
        if copied != len {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
    }
    let blank = vec![0xFF; PIECE];
    let mut left = wanted - len;
    while left > 0 {
        let piece = left.min(PIECE as u64);
        file.write_all(&blank[..piece as usize])?;
        left -= piece;
    }
    file.sync_all()
}

/// Puts `new` in the place of `save`, which becomes the backup. Nothing is ever
/// deleted, so that both are on the card whenever this is interrupted.
fn replace(save: &Path, new: &Path) -> io::Result<()> {
    let mut backup = beside(save, ".bak");
    let mut number = 1;
    // An older backup may be the only good one.
    while backup.try_exists()? {
        number += 1;
        backup = beside(save, &format!(".bak{number}"));
    }
    fs::rename(save, &backup)?;
    fs::rename(new, save).inspect_err(|_| {
        let _ = fs::rename(&backup, save);
    })
}

/// `a.sav` and `.bak` make `a.sav.bak`, which is not taken for a save.
fn beside(save: &Path, suffix: &str) -> PathBuf {
    let mut path = OsString::from(save);
    path.push(suffix);
    path.into()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn files(folder: &Path) -> Vec<String> {
        let mut names: Vec<_> = fs::read_dir(folder)
            .unwrap()
            .map(|f| f.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    fn grown(start: &[u8], len: usize) -> Vec<u8> {
        let mut data = start.to_vec();
        data.resize(len, 0xFF);
        data
    }

    #[test]
    fn creates_saves_of_the_right_size() {
        let card = tempfile::tempdir().unwrap();
        let folder = card.path().join("saves");
        let save = folder.join("a.v1.sav");
        prepare(&save, Some(0)).unwrap();
        assert!(!save.exists(), "the game has none");
        prepare(&save, None).unwrap();
        assert_eq!(fs::read(&save).unwrap(), grown(b"", 512 * 1024));
        // Not a multiple of the pieces, and in the place of an empty file.
        for len in [512, 100_000] {
            fs::write(&save, "").unwrap();
            prepare(&save, Some(len)).unwrap();
            assert_eq!(fs::read(&save).unwrap(), grown(b"", len as usize));
        }
        assert_eq!(files(&folder), ["a.v1.sav"]);
    }

    #[test]
    fn grows_a_save_and_keeps_the_original() {
        let card = tempfile::tempdir().unwrap();
        let save = card.path().join("a.sav");
        fs::write(&save, "progress").unwrap();
        for enough in [None, Some(0), Some(4), Some(8)] {
            prepare(&save, enough).unwrap();
            assert_eq!(fs::read(&save).unwrap(), b"progress");
        }
        assert_eq!(files(card.path()), ["a.sav"]);

        prepare(&save, Some(512)).unwrap();
        prepare(&save, Some(512)).unwrap();
        assert_eq!(fs::read(&save).unwrap(), grown(b"progress", 512));
        assert_eq!(files(card.path()), ["a.sav", "a.sav.bak"]);

        fs::write(&save, "other").unwrap();
        prepare(&save, Some(512)).unwrap();
        assert_eq!(files(card.path()), ["a.sav", "a.sav.bak", "a.sav.bak2"]);
        let read = |name: &str| fs::read(card.path().join(name)).unwrap();
        assert_eq!(read("a.sav.bak"), b"progress");
        assert_eq!(read("a.sav.bak2"), b"other");
    }

    #[test]
    fn survives_an_interruption() {
        let card = tempfile::tempdir().unwrap();
        let save = card.path().join("a.sav");
        let new = card.path().join("a.sav.new");
        // While writing: the save is still there, and what was written is not used.
        fs::write(&save, "progress").unwrap();
        fs::write(&new, "prog").unwrap();
        prepare(&save, Some(512)).unwrap();
        assert_eq!(fs::read(&save).unwrap(), grown(b"progress", 512));
        // Between the two steps of `replace`.
        fs::rename(&save, &new).unwrap();
        prepare(&save, Some(512)).unwrap();
        assert_eq!(fs::read(&save).unwrap(), grown(b"progress", 512));
        assert!(!new.exists());
        // While creating.
        fs::remove_file(&save).unwrap();
        fs::write(&new, "x").unwrap();
        prepare(&save, Some(512)).unwrap();
        assert_eq!(fs::read(&save).unwrap(), grown(b"", 512));
    }

    #[test]
    fn a_failure_leaves_the_save_alone() {
        let card = tempfile::tempdir().unwrap();
        let save = card.path().join("a.sav");
        fs::write(&save, "progress").unwrap();
        // Something in the way of the new file.
        fs::create_dir(card.path().join("a.sav.new")).unwrap();
        assert!(prepare(&save, Some(512)).is_err());
        assert_eq!(fs::read(&save).unwrap(), b"progress");
        assert!(!card.path().join("a.sav.bak").exists());
    }
}
