//! Reads QR codes in the pictures of the camera.

use quircs::Quirc;

use crate::picture::Picture;

/// What the camera takes. Smaller pictures are not sharp enough: at a distance where
/// it can focus, the code of a screen fills a third of them.
pub const WIDTH: usize = 640;
pub const HEIGHT: usize = 480;
/// Two bytes for each pixel: five bits of red, six of green and five of blue.
pub const BYTES: usize = WIDTH * HEIGHT * 2;

fn color(pixel: [u8; 2]) -> [u8; 3] {
    let pixel = u16::from_le_bytes(pixel);
    let (red, green, blue) = (pixel >> 11, pixel >> 5 & 63, pixel & 31);
    [(red << 3) as u8, (green << 2) as u8, (blue << 3) as u8]
}

/// The text of the first code that can be read.
pub fn read(photo: &[u8]) -> Option<String> {
    let light = |p: &[u8; 2]| {
        let [red, green, blue] = color(*p).map(u32::from);
        ((red * 5 + green * 9 + blue * 2) / 16) as u8
    };
    let gray: Vec<u8> = photo.as_chunks().0.iter().map(light).collect();
    if gray.len() != WIDTH * HEIGHT {
        return None;
    }
    let mut reader = Quirc::default();
    let mut texts = reader.identify(WIDTH, HEIGHT, &gray).filter_map(|code| {
        let data = code.ok()?.decode().ok()?;
        String::from_utf8(data.payload).ok()
    });
    texts.next()
}

/// Half as large, to show it.
pub fn preview(photo: &[u8]) -> Picture {
    let (width, height) = (WIDTH / 2, HEIGHT / 2);
    let mut rgba = Vec::with_capacity(width * height * 4);
    for row in photo.as_chunks::<{ WIDTH * 2 }>().0.iter().step_by(2) {
        for pixel in row.as_chunks().0.iter().step_by(2) {
            let [red, green, blue] = color(*pixel);
            rgba.extend([red, green, blue, 255]);
        }
    }
    Picture {
        width,
        height,
        rgba,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use conchiglia_core::cloud::Account;
    use qrcodegen::{QrCode, QrCodeEcc};

    const CODE: &str = "conchiglia:http://192.168.1.5:8766#ada:abcde-fghij-kmnpq-rstuv-wxyz2-34567";

    /// Random numbers, always the same.
    fn noise(seed: &mut u32) -> f32 {
        *seed ^= *seed << 13;
        *seed ^= *seed >> 17;
        *seed ^= *seed << 5;
        *seed as f32 / u32::MAX as f32
    }

    /// A code on a screen, as the camera may see it: turned, seen from one side, out of
    /// focus, with little light and with noise. `size` is that of a module in pixels.
    fn photo(size: f32, turn: f32, tilt: f32, blur: i32) -> Vec<u8> {
        let code = QrCode::encode_text(CODE, QrCodeEcc::Low).unwrap();
        let middle = code.size() as f32 / 2.0;
        let (sin, cos) = turn.sin_cos();
        let light = |x: f32, y: f32| {
            let (x, y) = (x - WIDTH as f32 / 2.0, y - HEIGHT as f32 / 2.0);
            let far = size * (1.0 + tilt * x / WIDTH as f32);
            let (x, y) = ((x * cos - y * sin) / far, (x * sin + y * cos) / far);
            let edge = middle + 4.0;
            if x.abs() > edge || y.abs() > edge {
                return 0.15;
            }
            let at = |v: f32| (v + middle).floor() as i32;
            if code.get_module(at(x), at(y)) {
                0.1
            } else {
                0.7
            }
        };
        let mut seed = 7;
        let mut bytes = Vec::with_capacity(BYTES);
        for y in 0..HEIGHT {
            for x in 0..WIDTH {
                let around = (-blur..=blur).flat_map(|v| (-blur..=blur).map(move |u| (u, v)));
                let sum: f32 = around
                    .map(|(u, v)| light(x as f32 + u as f32, y as f32 + v as f32))
                    .sum();
                let seen = sum / ((2 * blur + 1).pow(2) as f32);
                let value = (seen + noise(&mut seed) * 0.1).clamp(0.0, 1.0);
                let (five, six) = ((value * 31.0) as u16, (value * 63.0) as u16);
                bytes.extend((five << 11 | six << 5 | five).to_le_bytes());
            }
        }
        bytes
    }

    #[test]
    fn reads_what_the_camera_sees() {
        for (size, turn, tilt, blur) in [
            (4.0, 0.0, 0.0, 0),
            (4.0, 0.2, 0.2, 1),
            (6.0, -0.5, 0.3, 2),
            (9.0, 3.0, -0.3, 3),
        ] {
            let text = read(&photo(size, turn, tilt, blur));
            assert_eq!(text.as_deref(), Some(CODE), "{size} {turn} {tilt} {blur}");
        }
        let account = Account::from_code(CODE).unwrap();
        assert_eq!(account.user, "ada");
    }

    #[test]
    fn survives_pictures_without_a_code() {
        assert_eq!(read(&[]), None);
        assert_eq!(read(&vec![0; BYTES]), None);
        let mut seed = 1;
        let snow: Vec<u8> = (0..BYTES)
            .map(|_| (noise(&mut seed) * 255.0) as u8)
            .collect();
        assert_eq!(read(&snow), None);
        // Half of a code, and one with a scratch across it.
        let whole = photo(8.0, 0.1, 0.0, 0);
        let mut half = whole.clone();
        half[BYTES / 2..].fill(0);
        assert_eq!(read(&half), None);
        let mut scratched = whole;
        for row in scratched.as_chunks_mut::<{ WIDTH * 2 }>().0 {
            row[WIDTH - 40..WIDTH + 40].fill(0xFF);
        }
        assert_eq!(read(&scratched), None);
    }

    #[test]
    fn shows_the_colors() {
        let mut photo = vec![0; BYTES];
        photo[..2].copy_from_slice(&0xF800_u16.to_le_bytes());
        photo[4..6].copy_from_slice(&0x07E0_u16.to_le_bytes());
        let last = (HEIGHT - 2) * WIDTH + WIDTH - 2;
        photo[last * 2..last * 2 + 2].copy_from_slice(&0x001F_u16.to_le_bytes());
        let picture = preview(&photo);
        assert_eq!((picture.width, picture.height), (320, 240));
        assert_eq!(picture.rgba[..8], [248, 0, 0, 255, 0, 252, 0, 255]);
        assert_eq!(picture.rgba[320 * 240 * 4 - 4..], [0, 0, 248, 255]);
    }
}
