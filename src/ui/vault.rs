//! The save of a GBA game in its title, read and written as the system does.
//!
//! The system has it signed with a key of the console, and only lets its own programs reach
//! it. Luma3DS lends us a connection of theirs.

use std::ffi::c_void;

use conchiglia_3ds::gba_save::{HEADER, find, hash, header, sign, signature};

use super::system::check;

const SD: u32 = 1;
const PATH_BINARY: u8 = 2;
/// The save and the content of a title.
const TITLES: u32 = 0x2345_678A;
/// The saves of all titles.
const SAVES: u32 = 0x5678_90B2;
const READ: u32 = 1;
const WRITE: u32 = 2;
const FLUSH: u32 = 1;
/// The save is there, but the system has not made it ready: the game never ran.
const BLANK: i32 = 0xC8A0_4555_u32 as i32;
/// There is no save at all.
const MISSING: i32 = 0xC880_4478_u32 as i32;
const PIECE: usize = 32 * 1024;

#[repr(C)]
struct FsPath {
    kind: u8,
    size: u32,
    data: *const c_void,
}

impl FsPath {
    fn new(path: &[u32]) -> Self {
        Self {
            kind: PATH_BINARY,
            size: size_of_val(path) as u32,
            data: path.as_ptr().cast(),
        }
    }
}

unsafe extern "C" {
    fn svcCloseHandle(handle: u32) -> i32;
    fn FSUSER_FormatSaveData(
        archive: u32,
        path: FsPath,
        block: u32,
        folders: u32,
        files: u32,
        folder_buckets: u32,
        file_buckets: u32,
        twice: bool,
    ) -> i32;
    fn FSUSER_GetSdmcCid(out: *mut u8, len: u32) -> i32;
    fn FSPXI_GetSdmcCid(session: u32, out: *mut c_void, len: u32) -> i32;
    fn FSPXI_OpenArchive(session: u32, archive: *mut u64, id: u32, path: FsPath) -> i32;
    fn FSPXI_CloseArchive(session: u32, archive: u64) -> i32;
    fn FSPXI_OpenFile(
        session: u32,
        file: *mut u64,
        archive: u64,
        path: FsPath,
        flags: u32,
        attributes: u32,
    ) -> i32;
    fn FSPXI_CloseFile(session: u32, file: u64) -> i32;
    fn FSPXI_GetFileSize(session: u32, file: u64, size: *mut u64) -> i32;
    fn FSPXI_ReadFile(
        session: u32,
        file: u64,
        read: *mut u32,
        offset: u64,
        buffer: *mut c_void,
        size: u32,
    ) -> i32;
    fn FSPXI_WriteFile(
        session: u32,
        file: u64,
        written: *mut u32,
        offset: u64,
        buffer: *const c_void,
        size: u32,
        flags: u32,
    ) -> i32;
    fn FSPXI_CalcSavegameMAC(
        session: u32,
        file: u64,
        input: *const c_void,
        input_len: u32,
        output: *mut c_void,
        output_len: u32,
    ) -> i32;
}

/// Which part has failed, for those who look for the reason.
fn named(name: &str) -> impl Fn(String) -> String {
    move |error| format!("{name} {error}")
}

/// A connection of the system's own.
struct Session(u32);

impl Session {
    fn borrow() -> Result<Self, String> {
        let name = c"PxiFS0";
        let mut handle = 0_u32;
        let mut result = 0_i32; // The operation, then its result.
        // SAFETY: Luma3DS writes one handle, and reads the name up to its end. Without
        // Luma3DS the call does not exist, but then neither would this program run.
        unsafe {
            std::arch::asm!(
                "svc 0xB0",
                inout("r0") result,
                inout("r1") &raw mut handle => _,
                inout("r2") name.as_ptr() => _,
                lateout("r3") _,
                lateout("r12") _,
                options(nostack),
            );
        }
        check(result).map_err(named("PxiFS0"))?;
        Ok(Self(handle))
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        // SAFETY: the handle is ours.
        unsafe { svcCloseHandle(self.0) };
    }
}

/// An open title.
struct Place {
    session: Session,
    archive: u64,
}

impl Place {
    fn open(title: u64) -> Result<Self, String> {
        let session = Session::borrow()?;
        let path = [title as u32, (title >> 32) as u32, SD, 1];
        let mut archive = 0;
        // SAFETY: the path lives through the call.
        let result =
            unsafe { FSPXI_OpenArchive(session.0, &mut archive, TITLES, FsPath::new(&path)) };
        check(result).map_err(named("title"))?;
        Ok(Self { session, archive })
    }

    /// `None` if the save is not ready.
    fn save(&self) -> Result<Option<u64>, String> {
        let path = [1, 1, 3, 0, 0];
        let mut file = 0;
        // SAFETY: the archive is open, and the path lives through the call.
        let result = unsafe {
            FSPXI_OpenFile(
                self.session.0,
                &mut file,
                self.archive,
                FsPath::new(&path),
                READ | WRITE,
                0,
            )
        };
        if matches!(result, BLANK | MISSING) {
            return Ok(None);
        }
        check(result).map_err(named("save"))?;
        Ok(Some(file))
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        // SAFETY: it is open, and the session still is.
        unsafe { FSPXI_CloseArchive(self.session.0, self.archive) };
    }
}

/// The save of a title.
pub struct Vault {
    file: u64,
    place: Place,
    title: u64,
}

/// What a game has saved.
pub struct Found {
    pub save: Vec<u8>,
    /// Otherwise the console would not accept it: it was not written to the end.
    pub is_whole: bool,
}

impl Vault {
    /// `None` if the game never ran.
    pub fn open(title: u64) -> Result<Option<Self>, String> {
        let place = Place::open(title)?;
        let file = place.save()?;
        Ok(file.map(|file| Self { file, place, title }))
    }

    /// The same, after what the system does when a game runs for the first time.
    pub fn create(title: u64) -> Result<Self, String> {
        let path = [SD, title as u32, (title >> 32) as u32];
        // SAFETY: the path lives through the call.
        let result =
            unsafe { FSUSER_FormatSaveData(SAVES, FsPath::new(&path), 0x200, 1, 1, 3, 3, false) };
        check(result).map_err(named("format"))?;
        Self::open(title)?.ok_or_else(|| "format".to_owned())
    }

    fn session(&self) -> u32 {
        self.place.session.0
    }

    fn size(&self) -> Result<usize, String> {
        let mut size = 0;
        // SAFETY: the file is open.
        let result = unsafe { FSPXI_GetFileSize(self.session(), self.file, &mut size) };
        check(result).map_err(named("size"))?;
        Ok(size as usize)
    }

    fn read(&self) -> Result<Vec<u8>, String> {
        let mut all = vec![0; self.size()?];
        let mut at = 0;
        for piece in all.chunks_mut(PIECE) {
            let mut read = 0;
            // SAFETY: the pointer and the length are those of `piece`.
            let result = unsafe {
                FSPXI_ReadFile(
                    self.session(),
                    self.file,
                    &mut read,
                    at,
                    piece.as_mut_ptr().cast(),
                    piece.len() as u32,
                )
            };
            check(result).map_err(named("read"))?;
            if read as usize != piece.len() {
                return Err(format!("read {read} / {}", piece.len()));
            }
            at += u64::from(read);
        }
        Ok(all)
    }

    fn write(&self, at: usize, what: &[u8]) -> Result<(), String> {
        let mut at = at as u64;
        for piece in what.chunks(PIECE) {
            let mut written = 0;
            // SAFETY: the pointer and the length are those of `piece`.
            let result = unsafe {
                FSPXI_WriteFile(
                    self.session(),
                    self.file,
                    &mut written,
                    at,
                    piece.as_ptr().cast(),
                    piece.len() as u32,
                    FLUSH,
                )
            };
            check(result).map_err(named("write"))?;
            if written as usize != piece.len() {
                return Err(format!("write {written} / {}", piece.len()));
            }
            at += u64::from(written);
        }
        Ok(())
    }

    /// The signature of a save. The first answer after opening the file may be an old one.
    fn mac(&self, head: &[u8], save: &[u8]) -> Result<[u8; 16], String> {
        let hash = hash(head, save);
        let mut before = None;
        for _ in 0..10 {
            let mut mac = [0_u8; 16];
            // SAFETY: the pointers and the lengths are those of the two arrays.
            let result = unsafe {
                FSPXI_CalcSavegameMAC(
                    self.session(),
                    self.file,
                    hash.as_ptr().cast(),
                    hash.len() as u32,
                    mac.as_mut_ptr().cast(),
                    mac.len() as u32,
                )
            };
            check(result).map_err(named("signature"))?;
            if before.replace(mac) == Some(mac) {
                return Ok(mac);
            }
        }
        Err("signature".to_owned())
    }

    /// `None` if the game has never saved.
    pub fn get(&self) -> Result<Option<Found>, String> {
        let room = self.read()?;
        let mut newest = None;
        for (at, len) in find(&room) {
            let (head, save) = room[at..at + HEADER + len].split_at(HEADER);
            let is_whole = self.mac(head, save)? == *signature(head);
            let save = save.to_vec();
            if is_whole {
                return Ok(Some(Found { save, is_whole }));
            }
            // The one before it may be good: this is what the console does too.
            newest.get_or_insert(Found { save, is_whole });
        }
        Ok(newest)
    }

    /// Replaces all that is there.
    pub fn put(&self, save: &[u8]) -> Result<(), String> {
        let size = self.size()?;
        if HEADER + save.len() > size {
            return Err(format!("size {size}"));
        }
        let mut head = header(self.title, &self.card()?, save.len());
        let mac = self.mac(&head, save)?;
        sign(&mut head, &mac);
        let mut room = [&head, save].concat();
        room.resize(size, 0);
        self.write(0, &room)?;
        match self.get()? {
            Some(now) if now.is_whole && now.save == save => Ok(()),
            _ => Err("verify".to_owned()),
        }
    }

    /// The number of the SD card.
    fn card(&self) -> Result<[u8; 16], String> {
        let mut card = [0; 16];
        // SAFETY: the length is that of the array.
        if unsafe { FSUSER_GetSdmcCid(card.as_mut_ptr(), 16) } < 0 {
            // SAFETY: as above.
            let result = unsafe { FSPXI_GetSdmcCid(self.session(), card.as_mut_ptr().cast(), 16) };
            check(result).map_err(named("card"))?;
        }
        Ok(card)
    }
}

impl Drop for Vault {
    fn drop(&mut self) {
        // SAFETY: it is open, and its place still is.
        unsafe { FSPXI_CloseFile(self.session(), self.file) };
    }
}
