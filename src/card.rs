//! The SD card as DS programs see it: their paths and their settings files.

use std::io;
use std::path::Path;

/// `sdmc:/roms/nds/a.nds` is `sd:/roms/nds/a.nds` to a DS program. `root` is the
/// SD card.
pub(crate) fn ds_path(root: &Path, file: &Path) -> io::Result<String> {
    file.strip_prefix(root)
        .ok()
        .and_then(Path::to_str)
        .map(|p| format!("sd:/{p}"))
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "not on the SD card"))
}

/// Sets values in one section of an INI file and leaves the rest as it is.
pub(crate) fn set_ini(ini: &str, section: &str, values: &[(&str, &str)]) -> String {
    let newline = if ini.contains("\r\n") { "\r\n" } else { "\n" };
    let header = format!("[{section}]");
    let mut lines: Vec<String> = ini.lines().map(str::to_owned).collect();
    let start = match lines.iter().position(|l| l.trim() == header) {
        Some(at) => at + 1,
        None => {
            lines.push(header);
            lines.len()
        }
    };
    for (key, value) in values {
        let end = lines[start..]
            .iter()
            .position(|l| l.trim_start().starts_with('['))
            .map_or(lines.len(), |n| start + n);
        let line = format!("{key} = {value}");
        let existing = lines[start..end]
            .iter()
            .position(|l| l.split_once('=').is_some_and(|(k, _)| k.trim() == *key));
        match existing {
            Some(at) => lines[start + at] = line,
            None => lines.insert(start, line),
        }
    }
    lines.iter().flat_map(|l| [l.as_str(), newline]).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changes_only_what_it_must() {
        let ini =
            "[SRLOADER]\r\nTHEME = 0\r\nROM_PATH = sd:/old.nds\r\n\r\n[OTHER]\r\nROM_PATH = x\r\n";
        assert_eq!(
            set_ini(
                ini,
                "SRLOADER",
                &[("ROM_PATH", "sd:/new.nds"), ("LAUNCH_TYPE", "1")]
            ),
            "[SRLOADER]\r\nLAUNCH_TYPE = 1\r\nTHEME = 0\r\nROM_PATH = sd:/new.nds\r\n\r\n[OTHER]\r\nROM_PATH = x\r\n"
        );
        assert_eq!(set_ini("", "A", &[("B", "1")]), "[A]\nB = 1\n");
    }
}
