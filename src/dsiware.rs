//! Starts downloadable DSi games with nds-bootstrap.
//!
//! These do not save on a cartridge. On a DSi each has two small disks in the
//! memory of the console, one public and one private, and some also have a file
//! with a banner that the game can change. nds-bootstrap gives the game files on
//! the SD card instead, but does not create them. We do, with the names other
//! launchers use, so that all go on with the same saves.

use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Component, Path, PathBuf};

use conchiglia_core::store::write_atomic;

use crate::card::ds_path;

/// nds-bootstrap ignores longer paths, and the game would run without saves.
const MAX_PATH: usize = 61;
/// From this size on, nds-bootstrap treats the game as a cartridge, with a
/// single save.
const LARGE: u32 = 64 * 1024 * 1024;
/// No game comes near it: the header must be damaged.
const MAX_SAVE: u32 = 32 * 1024 * 1024;

const SECTOR: usize = 512;
/// A disk with more clusters would no longer be FAT12.
const MAX_CLUSTERS: usize = 4084;

const BANNER_LEN: usize = 0x4000;
/// The kind of banner that moves, the only one these files have.
const BANNER_VERSION: u16 = 0x0103;

/// Creates the saves the game lacks, and tells the settings of nds-bootstrap that
/// differ from those of other games. `root` is the SD card.
///
/// `short` gives the 8.3 name of the last part of a path that exists: the game
/// receives the paths, and DSi games know no other names.
pub fn settings(
    root: &Path,
    rom: &Path,
    short: impl Fn(&Path) -> io::Result<String>,
) -> io::Result<Vec<(String, String)>> {
    let header = Header::read(rom)?;
    let rom_path = ds_path(root, rom)?;
    // First, so that a path that is too long leaves nothing behind.
    let app_path = short_path(root, rom, &short)?;

    let [public, private] = if header.is_large() {
        let len = match header.public_len {
            0 => header.private_len,
            len => len,
        };
        let save = provide(rom, "sav", len > 0, || blank(len))?;
        [save.clone(), save]
    } else {
        let disk = |extension, len| provide(rom, extension, len > 0, || format_disk(len));
        [
            disk("pub", header.public_len)?,
            disk("prv", header.private_len)?,
        ]
    };
    let banner = provide(rom, "bnr", header.saves_banner, || Ok(blank_banner()))?;
    // Empty for what the game does not have.
    let save_path = |file: Option<PathBuf>| {
        file.map_or_else(|| Ok(String::new()), |f| short_path(root, &f, &short))
    };

    Ok([
        ("NDS_PATH", rom_path),
        ("APP_PATH", app_path),
        ("SAV_PATH", save_path(public)?),
        ("PRV_PATH", save_path(private)?),
        ("BNR_PATH", save_path(banner)?),
        ("DSIWARE_SLOT1_MODE", "0".into()),
        // As on a DSi, which these games are made for.
        ("DSI_MODE", "1".into()),
        ("BOOST_CPU", "1".into()),
        ("BOOST_VRAM", "1".into()),
        ("DONOR_SDK_VER", "5".into()),
        ("GAME_SOFT_RESET", "1".into()),
    ]
    .map(|(key, value)| (key.to_owned(), value))
    .into())
}

/// What the header of a DSi game tells about its saves.
#[derive(Debug, PartialEq)]
struct Header {
    saves_banner: bool,
    total_len: u32,
    public_len: u32,
    private_len: u32,
}

impl Header {
    fn read(rom: &Path) -> io::Result<Self> {
        let mut header = [0; 0x240];
        File::open(rom)?.read_exact(&mut header)?;
        let number = |at: usize| {
            let [a, b, c, d] = [0, 1, 2, 3].map(|i| header[at + i]);
            u32::from_le_bytes([a, b, c, d])
        };
        Ok(Self {
            saves_banner: header[0x1BF] & 4 != 0,
            total_len: number(0x210),
            public_len: number(0x238),
            private_len: number(0x23C),
        })
    }

    fn is_large(&self) -> bool {
        self.total_len >= LARGE
    }
}

/// Finds a save of the game, or creates it if `needed`. One with something in it
/// is never touched, whatever its size.
fn provide(
    rom: &Path,
    extension: &str,
    needed: bool,
    contents: impl FnOnce() -> io::Result<Vec<u8>>,
) -> io::Result<Option<PathBuf>> {
    if !needed {
        return Ok(None);
    }
    let beside = rom.with_extension(extension);
    let name = beside.file_name().unwrap_or_default();
    // As for the other games: `saves` comes first.
    let in_folder = rom.with_file_name("saves").join(name);
    for file in [&in_folder, &beside] {
        if has_contents(file)? {
            return Ok(Some(file.clone()));
        }
    }
    write_atomic(&in_folder, &contents()?)?;
    Ok(Some(in_folder))
}

/// An error other than a missing file must not pass for one: we would write over
/// a save that is there.
fn has_contents(file: &Path) -> io::Result<bool> {
    match fs::metadata(file) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
        found => Ok(found?.len() > 0),
    }
}

fn blank(len: u32) -> io::Result<Vec<u8>> {
    if len > MAX_SAVE {
        return Err(invalid(format!("save of {len} bytes")));
    }
    Ok(vec![0; len as usize])
}

fn blank_banner() -> Vec<u8> {
    let mut banner = vec![0; BANNER_LEN];
    banner[..2].copy_from_slice(&BANNER_VERSION.to_le_bytes());
    banner
}

/// How a disk is divided. The DSi derives it from the size of the save, and games
/// may compare.
#[derive(Debug, PartialEq)]
struct Geometry {
    cylinders: usize,
    heads: usize,
    sectors_per_track: usize,
}

impl Geometry {
    /// The largest that fits in `sectors`, among those with nearly equal sides.
    fn fitting(sectors: usize) -> Option<Self> {
        (1..)
            .flat_map(|n| [(n, n, n), (n, n, n + 1), (n, n + 1, n + 1)])
            .map(|(cylinders, heads, sectors_per_track)| Self {
                cylinders,
                heads,
                sectors_per_track,
            })
            .take_while(|geometry| geometry.sectors() <= sectors)
            .last()
    }

    /// It can be less than the file has. The rest stays unused.
    fn sectors(&self) -> usize {
        self.cylinders * self.heads * self.sectors_per_track
    }
}

/// An empty FAT12 disk in a file of `len` bytes.
fn format_disk(len: u32) -> io::Result<Vec<u8>> {
    let mut disk = blank(len)?;
    let unusable = || invalid(format!("save of {len} bytes"));
    let geometry = Geometry::fitting(disk.len() / SECTOR).ok_or_else(unusable)?;
    let sectors = geometry.sectors();
    let cluster = match sectors {
        0..=1024 => 1,
        1025..=8192 => 4,
        _ => 8,
    };
    let root_entries: usize = if len < 0x8C000 { 32 } else { 512 };
    let clusters = sectors.div_ceil(cluster);
    // Two clusters take three bytes.
    let table = (clusters.div_ceil(2) * 3).div_ceil(SECTOR);
    let used = 1 + 2 * table + root_entries * 32 / SECTOR;
    if sectors <= used || (sectors - used) / cluster > MAX_CLUSTERS {
        return Err(unusable());
    }

    let mut put = |at: usize, bytes: &[u8]| disk[at..at + bytes.len()].copy_from_slice(bytes);
    let word = |value: usize| (value as u16).to_le_bytes();
    put(0x00, &[0xE9, 0, 0]); // A jump: nothing starts from here.
    put(0x03, b"MSWIN4.1");
    put(0x0B, &word(SECTOR));
    put(0x0D, &[cluster as u8]);
    put(0x0E, &word(1)); // Reserved sectors: this one.
    put(0x10, &[2]); // Tables, one a copy of the other.
    put(0x11, &word(root_entries));
    put(0x13, &word(sectors));
    put(0x15, &[0xF8]); // A disk that is not removable.
    put(0x16, &word(table));
    put(0x18, &word(geometry.sectors_per_track));
    put(0x1A, &word(geometry.heads));
    put(0x24, &[5]); // Drive number.
    put(0x26, &[0x29]); // The next three are there.
    put(0x27, &0x1234_5678_u32.to_le_bytes());
    put(0x2B, b"VOLUMELABEL");
    put(0x36, b"FAT12   ");
    put(0x1FE, &[0x55, 0xAA]);
    for copy in 0..2 {
        // The first two entries stand for no cluster.
        put((1 + copy * table) * SECTOR, &[0xF8, 0xFF, 0xFF]);
    }
    Ok(disk)
}

/// The path of a file that exists, for DS programs, with 8.3 names only.
fn short_path(
    root: &Path,
    file: &Path,
    short: impl Fn(&Path) -> io::Result<String>,
) -> io::Result<String> {
    let inside = file
        .strip_prefix(root)
        .map_err(|_| invalid("not on the SD card".into()))?;
    let mut so_far = root.to_owned();
    let mut names = Vec::new();
    for part in inside.components() {
        let Component::Normal(part) = part else {
            return Err(invalid(format!("unusual path: {}", inside.display())));
        };
        so_far.push(part);
        let name = short(&so_far)?;
        if !is_short(&name) {
            return Err(invalid(format!("no short name: {}", part.display())));
        }
        names.push(name);
    }
    let path = format!("sd:/{}", names.join("/"));
    if path.len() > MAX_PATH {
        let len = path.len();
        return Err(invalid(format!(
            "path too long ({len} > {MAX_PATH}), use fewer folders: {path}"
        )));
    }
    Ok(path)
}

fn is_short(name: &str) -> bool {
    let (stem, extension) = name.split_once('.').unwrap_or((name, "x"));
    let valid = |part: &str, max| {
        (1..=max).contains(&part.len())
            && part
                .bytes()
                .all(|b| b.is_ascii_graphic() && !br#""*+,./:;<=>?[\]|"#.contains(&b))
    };
    valid(stem, 8) && valid(extension, 3)
}

fn invalid(problem: String) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, problem)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn put(rom: &mut [u8], at: usize, value: u32) {
        rom[at..at + 4].copy_from_slice(&value.to_le_bytes());
    }

    fn game(root: &Path, total: u32, public: u32, private: u32, flags: u8) -> PathBuf {
        let rom = root.join("roms/dsiware/A long name.v1.nds");
        fs::create_dir_all(rom.parent().unwrap()).unwrap();
        let mut data = vec![0; 0x400];
        data[0x1BF] = flags;
        put(&mut data, 0x210, total);
        put(&mut data, 0x238, public);
        put(&mut data, 0x23C, private);
        fs::write(&rom, data).unwrap();
        rom
    }

    /// Upper case, and cut if needed. Like the console, only for what exists.
    fn short(path: &Path) -> io::Result<String> {
        fs::metadata(path)?;
        let cut = |s: &std::ffi::OsStr, max| {
            let s: String = s.to_str().unwrap().split([' ', '.']).collect();
            s[..s.len().min(max)].to_uppercase()
        };
        let stem = cut(path.file_stem().unwrap(), 8);
        Ok(match path.extension() {
            Some(extension) => format!("{stem}.{}", cut(extension, 3)),
            None => stem,
        })
    }

    fn value<'a>(settings: &'a [(String, String)], key: &str) -> &'a str {
        let mut found = settings.iter().filter(|(k, _)| k == key);
        let (_, value) = found.next().unwrap();
        assert!(found.next().is_none(), "{key} twice");
        value
    }

    #[test]
    fn prepares_a_game() {
        let card = tempfile::tempdir().unwrap();
        let root = card.path();
        let rom = game(root, 0x80_0000, 0x4000, 0x2_0000, 4);
        let settings = settings(root, &rom, short).unwrap();
        for (key, expected) in [
            ("NDS_PATH", "sd:/roms/dsiware/A long name.v1.nds"),
            ("APP_PATH", "sd:/ROMS/DSIWARE/ALONGNAM.NDS"),
            ("SAV_PATH", "sd:/ROMS/DSIWARE/SAVES/ALONGNAM.PUB"),
            ("PRV_PATH", "sd:/ROMS/DSIWARE/SAVES/ALONGNAM.PRV"),
            ("BNR_PATH", "sd:/ROMS/DSIWARE/SAVES/ALONGNAM.BNR"),
            ("DSI_MODE", "1"),
        ] {
            assert_eq!(value(&settings, key), expected);
        }
        let read = |extension: &str| {
            let name = format!("saves/A long name.v1.{extension}");
            fs::read(rom.with_file_name(name)).unwrap()
        };
        assert_eq!(read("pub"), format_disk(0x4000).unwrap());
        assert_eq!(read("prv"), format_disk(0x2_0000).unwrap());
        let banner = read("bnr");
        assert_eq!(banner.len(), 0x4000);
        assert_eq!(banner[..2], [3, 1]);
        assert!(banner[2..].iter().all(|b| *b == 0));
    }

    #[test]
    fn creates_only_what_is_needed() {
        let card = tempfile::tempdir().unwrap();
        let root = card.path();
        let rom = game(root, 0x80_0000, 0, 0, 0xFB);
        let settings = settings(root, &rom, short).unwrap();
        for key in ["SAV_PATH", "PRV_PATH", "BNR_PATH"] {
            assert_eq!(value(&settings, key), "");
        }
        assert!(!rom.with_file_name("saves").exists());
    }

    #[test]
    fn large_games_have_one_save() {
        let card = tempfile::tempdir().unwrap();
        let root = card.path();
        for (public, private, expected) in [(0x4000, 0x8000, 0x4000), (0, 0x8000, 0x8000)] {
            let rom = game(root, LARGE, public, private, 0);
            let settings = settings(root, &rom, short).unwrap();
            let path = "sd:/ROMS/DSIWARE/SAVES/ALONGNAM.SAV";
            assert_eq!(value(&settings, "SAV_PATH"), path);
            assert_eq!(value(&settings, "PRV_PATH"), path);
            let folder = rom.with_file_name("saves");
            assert_eq!(fs::read_dir(&folder).unwrap().count(), 1);
            let save = fs::read(folder.join("A long name.v1.sav")).unwrap();
            assert_eq!(save, vec![0; expected]);
            fs::remove_dir_all(folder).unwrap();
        }
    }

    #[test]
    fn leaves_progress_alone() {
        let card = tempfile::tempdir().unwrap();
        let root = card.path();
        let rom = game(root, 0, 0x4000, 0x4000, 0);
        let folder = rom.with_file_name("saves");
        fs::create_dir(&folder).unwrap();
        // One beside the game, and one in the folder that comes before it.
        let public = rom.with_extension("pub");
        let private = folder.join("A long name.v1.prv");
        fs::write(&public, "public").unwrap();
        fs::write(&private, "private").unwrap();
        fs::write(rom.with_extension("prv"), "older").unwrap();
        // Empty, so not in the way.
        fs::write(folder.join("A long name.v1.pub"), "").unwrap();
        let paths = settings(root, &rom, short).unwrap();
        assert_eq!(value(&paths, "SAV_PATH"), "sd:/ROMS/DSIWARE/ALONGNAM.PUB");
        assert_eq!(
            value(&paths, "PRV_PATH"),
            "sd:/ROMS/DSIWARE/SAVES/ALONGNAM.PRV"
        );
        assert_eq!(fs::read(&public).unwrap(), b"public");
        assert_eq!(fs::read(&private).unwrap(), b"private");

        // An empty one is filled when there is no other.
        fs::remove_file(&public).unwrap();
        settings(root, &rom, short).unwrap();
        let filled = fs::read(folder.join("A long name.v1.pub")).unwrap();
        assert_eq!(filled.len(), 0x4000);
    }

    #[test]
    fn refuses_paths_the_game_cannot_use() {
        let card = tempfile::tempdir().unwrap();
        let root = card.path();
        let at_most = |len: usize| {
            // `sd:/`, folders with a slash each, and `A.NDS`.
            let mut folder = root.to_owned();
            let mut left = len - "sd:/A.NDS".len();
            while left > 0 {
                let part = left.min(9);
                folder.push("F".repeat(part - 1));
                left -= part;
            }
            fs::create_dir_all(&folder).unwrap();
            let file = folder.join("a.nds");
            fs::write(&file, "").unwrap();
            short_path(root, &file, short)
        };
        assert_eq!(at_most(61).unwrap().len(), 61);
        let error = at_most(62).unwrap_err().to_string();
        assert!(error.contains("too long (62 > 61)"), "{error}");

        let rom = game(root, 0, 0x4000, 0, 0);
        let long = |_: &Path| Ok("A long name.v1.nds".into());
        assert!(settings(root, &rom, long).is_err());
        assert!(!rom.with_file_name("saves").exists());
        assert!(settings(&root.join("other"), &rom, short).is_err());

        for name in ["A", "ABCDEFGH.NDS", "A_LONG~1.N", "{A}.1"] {
            assert!(is_short(name), "{name}");
        }
        for name in [
            "",
            ".A",
            "A.",
            "A.B.C",
            "ABCDEFGHI",
            "A.NDSX",
            "A B",
            "Città",
        ] {
            assert!(!is_short(name), "{name}");
        }
    }

    #[test]
    fn refuses_a_damaged_header() {
        let card = tempfile::tempdir().unwrap();
        let root = card.path();
        for (total, public) in [
            (0, 1),
            (0, 0x600),
            (0, 0x100_0000),
            (0, u32::MAX),
            (LARGE, u32::MAX),
        ] {
            let rom = game(root, total, public, 0, 0);
            assert!(settings(root, &rom, short).is_err(), "{public}");
            assert!(!rom.with_file_name("saves").exists());
        }
        fs::write(root.join("short.nds"), [0; 0x23F]).unwrap();
        assert!(settings(root, &root.join("short.nds"), short).is_err());
    }

    #[test]
    fn divides_disks_evenly() {
        let sides = |sectors| {
            let g = Geometry::fitting(sectors).unwrap();
            (g.cylinders, g.heads, g.sectors_per_track)
        };
        assert_eq!(sides(1), (1, 1, 1));
        assert_eq!(sides(0x4000 / SECTOR), (3, 3, 3));
        assert_eq!(sides(50), (3, 4, 4));
        assert_eq!(sides(0x2_0000 / SECTOR), (6, 6, 7));
        assert_eq!(Geometry::fitting(0), None);
    }

    /// Reads the disks as a driver would, with nothing in common with the code
    /// that makes them.
    #[test]
    fn disks_are_valid() {
        let sizes = (1..=64).map(|n| n * 0x4000).chain([
            0x8_BE00, 0x8_C000, 0x20_0000, 0x40_0000, 0x80_0000, 0xFF_0000,
        ]);
        for len in sizes {
            let disk = format_disk(len).unwrap();
            assert_eq!(disk.len(), len as usize);
            let byte = |at: usize| usize::from(disk[at]);
            let word = |at: usize| byte(at) | byte(at + 1) << 8;
            assert_eq!(word(0x1FE), 0xAA55, "signature");
            let (sector, cluster, reserved) = (word(0x0B), byte(0x0D), word(0x0E));
            assert_eq!((sector, reserved, byte(0x10)), (512, 1, 2));
            assert!(cluster.is_power_of_two());
            let (entries, total, table) = (word(0x11), word(0x13), word(0x16));
            assert_eq!(entries * 32 % sector, 0, "the root fills its sectors");
            assert!(total * sector <= disk.len());
            assert_eq!(total % (word(0x18) * word(0x1A)), 0, "whole cylinders");
            let data = reserved + 2 * table + entries * 32 / sector;
            let clusters = (total - data) / cluster;
            assert!((1..4085).contains(&clusters), "FAT12, {clusters}");
            assert!(table * sector * 2 >= (clusters + 2) * 3, "{len:#x}: room");
            for copy in 0..2 {
                let start = (reserved + copy * table) * sector;
                assert_eq!(disk[start..start + 3], [0xF8, 0xFF, 0xFF]);
                let rest = &disk[start + 3..start + table * sector];
                assert!(rest.iter().all(|b| *b == 0), "everything is free");
            }
            let after = (reserved + 2 * table) * sector;
            assert!(disk[after..].iter().all(|b| *b == 0), "no files");
        }
    }
}
