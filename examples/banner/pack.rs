//! Puts a model and a sound together the way the HOME menu wants them.
//! See <https://www.3dbrew.org/wiki/CBMD> and <https://www.3dbrew.org/wiki/BCWAV>.

use std::collections::HashMap;

use crate::shell::OPENING;
use conchiglia_core::sound::{SAMPLE_RATE, Sound, render};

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

/// What Conchiglia plays when it is ready, at the moment the shell opens.
fn sound() -> Vec<f32> {
    const GAIN: f32 = 3.0;
    let mut samples = vec![0.0; (OPENING * SAMPLE_RATE as f32) as usize * 2];
    samples.extend(render(Sound::Ready).iter().map(|s| s * GAIN));
    samples
}

/// The sound as BCWAV.
fn jingle() -> Vec<u8> {
    let samples = sound();
    // Two channels, at half the rate.
    let channel = |side: usize| -> Vec<u8> {
        let frames = samples.as_chunks::<4>().0.iter();
        frames
            .map(|f| (f[side] + f[side + 2]) / 2.0)
            .flat_map(|s| ((s.clamp(-1.0, 1.0) * f32::from(i16::MAX)) as i16).to_le_bytes())
            .collect()
    };
    let channels = [channel(0), channel(1)];
    let frames = channels[0].len() as u32 / 2;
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
