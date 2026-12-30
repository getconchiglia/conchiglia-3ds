//! Starts a GBA game with open_agb_firm.
//!
//! A 3DS has the hardware of the GBA inside, and open_agb_firm runs the games on it. It
//! takes the place of the whole system, so that no application can open it: the console has
//! to restart. Luma3DS opens it if a button is held in the meantime, and it finds which game
//! to run in a file that we have written before.

use std::collections::BTreeSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use conchiglia_core::library::stem;
use conchiglia_core::store::write_atomic;

/// The one that the launcher carries.
pub const VERSION: &str = "beta 2024-12-24";

/// What the launcher carries: the program, and its list of the kind of save of each game.
pub const FIRM: &str = "open_agb_firm.firm";
pub const DATABASE: &str = "gba_db.bin";

const PAYLOADS: &str = "luma/payloads";
const FOLDER: &str = "3ds/open_agb_firm";
const SETTINGS: &str = "3ds/open_agb_firm/config.ini";
/// The game to run is on the first line. If this file is missing, it asks for one.
pub const REQUEST: &str = "3ds/open_agb_firm/autoboot.txt";
/// On the second line, which open_agb_firm does not read: the file is ours.
const MARK: &str = "conchiglia";
/// It has room for 511 bytes of path, and for 253 of name. It adds something to both.
const PATH_MAX: usize = 480;
const NAME_MAX: usize = 250;

/// Held while the console starts, it makes Luma3DS open what begins with its letter in
/// `luma/payloads`. B would do too, but it is the one that cancels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    X,
    Y,
}

impl Button {
    const ALL: [Self; 2] = [Self::X, Self::Y];

    pub fn name(self) -> &'static str {
        match self {
            Self::X => "X",
            Self::Y => "Y",
        }
    }

    fn prefix(self) -> &'static str {
        match self {
            Self::X => "x_",
            Self::Y => "y_",
        }
    }
}

/// Whether open_agb_firm is there, and which button opens it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Presence {
    Installed(Button),
    /// It can be installed for this one.
    Missing(Button),
    /// The buttons already open other programs.
    NoRoom,
}

/// A copy that the user has put there is as good as ours, whatever its version.
pub fn look(root: &Path) -> io::Result<Presence> {
    let names = match fs::read_dir(root.join(PAYLOADS)) {
        Ok(entries) => entries
            .map(|entry| Ok(entry?.file_name().to_string_lossy().to_lowercase()))
            .collect::<io::Result<Vec<_>>>()?,
        Err(error) if error.kind() == io::ErrorKind::NotFound => Vec::new(),
        Err(error) => return Err(error),
    };
    let mut free = None;
    for button in Button::ALL {
        let opened = |name: &&String| name.starts_with(button.prefix()) && name.ends_with(".firm");
        let mut opened = names.iter().filter(opened).peekable();
        if opened.peek().is_none() {
            free = free.or(Some(button));
        } else if opened.all(|name| name.contains("open_agb_firm")) {
            // With another one beside it, there is no telling which of them opens.
            return Ok(Presence::Installed(button));
        }
    }
    Ok(free.map_or(Presence::NoRoom, Presence::Missing))
}

/// Puts open_agb_firm on the card. It makes the rest of what it needs by itself.
pub fn install(root: &Path, button: Button, firm: &[u8], database: &[u8]) -> io::Result<()> {
    let list = root.join(FOLDER).join(DATABASE);
    if !list.exists() {
        write(&list, database)?;
    }
    // Last, since this is what `look` looks for.
    let name = format!("{}{FIRM}", button.prefix());
    write(&root.join(PAYLOADS).join(name), firm)
}

/// Puts `firm` back in place of a modified copy, which a trial version of the launcher has
/// installed. The copies of others stay.
pub fn mend(root: &Path, button: Button, firm: &[u8]) -> io::Result<()> {
    const MARK: &[u8] = b"modified by Conchiglia 3DS (";
    for entry in fs::read_dir(root.join(PAYLOADS))? {
        let file = entry?.path();
        let name = file.file_name().unwrap_or_default().to_string_lossy();
        if name.to_lowercase().starts_with(button.prefix())
            && name.to_lowercase().ends_with(".firm")
            && fs::read(&file)?
                .windows(MARK.len())
                .any(|part| part == MARK)
        {
            write(&file, firm)?;
        }
    }
    Ok(())
}

/// Reads it again too: the console would stop while it starts if this were damaged.
fn write(file: &Path, content: &[u8]) -> io::Result<()> {
    write_atomic(file, content)?;
    if fs::read(file)? == content {
        return Ok(());
    }
    let _ = fs::remove_file(file);
    let name = file.file_name().unwrap_or_default().to_string_lossy();
    Err(invalid(format!("{name} was damaged by the SD card")))
}

/// Makes open_agb_firm run `rom` when it opens, until [`forget`]. `root` is the SD card.
/// The error is of the kind `AlreadyExists` if somebody else has chosen a game.
pub fn prepare(root: &Path, rom: &Path) -> io::Result<()> {
    let path = rom.strip_prefix(root).ok().and_then(Path::to_str);
    let path = path.ok_or_else(|| invalid("not on the SD card".into()))?;
    let name = rom.file_name().unwrap_or_default();
    if path.len() > PATH_MAX || name.len() > NAME_MAX {
        return Err(invalid("the name of the file is too long".into()));
    }
    let request = root.join(REQUEST);
    if request.exists() && !is_ours(&request) {
        return Err(io::ErrorKind::AlreadyExists.into());
    }
    write(&request, format!("sdmc:/{path}\n{MARK}\n").as_bytes())
}

/// Withdraws what [`prepare`] has asked. Without this, open_agb_firm would run that game
/// even when the user opens it for another.
pub fn forget(root: &Path) -> io::Result<()> {
    let request = root.join(REQUEST);
    if is_ours(&request) {
        fs::remove_file(request)?;
    }
    Ok(())
}

fn is_ours(request: &Path) -> bool {
    fs::read_to_string(request).is_ok_and(|text| text.lines().nth(1) == Some(MARK))
}

/// Where open_agb_firm keeps the saves.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Saves {
    /// All together, by the name of the game. `None` if they are beside each game, which can
    /// be chosen in its settings.
    folder: Option<PathBuf>,
    /// It has slots of its own, which are chosen there too. Those of Conchiglia are others,
    /// and take the place of the one that it uses.
    slot: u8,
    /// The names of the games that have settings of their own, if the folder tells.
    own: BTreeSet<String>,
}

impl Saves {
    pub fn find(root: &Path) -> Self {
        let settings = Settings::read(&root.join(SETTINGS));
        let mut saves = Self {
            folder: None,
            slot: settings.slot.unwrap_or(0),
            own: BTreeSet::new(),
        };
        if !settings.beside {
            let folder = root.join(FOLDER).join("saves");
            let entries = fs::read_dir(&folder).into_iter().flatten().flatten();
            let paths = entries.map(|entry| entry.path());
            let own =
                paths.filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("ini")));
            saves.own = own.map(|p| stem(&p).to_lowercase()).collect();
            saves.folder = Some(folder);
        }
        saves
    }

    /// `None` if they are beside each game.
    pub fn folder(&self) -> Option<&Path> {
        self.folder.as_deref()
    }

    pub fn of(&self, rom: &Path) -> PathBuf {
        let mut slot = self.slot;
        let base = match &self.folder {
            Some(folder) => folder.join(rom.file_name().unwrap_or_default()),
            None => rom.to_owned(),
        };
        if self.folder.is_none() || self.own.contains(&stem(rom).to_lowercase()) {
            slot = Settings::read(&base.with_extension("ini"))
                .slot
                .unwrap_or(slot);
        }
        match slot {
            0 => base.with_extension("sav"),
            slot => base.with_extension(format!("{slot}.sav")),
        }
    }
}

/// What matters to us in the settings of open_agb_firm, or in those for a single game.
#[derive(Default)]
struct Settings {
    beside: bool,
    slot: Option<u8>,
}

impl Settings {
    fn read(file: &Path) -> Self {
        let text = fs::read(file).unwrap_or_default();
        Self::parse(&String::from_utf8_lossy(&text))
    }

    fn parse(text: &str) -> Self {
        let mut settings = Self::default();
        let mut section = "";
        for line in text.lines().map(str::trim) {
            if let Some(name) = line.strip_prefix('[') {
                section = name.trim_end_matches(']');
            } else if let Some((key, value)) = line.split_once('=') {
                // What follows a semicolon is a comment.
                let value = value.split(';').next().unwrap_or_default().trim();
                match (section, key.trim()) {
                    ("general", "useSavesFolder") => settings.beside = value != "true",
                    ("game", "saveSlot") => settings.slot = value.parse().ok().filter(|s| *s < 10),
                    _ => {}
                }
            }
        }
        settings
    }
}

fn invalid(problem: String) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, problem)
}

#[cfg(test)]
mod tests {
    use super::*;

    const X_FIRM: &str = "luma/payloads/x_open_agb_firm.firm";

    #[test]
    fn the_version_shown_is_the_one_in_the_package() {
        let script = include_str!("../assets/openagb.sh");
        let version = VERSION.replace(' ', "_");
        assert!(script.contains(&format!("\nversion={version}\n")));
    }

    fn card(files: &[(&str, &str)]) -> tempfile::TempDir {
        let card = tempfile::tempdir().unwrap();
        for (file, content) in files {
            let file = card.path().join(file);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, content).unwrap();
        }
        card
    }

    #[test]
    fn installs_where_a_button_is_free() {
        let new = card(&[]);
        let root = new.path();
        assert_eq!(look(root).unwrap(), Presence::Missing(Button::X));
        install(root, Button::X, b"firm", b"list").unwrap();
        assert_eq!(look(root).unwrap(), Presence::Installed(Button::X));
        assert_eq!(fs::read(root.join(X_FIRM)).unwrap(), b"firm");
        let list = root.join("3ds/open_agb_firm/gba_db.bin");
        assert_eq!(fs::read(&list).unwrap(), b"list");
        // One that is there already may be newer.
        install(root, Button::X, b"firm", b"another").unwrap();
        assert_eq!(fs::read(&list).unwrap(), b"list");
        let left = fs::read_dir(root.join(PAYLOADS)).unwrap().count();
        assert_eq!(left, 1);
    }

    #[test]
    fn leaves_the_programs_of_others_alone() {
        let look = |files: &[&str]| {
            let files: Vec<_> = files
                .iter()
                .map(|f| (format!("luma/payloads/{f}"), "x"))
                .collect();
            let files: Vec<_> = files.iter().map(|(f, c)| (f.as_str(), *c)).collect();
            super::look(card(&files).path()).unwrap()
        };
        let missing = Presence::Missing;
        assert_eq!(look(&["start_GodMode9.firm"]), missing(Button::X));
        assert_eq!(look(&["X_GodMode9.firm"]), missing(Button::Y));
        assert_eq!(look(&["x_old.txt", "xx.firm"]), missing(Button::X));
        assert_eq!(look(&["x_a.firm", "y_b.firm"]), Presence::NoRoom);
        let installed = Presence::Installed;
        let theirs = "Y_open_agb_firm-beta.FIRM";
        assert_eq!(look(&[theirs]), installed(Button::Y));
        assert_eq!(look(&["x_a.firm", theirs]), installed(Button::Y));
        // Either could open.
        assert_eq!(look(&["y_a.firm", theirs]), missing(Button::X));
        assert_eq!(look(&["x_a.firm", "y_a.firm", theirs]), Presence::NoRoom);
    }

    #[test]
    fn mends_only_the_modified_copy() {
        let modified = "FIRM modified by Conchiglia 3DS (1) and more";
        let names = [X_FIRM, "luma/payloads/X_open_agb_firm-beta.FIRM"];
        for (name, before, after) in [
            (names[0], modified, "firm"),
            (names[1], modified, "firm"),
            (names[0], "FIRM of the user", "FIRM of the user"),
        ] {
            let card = card(&[(name, before), ("luma/payloads/y_b.firm", modified)]);
            let root = card.path();
            mend(root, Button::X, b"firm").unwrap();
            assert_eq!(fs::read_to_string(root.join(name)).unwrap(), after);
            let other = fs::read_to_string(root.join("luma/payloads/y_b.firm")).unwrap();
            assert_eq!(other, modified);
            assert_eq!(fs::read_dir(root.join(PAYLOADS)).unwrap().count(), 2);
        }
    }

    #[test]
    fn asks_for_a_game_until_it_is_forgotten() {
        let card = card(&[]);
        let root = card.path();
        let request = root.join(REQUEST);
        for name in ["roms/Città (Hack).gba", "b.gba"] {
            prepare(root, &root.join(name)).unwrap();
            let text = fs::read_to_string(&request).unwrap();
            assert_eq!(text, format!("sdmc:/{name}\nconchiglia\n"));
        }
        forget(root).unwrap();
        assert!(!request.exists());
        forget(root).unwrap();

        let long = "a".repeat(NAME_MAX);
        assert!(prepare(root, &root.join(format!("{long}.gba"))).is_err());
        let deep = format!("{0}/{0}/a.gba", &long[..240]);
        assert!(prepare(root, &root.join(deep)).is_err());
        assert!(prepare(root, Path::new("/elsewhere/a.gba")).is_err());
        assert!(!request.exists());
    }

    #[test]
    fn keeps_the_requests_of_others() {
        let theirs = "sdmc:/theirs.gba\n";
        let card = card(&[(REQUEST, theirs)]);
        let root = card.path();
        let error = prepare(root, &root.join("a.gba")).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::AlreadyExists);
        forget(root).unwrap();
        assert_eq!(fs::read_to_string(root.join(REQUEST)).unwrap(), theirs);
    }

    #[test]
    fn knows_where_the_saves_are() {
        let place = |settings: &str| {
            let card = card(&[(SETTINGS, settings)]);
            let save = Saves::find(card.path()).of(&card.path().join("roms/a.b.gba"));
            save.strip_prefix(card.path()).unwrap().to_owned()
        };
        let folder = Path::new("3ds/open_agb_firm/saves/a.b.sav");
        let beside = Path::new("roms/a.b.sav");
        assert_eq!(place(""), folder);
        assert_eq!(place("[general]\r\nuseSavesFolder=true\r\n"), folder);
        assert_eq!(
            place("[general]\nuseSavesFolder = false\n[video]\n"),
            beside
        );
        assert_eq!(place("[general]\nuseSavesFolder=true ; mine\n"), folder);
        assert_eq!(place("[video]\nuseSavesFolder=false\n"), folder);
        let save = Saves::find(Path::new("/gone")).of(Path::new("/gone/a.gba"));
        assert_eq!(save, Path::new("/gone/3ds/open_agb_firm/saves/a.sav"));
    }

    #[test]
    fn follows_the_slots_that_open_agb_firm_uses() {
        let place = |files: &[(&str, &str)], rom: &str| {
            let card = card(files);
            let save = Saves::find(card.path()).of(&card.path().join(rom));
            let save = save.strip_prefix(card.path()).unwrap();
            save.to_str().unwrap().to_owned()
        };
        let all = (SETTINGS, "[game]\nsaveSlot=3\n");
        let own = ("3ds/open_agb_firm/saves/a.INI", "[game]\nsaveSlot=0\n");
        assert_eq!(place(&[all], "a.gba"), "3ds/open_agb_firm/saves/a.3.sav");
        // On a card, small and capital letters are the same.
        if cfg!(target_os = "macos") {
            let files = [all, own];
            assert_eq!(place(&files, "a.gba"), "3ds/open_agb_firm/saves/a.sav");
            assert_eq!(place(&files, "b.gba"), "3ds/open_agb_firm/saves/b.3.sav");
        }
        let beside = (SETTINGS, "[general]\nuseSavesFolder=false\n");
        let own = ("roms/a.ini", "[game]\nsaveSlot=2 ; mine\n");
        assert_eq!(place(&[beside, own], "roms/a.gba"), "roms/a.2.sav");
        let wrong = (SETTINGS, "[game]\nsaveSlot=12\n[video]\nsaveSlot=1\n");
        assert_eq!(place(&[wrong], "a.gba"), "3ds/open_agb_firm/saves/a.sav");
    }
}
