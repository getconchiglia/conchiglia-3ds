//! Shows a game on the whole upper screen, which is wider than that of a DS.
//!
//! Two things are needed. The game must draw a wider picture, which takes a patch
//! made for it. And the console must stretch it, which is the work of `TwlBg`, a
//! part of the DS mode of the 3DS. Luma3DS can load another one from the card if
//! its option for external firmware and modules is on. Such a file cannot be given
//! away, so the user has to make it, usually with TWPatch.
//!
//! The other `TwlBg` has to be in place before the DS mode starts, and stays there
//! until the launcher opens again and calls [`restore`]. Until then everything
//! that runs in DS mode is stretched: DS cartridges and other programs opened from
//! the HOME menu too. It is only the picture, and nothing is written to the
//! console itself, but the user should know. The way back without the launcher is
//! to delete `luma/sysmodules/TwlBg.cxi`, or to turn off the option of Luma3DS.
//!
//! The user may already have a `TwlBg` there. It is copied and never moved, so
//! that there is a whole one on the card at every moment. These are the steps, and
//! [`restore`] is right after a stop between any two of them:
//!
//! 1. their file is copied to [`THEIRS`];
//! 2. ours is copied to [`PLACED`], which tells later whether the file in place
//!    is the one we put there;
//! 3. ours takes the place of theirs.

use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use conchiglia_core::store::write_atomic;

/// Where Luma3DS looks.
const MODULE: &str = "luma/sysmodules/TwlBg.cxi";
const LUMA_SETTINGS: &str = "luma/config.ini";

/// What the user adds to the launcher: the module, and patches as single files or
/// packed.
const FOLDER: &str = "3ds/conchiglia/widescreen";
const OURS: &str = "3ds/conchiglia/widescreen/Widescreen.cxi";
const PATCH_PACK: &str = "3ds/conchiglia/widescreen/widescreen.pck";

/// The user's own module, while ours is in its place.
const THEIRS: &str = "3ds/conchiglia/widescreen/TwlBg.original.cxi";
/// A copy of what we put in place. It is there as long as there is something to
/// put back.
const PLACED: &str = "3ds/conchiglia/widescreen/TwlBg.placed.cxi";
/// Where nds-bootstrap looks for the patch.
const PATCH: &str = "_nds/nds-bootstrap/wideCheatData.bin";

/// Far more than any of these files, only not to fill the memory.
const MODULE_MAX: u64 = 8 * 1024 * 1024;
const PACK_MAX: u64 = 4 * 1024 * 1024;
/// nds-bootstrap takes no more than this, for all the patches together.
const PATCH_MAX: usize = 0x4000;
/// In a pack, a patch for every version of a game.
const ANY_VERSION: u16 = 0xFFFF;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// The game will fill the screen.
    On,
    /// Not asked for.
    Off,
    /// There is no patch for this version of the game.
    NoPatch,
    /// Luma3DS does not load modules from the card.
    LumaOff,
    /// There is no module for the wide screen, or it is damaged.
    NoModule,
}

/// Prepares the card for a game about to start, wide or not: call it before every
/// start, since what is left from another game would harm this one. `root` is the
/// SD card, and `code` and `header_crc` are in the header of the game.
pub fn apply(root: &Path, code: &str, header_crc: u16, wanted: bool) -> io::Result<Outcome> {
    restore(root)?;
    remove(&root.join(PATCH))?;
    if !wanted {
        return Ok(Outcome::Off);
    }
    let Some(patch) = find_patch(root, code, header_crc)? else {
        return Ok(Outcome::NoPatch);
    };
    if !luma_loads_modules(root)? {
        return Ok(Outcome::LumaOff);
    }
    let Some(ours) = find_module(root)? else {
        return Ok(Outcome::NoModule);
    };
    let placed = place(root, &ours).and_then(|()| {
        // Some games need none, and their patch is empty.
        if patch.is_empty() {
            Ok(())
        } else {
            write_atomic(&root.join(PATCH), &patch)
        }
    });
    if let Err(error) = placed {
        // If this fails too, it is tried again when the launcher opens.
        let _ = restore(root);
        return Err(error);
    }
    Ok(Outcome::On)
}

/// Puts back what [`apply`] changed. Call it when the launcher opens, and when a
/// start fails after `apply`. It does nothing if there is nothing to put back.
pub fn restore(root: &Path) -> io::Result<()> {
    let [module, theirs, placed] = [MODULE, THEIRS, PLACED].map(|p| root.join(p));
    let ours = read(&placed, MODULE_MAX)?;
    let mut original = read(&theirs, MODULE_MAX)?;
    if ours.is_none() && original.is_none() {
        return Ok(());
    }
    if original.as_deref().is_some_and(|copy| !is_module(copy)) {
        // A bad copy, so it was made but theirs was not replaced.
        fs::rename(&theirs, free_name(root)?)?;
        original = None;
    }
    let current = read(&module, MODULE_MAX)?;
    match current {
        // Already back, or never replaced.
        Some(_) if current == original => {}
        Some(_) if current == ours => remove(&module)?,
        // Someone has put another one there in the meantime. It stays, and so does
        // the older one, under another name.
        Some(ref other) if ours.is_none() || is_module(other) => {
            if original.is_some() {
                fs::rename(&theirs, free_name(root)?)?;
            }
            return finish(root);
        }
        // Damaged: with it, Luma3DS would not start the DS mode at all.
        Some(_) => fs::rename(&module, free_name(root)?)?,
        None => {}
    }
    if let Some(original) = &original {
        if current != Some(original.clone()) {
            write_atomic(&module, original)?;
        }
        if read(&module, MODULE_MAX)?.as_ref() != Some(original) {
            return Err(damaged("TwlBg.cxi was not written well"));
        }
        remove(&theirs)?;
    }
    finish(root)
}

/// The last step of [`restore`], when the right module is in place.
fn finish(root: &Path) -> io::Result<()> {
    remove(&root.join(PATCH))?;
    let placed = root.join(PLACED);
    // The user may have moved the module in place of copying it. If so, this is the
    // last copy of a file they have made.
    let ours = root.join(OURS);
    if placed.try_exists()? && !ours.try_exists()? {
        return fs::rename(placed, ours);
    }
    remove(&placed)
}

fn place(root: &Path, ours: &[u8]) -> io::Result<()> {
    let module = root.join(MODULE);
    let current = read(&module, MODULE_MAX)?;
    if current.as_deref() == Some(ours) {
        // The user keeps it there: not ours to remove.
        return Ok(());
    }
    if let Some(current) = current {
        if !is_module(&current) {
            // We could not tell later whether it is good.
            return Err(damaged("there is another kind of TwlBg.cxi"));
        }
        let theirs = root.join(THEIRS);
        write_atomic(&theirs, &current)?;
        if read(&theirs, MODULE_MAX)?.as_ref() != Some(&current) {
            return Err(damaged("the copy of TwlBg.cxi is not good"));
        }
    }
    let placed = root.join(PLACED);
    write_atomic(&placed, ours)?;
    if read(&placed, MODULE_MAX)?.as_deref() != Some(ours) {
        return Err(damaged("the copy of Widescreen.cxi is not good"));
    }
    write_atomic(&module, ours)
}

fn find_module(root: &Path) -> io::Result<Option<Vec<u8>>> {
    Ok(read(&root.join(OURS), MODULE_MAX)?.filter(|module| is_module(module)))
}

/// Whether this is a whole `TwlBg`, not encrypted. Luma3DS stops the console with
/// an error on anything else.
fn is_module(data: &[u8]) -> bool {
    let Some(blocks) = data.get(0x104..0x108) else {
        return false;
    };
    let blocks = u32::from_le_bytes([blocks[0], blocks[1], blocks[2], blocks[3]]);
    &data[0x100..0x104] == b"NCCH"
        && data.get(0x200..0x208) == Some(b"TwlBg\0\0\0")
        && u64::from(blocks) * 0x200 <= data.len() as u64
}

fn luma_loads_modules(root: &Path) -> io::Result<bool> {
    let Some(settings) = read(&root.join(LUMA_SETTINGS), PACK_MAX)? else {
        return Ok(false);
    };
    let mut in_boot = false;
    for line in String::from_utf8_lossy(&settings).lines().map(str::trim) {
        if line.starts_with('[') {
            in_boot = line == "[boot]";
        } else if in_boot
            && let Some((key, value)) = line.split_once('=')
            && key.trim() == "enable_external_firm_and_modules"
        {
            return Ok(value.trim() == "1");
        }
    }
    Ok(false)
}

fn find_patch(root: &Path, code: &str, header_crc: u16) -> io::Result<Option<Vec<u8>>> {
    // It becomes part of a path.
    if code.len() != 4 || !code.bytes().all(|b| b.is_ascii_alphanumeric()) {
        return Ok(None);
    }
    // Most names leave out the zeros at the start.
    for name in [
        format!("{code}-{header_crc:X}.bin"),
        format!("{code}-{header_crc:04X}.bin"),
    ] {
        if let Some(patch) = read(&root.join(FOLDER).join(name), PACK_MAX)?
            && is_patch(&patch)
        {
            return Ok(Some(patch));
        }
    }
    if let Some(pack) = read(&root.join(PATCH_PACK), PACK_MAX)?
        && let Some(patch) = unpack(&pack, code.as_bytes(), header_crc)
        && is_patch(patch)
    {
        return Ok(Some(patch.to_vec()));
    }
    Ok(None)
}

/// The patch is a list of codes for the cheat engine, of eight bytes each.
fn is_patch(data: &[u8]) -> bool {
    data.len() <= PATCH_MAX && data.len().is_multiple_of(8)
}

/// Finds a game in a pack. After the mark and the number of patches there are
/// eight empty bytes, then sixteen for each patch: the code of the game, the
/// checksum of its header, where the patch is, its length, and two we do not need.
/// The numbers are packed with no gaps, so those of four bytes are not aligned.
fn unpack<'a>(pack: &'a [u8], code: &[u8], header_crc: u16) -> Option<&'a [u8]> {
    const START: usize = 16;
    const ENTRY: usize = 16;
    if pack.get(..4)? != b".PCK" {
        return None;
    }
    let number = |data: &[u8], at: usize| -> Option<usize> {
        let bytes = data.get(at..at + 4)?.try_into().ok()?;
        usize::try_from(u32::from_le_bytes(bytes)).ok()
    };
    let end = number(pack, 4)?.checked_mul(ENTRY)?.checked_add(START)?;
    let entry = pack
        .get(START..end)?
        .as_chunks::<ENTRY>()
        .0
        .iter()
        .find(|entry| {
            let version = u16::from_le_bytes([entry[4], entry[5]]);
            &entry[..4] == code && (version == header_crc || version == ANY_VERSION)
        })?;
    let from = number(entry, 6)?;
    // Not something of the list itself.
    (from >= end).then_some(())?;
    pack.get(from..from.checked_add(number(entry, 10)?)?)
}

/// `None` if the file is not there. Any other problem is an error: taking it for
/// a missing file would lose the user's own.
fn read(path: &Path, max: u64) -> io::Result<Option<Vec<u8>>> {
    let file = match File::open(path) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        file => file?,
    };
    let mut data = Vec::new();
    file.take(max + 1).read_to_end(&mut data)?;
    if data.len() as u64 > max {
        return Err(damaged("file too large"));
    }
    Ok(Some(data))
}

fn remove(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        done => done,
    }
}

/// For a module that has lost its place but may still matter to the user.
fn free_name(root: &Path) -> io::Result<PathBuf> {
    let folder = root.join(FOLDER);
    for number in 1..1000 {
        let path = folder.join(format!("TwlBg.saved-{number}.cxi"));
        if !path.try_exists()? {
            return Ok(path);
        }
    }
    Err(io::ErrorKind::AlreadyExists.into())
}

fn damaged(problem: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, problem)
}

#[cfg(test)]
mod tests {
    use super::*;

    const CODES: [u8; 8] = [1, 2, 3, 4, 5, 6, 7, 8];

    fn module(tag: u8) -> Vec<u8> {
        let mut data = vec![tag; 0x400];
        data[0x100..0x104].copy_from_slice(b"NCCH");
        data[0x104..0x108].copy_from_slice(&2_u32.to_le_bytes());
        data[0x200..0x208].copy_from_slice(b"TwlBg\0\0\0");
        data
    }

    fn write(root: &Path, path: &str, data: &[u8]) {
        write_atomic(&root.join(path), data).unwrap();
    }

    fn at(root: &Path, path: &str) -> Option<Vec<u8>> {
        read(&root.join(path), MODULE_MAX).unwrap()
    }

    /// Everything a wide game needs, and the user's own module if there is one.
    fn card(own: Option<u8>) -> tempfile::TempDir {
        let card = tempfile::tempdir().unwrap();
        let root = card.path();
        let on = b"[boot]\r\nenable_external_firm_and_modules = 1\r\n";
        write(root, LUMA_SETTINGS, on);
        write(root, OURS, &module(b'W'));
        let patch = format!("{}/ABCD-38D.bin", FOLDER);
        write(root, &patch, &CODES);
        if let Some(own) = own {
            write(root, MODULE, &module(own));
        }
        card
    }

    fn assert_clean(root: &Path) {
        for path in [THEIRS, PLACED, PATCH] {
            assert_eq!(at(root, path), None, "{path}");
        }
    }

    #[test]
    fn goes_and_comes_back() {
        for own in [None, Some(b'O')] {
            let card = card(own);
            let root = card.path();
            for _ in 0..2 {
                assert_eq!(apply(root, "ABCD", 0x38D, true).unwrap(), Outcome::On);
                assert_eq!(at(root, MODULE), Some(module(b'W')));
                assert_eq!(at(root, PATCH), Some(CODES.to_vec()));
                assert_eq!(at(root, THEIRS), own.map(module));
            }
            // The next game is not wide.
            assert_eq!(apply(root, "ABCD", 0x38D, false).unwrap(), Outcome::Off);
            assert_eq!(at(root, MODULE), own.map(module));
            assert_clean(root);
            restore(root).unwrap();
            assert_eq!(at(root, MODULE), own.map(module));
            assert_eq!(at(root, OURS), Some(module(b'W')));
        }
    }

    #[test]
    fn needs_everything() {
        let card = card(Some(b'O'));
        let root = card.path();
        let expect = |code: &str, crc, outcome| {
            write(root, PATCH, b"of another game");
            assert_eq!(apply(root, code, crc, true).unwrap(), outcome);
            assert_eq!(at(root, MODULE), Some(module(b'O')));
            assert_clean(root);
        };
        expect("ABCD", 1, Outcome::NoPatch);
        expect("ABCE", 0x38D, Outcome::NoPatch);
        expect("../A", 0x38D, Outcome::NoPatch);
        write(root, OURS, &module(b'W')[..0x3FF]);
        expect("ABCD", 0x38D, Outcome::NoModule);
        write(
            root,
            LUMA_SETTINGS,
            b"[boot]\n[misc]\nenable_external_firm_and_modules = 1",
        );
        expect("ABCD", 0x38D, Outcome::LumaOff);
        remove(&root.join(LUMA_SETTINGS)).unwrap();
        expect("ABCD", 0x38D, Outcome::LumaOff);
    }

    /// Every state a stop can leave, with and without a module of the user.
    #[test]
    fn restores_from_any_step() {
        for own in [None, Some(module(b'O'))] {
            let ours = Some(module(b'W'));
            let none = None;
            let mut states = vec![
                // Placing.
                (&own, &none, &none),
                (&own, &own, &none),
                (&own, &own, &ours),
                (&none, &own, &ours),
                (&ours, &own, &ours),
            ];
            if own.is_some() {
                // Putting back.
                states.extend([(&own, &none, &ours)]);
            }
            for (step, (current, theirs, placed)) in states.into_iter().enumerate() {
                let card = card(None);
                let root = card.path();
                for (path, data) in [(MODULE, current), (THEIRS, theirs), (PLACED, placed)] {
                    if let Some(data) = data {
                        write(root, path, data);
                    }
                }
                // Half of a file that had not got its name yet.
                fs::create_dir_all(root.join("luma/sysmodules")).unwrap();
                fs::write(root.join(MODULE).with_extension("tmp"), "half").unwrap();
                restore(root).unwrap();
                assert_eq!(at(root, MODULE), own, "step {step}");
                assert_clean(root);
            }
        }
    }

    #[test]
    fn leaves_what_others_put_there() {
        let card = card(Some(b'O'));
        let root = card.path();
        let saved = |n| at(root, &format!("{}/TwlBg.saved-{n}.cxi", FOLDER));
        apply(root, "ABCD", 0x38D, true).unwrap();
        write(root, MODULE, &module(b'N'));
        restore(root).unwrap();
        assert_eq!(at(root, MODULE), Some(module(b'N')));
        assert_eq!(saved(1), Some(module(b'O')));
        assert_clean(root);

        // A damaged one gives way, but is not deleted either.
        apply(root, "ABCD", 0x38D, true).unwrap();
        write(root, MODULE, b"half");
        restore(root).unwrap();
        assert_eq!(at(root, MODULE), Some(module(b'N')));
        assert_eq!(saved(2), Some(b"half".to_vec()));
        assert_clean(root);

        // What we do not know is not replaced, and a bad copy never takes over.
        write(root, MODULE, b"unknown");
        assert!(apply(root, "ABCD", 0x38D, true).is_err());
        write(root, THEIRS, b"half");
        restore(root).unwrap();
        assert_eq!(at(root, MODULE), Some(b"unknown".to_vec()));
        assert_clean(root);

        // The user always wants the wide one.
        write(root, MODULE, &module(b'W'));
        assert_eq!(apply(root, "ABCD", 0x38D, true).unwrap(), Outcome::On);
        restore(root).unwrap();
        assert_eq!(at(root, MODULE), Some(module(b'W')));
    }

    #[test]
    fn never_deletes_the_last_wide_module() {
        let card = card(Some(b'O'));
        let root = card.path();
        apply(root, "ABCD", 0x38D, true).unwrap();
        fs::rename(root.join(OURS), root.join(MODULE)).unwrap();
        restore(root).unwrap();
        assert_eq!(at(root, MODULE), Some(module(b'O')));
        assert_eq!(at(root, OURS), Some(module(b'W')));
        assert_clean(root);
    }

    #[test]
    fn a_failed_start_changes_nothing() {
        let card = card(Some(b'O'));
        let root = card.path();
        // A folder where the patch should go.
        fs::create_dir_all(root.join(PATCH)).unwrap();
        assert!(apply(root, "ABCD", 0x38D, true).is_err());
        assert_eq!(at(root, MODULE), Some(module(b'O')));
        assert_eq!(at(root, THEIRS), None);
    }

    fn pack(entries: &[(&[u8; 4], u16, u32, u32)], data: &[u8]) -> Vec<u8> {
        let mut pack = b".PCK".to_vec();
        pack.extend((entries.len() as u32).to_le_bytes());
        pack.extend([0; 8]);
        for (code, crc, from, len) in entries {
            pack.extend(*code);
            pack.extend(crc.to_le_bytes());
            pack.extend(from.to_le_bytes());
            pack.extend(len.to_le_bytes());
            pack.extend([1, 0]);
        }
        pack.extend(data);
        pack
    }

    #[test]
    fn reads_packs() {
        let good = pack(
            &[
                (b"AAAA", 1, 96, 0),
                (b"ABCD", 2, 96, 8),
                (b"ABCD", 3, 104, 8),
                (b"EFGH", ANY_VERSION, 96, 16),
                (b"IJKL", 1, 16, 8),
            ],
            &[[7; 8], CODES].concat(),
        );
        assert_eq!(unpack(&good, b"AAAA", 1), Some(&[][..]));
        assert_eq!(unpack(&good, b"ABCD", 3), Some(&CODES[..]));
        assert_eq!(unpack(&good, b"EFGH", 9).map(<[u8]>::len), Some(16));
        assert_eq!(unpack(&good, b"ABCD", 4), None);
        assert_eq!(unpack(&good, b"IJKL", 1), None, "inside the list");
        for len in 0..good.len() {
            assert_eq!(unpack(&good[..len], b"ABCD", 3), None, "cut at {len}");
        }
        for (from, len) in [(33, 8), (u32::MAX, 8), (32, u32::MAX), (u32::MAX, u32::MAX)] {
            let bad = pack(&[(b"ABCD", 3, from, len)], &CODES);
            assert_eq!(unpack(&bad, b"ABCD", 3), None, "{from} {len}");
        }
        let mut bad = good.clone();
        bad[4..8].fill(0xFF);
        assert_eq!(unpack(&bad, b"ABCD", 3), None);

        let card = card(None);
        write(card.path(), PATCH_PACK, &good);
        assert_eq!(apply(card.path(), "ABCD", 3, true).unwrap(), Outcome::On);
        assert_eq!(at(card.path(), PATCH), Some(CODES.to_vec()));
        // Nothing to patch, but it still needs the module.
        assert_eq!(apply(card.path(), "AAAA", 1, true).unwrap(), Outcome::On);
        assert_eq!(at(card.path(), PATCH), None);
        assert_eq!(at(card.path(), MODULE), Some(module(b'W')));
    }
}
