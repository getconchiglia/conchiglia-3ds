//! Prepares the official nds-bootstrap to be installed as a title:
//! `cargo run --example bootstrap -- <original> <result> <revision>`.
//!
//! When no other program starts it, nds-bootstrap looks for a copy of itself at
//! a fixed path. We give it a path of ours, so that it never finds the copy of
//! another launcher, which may be another version.
//!
//! It also becomes a system application, which the HOME menu does not show.

use std::{env, fs};

use sha1::{Digest, Sha1};

const THEIRS: &[u8] = b"sd:/_nds/nds-bootstrap-nightly.nds\0";
/// Where the header tells the category of the title.
const CATEGORY: usize = 0x234;
const REVISION: usize = 0x1E;
/// A checksum of the header up to there.
const CRC: usize = 0x15E;
/// The part of the header that its own digest covers, and where that is.
const SIGNED: usize = 0xE00;
const DIGEST: usize = 0xFEC;
const OURS: &[u8] = b"sd:/3ds/conchiglia/bootstrap.nds\0";

fn main() {
    let mut args = env::args().skip(1);
    let (Some(original), Some(result), Some(revision)) = (args.next(), args.next(), args.next())
    else {
        panic!("needed: the original, the result and the revision");
    };
    let revision: u8 = revision.parse().expect("the revision is a number");
    assert!(revision < 64, "the package has six bits for it");
    let mut program = fs::read(original).expect("the original can be read");
    assert_eq!(&program[0x0C..0x10], b"KBSE", "not nds-bootstrap");
    let found: Vec<_> = program
        .windows(THEIRS.len())
        .enumerate()
        .filter_map(|(at, bytes)| (bytes == THEIRS).then_some(at))
        .collect();
    let [at] = found[..] else {
        panic!("the path is there {} times instead of once", found.len());
    };
    program[at..at + THEIRS.len()].fill(0);
    program[at..at + OURS.len()].copy_from_slice(OURS);
    assert_eq!(program[CRC..CRC + 2], crc16(&program[..CRC]).to_le_bytes());
    assert_eq!(program[DIGEST..DIGEST + 20], digest(&program));
    let category = &mut program[CATEGORY..CATEGORY + 4];
    assert_eq!(category, [4, 0, 3, 0], "not a downloadable application");
    category[0] = 5;
    program[REVISION] = revision;
    let crc = crc16(&program[..CRC]);
    program[CRC..CRC + 2].copy_from_slice(&crc.to_le_bytes());
    let digest = digest(&program);
    program[DIGEST..DIGEST + 20].copy_from_slice(&digest);
    fs::write(result, program).expect("the result can be written");
}

fn digest(program: &[u8]) -> [u8; 20] {
    Sha1::digest(&program[..SIGNED]).into()
}

fn crc16(data: &[u8]) -> u16 {
    data.iter().fold(0xFFFF, |crc, byte| {
        (0..8).fold(crc ^ u16::from(*byte), |crc, _| {
            (crc >> 1) ^ if crc & 1 == 1 { 0xA001 } else { 0 }
        })
    })
}
