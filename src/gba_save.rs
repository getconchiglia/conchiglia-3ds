//! The save of a GBA game, as the console keeps it for the titles that it runs by itself.
//!
//! There is room for two of them, each after its header, so that one is always whole. The
//! one saved more times counts. The bytes of the save itself are in the order that the
//! hardware uses, as in the files of open_agb_firm.

use sha2::{Digest, Sha256};

pub const HEADER: usize = 0x200;
/// Where the signature is, and what it is made of begins.
const MAC: usize = 0x10;
const SIGNED: usize = 0x30;
/// What is there before a game saves for the first time.
const BLANK: u8 = 0xFF;

fn word(from: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(from[at..at + 4].try_into().expect("four bytes"))
}

/// The header for a save where there was none yet. `card` is the number of the SD card.
pub fn header(title: u64, card: &[u8; 16], len: usize) -> [u8; HEADER] {
    let mut head = [0xFF; HEADER];
    head[..4].copy_from_slice(b".SAV");
    head[0x30..0x34].copy_from_slice(&1u32.to_le_bytes());
    head[0x34..0x38].copy_from_slice(&1u32.to_le_bytes());
    head[0x38..0x40].copy_from_slice(&title.to_le_bytes());
    head[0x40..0x50].copy_from_slice(card);
    head[0x50..0x54].copy_from_slice(&(HEADER as u32).to_le_bytes());
    head[0x54..0x58].copy_from_slice(&(len as u32).to_le_bytes());
    // The clock, which has not been set.
    head[0x60..0x68].fill(0);
    head
}

/// What the console signs.
pub fn hash(head: &[u8], save: &[u8]) -> [u8; 32] {
    let mut sha = Sha256::new();
    sha.update(&head[SIGNED..HEADER]);
    sha.update(save);
    sha.finalize().into()
}

pub fn signature(head: &[u8]) -> &[u8] {
    &head[MAC..MAC + 16]
}

pub fn sign(head: &mut [u8], mac: &[u8; 16]) {
    head[MAC..MAC + 16].copy_from_slice(mac);
}

/// Where the headers are, the one that counts first, and how long the saves are.
pub fn find(room: &[u8]) -> Vec<(usize, usize)> {
    let slot = |at: usize| {
        let head = room.get(at..at + HEADER)?;
        let len = head.starts_with(b".SAV").then(|| word(head, 0x54))? as usize;
        let is_whole = (1..=128 << 10).contains(&len) && room.len() >= at + HEADER + len;
        is_whole.then(|| (word(head, 0x34), at, len))
    };
    let first = slot(0);
    // If the first is damaged, the size of the other is not known.
    let sizes = first.map_or(vec![512, 8 << 10, 32 << 10, 64 << 10, 128 << 10], |f| {
        vec![f.2]
    });
    let second = sizes
        .into_iter()
        .find_map(|len| slot(HEADER + len).filter(|s| s.2 == len));
    let mut found: Vec<_> = first.into_iter().chain(second).collect();
    // The first of the two if they are equal, since sorting keeps the order.
    found.sort_by_key(|s| std::cmp::Reverse(s.0));
    found.into_iter().map(|(_, at, len)| (at, len)).collect()
}

/// Whether nothing was ever saved there.
pub fn is_blank(save: &[u8]) -> bool {
    [BLANK, 0].iter().any(|b| save.iter().all(|s| s == b))
}

/// A file as the game needs it. Some have more at the end, such as the time of a clock.
pub fn fit(file: Option<Vec<u8>>, len: usize) -> Vec<u8> {
    let mut save = file.unwrap_or_default();
    save.resize(len, BLANK);
    save
}

/// The other way round: a new save, with what else was in the file.
pub fn merge(save: &[u8], file: Option<&[u8]>) -> Vec<u8> {
    let rest = file.and_then(|file| file.get(save.len()..));
    [save, rest.unwrap_or_default()].concat()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_newest() {
        let mut room = vec![0; 0x30000];
        assert_eq!(find(&room), []);
        let mut head = header(7, &[3; 16], 512);
        room[..HEADER].copy_from_slice(&head);
        assert_eq!(find(&room), [(0, 512)]);
        let second = HEADER + 512;
        room[second..second + HEADER].copy_from_slice(&head);
        assert_eq!(find(&room), [(0, 512), (second, 512)]);
        head[0x34] = 2;
        room[second..second + HEADER].copy_from_slice(&head);
        assert_eq!(find(&room), [(second, 512), (0, 512)]);
        room[..4].fill(0);
        assert_eq!(find(&room), [(second, 512)]);
        // Less room than it says.
        assert_eq!(find(&room[..second + HEADER + 511]), []);
        // The rest of a longer save is not one.
        let mut room = vec![0; 0x30000];
        room[..HEADER].copy_from_slice(&header(7, &[3; 16], 64 << 10));
        room[second..second + HEADER].copy_from_slice(&head);
        assert_eq!(find(&room), [(0, 64 << 10)]);
    }

    #[test]
    fn the_signature_is_not_in_what_is_signed() {
        let mut head = header(7, &[3; 16], 512);
        let before = hash(&head, &[1; 512]);
        sign(&mut head, &[9; 16]);
        assert_eq!(signature(&head), [9; 16]);
        assert_eq!(hash(&head, &[1; 512]), before);
        assert_ne!(hash(&head, &[2; 512]), before);
    }

    #[test]
    fn files_keep_what_the_game_does_not_know() {
        assert_eq!(fit(None, 3), [0xFF; 3]);
        assert_eq!(fit(Some(vec![1]), 3), [1, 0xFF, 0xFF]);
        assert_eq!(fit(Some(vec![1, 2, 3, 4]), 3), [1, 2, 3]);
        assert_eq!(merge(&[7, 8], Some(&[1, 2, 3])), [7, 8, 3]);
        assert_eq!(merge(&[7, 8], Some(&[1])), [7, 8]);
        assert_eq!(merge(&[7, 8], None), [7, 8]);
        assert!(is_blank(&[0xFF; 9]) && is_blank(&[0; 9]) && !is_blank(&[0, 0xFF]));
    }
}
