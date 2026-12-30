//! Puts a model and a sound together the way the HOME menu wants them.
//! See <https://www.3dbrew.org/wiki/CBMD> and <https://www.3dbrew.org/wiki/BCWAV>.

use std::collections::HashMap;

use conchiglia_core::sound::{Note, SAMPLE_RATE, Voice, mix};

use crate::motion::{JUMP, LANDING, OPENING, RETURN};

const HEADER: usize = 0x88;

pub fn banner(cgfx: &[u8]) -> Vec<u8> {
    let mut banner = b"CBMD".to_vec();
    push(&mut banner, &[0, HEADER as u32]);
    // The same model for every language.
    banner.resize(HEADER, 0);
    banner.extend(compress(cgfx));
    banner.resize(banner.len().next_multiple_of(0x20), 0);
    let sound = banner.len() as u32;
    banner[0x84..0x88].copy_from_slice(&sound.to_le_bytes());
    banner.extend(jingle());
    banner
}

fn push(bytes: &mut Vec<u8>, words: &[u32]) {
    bytes.extend(words.iter().flat_map(|w| w.to_le_bytes()));
}

/// What is heard while the shell jumps, lands and opens, and when the pearl is back. It is over
/// before 3 seconds, the most that the HOME menu plays.
fn sound() -> Vec<f32> {
    use Voice::{Bell, Bounce, Breath, Pop, Wood};
    const GAIN: f32 = 1.6;
    let note = Note::new;
    let step = (RETURN - OPENING) / 6.0;
    let rise = |i: f32| OPENING + 0.04 + i * step;
    let notes = [
        note(Breath, 69.0, JUMP, 0.34, 0.07),
        note(Bounce, 50.0, LANDING, 0.17, 0.2),
        note(Wood, 62.0, LANDING, 0.16, 0.12),
        note(Pop, 81.0, OPENING, 0.07, 0.14),
        note(Bell, 78.0, rise(0.0), 0.34, 0.12).pan(-0.4),
        note(Bell, 81.0, rise(1.0), 0.34, 0.12).pan(0.3),
        note(Bell, 83.0, rise(2.0), 0.34, 0.12).pan(-0.2),
        note(Bell, 88.0, rise(3.4), 0.4, 0.13).pan(0.4),
        note(Bell, 86.0, RETURN, 0.95, 0.15),
        note(Bell, 78.0, RETURN, 0.95, 0.06).pan(0.5),
        note(Wood, 74.0, RETURN, 0.6, 0.09).pan(-0.5),
        note(Wood, 62.0, RETURN, 0.6, 0.09),
    ];
    let samples = mix(&notes, 0.25);
    samples.iter().map(|sample| sample * GAIN).collect()
}

/// The two sides of the sound, at half the rate.
fn sides() -> [Vec<i16>; 2] {
    let samples = sound();
    [0, 1].map(|side| {
        let frames = samples.as_chunks::<4>().0.iter();
        frames
            .map(|f| (f[side] + f[side + 2]) / 2.0)
            .map(|s| (s.clamp(-1.0, 1.0) * f32::from(i16::MAX)) as i16)
            .collect()
    })
}

/// The sound as BCWAV.
fn jingle() -> Vec<u8> {
    let channels = sides().map(|side| -> Vec<u8> {
        let samples = side.iter();
        samples.flat_map(|sample| sample.to_le_bytes()).collect()
    });
    let frames = channels[0].len() as u32 / 2;
    assert!(frames < 3 * SAMPLE_RATE / 2, "the sound is too long");
    let length = channels[0].len().next_multiple_of(0x20);

    const INFO: usize = 0x40;
    const INFO_SIZE: usize = 0x80;
    const DATA: usize = INFO + INFO_SIZE;
    /// The samples are aligned, after the name and the size of their block.
    const START: usize = 0x20;
    let data_size = START + 2 * length;
    let size = DATA + data_size;

    let mut wave = b"CWAV".to_vec();
    push(&mut wave, &[0x0040_FEFF, 0x0201_0000, size as u32, 2]);
    push(&mut wave, &[0x7000, INFO as u32, INFO_SIZE as u32]);
    push(&mut wave, &[0x7001, DATA as u32, data_size as u32]);
    wave.resize(INFO, 0);

    wave.extend(b"INFO");
    // 16 bits per sample, without repeating.
    push(
        &mut wave,
        &[INFO_SIZE as u32, 1, SAMPLE_RATE / 2, 0, frames, 0],
    );
    // Where each channel is described, from the count of channels.
    push(&mut wave, &[2, 0x7100, 0x14, 0x7100, 0x28]);
    for index in 0..channels.len() {
        let start = START - 8 + index * length;
        push(&mut wave, &[0x1F00, start as u32, 0, u32::MAX, 0]);
    }
    wave.resize(DATA, 0);

    wave.extend(b"DATA");
    push(&mut wave, &[data_size as u32]);
    wave.resize(DATA + START, 0);
    for channel in channels {
        wave.extend(&channel);
        wave.resize(wave.len().next_multiple_of(0x20), 0);
    }
    wave
}

/// The sound as a file that any player opens.
pub fn wav() -> Vec<u8> {
    let [left, right] = sides();
    let samples = left.iter().zip(&right).flat_map(|(l, r)| [*l, *r]);
    let samples: Vec<u8> = samples.flat_map(|sample| sample.to_le_bytes()).collect();
    let mut wave = b"RIFF".to_vec();
    push(&mut wave, &[36 + samples.len() as u32]);
    wave.extend(b"WAVEfmt ");
    // Whole numbers, two sides, 16 bits.
    let rate = SAMPLE_RATE / 2;
    push(&mut wave, &[16, 0x0002_0001, rate, rate * 4, 0x0010_0004]);
    wave.extend(b"data");
    push(&mut wave, &[samples.len() as u32]);
    wave.extend(samples);
    wave
}

/// The LZ11 format of Nintendo.
fn compress(data: &[u8]) -> Vec<u8> {
    const WINDOW: usize = 0x1000;
    const LONGEST: usize = 0x110;
    const TRIES: usize = 128;
    let mut packed = (0x11 | (data.len() as u32) << 8).to_le_bytes().to_vec();
    let mut seen: HashMap<&[u8], Vec<usize>> = HashMap::new();
    let mut at = 0;
    while at < data.len() {
        let flags = packed.len();
        packed.push(0);
        for bit in (0..8).rev() {
            if at >= data.len() {
                break;
            }
            let same = |from: usize| {
                let pairs = data[at..].iter().zip(&data[from..]);
                pairs.take(LONGEST).take_while(|(a, b)| a == b).count()
            };
            let places = data.get(at..at + 3).and_then(|start| seen.get(start));
            let (length, from) = places
                .into_iter()
                .flat_map(|places| places.iter().rev().take(TRIES))
                .filter(|&&from| at - from <= WINDOW)
                .map(|&from| (same(from), from))
                .max()
                .unwrap_or((0, 0));
            let step = if length >= 3 {
                packed[flags] |= 1 << bit;
                let back = at - from - 1;
                if length > 0x10 {
                    packed.push(((length - 0x11) >> 4) as u8);
                    packed.push(((length - 0x11) << 4) as u8 | (back >> 8) as u8);
                } else {
                    packed.push(((length - 1) << 4) as u8 | (back >> 8) as u8);
                }
                packed.push(back as u8);
                length
            } else {
                packed.push(data[at]);
                1
            };
            for place in at..at + step {
                if let Some(start) = data.get(place..place + 3) {
                    seen.entry(start).or_default().push(place);
                }
            }
            at += step;
        }
    }
    packed.resize(packed.len().next_multiple_of(4), 0);
    packed
}
