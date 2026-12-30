//! Renders the interface sounds and links the graphics libraries of devkitPro.

use std::env;
use std::fs;
use std::path::Path;

use conchiglia_core::sound::{Sound, render};

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let out = env::var("OUT_DIR").expect("set by Cargo");
    for (name, sound) in [
        ("move", Sound::Move),
        ("click", Sound::Click),
        ("open", Sound::Open),
        ("close", Sound::Close),
        ("ready", Sound::Ready),
        ("error", Sound::Error),
        ("play", Sound::Play),
    ] {
        // Half the sample rate is plenty for the speakers of the console, which
        // are quieter than those of a computer.
        const GAIN: f32 = 3.0;
        let frames = render(sound);
        let frames = frames.as_chunks::<4>().0.iter();
        let samples = frames.flat_map(|f| [f[0] + f[2], f[1] + f[3]]);
        let samples: Vec<u8> = samples
            .map(|sum| (sum / 2.0 * GAIN).clamp(-1.0, 1.0) * f32::from(i16::MAX))
            .flat_map(|sample| (sample as i16).to_le_bytes())
            .collect();
        fs::write(Path::new(&out).join(name).with_extension("pcm"), samples)
            .expect("the output folder is writable");
    }

    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("horizon") {
        let devkitpro = env::var("DEVKITPRO").unwrap_or_else(|_| "/opt/devkitpro".into());
        println!("cargo:rustc-link-search=native={devkitpro}/libctru/lib");
        println!("cargo:rustc-link-lib=static=citro2d");
        println!("cargo:rustc-link-lib=static=citro3d");
        // They use functions of libctru that nothing else does, so the linker has
        // to look into it again after them.
        println!("cargo:rustc-link-arg=-lctru");
    }
}
