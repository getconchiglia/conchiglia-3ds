//! Images in memory, before they become textures.

use std::io::{self, BufRead, Seek};

use crate::glass::solid;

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
        self.scaled(scaled(self.width), scaled(self.height))
    }

    /// The square in the middle of the picture, this large and with round corners.
    pub fn tile(&self, side: usize, radius: f32) -> Self {
        let length = self.width.min(self.height);
        let (left, top) = ((self.width - length) / 2, (self.height - length) / 2);
        let rows = (top..top + length).flat_map(|row| {
            let from = (row * self.width + left) * 4;
            &self.rgba[from..from + length * 4]
        });
        let square = Self {
            width: length,
            height: length,
            rgba: rows.copied().collect(),
        };
        let mut tile = square.scaled(side, side);
        let corners = solid(side, side, radius).rgba;
        for (pixel, mask) in tile.rgba.iter_mut().zip(corners).skip(3).step_by(4) {
            *pixel = (u16::from(*pixel) * u16::from(mask) / 255) as u8;
        }
        tile
    }

    fn scaled(&self, width: usize, height: usize) -> Self {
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
    fn tiles_are_the_middle() {
        // One column of each color on the sides, and two in between.
        let row = [
            [9, 0, 0, 255],
            [0, 8, 0, 255],
            [0, 8, 0, 255],
            [0, 0, 7, 255],
        ];
        let picture = Picture {
            width: 4,
            height: 2,
            rgba: row.repeat(2).concat(),
        };
        let tile = picture.tile(20, 5.0);
        assert_eq!((tile.width, tile.height), (20, 20));
        let middle = (10 * 20 + 10) * 4;
        assert_eq!(tile.rgba[middle..middle + 4], [0, 8, 0, 255]);
        assert_eq!(tile.rgba[3], 0);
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
    fn swizzle_reaches_every_pixel_once() {
        let mut seen: Vec<_> = (0..16 * 32).map(|i| swizzle(i % 16, i / 16, 16)).collect();
        assert_eq!((seen[1], seen[16], seen[8]), (1, 2, 64));
        seen.sort();
        assert!(seen.into_iter().eq(0..16 * 32));
    }
}
