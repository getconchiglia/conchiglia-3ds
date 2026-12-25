//! Walks through the folders of the SD card to choose one, or a file.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use conchiglia_core::library::Listing;

pub struct Browser {
    root: PathBuf,
    current: PathBuf,
    /// Names of the folders in the current one.
    pub folders: Vec<String>,
    /// Names of the files that can be chosen there. They come after the folders.
    pub files: Vec<String>,
    /// DS files directly in the current folder.
    pub roms: usize,
    pub selected: usize,
    /// What the files end with. `None` to choose a folder.
    extension: Option<&'static str>,
}

impl Browser {
    /// Opens `start`, relative to `root`, or `root` itself if that fails.
    pub fn open(root: &Path, start: Option<&Path>) -> io::Result<Self> {
        let mut browser = Self::new(root, None);
        match start {
            Some(start) if browser.go(start.to_owned()).is_ok() => {}
            _ => browser.go(PathBuf::new())?,
        }
        Ok(browser)
    }

    /// To choose a file. Opens the folder of the file `start`, with that selected.
    pub fn open_files(
        root: &Path,
        start: Option<&Path>,
        extension: &'static str,
    ) -> io::Result<Self> {
        let mut browser = Self::new(root, Some(extension));
        match start.and_then(|s| s.parent().zip(s.file_name())) {
            Some((folder, file)) if browser.go(folder.to_owned()).is_ok() => {
                let at = browser
                    .files
                    .iter()
                    .position(|f| *f == file.to_string_lossy());
                browser.selected = at.map_or(0, |at| browser.folders.len() + at);
            }
            _ => browser.go(PathBuf::new())?,
        }
        Ok(browser)
    }

    fn new(root: &Path, extension: Option<&'static str>) -> Self {
        Self {
            root: root.to_owned(),
            current: PathBuf::new(),
            folders: Vec::new(),
            files: Vec::new(),
            roms: 0,
            selected: 0,
            extension,
        }
    }

    pub fn is_for_files(&self) -> bool {
        self.extension.is_some()
    }

    /// Folders and files.
    pub fn len(&self) -> usize {
        self.folders.len() + self.files.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The file at `index`, relative to the root. `None` if that is a folder.
    pub fn file(&self, index: usize) -> Option<PathBuf> {
        let name = self.files.get(index.checked_sub(self.folders.len())?)?;
        Some(self.current.join(name))
    }

    /// The current folder, relative to the root.
    pub fn current(&self) -> &Path {
        &self.current
    }

    pub fn enter(&mut self) -> io::Result<()> {
        match self.folders.get(self.selected) {
            Some(name) => self.go(self.current.join(name)),
            None => Ok(()),
        }
    }

    /// Goes to the parent and selects the folder we came from. Returns `false`
    /// at the root.
    pub fn leave(&mut self) -> io::Result<bool> {
        let Some(parent) = self.current.parent().map(Path::to_owned) else {
            return Ok(false);
        };
        let from = self.current.file_name().map(|n| n.to_owned());
        self.go(parent)?;
        self.selected = self
            .folders
            .iter()
            .position(|f| Some(f.as_ref()) == from.as_deref())
            .unwrap_or(0);
        Ok(true)
    }

    fn go(&mut self, to: PathBuf) -> io::Result<()> {
        // Joining an empty path would add a slash, which some calls refuse.
        let folder = on_card(&self.root, &to);
        let listing = Listing::read(&folder)?;
        self.files = match self.extension {
            Some(extension) => files(&folder, extension)?,
            None => Vec::new(),
        };
        self.folders = listing
            .folders
            .iter()
            .filter_map(|f| Some(f.file_name()?.to_string_lossy().into_owned()))
            .collect();
        self.folders.sort_by_key(|f| f.to_lowercase());
        self.roms = listing.roms.len();
        self.current = to;
        self.selected = 0;
        Ok(())
    }
}

fn files(folder: &Path, extension: &str) -> io::Result<Vec<String>> {
    let mut files = Vec::new();
    for entry in fs::read_dir(folder)?.flatten() {
        let path = entry.path();
        let is_one = path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case(extension));
        let name = entry.file_name().to_string_lossy().into_owned();
        if is_one && !name.starts_with('.') && path.is_file() {
            files.push(name);
        }
    }
    files.sort_by_key(|f| f.to_lowercase());
    Ok(files)
}

/// The full path of a folder given relative to the root of the card.
pub fn on_card(root: &Path, folder: &Path) -> PathBuf {
    if folder.as_os_str().is_empty() {
        root.to_owned()
    } else {
        root.join(folder)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn walks_the_card() {
        let card = tempfile::tempdir().unwrap();
        let root = card.path();
        for folder in ["roms/nds/saves", "Music", ".hidden"] {
            fs::create_dir_all(root.join(folder)).unwrap();
        }
        fs::write(root.join("roms/nds/a.nds"), "").unwrap();

        let mut browser = Browser::open(root, Some(Path::new("gone"))).unwrap();
        assert_eq!(browser.folders, ["Music", "roms"]);
        assert!(!browser.leave().unwrap(), "already at the root");

        browser.selected = 1;
        browser.enter().unwrap();
        browser.enter().unwrap();
        assert_eq!(browser.current(), Path::new("roms/nds"));
        assert_eq!((browser.roms, browser.folders.len()), (1, 1));

        assert!(browser.leave().unwrap() && browser.leave().unwrap());
        assert_eq!((browser.current(), browser.selected), (Path::new(""), 1));

        fs::remove_dir(root.join("Music")).unwrap();
        browser.selected = 0;
        assert!(browser.enter().is_err());
        assert_eq!(browser.current(), Path::new(""), "stays where it was");
        assert_eq!(
            Browser::open(root, Some(Path::new("roms")))
                .unwrap()
                .folders,
            ["nds"]
        );
    }

    #[test]
    fn chooses_a_file() {
        let card = tempfile::tempdir().unwrap();
        let root = card.path();
        fs::create_dir_all(root.join("cheats/old.dat")).unwrap();
        for file in ["b.dat", "A.DAT", "._b.dat", "a.nds", "readme"] {
            fs::write(root.join("cheats").join(file), "").unwrap();
        }
        let start = Path::new("cheats/b.dat");
        let mut browser = Browser::open_files(root, Some(start), "dat").unwrap();
        assert_eq!(browser.folders, ["old.dat"]);
        assert_eq!(browser.files, ["A.DAT", "b.dat"]);
        assert_eq!((browser.selected, browser.len()), (2, 3));
        assert_eq!(browser.file(0), None);
        assert_eq!(browser.file(2).as_deref(), Some(start));
        assert_eq!(browser.file(3), None);
        assert!(browser.leave().unwrap());
        assert!(browser.files.is_empty());

        // The folder is still there, or not even that.
        let gone = Some(Path::new("cheats/c.dat"));
        let browser = Browser::open_files(root, gone, "dat").unwrap();
        assert_eq!(
            (browser.current(), browser.selected),
            (Path::new("cheats"), 0)
        );
        let gone = Some(Path::new("gone/c.dat"));
        let browser = Browser::open_files(root, gone, "dat").unwrap();
        assert_eq!(browser.current(), Path::new(""));
        assert!(
            Browser::open(root, Some(Path::new("cheats")))
                .unwrap()
                .files
                .is_empty()
        );
    }
}
