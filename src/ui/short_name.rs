//! The 8.3 names of what is on the SD card. The standard library does not show
//! them, but the file system service of the console does.

use std::ffi::c_void;
use std::io;
use std::path::Path;

const ARCHIVE_SDMC: u32 = 9;
const PATH_EMPTY: u32 = 1;
const PATH_UTF16: u32 = 4;
/// How many entries are read at a time.
const BATCH: usize = 32;

/// `FS_Path`.
#[repr(C)]
struct FsPath {
    kind: u32,
    /// In bytes, with the final zero.
    size: u32,
    data: *const c_void,
}

/// `FS_DirectoryEntry`.
#[repr(C)]
#[derive(Clone)]
struct Entry {
    name: [u16; 0x106],
    short_name: [u8; 10],
    short_extension: [u8; 4],
    valid: u8,
    reserved: u8,
    attributes: u32,
    size: u64,
}

const _: () = assert!(size_of::<Entry>() == 0x228);

unsafe extern "C" {
    fn FSUSER_OpenArchive(archive: *mut u64, id: u32, path: FsPath) -> i32;
    fn FSUSER_CloseArchive(archive: u64) -> i32;
    fn FSUSER_OpenDirectory(directory: *mut u32, archive: u64, path: FsPath) -> i32;
    fn FSDIR_Read(directory: u32, read: *mut u32, count: u32, entries: *mut Entry) -> i32;
    fn FSDIR_Close(directory: u32) -> i32;
}

/// The 8.3 name of the last part of `path`, which must exist. If the console
/// tells none, it is the name itself.
pub fn short_name(path: &Path) -> io::Result<String> {
    let invalid = || io::Error::from(io::ErrorKind::InvalidInput);
    let name = path.file_name().and_then(|n| n.to_str());
    let name = name.ok_or_else(invalid)?.to_lowercase();
    let folder = path.parent().and_then(Path::to_str);
    let folder = folder.and_then(|f| f.strip_prefix("sdmc:"));
    let folder = match folder.ok_or_else(invalid)? {
        "" => "/",
        folder => folder,
    };

    let directory = Directory::open(folder)?;
    let empty = Entry {
        name: [0; 0x106],
        short_name: [0; 10],
        short_extension: [0; 4],
        valid: 0,
        reserved: 0,
        attributes: 0,
        size: 0,
    };
    let mut entries = vec![empty; BATCH];
    loop {
        let read = directory.read(&mut entries)?;
        if read == 0 {
            return Err(io::ErrorKind::NotFound.into());
        }
        for entry in &entries[..read] {
            let len = entry.name.iter().position(|c| *c == 0);
            let long = String::from_utf16_lossy(&entry.name[..len.unwrap_or(entry.name.len())]);
            // Case does not tell files apart on the card.
            if long.to_lowercase() == name {
                return Ok(entry.short().unwrap_or(long));
            }
        }
    }
}

impl Entry {
    fn short(&self) -> Option<String> {
        let name = field(&self.short_name);
        let extension = field(&self.short_extension);
        match (name.is_empty(), extension.is_empty()) {
            (true, _) => None,
            (_, true) => Some(name),
            _ => Some(format!("{name}.{extension}")),
        }
    }
}

/// A field may end with a zero or be filled with spaces.
fn field(bytes: &[u8]) -> String {
    let len = bytes.iter().position(|b| *b == 0).unwrap_or(bytes.len());
    String::from_utf8_lossy(&bytes[..len]).trim_end().to_owned()
}

struct Directory {
    archive: u64,
    handle: u32,
}

impl Directory {
    /// `folder` begins from the root of the card, as in `/roms/nds`.
    fn open(folder: &str) -> io::Result<Self> {
        let folder: Vec<u16> = folder.encode_utf16().chain([0]).collect();
        let nothing = FsPath {
            kind: PATH_EMPTY,
            size: 1,
            data: c"".as_ptr().cast(),
        };
        let mut archive = 0;
        // SAFETY: the service is open as long as the launcher runs, and the
        // pointers live long enough.
        check(unsafe { FSUSER_OpenArchive(&mut archive, ARCHIVE_SDMC, nothing) })?;
        let path = FsPath {
            kind: PATH_UTF16,
            size: size_of_val(&folder[..]) as u32,
            data: folder.as_ptr().cast(),
        };
        let mut handle = 0;
        // SAFETY: as above, and the size is that of `folder`.
        let opened = check(unsafe { FSUSER_OpenDirectory(&mut handle, archive, path) });
        if let Err(error) = opened {
            // SAFETY: nothing is open in it.
            unsafe { FSUSER_CloseArchive(archive) };
            return Err(error);
        }
        Ok(Self { archive, handle })
    }

    /// How many entries were read, or 0 at the end.
    fn read(&self, entries: &mut [Entry]) -> io::Result<usize> {
        let mut read = 0;
        let count = entries.len() as u32;
        // SAFETY: there is room for `count` entries, which any bytes can fill.
        check(unsafe { FSDIR_Read(self.handle, &mut read, count, entries.as_mut_ptr()) })?;
        Ok(entries.len().min(read as usize))
    }
}

impl Drop for Directory {
    fn drop(&mut self) {
        // SAFETY: both are open, and nobody else has them.
        unsafe {
            FSDIR_Close(self.handle);
            FSUSER_CloseArchive(self.archive);
        }
    }
}

fn check(result: i32) -> io::Result<()> {
    if result < 0 {
        Err(io::Error::other(format!("0x{result:08X}")))
    } else {
        Ok(())
    }
}
