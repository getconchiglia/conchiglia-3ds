//! What the launcher carries, and how it puts it in the memory of the console.

use std::ffi::c_char;
use std::{fs, io};

use conchiglia_3ds::bootstrap::Title;
use ctru::services::am::Am;
use ctru::services::fs::MediaType;

const NAND: u8 = 0;
/// Small enough to show the progress.
const PIECE: usize = 64 * 1024;

unsafe extern "C" {
    fn romfsMountSelf(name: *const c_char) -> i32;
    fn romfsUnmount(name: *const c_char) -> i32;
    fn hidScanInput();
    fn hidKeysHeld() -> u32;
    fn aptSetHomeAllowed(allowed: bool);
    fn aptSetSleepAllowed(allowed: bool);
    fn AM_StartCiaInstall(media: u8, cia: *mut u32) -> i32;
    fn AM_FinishCiaInstall(cia: u32) -> i32;
    fn AM_CancelCIAInstall(cia: u32) -> i32;
    fn FSFILE_Write(
        file: u32,
        written: *mut u32,
        offset: u64,
        data: *const u8,
        len: u32,
        flags: u32,
    ) -> i32;
}

/// The package of a program that comes with the launcher.
pub fn package(title: &Title) -> io::Result<Vec<u8>> {
    carried(title.package)
}

/// The lists of what some games need, for `compat::Table`.
pub fn compat_lists() -> io::Result<Vec<u8>> {
    carried("compat.txt")
}

fn carried(name: &str) -> io::Result<Vec<u8>> {
    // SAFETY: the name is a C string, and nothing in there stays open.
    unsafe {
        if romfsMountSelf(c"romfs".as_ptr()) < 0 {
            return Err(io::ErrorKind::NotFound.into());
        }
        let file = fs::read(format!("romfs:/{name}"));
        romfsUnmount(c"romfs".as_ptr());
        file
    }
}

/// The version of a title in the memory of the console.
pub fn installed_version(id: u64) -> ctru::Result<Option<u16>> {
    let am = Am::new()?;
    let titles = am.title_list(MediaType::Nand)?;
    Ok(titles.iter().find(|t| t.id() == id).map(|t| t.version()))
}

/// Installs a package in the memory of the console, all of it or nothing.
/// `progress` goes from 0 to 1.
pub fn install(package: &[u8], mut progress: impl FnMut(f32)) -> Result<(), String> {
    let _am = Am::new().map_err(|e| e.to_string())?;
    let _awake = Awake::new();
    let mut cia = 0;
    // SAFETY: the service is open, and `cia` lives long enough.
    check(unsafe { AM_StartCiaInstall(NAND, &mut cia) })?;
    let mut sent = 0;
    for piece in package.chunks(PIECE) {
        progress(sent as f32 / package.len() as f32);
        let len = piece.len() as u32;
        let mut written = 0;
        // SAFETY: the pointers and the length are those of `piece`.
        let result =
            unsafe { FSFILE_Write(cia, &mut written, sent as u64, piece.as_ptr(), len, 0) };
        let result = check(result).and_then(|()| {
            (written == len)
                .then_some(())
                .ok_or_else(|| format!("{written} / {len}"))
        });
        if let Err(error) = result {
            // SAFETY: it has not been finished.
            unsafe { AM_CancelCIAInstall(cia) };
            return Err(error);
        }
        sent += piece.len();
    }
    progress(1.0);
    // SAFETY: everything has been written.
    check(unsafe { AM_FinishCiaInstall(cia) })
}

fn check(result: i32) -> Result<(), String> {
    if result < 0 {
        Err(format!("0x{result:08X}"))
    } else {
        Ok(())
    }
}

/// Whether B is held, while something long keeps the usual input from being read.
/// Only call it as long as `Hid` is open.
pub fn wants_to_stop() -> bool {
    const B: u32 = 1 << 1;
    // SAFETY: the service is open for as long as the launcher runs.
    unsafe {
        hidScanInput();
        hidKeysHeld() & B != 0
    }
}

/// Keeps the console from sleeping or going to the HOME menu.
pub struct Awake;

impl Awake {
    pub fn new() -> Self {
        // SAFETY: APT is open as long as the launcher runs.
        unsafe {
            aptSetHomeAllowed(false);
            aptSetSleepAllowed(false);
        }
        Self
    }
}

impl Drop for Awake {
    fn drop(&mut self) {
        // SAFETY: as above.
        unsafe {
            aptSetSleepAllowed(true);
            aptSetHomeAllowed(true);
        }
    }
}
