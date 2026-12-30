//! Small copies of the covers, as large as they are shown.
//!
//! The pictures on the card may be many times larger, and take the console a good part of a
//! second each. So the first time a copy of the right size is put beside them.

use std::fs::{self, File};
use std::io::{self, BufReader};
use std::path::Path;

use conchiglia_core::store::{modified, write_atomic};

use crate::picture::Picture;

/// The longer side on the screen.
pub const SIDE: usize = 128;

const MAGIC: [u8; 4] = *b"CVR3";
const HEAD: usize = 4 + 16 + 2;

/// Reads the copy of the cover in `file`, or makes it first.
pub fn read(file: &Path, copy: &Path) -> io::Result<Picture> {
    let stamp = [fs::metadata(file)?.len(), modified(file)];
    if let Some(picture) = fs::read(copy).ok().and_then(|copy| unpack(&copy, stamp)) {
        return Ok(picture);
    }
    let picture = Picture::from_png(BufReader::new(File::open(file)?))?.fit(SIDE);
    // Without it, the next time only takes longer.
    let _ = write_atomic(copy, &pack(&picture, stamp));
    Ok(picture)
}

/// The size and the date of the original, then the picture.
fn pack(picture: &Picture, stamp: [u64; 2]) -> Vec<u8> {
    let mut copy = Vec::with_capacity(HEAD + picture.rgba.len());
    copy.extend(MAGIC);
    copy.extend(stamp.map(u64::to_le_bytes).as_flattened());
    copy.extend([picture.width as u8, picture.height as u8]);
    copy.extend(&picture.rgba);
    copy
}

/// `None` if it is of another picture, or damaged.
fn unpack(copy: &[u8], stamp: [u64; 2]) -> Option<Picture> {
    let (head, rgba) = copy.split_at_checked(HEAD)?;
    let (width, height) = (usize::from(head[20]), usize::from(head[21]));
    let is_right = head[..4] == MAGIC
        && head[4..20] == *stamp.map(u64::to_le_bytes).as_flattened()
        && (1..=SIDE).contains(&width)
        && (1..=SIDE).contains(&height)
        && rgba.len() == width * height * 4;
    is_right.then(|| Picture {
        width,
        height,
        rgba: rgba.to_vec(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, SystemTime};

    fn png(width: u32, height: u32, color: [u8; 4]) -> Vec<u8> {
        let mut file = Vec::new();
        let mut encoder = png::Encoder::new(&mut file, width, height);
        encoder.set_color(png::ColorType::Rgba);
        let mut writer = encoder.write_header().unwrap();
        let pixels = color.repeat((width * height) as usize);
        writer.write_image_data(&pixels).unwrap();
        writer.finish().unwrap();
        file
    }

    #[test]
    fn copies_follow_their_covers() {
        let card = tempfile::tempdir().unwrap();
        let file = card.path().join("ABCE.png");
        let copy = card.path().join("cache/ABCE.img");
        assert!(read(&file, &copy).is_err());
        assert!(!copy.exists());

        let (red, blue) = ([200, 10, 10, 255], [10, 10, 200, 255]);
        fs::write(&file, png(512, 256, red)).unwrap();
        let first = read(&file, &copy).unwrap();
        assert_eq!((first.width, first.height), (128, 64));
        assert_eq!(first.rgba[..4], red);
        assert_eq!(fs::metadata(&copy).unwrap().len(), 22 + 128 * 64 * 4);

        // The copy is what is read, as long as it belongs to the cover.
        let mut other = first.clone();
        other.rgba[0] = 1;
        let stamp = [fs::metadata(&file).unwrap().len(), modified(&file)];
        fs::write(&copy, pack(&other, stamp)).unwrap();
        assert_eq!(read(&file, &copy).unwrap(), other);
        fs::write(&copy, &pack(&other, stamp)[..5000]).unwrap();
        assert_eq!(read(&file, &copy).unwrap(), first, "cut short");
        assert_eq!(read(&file, &copy).unwrap(), first, "and mended");

        fs::write(&file, png(64, 64, blue)).unwrap();
        let later = SystemTime::now() + Duration::from_secs(60);
        File::options()
            .write(true)
            .open(&file)
            .unwrap()
            .set_modified(later)
            .unwrap();
        let second = read(&file, &copy).unwrap();
        assert_eq!((second.width, second.height), (64, 64), "not enlarged");
        assert_eq!(second.rgba[..4], blue);

        // One that is not a picture, even with a good copy of the one before.
        fs::write(&file, b"nothing").unwrap();
        assert!(read(&file, &copy).is_err());
    }
}
