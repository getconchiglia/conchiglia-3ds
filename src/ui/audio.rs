//! Plays the sounds of Conchiglia, rendered by `build.rs`.
//!
//! It uses CSND, the older of the two ways to do it. The other one, NDSP, is
//! silent unless `dspfirm.cdc` has been copied from the console to the SD card.

use std::ffi::c_void;

use ctru::linear::LinearAllocator;

mod ffi {
    use std::ffi::c_void;

    /// 16 bits per sample, played once, smoothed.
    pub const FORMAT: u32 = 1 << 12 | 2 << 10 | 1 << 6;

    unsafe extern "C" {
        /// The channels that can be used, one for each bit.
        pub static csndChannels: u32;
        pub fn csndInit() -> i32;
        pub fn csndExit();
        pub fn csndExecCmds(wait: bool) -> i32;
        pub fn CSND_FlushDataCache(address: *const c_void, size: u32) -> i32;
        pub fn CSND_SetPlayState(channel: u32, state: u32);
        pub fn csndPlaySound(
            channel: i32,
            flags: u32,
            sample_rate: u32,
            volume: f32,
            pan: f32,
            data: *mut c_void,
            repeated: *mut c_void,
            size: u32,
        ) -> i32;
    }
}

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

/// In the order of [`Sound`]. All of the left side, then all of the right one.
static SAMPLES: [&[u8]; 7] = [
    sample!("move"),
    sample!("click"),
    sample!("open"),
    sample!("close"),
    sample!("ready"),
    sample!("error"),
    sample!("play"),
];

const RATE: u32 = 24_000;

pub struct Player {
    /// Where the audio hardware can read them.
    sounds: Vec<Box<[u8], LinearAllocator>>,
    /// A left and a right channel for each sound that can be heard at once.
    voices: Vec<[u32; 2]>,
    next: usize,
}

impl Player {
    /// `None` when the console does not let us play.
    pub fn new() -> Option<Self> {
        // SAFETY: `drop` ends what this begins.
        if unsafe { ffi::csndInit() } < 0 {
            return None;
        }
        // SAFETY: written only by the call above.
        let allowed = unsafe { ffi::csndChannels };
        let channels: Vec<_> = (0..32).filter(|c| allowed >> c & 1 == 1).collect();
        let sounds = SAMPLES
            .iter()
            .map(|samples| {
                let mut sound = Vec::with_capacity_in(samples.len(), LinearAllocator);
                sound.extend_from_slice(samples);
                // The hardware does not see what is still in the cache.
                // SAFETY: the address and the size are those of the buffer.
                unsafe { ffi::CSND_FlushDataCache(sound.as_ptr().cast(), sound.len() as u32) };
                sound.into_boxed_slice()
            })
            .collect();
        Some(Self {
            sounds,
            voices: channels.as_chunks().0.to_vec(),
            next: 0,
        })
    }

    pub fn play(&mut self, sound: Sound) {
        // In turn, so that a sound does not cut the previous one.
        let Some(voice) = self.voices.get(self.next) else {
            return;
        };
        self.next = (self.next + 1) % self.voices.len();
        let sound = &self.sounds[sound as usize];
        let (left, right) = sound.split_at(sound.len() / 2);
        for (channel, side, pan) in [(voice[0], left, -1.0), (voice[1], right, 1.0)] {
            let data: *mut c_void = side.as_ptr().cast_mut().cast();
            // SAFETY: the samples are only read, and live until `drop` has
            // stopped every channel.
            unsafe {
                ffi::CSND_SetPlayState(channel, 0);
                let size = side.len() as u32;
                ffi::csndPlaySound(
                    channel as i32,
                    ffi::FORMAT,
                    RATE,
                    1.0,
                    pan,
                    data,
                    data,
                    size,
                );
            }
        }
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        // SAFETY: `new` succeeded, and nothing plays after this.
        unsafe {
            for channel in self.voices.as_flattened() {
                ffi::CSND_SetPlayState(*channel, 0);
            }
            ffi::csndExecCmds(true);
            ffi::csndExit();
        }
    }
}
