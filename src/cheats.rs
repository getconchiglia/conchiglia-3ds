//! Cheats, from the database most flash cards use, `usrcheat.dat`.
//!
//! nds-bootstrap applies the codes it finds in `cheatData.bin`, whatever the
//! game. So the launcher looks for the game in the database, lets the user choose,
//! and writes the chosen codes before every start.
//!
//! The database begins with an index of games, each with the position of its
//! section. A section is a tree of names, notes and codes, aligned to 4 bytes.
//! Databases come from the internet and weigh tens of MB: only the section of the
//! game is read, and nothing in it is taken for granted.

use std::collections::{HashMap, HashSet};
use std::fmt;
use std::fs::{self, File};
use std::io::{self, BufReader, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use conchiglia_core::store::write_atomic;

use crate::config::DIR;

/// The most that nds-bootstrap accepts, in bytes. Beyond it, it silently applies
/// no cheats at all.
///
/// `wideCheatData.bin` and the fixes against copy protection that are made of
/// codes share this space, and downloadable DSi games have less: 0x2800 or 0x3000.
pub const MAX_LEN: usize = 0x4000;
const DSIWARE_MAX_LEN: usize = 0x2800;

const OUTPUT: &str = "_nds/nds-bootstrap/cheatData.bin";
const END: u32 = 0xCF00_0000;

const MAGIC: &[u8] = b"R4 CheatCode";
const INDEX: u64 = 0x100;
/// Code of the game, checksum of its header, position of its section.
const INDEX_ENTRY: usize = 16;
/// Far beyond any real database: they stop a damaged one from filling the memory
/// or reading the whole card. The most for a game is 248 KB in the largest known.
const MAX_GAMES: u64 = 0x10000;
const MAX_SECTION: u64 = 1024 * 1024;

/// Where a database is looked for, unless the user has chosen one: our own folder,
/// and where Universal-Updater used to put it.
const PLACES: [&str; 2] = [
    "3ds/conchiglia/usrcheat.dat",
    "_nds/TWiLightMenu/extras/usrcheat.dat",
];

/// The database on the card, if there is one. `chosen` is relative to `root`.
pub fn database(root: &Path, chosen: Option<&Path>) -> Option<PathBuf> {
    let places = chosen.into_iter().chain(PLACES.map(Path::new));
    places.map(|p| root.join(p)).find(|file| file.is_file())
}

pub fn is_database(file: &Path) -> bool {
    let mut magic = [0; MAGIC.len()];
    let read = File::open(file).and_then(|mut f| f.read_exact(&mut magic));
    read.is_ok() && magic == MAGIC
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// A database on the card.
    Card,
    /// Conchiglia Cloud, which only sends the section of the game.
    Cloud,
}

/// The cheats on the card for the game in the file `rom`: those of the database, or else
/// those that the server has sent. `chosen` is as in [`database`].
pub fn find(
    root: &Path,
    chosen: Option<&Path>,
    rom: &Path,
) -> io::Result<Option<(Cheats, Source)>> {
    if let Some(database) = database(root, chosen)
        && let Some(cheats) = Cheats::load(&database, rom)?
        && !cheats.entries.is_empty()
    {
        return Ok(Some((cheats, Source::Card)));
    }
    let section = match fs::read(sent(root, &name(rom)?)) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        section => section?,
    };
    Ok(Some((read(&section)?, Source::Cloud)))
}

/// Keeps what the server has sent for a game, by its [`name`]. `None` if there is nothing
/// in it.
pub fn keep(root: &Path, name: &str, section: &[u8]) -> io::Result<Option<Cheats>> {
    let cheats = read(section)?;
    if cheats.entries.is_empty() {
        return Ok(None);
    }
    let file = sent(root, name);
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder)?;
    }
    write_atomic(&file, section)?;
    Ok(Some(cheats))
}

fn sent(root: &Path, name: &str) -> PathBuf {
    let folder = root.join(DIR).join("cheats");
    folder.join(format!("{name}.bin"))
}

/// What the server calls the game in the file `rom`: `ABCE-1A2B3C4D`.
pub fn name(rom: &Path) -> io::Result<String> {
    let (code, checksum) = key(rom)?;
    // Real games have nothing else in it, and it becomes the name of a file.
    let code = code.map(|c| {
        if c.is_ascii_alphanumeric() {
            c.into()
        } else {
            '_'
        }
    });
    Ok(format!("{}-{checksum:08X}", String::from_iter(code)))
}

/// Code of the game and checksum of its header.
fn key(rom: &Path) -> io::Result<([u8; 4], u32)> {
    let mut header = [0; 0x200];
    File::open(rom)?.read_exact(&mut header)?;
    let code = [header[0x0C], header[0x0D], header[0x0E], header[0x0F]];
    Ok((code, checksum(&header)))
}

fn read(section: &[u8]) -> io::Result<Cheats> {
    parse(section).ok_or_else(|| damaged("damaged cheats"))
}

/// The cheats of one game, in the order of the database.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Cheats {
    pub entries: Vec<Entry>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Entry {
    Folder(Folder),
    Cheat(Cheat),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Folder {
    pub name: String,
    pub note: String,
    /// Its cheats exclude each other.
    pub only_one: bool,
    pub cheats: Vec<Cheat>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cheat {
    /// Made from the names of the folder and the cheat and from its codes, so it
    /// also survives a newer database, unless this very cheat has changed. A
    /// position in the file could end up on another cheat. Unique in its game.
    pub id: u32,
    pub name: String,
    pub note: String,
    pub codes: Vec<u32>,
    /// Whether the database itself has it on. Flash cards keep the choices of the
    /// user there.
    pub enabled: bool,
}

impl Cheats {
    /// Looks in `database` for the cheats of the game in the file `rom`. `None` if
    /// it is not there: another version of the same game does not count, since
    /// its codes would write in the wrong places.
    pub fn load(database: &Path, rom: &Path) -> io::Result<Option<Self>> {
        let (code, checksum) = key(rom)?;
        let mut key = [0; 8];
        key[..4].copy_from_slice(&code);
        key[4..].copy_from_slice(&checksum.to_le_bytes());

        let mut file = File::open(database)?;
        section(&mut file, key)?.map(|s| read(&s)).transpose()
    }

    /// The cheats that the database has on, to start from the choices made
    /// elsewhere.
    pub fn enabled(&self) -> Vec<u32> {
        self.all().filter(|c| c.enabled).map(|c| c.id).collect()
    }

    /// `selected` after the user has touched the cheat `id`. Turning on a cheat
    /// turns off those it excludes.
    pub fn toggle(&self, selected: &[u32], id: u32) -> Vec<u32> {
        let mut after = selected.to_vec();
        after.retain(|s| *s != id);
        if after.len() < selected.len() || !self.all().any(|c| c.id == id) {
            return after;
        }
        for entry in &self.entries {
            if let Entry::Folder(folder) = entry
                && folder.only_one
                && folder.cheats.iter().any(|c| c.id == id)
            {
                after.retain(|s| folder.cheats.iter().all(|c| c.id != *s));
            }
        }
        after.push(id);
        after
    }

    /// The codes of the selected cheats, for [`write`]. Cheats that are no longer
    /// in the database are ignored.
    pub fn codes(&self, selected: &[u32]) -> Vec<u32> {
        let mut codes = Vec::new();
        for cheat in self.all().filter(|c| selected.contains(&c.id)) {
            codes.extend(&cheat.codes);
            // They are read in pairs: half a pair would shift all that follows,
            // the end included.
            if codes.len() % 2 == 1 {
                codes.push(0);
            }
        }
        codes
    }

    fn all(&self) -> impl Iterator<Item = &Cheat> {
        self.entries.iter().flat_map(|entry| match entry {
            Entry::Folder(folder) => folder.cheats.as_slice(),
            Entry::Cheat(cheat) => std::slice::from_ref(cheat),
        })
    }
}

#[derive(Debug)]
pub enum WriteError {
    /// Too many cheats at once: `len` bytes, when `room` is the most.
    TooLarge {
        len: usize,
        room: usize,
    },
    Io(io::Error),
}

impl fmt::Display for WriteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooLarge { len, room } => {
                write!(f, "too many cheats: {len} bytes out of {room}")
            }
            Self::Io(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for WriteError {}

impl From<io::Error> for WriteError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

/// Makes nds-bootstrap apply `codes`, or nothing if there are none. `root` is the
/// SD card. To call before every start, since the file says nothing about the
/// game it is for. `room` is what the game leaves: see [`room`].
pub fn write(root: &Path, codes: &[u32], room: usize) -> Result<(), WriteError> {
    let output = root.join(OUTPUT);
    // First, so that no failure leaves the codes of another game.
    match fs::remove_file(&output) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error.into()),
        _ => {}
    }
    if codes.is_empty() {
        return Ok(());
    }
    let bytes: Vec<u8> = codes
        .iter()
        .chain([&END])
        .flat_map(|word| word.to_le_bytes())
        .collect();
    if bytes.len() > room {
        let len = bytes.len();
        return Err(WriteError::TooLarge { len, room });
    }
    Ok(write_atomic(&output, &bytes)?)
}

/// How many bytes of cheats fit, next to the widescreen patch already on the card.
pub fn room(root: &Path, dsiware: bool) -> usize {
    let wide = fs::metadata(root.join("_nds/nds-bootstrap/wideCheatData.bin"));
    let wide = wide.map_or(0, |file| file.len() as usize);
    let all = if dsiware { DSIWARE_MAX_LEN } else { MAX_LEN };
    all.saturating_sub(wide)
}

/// CRC-32 as everywhere, but without the inversion at the end.
fn checksum(bytes: &[u8]) -> u32 {
    bytes.iter().fold(u32::MAX, |crc, byte| {
        (0..8).fold(crc ^ u32::from(*byte), |crc, _| {
            (crc >> 1) ^ if crc & 1 == 1 { 0xEDB8_8320 } else { 0 }
        })
    })
}

/// The part of the database about one game.
fn section(file: &mut File, key: [u8; 8]) -> io::Result<Option<Vec<u8>>> {
    let len = file.metadata()?.len();
    let mut magic = [0; MAGIC.len()];
    file.read_exact(&mut magic)?;
    if magic != MAGIC {
        return Err(damaged("not a cheat database"));
    }
    file.seek(SeekFrom::Start(INDEX))?;
    let mut index = BufReader::new(&mut *file).take(MAX_GAMES * INDEX_ENTRY as u64);
    let start = loop {
        match index_entry(&mut index)? {
            Some((found, start)) if found == key => break start,
            Some(_) => {}
            None => return Ok(None),
        }
    };
    // It ends where the next one begins.
    let end = match index_entry(&mut index)? {
        Some((_, next)) if next > start => next.min(len),
        _ => len,
    };
    let size = end.saturating_sub(start).min(MAX_SECTION);
    file.seek(SeekFrom::Start(start))?;
    let mut bytes = Vec::new();
    file.take(size).read_to_end(&mut bytes)?;
    Ok(Some(bytes))
}

/// The next game in the index and the position of its section. `None` at the end.
fn index_entry(index: &mut impl Read) -> io::Result<Option<([u8; 8], u64)>> {
    let mut entry = [0; INDEX_ENTRY];
    match index.read_exact(&mut entry) {
        Err(error) if error.kind() == io::ErrorKind::UnexpectedEof => return Ok(None),
        read => read?,
    }
    let [a, b, c, d, e, f, g, h, position @ ..] = entry;
    let position = u64::from_le_bytes(position);
    // Seeking takes a signed number.
    let valid = position != 0 && i64::try_from(position).is_ok();
    Ok(valid.then_some(([a, b, c, d, e, f, g, h], position)))
}

/// `None` if the structure does not hold.
fn parse(section: &[u8]) -> Option<Cheats> {
    let mut reader = Reader(section);
    reader.string()?; // The title of the game.
    reader.align(section)?;
    // The upper bits say whether the cheats of the game are on as a whole.
    let count = reader.word()? & 0x0FFF_FFFF;
    reader.bytes(32)?; // Codes for the flash card.

    let mut ids = Ids::default();
    let mut entries = Vec::new();
    // Folders and the cheats inside them all count. Each takes at least a word of
    // the section, so a false count ends there.
    let mut done = 0;
    while done < count {
        done += 1;
        let mut ahead = Reader(reader.0);
        let head = ahead.word()?;
        if head >> 28 & 1 == 0 {
            entries.extend(cheat(&mut reader, b"", &mut ids)?.map(Entry::Cheat));
            continue;
        }
        reader = ahead;
        let (name, note) = (reader.string()?, reader.string()?);
        reader.align(section)?;
        let only_one = head >> 24 == 0x11;
        let inside = head & 0x00FF_FFFF;
        let mut cheats: Vec<Cheat> = Vec::new();
        let mut taken = false;
        for _ in 0..inside {
            let Some(mut cheat) = cheat(&mut reader, name, &mut ids)? else {
                continue;
            };
            // The first one wins.
            cheat.enabled &= !(only_one && taken);
            taken |= cheat.enabled;
            cheats.push(cheat);
        }
        done = done.saturating_add(inside);
        entries.push(Entry::Folder(Folder {
            name: decode(name),
            note: decode(note),
            only_one,
            cheats,
        }));
    }
    Some(Cheats { entries })
}

/// The next cheat. The outer `None` means that the section is over too early, the
/// inner one that this cheat has no codes, as those that are only a remark, or
/// does not fit in its own length.
fn cheat(reader: &mut Reader, folder: &[u8], ids: &mut Ids) -> Option<Option<Cheat>> {
    let head = reader.word()?;
    let len = usize::try_from(head & 0x00FF_FFFF).ok()?.checked_mul(4)?;
    let content = reader.bytes(len)?;
    Some(read_cheat(content).map(|(name, note, codes)| {
        Cheat {
            id: ids.make(&[folder, &[0], name, &[0], codes]),
            name: decode(name),
            note: decode(note),
            codes: codes
                .as_chunks()
                .0
                .iter()
                .map(|word| u32::from_le_bytes(*word))
                .collect(),
            enabled: head >> 24 != 0,
        }
    }))
}

/// Name, note and codes.
fn read_cheat(content: &[u8]) -> Option<(&[u8], &[u8], &[u8])> {
    let mut reader = Reader(content);
    let (name, note) = (reader.string()?, reader.string()?);
    reader.align(content)?;
    let len = usize::try_from(reader.word()?).ok()?.checked_mul(4)?;
    let codes = reader.bytes(len)?;
    (!codes.is_empty()).then_some((name, note, codes))
}

/// What is left to read.
struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn bytes(&mut self, len: usize) -> Option<&'a [u8]> {
        let (bytes, rest) = self.0.split_at_checked(len)?;
        self.0 = rest;
        Some(bytes)
    }

    fn word(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.bytes(4)?.try_into().ok()?))
    }

    /// Up to a zero, which is skipped.
    fn string(&mut self) -> Option<&'a [u8]> {
        let len = self.0.iter().position(|b| *b == 0)?;
        let text = self.bytes(len)?;
        self.bytes(1)?;
        Some(text)
    }

    /// Skips to a multiple of 4 from the start of `whole`, of which this is the rest.
    fn align(&mut self, whole: &[u8]) -> Option<()> {
        let read = whole.len() - self.0.len();
        self.bytes(read.next_multiple_of(4) - read).map(|_| ())
    }
}

/// Gives every cheat of a game its number.
#[derive(Default)]
struct Ids {
    used: HashSet<u32>,
    /// Where to look for a free number, for each one that was wanted. Without it,
    /// thousands of equal cheats would take forever.
    next: HashMap<u32, u32>,
}

impl Ids {
    /// Must never change, or users lose their choices.
    fn make(&mut self, parts: &[&[u8]]) -> u32 {
        // FNV-1a. The hashes in the standard library may change.
        let hash = parts
            .iter()
            .flat_map(|part| part.iter())
            .fold(0x811C_9DC5_u32, |hash, byte| {
                (hash ^ u32::from(*byte)).wrapping_mul(0x0100_0193)
            });
        let next = self.next.entry(hash).or_insert(hash);
        loop {
            let id = *next;
            *next = next.wrapping_add(1);
            if self.used.insert(id) {
                return id;
            }
        }
    }
}

/// Most text is UTF-8, but old databases have others. What is not UTF-8 is read as
/// Latin-1: right for European languages, while Chinese comes out garbled, but one
/// cheat can still be told from another.
fn decode(text: &[u8]) -> String {
    let text = match std::str::from_utf8(text) {
        Ok(text) => text.to_owned(),
        Err(_) => text.iter().map(|b| char::from(*b)).collect(),
    };
    text.chars()
        .filter(|c| *c == '\n' || !c.is_control())
        .collect()
}

fn damaged(what: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, what)
}

#[cfg(test)]
mod tests {
    use super::*;
    use conchiglia_core::nds::synthetic_rom;

    fn pad(bytes: &mut Vec<u8>) {
        bytes.resize(bytes.len().next_multiple_of(4), 0);
    }

    fn strings(texts: &[&[u8]]) -> Vec<u8> {
        let mut bytes = Vec::new();
        for text in texts {
            bytes.extend(*text);
            bytes.push(0);
        }
        bytes
    }

    fn item(on: bool, name: &[u8], codes: &[u32]) -> Vec<u8> {
        let mut content = strings(&[name, b"note"]);
        pad(&mut content);
        content.extend((codes.len() as u32).to_le_bytes());
        content.extend(codes.iter().flat_map(|c| c.to_le_bytes()));
        let head = (content.len() / 4) as u32 | u32::from(on) << 24;
        [&head.to_le_bytes()[..], &content].concat()
    }

    fn folder(only_one: bool, name: &[u8], items: &[Vec<u8>]) -> Vec<u8> {
        let head = items.len() as u32 | if only_one { 0x1100_0000 } else { 0x1000_0000 };
        let mut bytes = head.to_le_bytes().to_vec();
        bytes.extend(strings(&[name, b""]));
        pad(&mut bytes);
        bytes.extend(items.concat());
        bytes
    }

    fn game(count: u32, items: &[Vec<u8>]) -> Vec<u8> {
        let mut bytes = strings(&[b"Title"]);
        pad(&mut bytes);
        bytes.extend((count | 0xF000_0000).to_le_bytes());
        bytes.extend([0; 32]);
        bytes.extend(items.concat());
        bytes
    }

    /// Two loose cheats and two folders, seven items in all with a remark.
    fn sample() -> Vec<u8> {
        game(
            9,
            &[
                item(false, "Città".as_bytes(), &[0x0200_0000, 1]),
                folder(
                    true,
                    b"Lives",
                    &[
                        item(true, b"One", &[0x0200_0004, 1]),
                        item(true, b"Nine", &[0x0200_0004, 9]),
                    ],
                ),
                item(false, b"Remark", &[]),
                folder(
                    false,
                    b"Items",
                    &[
                        item(true, b"Odd", &[0xE200_0000, 4, 7]),
                        item(false, b"Caf\xE9", &[0x0200_0008, 1]),
                    ],
                ),
                item(false, b"Last", &[0x0200_000C, 1]),
            ],
        )
    }

    fn data_base(games: &[([u8; 8], &[u8])]) -> Vec<u8> {
        let mut bytes = MAGIC.to_vec();
        bytes.resize(INDEX as usize, 0);
        let mut position = (INDEX as usize + (games.len() + 1) * INDEX_ENTRY) as u64;
        for (key, section) in games {
            bytes.extend(key);
            bytes.extend(position.to_le_bytes());
            position += section.len() as u64;
        }
        bytes.extend([0; INDEX_ENTRY]);
        for (_, section) in games {
            bytes.extend(*section);
        }
        bytes
    }

    /// A card with a game, and its key in the index.
    fn card() -> (tempfile::TempDir, PathBuf, [u8; 8]) {
        let card = tempfile::tempdir().unwrap();
        let rom = card.path().join("a.nds");
        let bytes = synthetic_rom("T", "ABCD", "Title", 0);
        fs::write(&rom, &bytes).unwrap();
        let mut key = *b"ABCD\0\0\0\0";
        key[4..].copy_from_slice(&checksum(&bytes[..0x200]).to_le_bytes());
        (card, rom, key)
    }

    fn load(bytes: &[u8], card: &Path) -> io::Result<Option<Cheats>> {
        let file = card.join("usrcheat.dat");
        fs::write(&file, bytes).unwrap();
        Cheats::load(&file, &card.join("a.nds"))
    }

    fn id(cheats: &Cheats, name: &str) -> u32 {
        cheats.all().find(|c| c.name == name).unwrap().id
    }

    #[test]
    fn checksum_is_not_inverted() {
        // The usual check value of CRC-32 is 0xCBF43926.
        assert_eq!(checksum(b"123456789"), !0xCBF4_3926);
    }

    #[test]
    fn finds_the_database() {
        let card = tempfile::tempdir().unwrap();
        let root = card.path();
        let chosen = Path::new("mine/cheats.dat");
        assert_eq!(database(root, Some(chosen)), None);
        // From the last place to the first.
        for place in PLACES.map(Path::new).into_iter().rev() {
            let file = root.join(place);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(&file, "").unwrap();
            assert_eq!(database(root, None), Some(file.clone()));
            assert_eq!(database(root, Some(chosen)), Some(file), "it is gone");
        }
        let file = root.join(chosen);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(&file, "nonsense").unwrap();
        assert_eq!(database(root, Some(chosen)), Some(file.clone()));
        assert!(!is_database(&file) && !is_database(root));
        fs::write(&file, data_base(&[])).unwrap();
        assert!(is_database(&file));
    }

    #[test]
    fn keeps_what_the_server_sends() {
        let (card, rom, key) = card();
        let root = card.path();
        let name = name(&rom).unwrap();
        // As in the index, but as a number.
        let [a, b, c, d] = [key[4], key[5], key[6], key[7]];
        assert_eq!(name, format!("ABCD-{d:02X}{c:02X}{b:02X}{a:02X}"));
        let find = || find(root, None, &rom).unwrap();
        assert_eq!(find(), None);
        assert!(keep(root, &name, b"nonsense").is_err());
        assert_eq!(keep(root, &name, &game(0, &[])).unwrap(), None);
        assert_eq!(find(), None);
        let cheats = keep(root, &name, &sample()).unwrap().unwrap();
        assert_eq!(find(), Some((cheats.clone(), Source::Cloud)));

        // A database on the card comes first, if it has the game.
        let file = root.join(PLACES[0]);
        let mut other = key;
        other[7] ^= 1;
        let mine = game(1, &[item(false, b"Mine", &[1, 2])]);
        fs::write(&file, data_base(&[(other, &mine)])).unwrap();
        assert_eq!(find(), Some((cheats, Source::Cloud)));
        fs::write(&file, data_base(&[(key, &mine)])).unwrap();
        assert_eq!(find(), Some((parse(&mine).unwrap(), Source::Card)));
    }

    #[test]
    fn finds_the_right_game() {
        let (card, _, key) = card();
        let mut other = key;
        other[7] ^= 1;
        let decoy = game(1, &[item(false, b"Wrong", &[1, 2])]);
        let right = sample();
        for games in [
            vec![(other, &decoy[..]), (key, &right), (other, &decoy)],
            vec![(other, &decoy), (key, &right)],
        ] {
            let cheats = load(&data_base(&games), card.path()).unwrap().unwrap();
            assert_eq!(cheats, parse(&right).unwrap());
        }
        let absent = load(&data_base(&[(other, &decoy)]), card.path());
        assert_eq!(absent.unwrap(), None, "another version");
        assert_eq!(load(&data_base(&[]), card.path()).unwrap(), None);
    }

    #[test]
    fn reads_the_tree() {
        let cheats = parse(&sample()).unwrap();
        let shape: Vec<_> = cheats
            .entries
            .iter()
            .map(|entry| match entry {
                Entry::Folder(f) => (f.name.as_str(), f.only_one, f.cheats.len()),
                Entry::Cheat(c) => (c.name.as_str(), false, 0),
            })
            .collect();
        assert_eq!(
            shape,
            [
                ("Città", false, 0),
                ("Lives", true, 2),
                ("Items", false, 2),
                ("Last", false, 0),
            ]
        );
        let Entry::Cheat(first) = &cheats.entries[0] else {
            panic!()
        };
        assert_eq!(first.note, "note");
        assert_eq!(first.codes, [0x0200_0000, 1]);
        // Both are on in a folder that allows one.
        assert_eq!(
            cheats.enabled(),
            [id(&cheats, "One"), id(&cheats, "Odd")],
            "the first wins"
        );
        id(&cheats, "Café");
    }

    #[test]
    fn ids_last() {
        let cheats = parse(&sample()).unwrap();
        // Written in the settings of users: this value must stay.
        assert_eq!(id(&cheats, "Last"), 585_065_162);
        // The place in the database and the marks do not matter.
        let moved = game(1, &[item(true, b"Last", &[0x0200_000C, 1])]);
        assert_eq!(parse(&moved).unwrap().enabled(), [id(&cheats, "Last")]);

        let equal = vec![item(true, b"Same", &[1, 2]); 1000];
        let ids = parse(&game(1000, &equal)).unwrap().enabled();
        assert_eq!(ids.iter().collect::<HashSet<_>>().len(), 1000);
    }

    #[test]
    fn toggles() {
        let cheats = parse(&sample()).unwrap();
        let [one, nine, odd, last] = ["One", "Nine", "Odd", "Last"].map(|name| id(&cheats, name));
        let unknown = 12345;
        let selected = cheats.toggle(&[unknown, one, odd], nine);
        assert_eq!(selected, [unknown, odd, nine]);
        assert_eq!(cheats.toggle(&selected, nine), [unknown, odd]);
        assert_eq!(cheats.toggle(&[one], last), [one, last]);
        assert_eq!(cheats.toggle(&[one, odd], odd), [one]);
        assert_eq!(cheats.toggle(&[one], unknown), [one]);
        assert_eq!(cheats.toggle(&[one, unknown], unknown), [one]);
    }

    #[test]
    fn writes_for_nds_bootstrap() {
        let card = tempfile::tempdir().unwrap();
        let root = card.path();
        let output = root.join(OUTPUT);
        write(root, &[], MAX_LEN).unwrap();
        assert!(!output.exists());

        let cheats = parse(&sample()).unwrap();
        let codes = cheats.codes(&[id(&cheats, "Last"), id(&cheats, "Odd"), 5]);
        assert_eq!(codes, [0xE200_0000, 4, 7, 0, 0x0200_000C, 1]);
        write(root, &codes, MAX_LEN).unwrap();
        let bytes = fs::read(&output).unwrap();
        assert_eq!(bytes.len(), 28);
        assert_eq!(bytes[..4], [0, 0, 0, 0xE2]);
        assert_eq!(bytes[24..], [0, 0, 0, 0xCF]);

        write(root, &vec![0; MAX_LEN / 4 - 1], MAX_LEN).unwrap();
        assert_eq!(fs::metadata(&output).unwrap().len(), MAX_LEN as u64);
        let error = write(root, &vec![0; MAX_LEN / 4], MAX_LEN).unwrap_err();
        assert!(matches!(error, WriteError::TooLarge { len, .. } if len == MAX_LEN + 4));
        assert!(!output.exists(), "nothing is left of the previous game");

        write(root, &codes, MAX_LEN).unwrap();
        write(root, &[], MAX_LEN).unwrap();
        assert!(!output.exists());
    }

    #[test]
    fn survives_truncation() {
        let (card, _, key) = card();
        let section = sample();
        for len in 0..section.len() {
            assert_eq!(parse(&section[..len]), None, "{len}");
        }
        let whole = data_base(&[(key, &section)]);
        for len in (0..whole.len()).step_by(7) {
            // Without the index the game is just not there.
            let read = load(&whole[..len], card.path());
            assert!(!matches!(read, Ok(Some(_))), "{len}");
        }
        assert!(load(b"something else entirely", card.path()).is_err());
    }

    #[test]
    fn survives_hostile_files() {
        let (card, _, key) = card();
        let section = sample();
        // Any byte, changed to the values that hurt most.
        for at in 0..section.len() {
            for value in [0, 1, 0x7F, 0x80, 0xFF] {
                let mut bytes = section.clone();
                bytes[at] = value;
                if let Some(cheats) = parse(&bytes) {
                    let words = cheats.all().map(|c| c.codes.len()).sum::<usize>();
                    assert!(words * 4 <= section.len());
                }
            }
        }
        // Counts that nothing backs.
        assert_eq!(parse(&game(0x0FFF_FFFF, &[])), None);
        let mut endless = game(1, &[]);
        endless.extend(0x10FF_FFFF_u32.to_le_bytes());
        endless.extend([0; 400]);
        assert_eq!(parse(&endless), None);
        // A cheat that claims the codes after it.
        let mut greedy = item(false, b"Greedy", &[1, 2]);
        let at = greedy.len() - 12;
        greedy[at] = 0xFF;
        let after = item(false, b"After", &[3, 4]);
        let cheats = parse(&game(2, &[greedy, after])).unwrap();
        assert_eq!(cheats.all().count(), 1);
        id(&cheats, "After");

        let whole = data_base(&[(key, &section)]);
        for position in [1, 0x100, whole.len() as u64, u64::MAX, i64::MAX as u64] {
            let mut bytes = whole.clone();
            bytes[INDEX as usize + 8..][..8].copy_from_slice(&position.to_le_bytes());
            if let Ok(Some(cheats)) = load(&bytes, card.path()) {
                assert_eq!(cheats, Cheats::default(), "{position}");
            }
        }
        // An index without an end.
        let mut bytes = whole;
        bytes.truncate(INDEX as usize);
        bytes.resize(3 * 1024 * 1024, 1);
        assert_eq!(load(&bytes, card.path()).unwrap(), None);
        // A game that is not whole.
        fs::write(card.path().join("a.nds"), "short").unwrap();
        assert!(load(&bytes, card.path()).is_err());
    }

    #[test]
    fn shares_the_room_with_the_widescreen_patch() {
        let card = tempfile::tempdir().unwrap();
        let root = card.path();
        assert_eq!((room(root, false), room(root, true)), (0x4000, 0x2800));
        let folder = root.join("_nds/nds-bootstrap");
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("wideCheatData.bin"), [0; 0x100]).unwrap();
        assert_eq!(room(root, false), 0x3F00);
        fs::write(folder.join("wideCheatData.bin"), vec![0; 0x5000]).unwrap();
        assert_eq!(room(root, true), 0);
    }
}
