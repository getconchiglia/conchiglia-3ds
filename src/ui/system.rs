//! What the launcher carries, and how it puts it in the memory of the console.

use std::env;
use std::ffi::{c_char, c_void};
use std::fs;
use std::io::{self, Write};

use conchiglia_3ds::bootstrap::Title;
use conchiglia_3ds::gba;
use conchiglia_3ds::update::Form;
use ctru::services::am::Am;
use ctru::services::fs::MediaType;

/// Small enough to show the progress.
const PIECE: usize = 64 * 1024;

unsafe extern "C" {
    fn romfsMountSelf(name: *const c_char) -> i32;
    fn romfsUnmount(name: *const c_char) -> i32;
    fn hidScanInput();
    fn hidKeysHeld() -> u32;
    fn aptSetHomeAllowed(allowed: bool);
    fn aptSetSleepAllowed(allowed: bool);
    fn APT_HardwareResetAsync() -> i32;
    fn APT_GetProgramID(id: *mut u64) -> i32;
    fn aptSetChainloader(title: u64, media: u8);
    /// From the Homebrew Launcher, if that has opened this.
    static __service_ptr: *const c_void;
    fn nsInit() -> i32;
    fn nsExit();
    fn NS_RebootSystem() -> i32;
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

/// open_agb_firm, and the list it comes with.
pub fn agb_program() -> io::Result<(Vec<u8>, Vec<u8>)> {
    Ok((carried(gba::FIRM)?, carried(gba::DATABASE)?))
}

pub fn carried(name: &str) -> io::Result<Vec<u8>> {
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
    let mut cia = Cia::start(MediaType::Nand)?;
    for piece in package.chunks(PIECE) {
        progress(cia.sent as f32 / package.len() as f32);
        cia.write_all(piece).map_err(|e| e.to_string())?;
    }
    progress(1.0);
    cia.finish()
}

/// A package on its way into the system. Nothing stays of it unless it is finished.
pub struct Cia {
    handle: u32,
    sent: u64,
    is_finished: bool,
}

impl Cia {
    /// Only while [`Am`] is open.
    pub fn start(media: MediaType) -> Result<Self, String> {
        let mut handle = 0;
        // SAFETY: the service is open, and `handle` lives long enough.
        check(unsafe { AM_StartCiaInstall(media as u8, &mut handle) })?;
        Ok(Self {
            handle,
            sent: 0,
            is_finished: false,
        })
    }

    /// Once everything has been written.
    pub fn finish(mut self) -> Result<(), String> {
        self.is_finished = true;
        // SAFETY: it is open.
        check(unsafe { AM_FinishCiaInstall(self.handle) })
    }
}

impl Write for Cia {
    fn write(&mut self, piece: &[u8]) -> io::Result<usize> {
        let len = piece.len() as u32;
        let mut written = 0;
        // SAFETY: the pointers and the length are those of `piece`.
        let result =
            unsafe { FSFILE_Write(self.handle, &mut written, self.sent, piece.as_ptr(), len, 0) };
        check(result).map_err(io::Error::other)?;
        self.sent += u64::from(written);
        Ok(written as usize)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Drop for Cia {
    fn drop(&mut self) {
        if !self.is_finished {
            // SAFETY: it is open.
            unsafe { AM_CancelCIAInstall(self.handle) };
        }
    }
}

pub fn check(result: i32) -> Result<(), String> {
    if result < 0 {
        Err(format!("0x{result:08X}"))
    } else {
        Ok(())
    }
}

mod power {
    unsafe extern "C" {
        pub fn ptmuInit() -> i32;
        pub fn ptmuExit();
        pub fn PTMU_GetBatteryLevel(level: *mut u8) -> i32;
        pub fn PTMU_GetBatteryChargeState(charging: *mut u8) -> i32;
        pub fn srvSetBlockingPolicy(non_blocking: bool);
        pub fn mcuHwcInit() -> i32;
        pub fn mcuHwcExit();
        pub fn MCUHWC_GetBatteryLevel(percent: *mut u8) -> i32;
    }
}

/// The battery of the console.
#[derive(Clone, Copy, PartialEq)]
pub struct Battery {
    pub percent: u8,
    pub is_charging: bool,
}

impl Battery {
    /// `None` if the console does not tell.
    pub fn read() -> Option<Self> {
        let (mut level, mut charging) = (0, 0);
        // SAFETY: the service is open in between, and the places live long enough.
        let result = unsafe {
            check(power::ptmuInit()).and_then(|()| {
                let result = check(power::PTMU_GetBatteryLevel(&mut level))
                    .and_then(|()| check(power::PTMU_GetBatteryChargeState(&mut charging)));
                power::ptmuExit();
                result
            })
        };
        result.ok()?;
        // Only from 0 to 5, where 1 means that it is nearly empty.
        let about = level.min(5) * 20;
        Some(Self {
            percent: percent().unwrap_or(about),
            is_charging: charging != 0,
        })
    }
}

/// What the chip that looks after the battery says. Not every console lets us ask, and
/// only one program at a time can, so it is not kept open.
fn percent() -> Option<u8> {
    let mut percent = 0;
    // SAFETY: as above. Waiting for our turn could take forever.
    let result = unsafe {
        power::srvSetBlockingPolicy(true);
        let opened = check(power::mcuHwcInit());
        power::srvSetBlockingPolicy(false);
        opened.and_then(|()| {
            let result = check(power::MCUHWC_GetBatteryLevel(&mut percent));
            power::mcuHwcExit();
            result
        })
    };
    result.ok().map(|()| percent.min(100))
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

/// How the launcher is on the console.
pub fn form() -> Form {
    // SAFETY: it is set before the program begins, and stays the same.
    if unsafe { __service_ptr.is_null() } {
        return Form::Title;
    }
    Form::File(env::args_os().next().unwrap_or_default().into())
}

/// Makes the installed launcher the next application, for when this one ends. Returns whether that
/// is possible.
pub fn start_again() -> bool {
    let mut id = 0;
    // SAFETY: APT is open as long as the launcher runs, and `id` lives long enough.
    unsafe {
        let is_known = APT_GetProgramID(&mut id) >= 0;
        if is_known {
            aptSetChainloader(id, MediaType::Sd as u8);
        }
        is_known
    }
}

/// Restarts the console. It takes a moment, in which the launcher goes on.
pub fn restart() -> Result<(), String> {
    // SAFETY: APT is open as long as the launcher runs, and the other service in between.
    unsafe {
        check(APT_HardwareResetAsync()).or_else(|first| {
            check(nsInit())
                .and_then(|()| {
                    let result = check(NS_RebootSystem());
                    nsExit();
                    result
                })
                .map_err(|second| format!("{first}, {second}"))
        })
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
