//! Images in memory, before they become textures.

use std::io::{self, BufRead, Seek};

#[derive(Clone, Debug, PartialEq)]
pub struct Picture {
    pub width: usize,
    pub height: usize,
    /// Four bytes for each pixel, by rows from the top.
    pub rgba: Vec<u8>,
}

impl Picture {
    /// Calls `color` with the center of every pixel. Components go from 0 to 1.
    pub fn paint(width: usize, height: usize, color: impl Fn(f32, f32) -> [f32; 4]) -> Self {
        let mut rgba = Vec::with_capacity(width * height * 4);
        for y in 0..height {
            for x in 0..width {
                let pixel = color(x as f32 + 0.5, y as f32 + 0.5);
                rgba.extend(pixel.map(|c| (c.clamp(0.0, 1.0) * 255.0 + 0.5) as u8));
            }
        }
        Self {
            width,
            height,
            rgba,
        }
    }

    pub fn from_png(source: impl BufRead + Seek) -> io::Result<Self> {
        /// Larger files are not covers, and might not fit in memory.
        const MAX_SIDE: u32 = 1024;
        let mut decoder = png::Decoder::new(source);
        decoder.set_transformations(png::Transformations::ALPHA | png::Transformations::STRIP_16);
        let mut reader = decoder.read_info()?;
        let info = reader.info();
        if info.width > MAX_SIDE || info.height > MAX_SIDE {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "too large"));
        }
        let size = reader
            .output_buffer_size()
            .ok_or_else(|| io::Error::from(io::ErrorKind::InvalidData))?;
        let mut bytes = vec![0; size];
        let frame = reader.next_frame(&mut bytes)?;
        bytes.truncate(frame.buffer_size());
        let rgba = match frame.color_type {
            png::ColorType::GrayscaleAlpha => bytes
                .as_chunks::<2>()
                .0
                .iter()
                .flat_map(|p| [p[0], p[0], p[0], p[1]])
                .collect(),
            _ => bytes,
        };
        Ok(Self {
            width: frame.width as usize,
            height: frame.height as usize,
            rgba,
        })
    }

    /// Shrinks the picture to fit in `side`, averaging the pixels it merges.
    pub fn fit(self, side: usize) -> Self {
        let largest = self.width.max(self.height);
        if largest <= side {
            return self;
        }
        let scaled = |length: usize| (length * side / largest).max(1);
        let (width, height) = (scaled(self.width), scaled(self.height));
        let mut rgba = Vec::with_capacity(width * height * 4);
        for y in 0..height {
            let rows = y * self.height / height..((y + 1) * self.height).div_ceil(height);
            for x in 0..width {
                let columns = x * self.width / width..((x + 1) * self.width).div_ceil(width);
                let mut sum = [0u32; 4];
                for row in rows.clone() {
                    for column in columns.clone() {
                        let at = (row * self.width + column) * 4;
                        for (total, value) in sum.iter_mut().zip(&self.rgba[at..at + 4]) {
                            *total += u32::from(*value);
                        }
                    }
                }
                let count = (rows.len() * columns.len()) as u32;
                rgba.extend(sum.map(|s| (s / count) as u8));
            }
        }
        Self {
            width,
            height,
            rgba,
        }
    }

    /// A vivid color that goes with the picture, for the lights behind the glass.
    pub fn glow(&self) -> [u8; 3] {
        // Gray pixels say little about the mood of a picture, so colorful ones
        // count more.
        let mut sum = [0u64; 3];
        let mut weights = 0;
        for pixel in self.rgba.as_chunks::<4>().0.iter().filter(|p| p[3] > 127) {
            let high = pixel[..3].iter().max().copied().unwrap_or(0);
            let low = pixel[..3].iter().min().copied().unwrap_or(0);
            let weight = u64::from(high - low);
            for (total, value) in sum.iter_mut().zip(pixel) {
                *total += u64::from(*value) * weight;
            }
            weights += weight;
        }
        let pixels = (self.rgba.len() / 4) as u64;
        if weights < pixels * 8 {
            return [64, 168, 178];
        }
        let mean = sum.map(|s| (s / weights) as f32);
        let high = mean.iter().fold(1.0f32, |a, b| a.max(*b));
        mean.map(|c| (c / high * 235.0) as u8)
    }
}

/// Where a texture of `width` keeps the pixel at `x`, `y`: in tiles of 8 by 8
/// pixels, whose bits are interleaved.
pub fn swizzle(x: usize, y: usize, width: usize) -> usize {
    let spread = |n: usize| (n & 1) | (n & 2) << 1 | (n & 4) << 2;
    let tile = (y / 8) * (width / 8) + x / 8;
    tile * 64 + (spread(x) | spread(y) << 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn solid(width: usize, height: usize, pixel: [u8; 4]) -> Picture {
        Picture {
            width,
            height,
            rgba: pixel.repeat(width * height),
        }
    }

    #[test]
    fn fits_without_changing_colors() {
        let small = solid(300, 150, [10, 200, 30, 255]).fit(128);
        assert_eq!(small, solid(128, 64, [10, 200, 30, 255]));
        let same = solid(20, 10, [1, 2, 3, 4]);
        assert_eq!(same.clone().fit(128), same);
    }

    #[test]
    fn reads_png() {
        for (color, bytes) in [
            (png::ColorType::Rgb, vec![9, 8, 7]),
            (png::ColorType::Grayscale, vec![9]),
        ] {
            let mut file = Vec::new();
            let mut encoder = png::Encoder::new(&mut file, 1, 1);
            encoder.set_color(color);
            let mut writer = encoder.write_header().unwrap();
            writer.write_image_data(&bytes).unwrap();
            writer.finish().unwrap();
            let picture = Picture::from_png(io::Cursor::new(file)).unwrap();
            assert_eq!((picture.rgba[0], picture.rgba[3]), (9, 255), "{color:?}");
        }
        assert!(Picture::from_png(io::Cursor::new(b"nope")).is_err());
    }

    #[test]
    fn glows_in_its_own_color() {
        let [r, g, b] = solid(4, 4, [100, 20, 20, 255]).glow();
        assert!(r > 200 && g < 100 && b < 100);
        assert_eq!(solid(4, 4, [90, 90, 90, 255]).glow(), [64, 168, 178]);
    }

    #[test]
    fn swizzle_reaches_every_pixel_once() {
        let mut seen: Vec<_> = (0..16 * 32).map(|i| swizzle(i % 16, i / 16, 16)).collect();
        assert_eq!((seen[1], seen[16], seen[8]), (1, 2, 64));
        seen.sort();
        assert!(seen.into_iter().eq(0..16 * 32));
    }
}
