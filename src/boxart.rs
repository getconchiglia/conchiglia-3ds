//! The covers of GBA games, which have no picture of their own, from a public collection.
//!
//! The collection knows them by name. The package has a list with the name for each game code,
//! so that files may be called anything: see `examples/covers.rs`.

use std::collections::HashMap;
use std::io::{self, BufRead};
use std::path::Path;

use conchiglia_core::cloud::{Request, Transport};
use conchiglia_core::store::write_atomic;

/// The list, among the files that the launcher carries.
pub const LIST: &str = "gba-covers.txt";

/// Where the covers are.
pub const SITE: &str = "https://thumbnails.libretro.com";
const FOLDER: &str = "/Nintendo%20-%20Game%20Boy%20Advance/Named_Boxarts/";

/// The names of the covers of these games. A game that has none gets that of another region,
/// which has the same first three letters.
pub fn names(list: impl BufRead, codes: &[&str]) -> io::Result<HashMap<String, String>> {
    let mut names = HashMap::new();
    let mut others = HashMap::new();
    for line in list.lines() {
        let line = line?;
        let Some((known, name)) = line.split_once(' ').filter(|(code, _)| code.len() == 4) else {
            continue;
        };
        for code in codes {
            if *code == known {
                names.insert(known.to_owned(), name.to_owned());
            } else if code.get(..3) == known.get(..3) {
                others.insert((*code).to_owned(), name.to_owned());
            }
        }
    }
    for (code, name) in others {
        names.entry(code).or_insert(name);
    }
    Ok(names)
}

fn url(site: &str, name: &str) -> String {
    let mut url = format!("{site}{FOLDER}");
    for byte in name.bytes() {
        if byte.is_ascii_alphanumeric() || b"-_.~".contains(&byte) {
            url.push(byte as char);
        } else {
            url += &format!("%{byte:02X}");
        }
    }
    url + ".png"
}

/// Puts a cover in `file`. Returns whether there is one. Nothing is left behind if it fails.
pub fn download(
    transport: &impl Transport,
    site: &str,
    name: &str,
    file: &Path,
) -> io::Result<bool> {
    const PNG: &[u8] = b"\x89PNG\r\n\x1A\n";
    let program = concat!("conchiglia-3ds/", env!("CARGO_PKG_VERSION"));
    // The cache of the site may remember for days that a cover was missing. With something more
    // in the address, the site itself answers.
    for more in ["", "?again"] {
        let answer = transport.send(&Request {
            method: "GET",
            url: url(site, name) + more,
            headers: [
                ("User-Agent", program.to_owned()),
                ("Accept", "image/png".to_owned()),
                ("Accept-Encoding", "identity".to_owned()),
            ],
            body: &[],
        })?;
        match answer.status {
            200 if answer.body.starts_with(PNG) => {
                write_atomic(file, &answer.body)?;
                return Ok(true);
            }
            200 | 404 => {}
            status => return Err(io::Error::other(format!("HTTP {status}"))),
        }
    }
    Ok(false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::fs;

    use conchiglia_core::cloud::Response;

    #[test]
    fn finds_names_by_code() {
        let list = "# A list\n\nABCE Lantern (USA)\nABCP Lantern (Europe)\nABDJ Other (Japan)\n";
        let names = names(list.as_bytes(), &["ABCP", "ABDE", "ABCD", "ZZZE", ""]).unwrap();
        assert_eq!(names["ABCP"], "Lantern (Europe)");
        assert_eq!(names["ABDE"], "Other (Japan)", "another region");
        assert!(names["ABCD"].starts_with("Lantern"));
        assert_eq!(names.len(), 3);
    }

    #[test]
    fn the_list_of_the_package_can_be_read() {
        let list = include_str!("../assets/gba-covers.txt");
        let codes = list.lines().filter(|line| !line.starts_with('#'));
        let mut before = "";
        for line in codes {
            let (code, name) = line.split_once(' ').unwrap();
            assert!(code.len() == 4 && code > before, "{line}");
            assert!(!name.is_empty() && !name.contains(['/', '\\']), "{line}");
            before = code;
        }
        assert!(list.lines().count() > 2000);
    }

    struct Site(u16, &'static [u8], RefCell<Vec<String>>);

    impl Transport for Site {
        fn send(&self, request: &Request) -> io::Result<Response> {
            self.2.borrow_mut().push(request.url.clone());
            Ok(Response {
                status: self.0,
                signature: None,
                body: self.1.to_vec(),
            })
        }
    }

    #[test]
    fn keeps_only_pictures() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("covers/gba/ABCE.png");
        let get = |status, body| {
            let site = Site(status, body, RefCell::default());
            let result = download(&site, "http://a", "Größe & Co (Europe)", &file);
            (result, site.2.take())
        };
        let (result, asked) = get(200, b"\x89PNG\r\n\x1A\nrest");
        assert!(result.unwrap());
        assert_eq!(
            asked,
            [
                "http://a/Nintendo%20-%20Game%20Boy%20Advance/Named_Boxarts/\
              Gr%C3%B6%C3%9Fe%20%26%20Co%20%28Europe%29.png"
            ]
        );
        assert!(file.is_file());
        fs::remove_file(&file).unwrap();
        let (result, asked) = get(404, b"not here");
        assert!(!result.unwrap());
        assert!(asked[0].ends_with(".png") && asked[1].ends_with(".png?again"));
        assert_eq!(asked.len(), 2);
        assert!(!get(200, b"<html>").0.unwrap(), "a page about something");
        assert!(get(503, b"").0.is_err());
        assert_eq!(fs::read_dir(file.parent().unwrap()).unwrap().count(), 0);
    }
}
