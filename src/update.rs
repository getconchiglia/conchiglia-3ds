//! New versions of Conchiglia: finds them and downloads them.
//!
//! The one that is installed goes straight into the system, which only takes it once it is whole
//! and has been checked. The file for the Homebrew Launcher waits beside the one in use for that.

use std::fs::{self, File};
use std::io::{self, ErrorKind, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};

use conchiglia_core::cloud::{Request, Transport};
use conchiglia_core::update::{Asset, Check, Release, Version};
use serde::{Deserialize, Serialize};

use crate::http::Http;

/// What we call ourselves when asking for something.
const PROGRAM: &str = concat!("conchiglia-3ds/", env!("CARGO_PKG_VERSION"));
/// At most once in this many seconds, if nobody asks.
const EVERY: u64 = 24 * 3600;

/// What is known about new versions, as part of the settings.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Updates {
    /// Whether to look for them when the launcher opens.
    pub automatic: bool,
    /// When that was done the last time, in seconds since 1970.
    pub checked: u64,
    /// The last one then. May be empty.
    pub latest: String,
}

impl Updates {
    /// One that is newer than this.
    pub fn newer(&self) -> Option<Version> {
        let latest = self.latest.parse().ok();
        latest.filter(|latest| *latest > current())
    }

    pub fn is_due(&self, now: u64) -> bool {
        // The clock may have been changed.
        self.automatic && !(self.checked..self.checked + EVERY).contains(&now)
    }
}

/// The version of this program.
pub fn current() -> Version {
    let version = env!("CARGO_PKG_VERSION").parse();
    version.expect("three numbers")
}

/// How the launcher is on the console.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Form {
    /// Installed, in the HOME menu.
    Title,
    /// A file that the Homebrew Launcher has opened.
    File(PathBuf),
}

impl Form {
    /// What the releases call the file with it.
    pub fn package(&self) -> &'static str {
        match self {
            Self::Title => "conchiglia-3ds.cia",
            Self::File(_) => "conchiglia-3ds.3dsx",
        }
    }

    /// A computer can start the launcher through the network, without a file on the card.
    pub fn is_on_console(&self) -> bool {
        match self {
            Self::Title => true,
            Self::File(file) => file.is_file(),
        }
    }
}

/// Asks for the last release. `site` is where: see [`conchiglia_core::update::latest`].
pub fn look(transport: &impl Transport, site: &str, form: &Form) -> io::Result<Release> {
    let answer = transport.send(&Request {
        method: "GET",
        url: site.to_owned(),
        headers: [
            ("User-Agent", PROGRAM.to_owned()),
            ("Accept", "application/vnd.github+json".to_owned()),
            ("Accept-Encoding", "identity".to_owned()),
        ],
        body: &[],
    })?;
    match answer.status {
        200 => Release::read(&answer.body, form.package()),
        status => Err(io::Error::other(format!("HTTP {status}"))),
    }
}

/// Downloads a file of a release. If this fails, what has been written is worth nothing. `each`
/// gets how many bytes there are, and tells whether to go on.
pub fn download<C: Fn(SocketAddr) -> io::Result<TcpStream>>(
    http: &Http<C>,
    asset: &Asset,
    to: &mut impl Write,
    mut each: impl FnMut(u64) -> bool,
) -> io::Result<()> {
    let mut check = Check::new(asset);
    http.fetch(&asset.url, PROGRAM, &mut |piece| {
        check.add(piece)?;
        to.write_all(piece)?;
        if each(check.done()) {
            Ok(())
        } else {
            Err(ErrorKind::ConnectionAborted.into())
        }
    })?;
    check.finish()
}

/// Where a new file waits, and where the old one goes until the new one is in its place.
fn beside(file: &Path) -> [PathBuf; 2] {
    ["new", "old"].map(|extension| file.with_extension(extension))
}

/// Downloads a file into the place of another, which stays as it is if that fails.
pub fn replace<C: Fn(SocketAddr) -> io::Result<TcpStream>>(
    http: &Http<C>,
    asset: &Asset,
    file: &Path,
    each: impl FnMut(u64) -> bool,
) -> io::Result<()> {
    let [new, old] = beside(file);
    let result = File::create(&new).and_then(|mut output| {
        download(http, asset, &mut output, each)?;
        output.sync_all()
    });
    let result = result.and_then(|()| {
        if old.exists() {
            fs::remove_file(&old)?;
        }
        // The card cannot put a file in the place of another.
        fs::rename(file, &old)?;
        fs::rename(&new, file).inspect_err(|_| _ = fs::rename(&old, file))
    });
    // None of them is needed any more. If one stays, it does no harm.
    let _ = fs::remove_file(if result.is_ok() { old } else { new });
    result
}

#[cfg(test)]
mod tests {
    use std::io::Read;
    use std::net::TcpListener;
    use std::thread;

    use conchiglia_core::update::synthetic_answer;

    use super::*;

    /// Gives the same answer to everyone.
    fn serve(status: u16, body: Vec<u8>) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        thread::spawn(move || {
            while let Ok((mut stream, _)) = listener.accept() {
                let mut request = [0; 4096];
                let _ = stream.read(&mut request);
                let len = body.len();
                let head = format!("HTTP/1.1 {status} X\r\nContent-Length: {len}\r\n\r\n");
                let _ = stream.write_all(&[head.as_bytes(), &body].concat());
            }
        });
        url
    }

    fn web() -> Http<impl Fn(SocketAddr) -> io::Result<TcpStream>> {
        Http::new(|address: SocketAddr| TcpStream::connect(address))
    }

    #[test]
    fn knows_when_to_look_and_what_is_newer() {
        let mut updates = Updates::default();
        assert!(!updates.is_due(1_000_000));
        updates.automatic = true;
        updates.checked = 1_000_000;
        for (now, is_due) in [(1_000_000, false), (1_086_399, false), (1_086_400, true)] {
            assert_eq!(updates.is_due(now), is_due);
        }
        // The clock has been put back.
        assert!(updates.is_due(999_999));
        for (latest, is_newer) in [("", false), ("0.9.9", false), ("999.0.0", true)] {
            updates.latest = latest.to_owned();
            assert_eq!(updates.newer().is_some(), is_newer);
        }
        updates.latest = current().to_string();
        assert_eq!(updates.newer(), None);
    }

    #[test]
    fn finds_the_file_for_how_it_is_on_the_console() {
        let card = tempfile::tempdir().unwrap();
        let file = Form::File(card.path().join("conchiglia-3ds.3dsx"));
        assert!(Form::Title.is_on_console() && !file.is_on_console());
        fs::write(card.path().join("conchiglia-3ds.3dsx"), "1").unwrap();
        assert!(file.is_on_console());

        let answer = synthetic_answer("v9.0.0", "conchiglia-3ds.cia", "a", b"new");
        let site = serve(200, answer.into_bytes());
        let release = look(&web(), &site, &Form::Title).unwrap();
        assert_eq!(
            (release.version.to_string(), release.file.is_some()),
            ("9.0.0".into(), true)
        );
        assert_eq!(look(&web(), &site, &file).unwrap().file, None);
        let error = look(&web(), &serve(403, Vec::new()), &file).unwrap_err();
        assert_eq!(error.to_string(), "HTTP 403");
    }

    #[test]
    fn replaces_the_file_only_with_a_whole_one() {
        let card = tempfile::tempdir().unwrap();
        let file = card.path().join("a.3dsx");
        fs::write(&file, "old").unwrap();
        // What another attempt left.
        fs::write(card.path().join("a.old"), "older").unwrap();
        let new = b"new ".repeat(50_000);
        let read = |url: &str, expected: &[u8]| {
            let answer = synthetic_answer("v9.0.0", "a", url, expected);
            Release::read(answer.as_bytes(), "a").unwrap().file.unwrap()
        };
        let there = || {
            let mut there: Vec<_> = fs::read_dir(card.path()).unwrap().flatten().collect();
            there.sort_by_key(|entry| entry.path());
            Vec::from_iter(there.into_iter().map(|entry| entry.file_name()))
        };

        let mut other = new.clone();
        other[9] ^= 1;
        let wrong = read(&serve(200, new.clone()), &other);
        assert!(replace(&web(), &wrong, &file, |_| true).is_err());
        let right = read(&serve(200, new.clone()), &new);
        let stopped = replace(&web(), &right, &file, |done| done < 50_000).unwrap_err();
        assert_eq!(stopped.kind(), ErrorKind::ConnectionAborted);
        assert_eq!(fs::read(&file).unwrap(), b"old");
        assert_eq!(there(), ["a.3dsx", "a.old"]);

        let mut last = 0;
        replace(&web(), &right, &file, |done| {
            last = done;
            true
        })
        .unwrap();
        assert_eq!((last, fs::read(&file).unwrap()), (new.len() as u64, new));
        assert_eq!(there(), ["a.3dsx"]);
    }
}
