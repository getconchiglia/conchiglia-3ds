//! Prepares the part of nds-bootstrap that runs homebrew to be installed as a
//! title: `cargo run --example homebrew -- <original> <result> <revision>`.
//!
//! It expects the program that opens it to pass its path, and stops if there is
//! none, as when it is opened as a title. It needs that path to read the rest of
//! itself. We put one of ours in the program, always used.
//!
//! It also gets a code of its own, since it has the same as the main program, and
//! becomes a system application, which the HOME menu does not show.

use std::{env, fs};

use conchiglia_3ds::homebrew::CODE;
use sha1::{Digest, Sha1};

const OURS: &[u8; 32] = b"sd:/3ds/conchiglia/homebrew.nds\0";
/// Only shown when the settings ask to wait for a cartridge, which ours never do.
/// Our path takes its place.
const MESSAGE: &[u8; 32] = b"Please insert a cartridge...\n\0\0\0";
/// Only written to the log of an emulator. The pointer to it becomes ours.
const NOTE: &[u8] = b"fat inited\0";
/// Reads the list of arguments and takes the first:
/// `ldr r3, [sp, #52]`, `add r0, sp, #80`, `ldr r1, [r3]`.
const FIRST_ARGUMENT: [u8; 6] = [0x0D, 0x9B, 0x14, 0xA8, 0x19, 0x68];

const CODE_AT: usize = 0x0C;
const REVISION: usize = 0x1E;
/// Where the program for the main processor is in the file, where it starts, where
/// it goes in memory and its length.
const ARM9: usize = 0x20;
/// A checksum of the header up to there.
const CRC: usize = 0x15E;
/// The identifier of the title: its code, from the last letter, and its category.
const TITLE: usize = 0x230;
/// The part of the header that its own digest covers, and where that is.
const SIGNED: usize = 0xE00;
const DIGEST: usize = 0xFEC;

fn main() {
    let mut args = env::args().skip(1);
    let (Some(original), Some(result), Some(revision)) = (args.next(), args.next(), args.next())
    else {
        panic!("needed: the original, the result and the revision");
    };
    let revision: u8 = revision.parse().expect("the revision is a number");
    assert!(revision < 64, "the package has six bits for it");
    let mut program = fs::read(original).expect("the original can be read");
    assert_eq!(&program[CODE_AT..CODE_AT + 4], b"KBSE", "not nds-bootstrap");
    assert_eq!(program[CRC..CRC + 2], crc16(&program[..CRC]).to_le_bytes());
    assert_eq!(program[DIGEST..DIGEST + 20], digest(&program));

    let [from, _, memory, len] = [0, 4, 8, 12].map(|i| number(&program, ARM9 + i));
    pass_path(&mut program[from..from + len], memory);

    let title = &mut program[TITLE..TITLE + 8];
    assert_eq!(
        title, *b"ESBK\x04\0\x03\0",
        "not a downloadable application"
    );
    for (to, letter) in title.iter_mut().zip(CODE.iter().rev()) {
        *to = *letter;
    }
    title[4] = 5;
    program[CODE_AT..CODE_AT + 4].copy_from_slice(CODE);
    program[REVISION] = revision;
    let crc = crc16(&program[..CRC]);
    program[CRC..CRC + 2].copy_from_slice(&crc.to_le_bytes());
    let digest = digest(&program);
    program[DIGEST..DIGEST + 20].copy_from_slice(&digest);
    fs::write(result, program).expect("the result can be written");
}

/// Makes the program use our path instead of its first argument. `memory` is where
/// `code` goes.
fn pass_path(code: &mut [u8], memory: usize) {
    let path = only(code, MESSAGE);
    let note = only(code, NOTE);
    // One place in the program uses each of the two texts.
    only(code, &address(memory + path));
    let pointer = only(code, &address(memory + note));
    code[path..path + OURS.len()].copy_from_slice(OURS);
    code[pointer..pointer + 4].copy_from_slice(&address(memory + path));

    // `ldr r1, [pc, #distance]`, in words from the next aligned instruction but one.
    let at = only(code, &FIRST_ARGUMENT) + 4;
    let base = (memory + at + 4) & !3;
    let distance = (memory + pointer)
        .checked_sub(base)
        .expect("the pointer comes after");
    assert_eq!(distance % 4, 0, "the pointer is aligned");
    let words = u8::try_from(distance / 4).expect("the pointer is near");
    code[at..at + 2].copy_from_slice(&[words, 0x49]);
}

/// Where `wanted` is, which must be there once.
fn only(data: &[u8], wanted: &[u8]) -> usize {
    let mut found = data
        .windows(wanted.len())
        .enumerate()
        .filter_map(|(at, bytes)| (bytes == wanted).then_some(at));
    let (Some(at), None) = (found.next(), found.next()) else {
        panic!("{wanted:02X?} is not there exactly once");
    };
    at
}

fn number(data: &[u8], at: usize) -> usize {
    u32::from_le_bytes(data[at..at + 4].try_into().unwrap()) as usize
}

fn address(at: usize) -> [u8; 4] {
    u32::try_from(at).expect("an address").to_le_bytes()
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
