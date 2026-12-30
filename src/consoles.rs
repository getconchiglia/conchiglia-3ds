//! The consoles whose games the launcher starts, as the user sees them: their names, and a
//! drawing of each.

use conchiglia_core::nds::Console;

use crate::glass::{distance, over};
use crate::picture::Picture;

/// In the order of the menu.
pub const CONSOLES: [Console; 2] = [Console::Ds, Console::Gba];

pub fn place(console: Console) -> usize {
    CONSOLES.iter().position(|c| *c == console).unwrap_or(0)
}

pub fn name(console: Console) -> &'static str {
    match console {
        Console::Ds => "Nintendo DS",
        Console::Gba => "Game Boy Advance",
    }
}

/// Among other words.
pub fn short(console: Console) -> &'static str {
    match console {
        Console::Ds => "DS",
        Console::Gba => "GBA",
    }
}

type Rgb = [f32; 3];

const PEARL: [Rgb; 2] = [[0.99, 0.96, 0.93], [0.80, 0.74, 0.75]];
const VIOLET: [Rgb; 2] = [[0.71, 0.64, 1.0], [0.40, 0.32, 0.77]];
const PLUM: [Rgb; 2] = [[0.45, 0.37, 0.80], [0.30, 0.23, 0.60]];
const INK: [Rgb; 2] = [[0.16, 0.20, 0.26], [0.09, 0.12, 0.16]];
const SEA: [Rgb; 2] = [[0.55, 0.92, 0.88], [0.13, 0.46, 0.58]];
const SUNSET: [Rgb; 2] = [[1.0, 0.79, 0.56], [0.93, 0.40, 0.50]];
const SHADE: [Rgb; 2] = [[0.56, 0.51, 0.54], [0.44, 0.39, 0.43]];

/// A rounded rectangle in a drawing that is 100 wide and tall.
struct Part {
    /// The upper left corner.
    at: (f32, f32),
    size: (f32, f32),
    radius: f32,
    /// From the top to the bottom.
    colors: [Rgb; 2],
    finish: Finish,
}

#[derive(Clone, Copy, PartialEq)]
enum Finish {
    /// Rounded edges that catch the light, and a shadow around.
    Shell,
    /// A reflection across it.
    Screen,
    Flat,
}

const fn part(
    (left, top, right, bottom): (f32, f32, f32, f32),
    radius: f32,
    colors: [Rgb; 2],
    finish: Finish,
) -> Part {
    Part {
        at: (left, top),
        size: (right - left, bottom - top),
        radius,
        colors,
        finish,
    }
}

const fn button(x: f32, y: f32, radius: f32, colors: [Rgb; 2]) -> Part {
    let sides = (x - radius, y - radius, x + radius, y + radius);
    part(sides, radius, colors, Finish::Flat)
}

/// One arm of the directional pad.
const fn arm(x: f32, y: f32, width: f32, height: f32) -> Part {
    let (w, h) = (width / 2.0, height / 2.0);
    part((x - w, y - h, x + w, y + h), 1.0, INK, Finish::Flat)
}

/// Open, with its two screens.
const DS: [Part; 17] = [
    part((25.0, 45.0, 75.0, 55.0), 3.0, SHADE, Finish::Flat),
    part((10.0, 6.0, 90.0, 49.0), 8.0, PEARL, Finish::Shell),
    part((10.0, 51.0, 90.0, 94.0), 8.0, PEARL, Finish::Shell),
    part((27.0, 10.5, 73.0, 44.5), 3.5, INK, Finish::Flat),
    part((30.0, 13.5, 70.0, 41.5), 1.5, SEA, Finish::Screen),
    part((27.0, 55.5, 73.0, 89.5), 3.5, INK, Finish::Flat),
    part((30.0, 58.5, 70.0, 86.5), 1.5, SUNSET, Finish::Screen),
    // The speakers.
    button(18.5, 24.0, 1.3, SHADE),
    button(18.5, 29.0, 1.3, SHADE),
    button(81.5, 24.0, 1.3, SHADE),
    button(81.5, 29.0, 1.3, SHADE),
    arm(18.5, 69.0, 11.0, 3.8),
    arm(18.5, 69.0, 3.8, 11.0),
    button(81.5, 64.6, 2.0, INK),
    button(81.5, 73.4, 2.0, INK),
    button(77.1, 69.0, 2.0, INK),
    button(85.9, 69.0, 2.0, INK),
];

/// Seen from the front, with the two buttons on its shoulders.
const GBA: [Part; 15] = [
    part((7.0, 20.0, 34.0, 40.0), 7.0, PLUM, Finish::Shell),
    part((66.0, 20.0, 93.0, 40.0), 7.0, PLUM, Finish::Shell),
    part((2.0, 24.0, 98.0, 79.0), 20.0, VIOLET, Finish::Shell),
    part((26.0, 29.0, 74.0, 69.0), 5.0, INK, Finish::Flat),
    part((31.0, 34.0, 69.0, 60.0), 1.5, SEA, Finish::Screen),
    arm(14.5, 46.0, 14.0, 4.8),
    arm(14.5, 46.0, 4.8, 14.0),
    button(81.0, 49.5, 3.7, SUNSET),
    button(90.0, 43.5, 3.7, SUNSET),
    button(19.5, 61.5, 1.6, PLUM),
    button(19.5, 67.0, 1.6, PLUM),
    // The speaker.
    button(80.0, 63.0, 1.3, PLUM),
    button(84.5, 61.0, 1.3, PLUM),
    button(80.0, 68.0, 1.3, PLUM),
    button(84.5, 66.0, 1.3, PLUM),
];

impl Part {
    /// How far the shadow of a shell goes.
    const SHADOW: f32 = 5.0;

    /// Paints it over what is already at a point. `scale` is the size of a pixel.
    fn paint(&self, below: [f32; 4], x: f32, y: f32, scale: f32) -> [f32; 4] {
        let (x, y) = (x - self.at.0, y - self.at.1);
        let (width, height) = self.size;
        let reach = if self.finish == Finish::Shell {
            Self::SHADOW + 2.0
        } else {
            scale
        };
        // Most parts are small, and the console is slow.
        if x < -reach || y < -reach || x > width + reach || y > height + reach {
            return below;
        }
        let mut below = below;
        if self.finish == Finish::Shell {
            let (away, _) = distance(x, y - 1.5, width, height, self.radius);
            let fade = (1.0 - away.max(0.0) / Self::SHADOW).clamp(0.0, 1.0);
            below = over(below, [0.0, 0.0, 0.0, 0.32 * fade * fade]);
        }
        let (edge, normal) = distance(x, y, width, height, self.radius);
        let inside = (0.5 - edge / scale).clamp(0.0, 1.0);
        if inside == 0.0 {
            return below;
        }
        let down = (y / height).clamp(0.0, 1.0);
        let shine = match self.finish {
            Finish::Flat => 0.0,
            Finish::Screen if x / width + down * 0.6 < 0.62 => 0.20,
            Finish::Screen => 0.0,
            Finish::Shell => {
                let rim = (1.0 + edge / 2.2).clamp(0.0, 1.0);
                -normal[1] * 0.45 * rim + 0.10 * (1.0 - down * 2.0).max(0.0)
            }
        };
        let color = |i: usize| {
            let [top, bottom] = self.colors.map(|c| c[i]);
            let plain = top + (bottom - top) * down;
            // Light goes toward white, and the lower edge toward black.
            if shine > 0.0 {
                plain + (1.0 - plain) * shine
            } else {
                plain * (1.0 + shine)
            }
        };
        over(below, [color(0), color(1), color(2), inside])
    }
}

/// The drawing of a console, as wide as it is tall.
pub fn icon(console: Console, side: usize) -> Picture {
    let parts = match console {
        Console::Ds => DS.as_slice(),
        Console::Gba => GBA.as_slice(),
    };
    let scale = 100.0 / side as f32;
    Picture::paint(side, side, |x, y| {
        let paint = |below, part: &Part| part.paint(below, x * scale, y * scale, scale);
        parts.iter().fold([0.0; 4], paint)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn consoles_are_in_their_place() {
        for console in CONSOLES {
            assert_eq!(CONSOLES[place(console)], console);
        }
        assert_ne!(place(Console::Ds), place(Console::Gba));
    }

    #[test]
    fn draws_each_console() {
        let pixel = |picture: &Picture, x: usize, y: usize| {
            let at = (y * picture.width + x) * 4;
            <[u8; 4]>::try_from(&picture.rgba[at..at + 4]).unwrap()
        };
        for side in [50, 100, 128] {
            let at = |percent: usize| percent * side / 100;
            let [ds, gba] = CONSOLES.map(|console| icon(console, side));
            assert_eq!((ds.width, ds.height), (side, side));
            for picture in [&ds, &gba] {
                assert_eq!(pixel(picture, 0, 0)[3], 0, "nothing in the corners");
                assert_eq!(pixel(picture, side - 1, side - 1)[3], 0);
            }
            // Two screens in one, and a single one in the other.
            let screen = |picture, y| {
                let [r, _, b, a] = pixel(picture, at(62), at(y));
                assert_eq!(a, 255);
                (b > r, r > b)
            };
            assert_eq!(screen(&ds, 28), (true, false), "the sea above");
            assert_eq!(screen(&ds, 72), (false, true), "the sunset below");
            assert_eq!(screen(&gba, 47), (true, false));
            assert_eq!(pixel(&gba, at(50), at(90))[3], 0, "it is wider than tall");
        }
    }
}
