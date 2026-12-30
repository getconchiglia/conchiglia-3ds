//! Plays the sounds of Conchiglia, rendered by `build.rs`.
//!
//! The chip that does it, the DSP, needs a program by Nintendo that cannot be distributed. Its
//! owner copies it from the console to `3ds/dspfirm.cdc` on the SD card, where every homebrew
//! program looks for it.

use ctru::linear::LinearAllocator;
use ctru::services::ndsp::wave::Wave;
use ctru::services::ndsp::{AudioFormat, AudioMix, Ndsp};

#[derive(Clone, Copy, PartialEq)]
pub enum Sound {
    Move,
    Click,
    Open,
    Close,
    Ready,
    Error,
    Play,
}

macro_rules! sample {
    ($name:literal) => {
        include_bytes!(concat!(env!("OUT_DIR"), "/", $name, ".pcm"))
    };
}

/// In the order of [`Sound`].
static SAMPLES: [&[u8]; 7] = [
    sample!("move"),
    sample!("click"),
    sample!("open"),
    sample!("close"),
    sample!("ready"),
    sample!("error"),
    sample!("play"),
];

const RATE: f32 = 24_000.0;
/// How many sounds can be heard at once.
const VOICES: u8 = 8;

type Samples = Box<[u8], LinearAllocator>;

pub struct Player {
    /// What each channel plays. They stay in the same place, since the console reads them, and
    /// they come before `dsp` to end before it.
    voices: Vec<Option<Wave<Samples>>>,
    next: u8,
    dsp: Ndsp,
}

impl Player {
    /// `None` without the program for the DSP, or if it does not work.
    pub fn new() -> Option<Self> {
        let dsp = Ndsp::new().ok()?;
        for id in 0..VOICES {
            let mut channel = dsp.channel(id).ok()?;
            channel.set_format(AudioFormat::PCM16Stereo);
            channel.set_sample_rate(RATE);
            channel.set_mix(&AudioMix::default());
        }
        Some(Self {
            voices: (0..VOICES).map(|_| None).collect(),
            next: 0,
            dsp,
        })
    }

    pub fn play(&mut self, sound: Sound) {
        // In turn, so that a sound does not cut the previous one.
        let id = self.next;
        self.next = (id + 1) % VOICES;
        let voice = &mut self.voices[usize::from(id)];
        // Ends what is still on this channel.
        *voice = None;
        let samples = SAMPLES[sound as usize];
        // Where the DSP can read them. A sound is not worth stopping for.
        let mut copy = Vec::new_in(LinearAllocator);
        if copy.try_reserve_exact(samples.len()).is_err() {
            return;
        }
        copy.extend_from_slice(samples);
        let wave = Wave::new(copy.into_boxed_slice(), AudioFormat::PCM16Stereo, false);
        let wave = voice.insert(wave);
        if let Ok(mut channel) = self.dsp.channel(id) {
            // It is new, so nothing else can be playing it.
            let _ = channel.queue_wave(wave);
        }
    }
}
