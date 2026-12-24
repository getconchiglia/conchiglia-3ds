//! Walks through the folders of the SD card to choose one.

use std::io;
use std::path::{Path, PathBuf};

use conchiglia_core::library::Listing;

pub struct Browser {
    root: PathBuf,
    current: PathBuf,
    /// Names of the folders in the current one.
    pub folders: Vec<String>,
    /// DS files directly in the current folder.
    pub roms: usize,
    pub selected: usize,
}

impl Browser {
    /// Opens `start`, relative to `root`, or `root` itself if that fails.
    pub fn open(root: &Path, start: Option<&Path>) -> io::Result<Self> {
        let mut browser = Self {
            root: root.to_owned(),
            current: PathBuf::new(),
            folders: Vec::new(),
            roms: 0,
            selected: 0,
        };
        match start {
            Some(start) if browser.go(start.to_owned()).is_ok() => {}
            _ => browser.go(PathBuf::new())?,
        }
        Ok(browser)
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
        let listing = Listing::read(&on_card(&self.root, &to))?;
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
}
