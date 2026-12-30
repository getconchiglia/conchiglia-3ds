//! Makes the pictures of the HOME menu: the icon, and the banner of the upper screen, where the
//! shell jumps and opens. `assets/banner.sh` runs this, before and after the converter.

mod model;
mod motion;
mod pack;

use std::fs::{self, File};
use std::path::Path;
use std::{env, io};

use conchiglia_core::icon::render::{WHOLE, draw};
use conchiglia_core::icon::{SQUARE, paint};
use motion::{LENGTH, parts};

fn main() -> io::Result<()> {
    let arguments: Vec<_> = env::args().skip(1).collect();
    match arguments.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["icon", side, file] => {
            let side = side.parse().map_err(io::Error::other)?;
            save(Path::new(file), (side, side), &icon(side))
        }
        ["model", folder] => model::write(Path::new(folder)),
        ["pack", cgfx, banner] => fs::write(banner, pack::banner(&fs::read(cgfx)?)),
        ["preview", folder] => preview(Path::new(folder)),
        _ => Err(io::Error::other(
            "icon <side> <png> | model <folder> | pack <cgfx> <banner> | preview <folder>",
        )),
    }
}

/// The icon without its transparency, since the HOME menu rounds the corners.
fn icon(side: usize) -> Vec<u8> {
    let rgba = paint(side, &SQUARE);
    let pixels = rgba.as_chunks::<4>().0.iter();
    pixels
        .flat_map(|&[red, green, blue, _]| [red, green, blue])
        .collect()
}

/// Saves a picture without transparency.
fn save(file: &Path, (width, height): (usize, usize), colors: &[u8]) -> io::Result<()> {
    let mut encoder = png::Encoder::new(File::create(file)?, width as u32, height as u32);
    encoder.set_color(png::ColorType::Rgb);
    encoder.write_header()?.write_image_data(colors)?;
    Ok(())
}

/// What the banner looks like: 30 pictures for each second, and its sound.
fn preview(folder: &Path) -> io::Result<()> {
    const RATE: f32 = 30.0;
    let parts = parts();
    for index in 0..(LENGTH * RATE) as usize {
        let seen = parts.iter().filter_map(|part| {
            let place = (part.place)(index as f32 / RATE)?;
            Some((&part.mesh, place.matrix()))
        });
        let things: Vec<_> = seen.collect();
        let picture = draw(WHOLE, &things, |_, _| [233.0, 235.0, 238.0]);
        let (width, height) = (WHOLE.width, WHOLE.height);
        let file = folder.join(format!("{index:03}.png"));
        save(&file, (width, height), &picture)?;
    }
    fs::write(folder.join("sound.wav"), pack::wav())
}
