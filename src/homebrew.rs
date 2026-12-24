//! Starts homebrew, the DS programs that are not commercial games.
//!
//! nds-bootstrap has a second program for them. It gives them the SD card, which
//! most cannot read by themselves on this console. It is installed as a title of
//! its own, made by `examples/homebrew.rs`. It reads the same settings file, but
//! only a few of its values.

use std::ffi::OsStr;
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::Path;

use conchiglia_core::store::write_atomic;

use crate::bootstrap::{Title, forget_restart};
use crate::card::{ds_path, set_ini};
use crate::config::DIR;

/// The program once installed. A system application, not in the HOME menu.
pub const TITLE_ID: u64 = 0x0004_8005_4B42_4845;
/// The code of the title, in the header of the program.
pub const CODE: &[u8; 4] = b"KBHE";
pub const TITLE: Title = Title {
    id: TITLE_ID,
    code: CODE,
    package: "homebrew.cia",
};

const SETTINGS: &str = "_nds/nds-bootstrap.ini";
/// The program reads parts of itself from there: it is written in its code.
const COPY: &str = "homebrew.nds";
/// The only names it takes. With others it waits forever on a black screen.
const EXTENSIONS: [&str; 5] = ["nds", "dsi", "ids", "srl", "app"];
/// The room it has for the path, which it does not check.
const PATH_MAX: usize = 256;

/// Makes the installed program run `rom` when it opens. `root` is the SD card, and
/// `program` the same program that is installed.
pub fn prepare(root: &Path, rom: &Path, program: &[u8]) -> io::Result<()> {
    let invalid = |problem| io::Error::new(io::ErrorKind::InvalidInput, problem);
    let extension = rom.extension().and_then(OsStr::to_str).unwrap_or_default();
    if !EXTENSIONS
        .iter()
        .any(|known| known.eq_ignore_ascii_case(extension))
    {
        return Err(invalid("not a DS program"));
    }
    let rom_path = ds_path(root, rom)?;
    // It writes `fat:` instead of `sd:`, and a zero at the end.
    if rom_path.len() + 2 > PATH_MAX {
        return Err(invalid("path too long"));
    }
    // Programs that know the DSi look for the card in the way of the DSi, but under
    // the name it has here they would not find their own files. As on a DS they use
    // the way in that nds-bootstrap gives them.
    let dsi_mode = if knows_dsi(rom)? { "0" } else { "1" };

    let copy = root.join(DIR).join(COPY);
    if !fs::read(&copy).is_ok_and(|now| now == program) {
        write_atomic(&copy, program)?;
    }
    // Or it would open the program that asked for a restart before.
    forget_restart(root)?;

    let settings = root.join(SETTINGS);
    let before = match fs::read_to_string(&settings) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => String::new(),
        read => read?,
    };
    let after = set_ini(
        &before,
        "NDS-BOOTSTRAP",
        &[
            ("NDS_PATH", &rom_path),
            ("HOMEBREW_ARG", ""),
            // An image of a card, for programs that cannot use the real one.
            ("RAM_DRIVE_PATH", ""),
            ("DSI_MODE", dsi_mode),
            ("CONSOLE_MODEL", "2"), // A 3DS.
            ("LANGUAGE", "-1"),
            ("BOOST_CPU", "0"),
            ("BOOST_VRAM", "0"),
            // It would wait for a cartridge, and its message is no longer there.
            ("RESETSLOT1", "0"),
        ],
    );
    if after != before {
        write_atomic(&settings, after.as_bytes())?;
    }
    Ok(())
}

fn knows_dsi(rom: &Path) -> io::Result<bool> {
    let mut header = [0; 0x13];
    File::open(rom)?.read_exact(&mut header)?;
    Ok(header[0x12] & 2 != 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prepares_a_program() {
        let card = tempfile::tempdir().unwrap();
        let root = card.path();
        let rom = root.join("roms/Tool.NDS");
        fs::create_dir_all(root.join("roms")).unwrap();
        fs::write(&rom, [0; 0x200]).unwrap();
        write_atomic(
            &root.join(SETTINGS),
            b"[NDS-BOOTSTRAP]\nRESETSLOT1 = 1\nHOTKEY = 1\n",
        )
        .unwrap();
        prepare(root, &rom, b"program").unwrap();
        let settings = fs::read_to_string(root.join(SETTINGS)).unwrap();
        for line in [
            "NDS_PATH = sd:/roms/Tool.NDS",
            "DSI_MODE = 1",
            "RESETSLOT1 = 0",
            "HOTKEY = 1",
        ] {
            assert!(settings.lines().any(|l| l == line), "{line}");
        }
        let copy = root.join("3ds/conchiglia/homebrew.nds");
        assert_eq!(fs::read(copy).unwrap(), b"program");

        fs::write(&rom, [2; 0x200]).unwrap();
        prepare(root, &rom, b"program").unwrap();
        let settings = fs::read_to_string(root.join(SETTINGS)).unwrap();
        assert!(settings.contains("DSI_MODE = 0\n"));
    }

    #[test]
    fn refuses_what_would_hang() {
        let card = tempfile::tempdir().unwrap();
        let root = card.path();
        let refused = |path: &Path| {
            let error = prepare(root, path, b"program").unwrap_err();
            assert_eq!(error.kind(), io::ErrorKind::InvalidInput);
        };
        refused(&root.join("tool.argv"));
        refused(Path::new("/elsewhere/tool.nds"));
        // `fat:/`, the name and a zero.
        let longest = root.join(format!("{}.nds", "a".repeat(PATH_MAX - 5 - 4 - 1)));
        fs::write(&longest, [0; 0x200]).unwrap();
        prepare(root, &longest, b"program").unwrap();
        refused(&root.join(format!("{}.nds", "a".repeat(PATH_MAX - 5 - 4))));
    }
}
