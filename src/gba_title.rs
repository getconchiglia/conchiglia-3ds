//! Turns a GBA game into a title that the console starts by itself, as it does with those of
//! its shop.
//!
//! The console has the hardware of the GBA inside, but the system only gives it to installed
//! titles that contain the game. So the launcher makes one for each, out of a template that
//! `assets/gba-title.sh` prepares: only the game, what tells the console how to run it, and
//! the hashes of all that are new. They are of the kind of those got with Download Play,
//! which the HOME menu does not show.

use std::io::{self, Read, Seek, SeekFrom, Write};

use serde::{Deserialize, Serialize};
use sha1::Sha1;
use sha2::{Digest, Sha256};

/// Its name in what the launcher carries.
pub const TEMPLATE: &str = "gba-title.cia";
/// The title in the template.
const MODEL: u64 = 0x0004_0000_0FA7_C300;
/// Ours are from here on, one every 0x100.
const FIRST: u64 = 0x0004_0001_0FB0_0000;
const COUNT: u64 = 0x800;

/// Large enough to read quickly, and small enough to show the progress.
pub const PIECE: usize = 512 * 1024;
const LARGEST: u64 = 32 << 20;
/// Places in the package: the list of what is in it, the content, and in the content the
/// files of the program.
const TMD: usize = 0x2F00;
const NCCH: usize = 0x3900;
const EXEFS: usize = 0xA00;
/// And in the list, the place of each hash that depends on the ones after it.
const RECORDS: usize = 0xC4;
const CONTENT: usize = RECORDS + 0x900;

/// The title for a game, always the same one. The others are for when that is taken.
pub fn title_for(game: &str, other: u64) -> u64 {
    // FNV-1a.
    let hash = game.bytes().fold(0xCBF2_9CE4_8422_2325, |hash: u64, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01B3)
    });
    FIRST + (hash ^ hash >> 32).wrapping_add(other) % COUNT * 0x100
}

/// Whether the launcher has made this title.
pub fn is_ours(title: u64) -> bool {
    (FIRST..FIRST + COUNT * 0x100).contains(&title)
}

/// The kind of memory for the saves, as the console calls it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct SaveKind(u8);

impl SaveKind {
    const NONE: Self = Self(0xF);

    pub fn len(self) -> usize {
        match self.0 {
            0 | 1 => 512,
            2 | 3 => 8 << 10,
            4..=9 => 64 << 10,
            0xA..=0xD => 128 << 10,
            0xE => 32 << 10,
            _ => 0,
        }
    }

    pub fn is_empty(self) -> bool {
        self.len() == 0
    }

    /// Room for two saves with their headers, and never less than this. The console does not
    /// keep the save if there is any other.
    pub fn room(self) -> u32 {
        (2 * (0x200 + self.len() as u32)).max(0x30000)
    }

    fn timings(self) -> [u32; 4] {
        match self.0 {
            2 | 3 | 0xA..=0xD => [0x17D43E, 0x26206, 0x86, 0x2DD13],
            _ => [0x27C886, 0x8CE35, 0x184, 0x31170],
        }
    }
}

/// What every title is made from.
pub struct Kit {
    template: Vec<u8>,
    /// What tells it from that of another version of the launcher.
    mark: [u8; 8],
    /// What each game saves with, as open_agb_firm lists it.
    games: Vec<u8>,
}

impl Kit {
    /// `None` if the template is not the one we know.
    pub fn new(template: Vec<u8>, games: Vec<u8>) -> Option<Self> {
        let content = word(template.get(..0x20)?, 0x18);
        let is_whole = template.len() >= NCCH + content && content > EXEFS + 0x200;
        let is_content = template.get(NCCH + 0x100..)?.starts_with(b"NCCH");
        let mut headers = template.get(..NCCH + EXEFS)?.to_vec();
        let is_known = rename(&mut headers, FIRST) == (5, 2);
        // The rest of the package is another every time that it is made.
        let mark = *Sha256::digest(&template[NCCH..]).first_chunk()?;
        (is_whole && is_content && is_known).then_some(Self {
            template,
            mark,
            games,
        })
    }

    /// Whether these are good for the titles made now.
    pub fn knows(&self, prints: &Prints) -> bool {
        prints.kit == self.mark
    }

    fn entries(&self) -> impl Iterator<Item = &[u8; 28]> {
        self.games.as_chunks().0.iter()
    }

    fn kind_of(entry: &[u8; 28]) -> SaveKind {
        SaveKind(entry[24] & 0xF)
    }

    fn by_code(&self, code: [u8; 4]) -> ByCode {
        let same = self.entries().filter(|e| e[20..24] == code);
        let mut kinds = same.map(Self::kind_of);
        match kinds.next() {
            None => ByCode::Unknown,
            Some(kind) if kinds.all(|k| k == kind) => ByCode::One(kind),
            Some(kind) => ByCode::Several(kind),
        }
    }

    fn by_hash(&self, sha1: &[u8]) -> Option<SaveKind> {
        self.entries().find(|e| e[..20] == *sha1).map(Self::kind_of)
    }
}

#[derive(Clone, Copy)]
enum ByCode {
    One(SaveKind),
    /// The versions of the game differ. This is that of the first.
    Several(SaveKind),
    Unknown,
}

fn invalid(what: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, what)
}

fn put(place: &mut [u8], at: usize, what: &[u8]) {
    place[at..at + what.len()].copy_from_slice(what);
}

fn word(from: &[u8], at: usize) -> usize {
    u32::from_le_bytes(from[at..at + 4].try_into().expect("four bytes")) as usize
}

/// Puts `new` wherever `old` is, and tells how many times.
fn swap(place: &mut [u8], old: [u8; 8], new: [u8; 8]) -> usize {
    let mut found = 0;
    for at in 0..=place.len() - old.len() {
        if place[at..].starts_with(&old) {
            put(place, at, &new);
            found += 1;
        }
    }
    found
}

/// Changes which title a package is of. Its hashes then have to be made again.
fn rename(headers: &mut [u8], title: u64) -> (usize, usize) {
    (
        swap(headers, MODEL.to_le_bytes(), title.to_le_bytes()),
        swap(headers, MODEL.to_be_bytes(), title.to_be_bytes()),
    )
}

/// How the console has to run the game. It goes after it, since it looks at the end.
fn footer(rom_len: u32, save: SaveKind) -> Vec<u8> {
    let mut end = Vec::with_capacity(0x360);
    let mut word = |n: u32| end.extend(n.to_le_bytes());
    word(0);
    word(rom_len);
    word(save.0.into());
    word(0xFFFF);
    save.timings().into_iter().for_each(&mut word);
    // No trails, and the colors as they are.
    word(0xFF);
    end.extend((0..=255).flat_map(|n: u8| [n; 3]));
    end.resize(0x330, 0);
    for n in [0, 0, rom_len, 0, 1, rom_len, 0x324, 0] {
        end.extend(n.to_le_bytes());
    }
    end.extend(b".CAA");
    for n in [1, rom_len + 0x330, 2 << 4] {
        end.extend(n.to_le_bytes());
    }
    end
}

/// What takes reading all of a game to know. It stays the same as long as neither the game
/// nor its title change.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Prints {
    pub title: u64,
    pub save: SaveKind,
    /// Which [`Kit`] it was for.
    kit: [u8; 8],
    code: [u8; 4],
    /// The hash of the program, which is the game and its footer.
    program: [u8; 32],
    /// And that of the whole content.
    content: [u8; 32],
}

/// Reads a game, a piece at a time. Twice, since what comes first depends on all of it.
pub struct Reading<R> {
    rom: R,
    len: u64,
    done: u64,
    prints: Prints,
    sha: Sha256,
    sha1: Option<Sha1>,
    by_code: ByCode,
    marks: Option<Marks>,
    piece: Vec<u8>,
}

impl<R: Read + Seek> Reading<R> {
    pub fn new(mut rom: R, title: u64) -> io::Result<Self> {
        let len = rom.seek(SeekFrom::End(0))?;
        if !(0xC0..=LARGEST).contains(&len) {
            return Err(invalid("the size is not that of a GBA game"));
        }
        rom.rewind()?;
        Ok(Self {
            rom,
            len,
            done: 0,
            prints: Prints {
                title,
                save: SaveKind::NONE,
                kit: [0; 8],
                code: [0; 4],
                program: [0; 32],
                content: [0; 32],
            },
            sha: Sha256::new(),
            sha1: None,
            by_code: ByCode::Unknown,
            marks: None,
            piece: Vec::new(),
        })
    }

    /// The one it is for.
    pub fn title(&self) -> u64 {
        self.prints.title
    }

    /// How much has been read, and how much there is to read in all.
    pub fn progress(&self) -> (u64, u64) {
        (self.done, 2 * self.len)
    }

    /// Reads up to `size` bytes. The answer comes with the last of them.
    pub fn step(&mut self, kit: &Kit, size: usize) -> io::Result<Option<Prints>> {
        let at = self.done % self.len;
        let now = (self.len - at).min(size as u64) as usize;
        self.piece.resize(now, 0);
        self.rom.read_exact(&mut self.piece)?;
        if self.done == 0 {
            self.begin(kit)?;
        }
        if self.done < self.len {
            if let Some(sha1) = &mut self.sha1 {
                sha1::Digest::update(sha1, &self.piece);
            }
            if let Some(marks) = &mut self.marks {
                marks.look(&self.piece);
            }
        }
        self.sha.update(&self.piece);
        self.done += now as u64;
        if self.done == self.len {
            self.rom.rewind()?;
            self.turn(kit);
        } else if self.done == 2 * self.len {
            let (_, padding) = Plan::around(kit, self.len, &self.prints);
            self.sha.update(&padding);
            self.prints.content = self.sha.finalize_reset().into();
            return Ok(Some(self.prints.clone()));
        }
        Ok(None)
    }

    /// Looks at the beginning of the game.
    fn begin(&mut self, kit: &Kit) -> io::Result<()> {
        let head = self.piece.get(..0xC0);
        let head = head.ok_or_else(|| invalid("the pieces are too small"))?;
        let sum = head[0xA0..0xBD].iter();
        let sum = sum.fold(0x19, |sum: u8, byte| sum.wrapping_add(*byte));
        if head[0xB2] != 0x96 || head[0xBD] != sum.wrapping_neg() {
            return Err(invalid("it does not begin like a GBA game"));
        }
        let code = head[0xAC..0xB0].try_into().expect("four bytes");
        self.by_code = kit.by_code(code);
        match self.by_code {
            ByCode::One(_) => {}
            ByCode::Several(_) => self.sha1 = Some(sha1::Digest::new()),
            ByCode::Unknown => self.marks = Some(Marks::default()),
        }
        // It becomes a part of the name of the title, which only has these.
        let plain = |c: u8| if c.is_ascii_alphanumeric() { c } else { b'0' };
        self.prints.code = code.map(plain);
        self.prints.kit = kit.mark;
        Ok(())
    }

    /// Between the first time and the second.
    fn turn(&mut self, kit: &Kit) {
        let is_large = self.len > LARGEST / 2;
        self.prints.save = match (self.by_code, self.sha1.take(), self.marks.take()) {
            (ByCode::One(kind), ..) => kind,
            (ByCode::Several(kind), Some(sha1), _) => {
                kit.by_hash(&sha1::Digest::finalize(sha1)).unwrap_or(kind)
            }
            (_, _, marks) => marks.map_or(SaveKind::NONE, |marks| marks.kind(is_large)),
        };
        self.sha.update(program_end(self.len, self.prints.save));
        self.prints.program = self.sha.finalize_reset().into();
        let (plan, _) = Plan::around(kit, self.len, &self.prints);
        self.sha.update(&plan.before[NCCH..]);
    }
}

/// What the libraries that games save with write in them.
#[derive(Default)]
struct Marks {
    /// The end of the last piece, where one may begin.
    rest: Vec<u8>,
    found: Option<SaveKind>,
}

impl Marks {
    /// They begin where a number would, and none is longer than this.
    const STEP: usize = 4;
    const LONGEST: usize = 16;

    fn look(&mut self, piece: &[u8]) {
        if self.found.is_some() {
            return;
        }
        self.rest.extend(&piece[..piece.len().min(Self::LONGEST)]);
        self.found = Self::find(&self.rest).or_else(|| Self::find(piece));
        let from = piece
            .len()
            .saturating_sub(Self::LONGEST)
            .next_multiple_of(4);
        self.rest = piece.get(from..).unwrap_or_default().to_vec();
    }

    fn find(text: &[u8]) -> Option<SaveKind> {
        let places = (0..text.len()).step_by(Self::STEP).map(|at| &text[at..]);
        places
            .filter(|text| matches!(text[0], b'E' | b'F' | b'S'))
            .find_map(Self::read)
    }

    fn read(text: &[u8]) -> Option<SaveKind> {
        if let Some(version) = text.strip_prefix(b"EEPROM_V") {
            // Two versions are in games with the larger of the two sizes.
            let version = version.get(..3)?;
            return Some(SaveKind(if matches!(version, b"121" | b"124") {
                2
            } else {
                0
            }));
        }
        // Whether they also have a clock is not written. It does no harm.
        let kinds: [(&[u8], u8); 5] = [
            (b"FLASH1M_V", 0xA),
            (b"FLASH512_V", 8),
            (b"FLASH_V", 8),
            (b"SRAM_V", 0xE),
            (b"SRAM_F_V", 0xE),
        ];
        let found = kinds.iter().find(|(mark, _)| text.starts_with(mark));
        found.map(|(_, kind)| SaveKind(*kind))
    }

    fn kind(self, is_large: bool) -> SaveKind {
        match self.found {
            // Where this memory is depends on how much room the game leaves.
            Some(SaveKind(kind @ (0 | 2))) if is_large => SaveKind(kind + 1),
            found => found.unwrap_or(SaveKind::NONE),
        }
    }
}

/// What comes after a game: its footer, where a multiple of 16 begins.
fn program_end(len: u64, save: SaveKind) -> Vec<u8> {
    let whole = len.next_multiple_of(16);
    let mut end = vec![0; (whole - len) as usize];
    end.extend(footer(whole as u32, save));
    end
}

/// The package of the title, without the game itself.
#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    before: Vec<u8>,
    after: Vec<u8>,
    rom_len: u64,
}

impl Plan {
    pub fn new(kit: &Kit, rom_len: u64, prints: &Prints) -> Self {
        let (mut plan, _) = Self::around(kit, rom_len, prints);
        let tmd = &mut plan.before[TMD..];
        put(tmd, CONTENT + 0x10, &prints.content);
        let sha = Sha256::digest(&tmd[CONTENT..][..0x30]);
        put(tmd, RECORDS + 4, &sha);
        let sha = Sha256::digest(&tmd[RECORDS..][..0x900]);
        put(tmd, 0xA4, &sha);
        plan
    }

    /// Everything but the hash of the content. Also returns the part of the content that
    /// comes after the game.
    fn around(kit: &Kit, len: u64, prints: &Prints) -> (Self, Vec<u8>) {
        let save = prints.save;
        let (ncch, meta) = kit.template[NCCH..].split_at(word(&kit.template, 0x18));
        let exefs = &ncch[EXEFS..];
        let mut before = kit.template[..NCCH + EXEFS + 0x200].to_vec();
        rename(&mut before, prints.title);
        let mut after = program_end(len, save);
        // Where something is among the files of the program.
        let place = |after: &[u8]| len as usize + after.len();
        let head = NCCH + EXEFS;
        let program_len = place(&after) as u32;
        put(&mut before, head + 12, &program_len.to_le_bytes());
        put(&mut before, head + 0x200 - 0x20, &prints.program);
        for at in (16..0xA0).step_by(16) {
            let (from, size) = (word(exefs, at + 8), word(exefs, at + 12));
            if size == 0 {
                break;
            }
            after.resize(after.len() + place(&after).wrapping_neg() % 0x200, 0);
            let start = place(&after) as u32;
            put(&mut before, head + at + 8, &start.to_le_bytes());
            after.extend(&exefs[0x200 + from..][..size]);
        }
        after.resize(after.len() + place(&after).wrapping_neg() % 0x200, 0);
        let exefs_len = 0x200 + place(&after);
        let romfs = EXEFS + exefs_len;
        after.resize(after.len() + romfs.wrapping_neg() % 0x1000, 0);
        let romfs = romfs.next_multiple_of(0x1000);
        after.extend(&ncch[word(ncch, 0x1B0) * 0x200..]);
        let content_end = after.clone();
        let new = EXEFS + 0x200 + place(&after);
        after.extend(meta);

        let units = |n: usize| ((n / 0x200) as u32).to_le_bytes();
        let n = &mut before[NCCH..];
        put(n, 0x104, &units(new));
        put(n, 0x150 + 6, &prints.code);
        put(n, 0x1A4, &units(exefs_len));
        put(n, 0x1B0, &units(romfs));
        put(n, 0x200 + 0x1C0, &save.room().to_le_bytes());
        let sha = Sha256::digest(&n[0x200..0x600]);
        put(n, 0x160, &sha);
        let sha = Sha256::digest(&n[EXEFS..EXEFS + 0x200]);
        put(n, 0x1C0, &sha);
        put(&mut before, 0x18, &(new as u64).to_le_bytes());
        put(&mut before, TMD + 0x5A, &save.room().to_le_bytes());
        let len_at = TMD + CONTENT + 8;
        put(&mut before, len_at, &(new as u64).to_be_bytes());
        let plan = Self {
            before,
            after,
            rom_len: len,
        };
        (plan, content_end)
    }

    /// The size of the package.
    pub fn len(&self) -> u64 {
        self.before.len() as u64 + self.rom_len + self.after.len() as u64
    }

    pub fn is_empty(&self) -> bool {
        false
    }

    /// `go_on` gets how much of the game is there. Returns whether all of it is: `go_on` may
    /// also stop it.
    pub fn write(
        &self,
        mut rom: impl Read,
        mut package: impl Write,
        mut go_on: impl FnMut(u64) -> bool,
    ) -> io::Result<bool> {
        package.write_all(&self.before)?;
        let mut piece = vec![0; PIECE];
        let mut done = 0;
        while done < self.rom_len {
            let now = (self.rom_len - done).min(PIECE as u64) as usize;
            rom.read_exact(&mut piece[..now])?;
            package.write_all(&piece[..now])?;
            done += now as u64;
            if !go_on(done) {
                return Ok(false);
            }
        }
        package.write_all(&self.after)?;
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use super::*;

    /// With everything where makerom puts it, but nothing that matters inside.
    fn template() -> Vec<u8> {
        let mut t: Vec<u8> = (0..NCCH + 0x3000 + 0x40).map(|n| (n % 251) as u8).collect();
        put(&mut t, 0x18, &0x3000_u64.to_le_bytes());
        for at in [0x100, 0x108, 0x3C0, 0x400, 0x800] {
            put(&mut t, NCCH + at + 0x20, &MODEL.to_le_bytes());
        }
        for at in [0x2C1C, 0x2F4C] {
            put(&mut t, at, &MODEL.to_be_bytes());
        }
        let n = &mut t[NCCH..];
        put(n, 0x100, b"NCCH");
        put(n, 0x1B0, &(0x2000_u32 / 0x200).to_le_bytes());
        n[EXEFS..EXEFS + 0x200].fill(0);
        put(n, EXEFS, b".code");
        put(n, EXEFS + 12, &0x300_u32.to_le_bytes());
        put(n, EXEFS + 16, b"logo");
        put(n, EXEFS + 24, &0x400_u32.to_le_bytes());
        put(n, EXEFS + 28, &0x700_u32.to_le_bytes());
        t
    }

    fn list(games: &[(&[u8], [u8; 4], u8)]) -> Vec<u8> {
        let entry = |(rom, code, kind): &(&[u8], [u8; 4], u8)| {
            let sha1 = <Sha1 as sha1::Digest>::digest(rom);
            [&sha1[..], code, &[*kind, 0, 0, 0]].concat()
        };
        games.iter().flat_map(entry).collect()
    }

    fn rom(code: [u8; 4], len: usize) -> Vec<u8> {
        let mut rom: Vec<u8> = (0..len).map(|n| (n * 7 % 253) as u8).collect();
        put(&mut rom, 0xAC, &code);
        rom[0xB2] = 0x96;
        let sum = rom[0xA0..0xBD]
            .iter()
            .fold(0x19, |sum: u8, byte| sum.wrapping_add(*byte));
        rom[0xBD] = sum.wrapping_neg();
        rom
    }

    fn prints(kit: &Kit, rom: &[u8], size: usize) -> Prints {
        let mut reading = Reading::new(Cursor::new(rom), title_for("a", 0)).unwrap();
        loop {
            if let Some(prints) = reading.step(kit, size).unwrap() {
                assert_eq!(
                    reading.progress(),
                    (2 * rom.len() as u64, 2 * rom.len() as u64)
                );
                return prints;
            }
        }
    }

    fn package(kit: &Kit, rom: &[u8], prints: &Prints) -> Vec<u8> {
        let plan = Plan::new(kit, rom.len() as u64, prints);
        let mut package = Vec::new();
        assert!(plan.write(rom, &mut package, |_| true).unwrap());
        assert_eq!(package.len() as u64, plan.len());
        package
    }

    /// Checks all that the console would, without the code above.
    fn check(package: &[u8], title: u64, game: &[u8], room: u32) {
        let sha = |bytes: &[u8]| Sha256::digest(bytes).to_vec();
        let len = word(package, 0x18);
        let (tmd, ncch) = (&package[TMD..], &package[NCCH..NCCH + len]);
        assert_eq!(tmd[0x4C..0x54], title.to_be_bytes());
        assert_eq!(word(tmd, 0x5A), room as usize);
        assert_eq!(tmd[0xA4..0xC4], sha(&tmd[0xC4..0x9C4]));
        assert_eq!(tmd[0xC8..0xE8], sha(&tmd[0x9C4..0x9F4]));
        assert_eq!(tmd[0x9CC..0x9D4], (len as u64).to_be_bytes());
        assert_eq!(tmd[0x9D4..0x9F4], sha(ncch));
        assert_eq!(word(ncch, 0x104) * 0x200, len);
        assert_eq!(ncch[0x160..0x180], sha(&ncch[0x200..0x600]));
        assert_eq!(ncch[0x1C0..0x1E0], sha(&ncch[EXEFS..EXEFS + 0x200]));
        assert_eq!(word(ncch, 0x3C0), room as usize);
        let model = MODEL.to_le_bytes();
        assert!(!package.windows(8).any(|w| w == model));
        let files = &ncch[EXEFS..];
        let file = |n: usize| {
            let (from, size) = (word(files, 16 * n + 8), word(files, 16 * n + 12));
            (from, &files[0x200 + from..][..size])
        };
        let (from, program) = file(0);
        assert_eq!((from, &program[..game.len()]), (0, game));
        assert_eq!(files[0x1E0..0x200], sha(program));
        assert_eq!(program.len(), game.len().next_multiple_of(16) + 0x360);
        let end = &program[program.len() - 16..];
        assert_eq!(
            (&end[..4], word(end, 8)),
            (&b".CAA"[..], program.len() - 0x30)
        );
        let (from, logo) = file(1);
        assert_eq!((from % 0x200, logo.len()), (0, 0x700));
        let old = &template()[NCCH + EXEFS + 0x600..][..0x700];
        assert_eq!(logo, old);
        let romfs = word(ncch, 0x1B0) * 0x200;
        assert_eq!((romfs % 0x1000, len - romfs), (0, 0x1000));
        assert_eq!(ncch[romfs..], template()[NCCH + 0x2000..NCCH + 0x3000]);
        assert_eq!(package[NCCH + len..], template()[NCCH + 0x3000..]);
    }

    #[test]
    fn makes_what_the_console_checks() {
        let game = rom(*b"ABCE", 5000);
        let kit = Kit::new(template(), list(&[(b"x", *b"ABCE", 0xE)])).unwrap();
        let found = prints(&kit, &game, 0x1000);
        assert_eq!(found.save.len(), 32 << 10);
        // However it is read.
        assert_eq!(prints(&kit, &game, PIECE), found);
        let text = serde_json::to_string(&found).unwrap();
        assert_eq!(serde_json::from_str::<Prints>(&text).unwrap(), found);
        let made = package(&kit, &game, &found);
        check(&made, found.title, &game, 0x30000);
        // Another size of the saves, and a game that ends where a number does.
        let game = rom(*b"ZZZE", 8192);
        let kit = Kit::new(template(), list(&[(b"x", *b"ZZZE", 0xB)])).unwrap();
        let found = prints(&kit, &game, 0x1000);
        check(&package(&kit, &game, &found), found.title, &game, 0x40400);
    }

    #[test]
    fn knows_how_games_save() {
        let (first, second) = (rom(*b"ABCE", 3000), rom(*b"ABCE", 3001));
        let games = list(&[(&first, *b"ABCE", 0xE), (&second, *b"ABCE", 2)]);
        let kit = Kit::new(template(), games).unwrap();
        let kind = |rom: &[u8]| prints(&kit, rom, 0x400).save;
        assert_eq!((kind(&first), kind(&second)), (SaveKind(0xE), SaveKind(2)));
        assert_eq!(kind(&rom(*b"ABCE", 3002)), SaveKind(0xE));
        // Not in the list, so it depends on what is written in it.
        for (mark, at, expected) in [
            ("EEPROM_V124", 0x200, 2),
            ("EEPROM_V126", 0x204, 0),
            // From one piece to the next.
            ("FLASH1M_V103", 0x400 - 4, 0xA),
            ("FLASH512_V131", 0x800 - 8, 8),
            ("FLASH_V126", 0x800, 8),
            ("SRAM_V113", 0xBF8, 0xE),
            ("SRAM_F_V102", 0xB00, 0xE),
            ("SRAM_V113", 0x301, 0xF),
            ("Something", 0x300, 0xF),
        ] {
            let mut game = rom(*b"QQQE", 3072);
            put(&mut game, at, &mark.as_bytes()[..mark.len().min(3072 - at)]);
            assert_eq!(kind(&game), SaveKind(expected), "{mark} at {at:#x}");
        }
        let mark = |found| Marks {
            found: Some(SaveKind(found)),
            ..Default::default()
        };
        assert_eq!(mark(2).kind(true), SaveKind(3));
        assert_eq!(mark(8).kind(true), SaveKind(8));
    }

    #[test]
    fn refuses_what_is_not_a_game() {
        let kit = Kit::new(template(), Vec::new()).unwrap();
        assert!(Reading::new(Cursor::new([0; 0xBF]), 1).is_err());
        let mut damaged = rom(*b"ABCE", 3000);
        damaged[0xA3] ^= 1;
        for game in [damaged, vec![0; 3000]] {
            let mut reading = Reading::new(Cursor::new(game), 1).unwrap();
            assert!(reading.step(&kit, PIECE).is_err());
        }
        // Nor what is not our template.
        let mut other = template();
        other[NCCH + 0x120] ^= 1;
        assert!(Kit::new(other, Vec::new()).is_none());
        assert!(Kit::new(template()[..NCCH].to_vec(), Vec::new()).is_none());
        assert!(Kit::new(Vec::new(), Vec::new()).is_none());
    }

    #[test]
    fn can_be_stopped() {
        let game = rom(*b"ABCE", PIECE + 5);
        let kit = Kit::new(template(), Vec::new()).unwrap();
        let found = prints(&kit, &game, PIECE);
        let plan = Plan::new(&kit, game.len() as u64, &found);
        let mut seen = Vec::new();
        let go_on = |done| {
            seen.push(done);
            false
        };
        assert!(!plan.write(&*game, io::sink(), go_on).unwrap());
        assert_eq!(seen, [PIECE as u64]);
        // The card may be full, or the game shorter than before.
        let mut full = [0; 100];
        assert!(plan.write(&*game, &mut full[..], |_| true).is_err());
        assert!(plan.write(&game[..PIECE], io::sink(), |_| true).is_err());
    }

    #[test]
    fn each_game_has_its_title() {
        let title = title_for("sdmc:/a.gba", 0);
        assert_eq!(title, title_for("sdmc:/a.gba", 0));
        assert_ne!(title, title_for("sdmc:/b.gba", 0));
        for other in 1..5000 {
            let another = title_for("sdmc:/a.gba", other);
            assert!(is_ours(another) && another.trailing_zeros() >= 8);
            assert_eq!(another == title, other % COUNT == 0);
        }
        assert!(!is_ours(MODEL) && !is_ours(FIRST + COUNT * 0x100));
    }
}
