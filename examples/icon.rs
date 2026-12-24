//! Draws `assets/icon.png`, the icon of Conchiglia as the console wants it.

use std::fs::File;
use std::io;

use conchiglia_core::icon::{filled, paint};

const SIDE: u32 = 48;

fn main() -> io::Result<()> {
    // The HOME menu rounds the corners itself, and does not support transparency.
    let rgba = paint(SIDE as usize, |x, y| Some(filled(x, y)));
    let file = File::create(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/icon.png"))?;
    let mut encoder = png::Encoder::new(file, SIDE, SIDE);
    encoder.set_color(png::ColorType::Rgba);
    encoder.write_header()?.write_image_data(&rgba)?;
    Ok(())
}
