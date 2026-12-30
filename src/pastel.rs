//! Paints the parts of the interface that never change: white cards with a soft shadow on light
//! paper, the ring around the selection, the frames of the games and the colored signs of the
//! tools. All of them are drawn for Conchiglia.
//!
//! The console could not compute this for every frame, so it happens once, when the launcher
//! starts.

use crate::glass::{distance, over, shape};
use crate::picture::Picture;

/// Room around a card for its shadow, and around the ring for its glow.
pub const SHADOW: usize = 6;
pub const GLOW: usize = 8;

type Rgb = [f32; 3];

fn white(alpha: f32) -> [f32; 4] {
    [1.0, 1.0, 1.0, alpha.clamp(0.0, 1.0)]
}

/// How much of a shadow there is at a point beside something of this size.
fn shadow_at((x, y): (f32, f32), (width, height): (f32, f32), radius: f32) -> f32 {
    let (away, _) = distance(x, y - 1.5, width, height, radius);
    let fade = (1.0 - (away + 1.0).max(0.0) / SHADOW as f32).clamp(0.0, 1.0);
    0.34 * fade * fade
}

/// A white card, with [`SHADOW`] pixels of shadow on every side.
pub fn card(width: usize, height: usize, radius: f32) -> Picture {
    let margin = SHADOW as f32;
    let (w, h) = (width as f32, height as f32);
    Picture::paint(width + 2 * SHADOW, height + 2 * SHADOW, |x, y| {
        let (x, y) = (x - margin, y - margin);
        let alpha = shadow_at((x, y), (w, h), radius);
        let shadow = [0.13, 0.15, 0.24, alpha];
        over(shadow, white(0.5 - distance(x, y, w, h, radius).0))
    })
}

/// The shadow of something square, to be tinted. It goes [`SHADOW`] pixels beyond it.
pub fn shadow(side: usize, radius: f32) -> Picture {
    let (length, margin) = (side as f32, SHADOW as f32);
    Picture::paint(side + 2 * SHADOW, side + 2 * SHADOW, |x, y| {
        let at = (x - margin, y - margin);
        white(shadow_at(at, (length, length), radius))
    })
}

/// The ring around something square, to be tinted. It glows [`GLOW`] pixels beyond it.
pub fn halo(side: usize, radius: f32) -> Picture {
    let (length, margin) = (side as f32, GLOW as f32);
    Picture::paint(side + 2 * GLOW, side + 2 * GLOW, |x, y| {
        // It begins on the edge and goes outwards.
        let (x, y) = (x - margin, y - margin);
        let away = distance(x, y, length, length, radius).0 - 1.0;
        let line = (2.0 - away.abs()).clamp(0.0, 1.0);
        let glow = (1.0 - away.abs() / (margin - 1.0)).clamp(0.0, 1.0);
        let glow = if away > 0.0 { 0.5 * glow * glow } else { 0.0 };
        white(line.max(glow))
    })
}

/// A rounded rectangle of a drawing that is 100 wide and tall. The ones that are not solid
/// are holes.
struct Part((f32, f32, f32, f32), f32, bool);

/// Open, with its two screens.
const DS: [Part; 10] = [
    Part((12.0, 6.0, 88.0, 47.0), 8.0, true),
    Part((12.0, 52.0, 88.0, 93.0), 8.0, true),
    Part((29.0, 13.0, 71.0, 40.0), 3.0, false),
    Part((31.0, 59.0, 69.0, 86.0), 3.0, false),
    Part((17.0, 70.5, 28.0, 74.5), 1.0, false),
    Part((20.5, 67.0, 24.5, 78.0), 1.0, false),
    Part((75.3, 65.8, 79.3, 69.8), 2.0, false),
    Part((79.7, 70.2, 83.7, 74.2), 2.0, false),
    Part((71.7, 70.2, 75.0, 74.2), 1.6, false),
    Part((75.3, 74.8, 79.3, 78.8), 2.0, false),
];

/// Seen from the front.
const GBA: [Part; 8] = [
    Part((9.0, 20.0, 34.0, 42.0), 7.0, true),
    Part((66.0, 20.0, 91.0, 42.0), 7.0, true),
    Part((3.0, 25.0, 97.0, 80.0), 19.0, true),
    Part((30.0, 34.0, 70.0, 63.0), 3.0, false),
    Part((9.5, 45.0, 23.5, 49.5), 1.2, false),
    Part((14.25, 40.25, 18.75, 54.25), 1.2, false),
    Part((76.5, 46.5, 83.5, 53.5), 3.5, false),
    Part((84.5, 40.0, 91.5, 47.0), 3.5, false),
];

/// The outline of a console, by its place among them, as a sign.
pub fn console(place: usize, side: usize) -> Picture {
    drawn(if place == 0 { &DS } else { &GBA }, side)
}

/// Each part goes over those before it.
fn drawn(parts: &[Part], side: usize) -> Picture {
    let scale = 100.0 / side as f32;
    Picture::paint(side, side, |x, y| {
        let mut alpha = 0.0_f32;
        for Part((left, top, right, bottom), radius, is_solid) in parts {
            let (x, y) = (x * scale - left, y * scale - top);
            let (edge, _) = distance(x, y, right - left, bottom - top, *radius);
            let inside = (0.5 - edge / scale).clamp(0.0, 1.0);
            alpha = if *is_solid {
                alpha.max(inside)
            } else {
                alpha.min(1.0 - inside)
            };
        }
        white(alpha)
    })
}

/// From the first to the last.
const ORDER: [Part; 3] = [
    Part((6.0, 14.0, 94.0, 28.0), 5.0, true),
    Part((6.0, 43.0, 68.0, 57.0), 5.0, true),
    Part((6.0, 72.0, 42.0, 86.0), 5.0, true),
];

/// Something to keep saves in.
const DISK: [Part; 4] = [
    Part((8.0, 8.0, 92.0, 92.0), 12.0, true),
    Part((29.0, 8.0, 71.0, 37.0), 2.0, false),
    Part((54.0, 8.0, 63.0, 30.0), 0.0, true),
    Part((24.0, 53.0, 76.0, 85.0), 3.0, false),
];

/// Three lines, each with something on it that can be moved.
const SLIDERS: [Part; 9] = [
    Part((6.0, 15.0, 94.0, 25.0), 4.0, true),
    Part((52.0, 2.0, 88.0, 38.0), 10.0, false),
    Part((58.0, 8.0, 82.0, 32.0), 10.0, true),
    Part((6.0, 45.0, 94.0, 55.0), 4.0, true),
    Part((12.0, 32.0, 48.0, 68.0), 10.0, false),
    Part((18.0, 38.0, 42.0, 62.0), 10.0, true),
    Part((6.0, 75.0, 94.0, 85.0), 4.0, true),
    Part((44.0, 62.0, 80.0, 98.0), 10.0, false),
    Part((50.0, 68.0, 74.0, 92.0), 10.0, true),
];

/// Where what is deleted goes.
const BIN: [Part; 7] = [
    Part((34.0, 2.0, 66.0, 24.0), 7.0, true),
    Part((43.0, 11.0, 57.0, 24.0), 2.0, false),
    Part((6.0, 14.0, 94.0, 26.0), 5.0, true),
    Part((15.0, 33.0, 85.0, 98.0), 11.0, true),
    Part((15.0, 33.0, 85.0, 40.0), 0.0, true),
    Part((35.0, 46.0, 44.0, 86.0), 4.0, false),
    Part((56.0, 46.0, 65.0, 86.0), 4.0, false),
];

/// Where the games are.
const FOLDER: [Part; 3] = [
    Part((5.0, 13.0, 48.0, 50.0), 9.0, true),
    Part((5.0, 24.0, 95.0, 88.0), 10.0, true),
    Part((16.0, 38.0, 84.0, 45.0), 2.0, false),
];

/// The directions of a console.
const PAD: [Part; 3] = [
    Part((34.0, 4.0, 66.0, 96.0), 8.0, true),
    Part((4.0, 34.0, 96.0, 66.0), 8.0, true),
    Part((40.0, 40.0, 60.0, 60.0), 10.0, false),
];

/// The usual picture in a wide screen.
const WIDE: [Part; 3] = [
    Part((2.0, 20.0, 98.0, 80.0), 10.0, true),
    Part((12.0, 30.0, 88.0, 70.0), 4.0, false),
    Part((34.0, 38.0, 66.0, 62.0), 3.0, true),
];

/// A letter in a circle, for what there is to know.
const INFO: [Part; 3] = [
    Part((2.0, 2.0, 98.0, 98.0), 48.0, true),
    Part((42.0, 20.0, 58.0, 36.0), 8.0, false),
    Part((43.0, 44.0, 57.0, 80.0), 4.0, false),
];

pub fn folder(side: usize) -> Picture {
    drawn(&FOLDER, side)
}

pub fn info(side: usize) -> Picture {
    drawn(&INFO, side)
}

pub fn pad(side: usize) -> Picture {
    drawn(&PAD, side)
}

pub fn wide(side: usize) -> Picture {
    drawn(&WIDE, side)
}

/// Lightning, for what makes a game faster.
pub fn bolt(side: usize) -> Picture {
    const CORNERS: [(f32, f32); 6] = [
        (0.70, 0.0),
        (0.10, 0.59),
        (0.44, 0.59),
        (0.30, 1.0),
        (0.90, 0.41),
        (0.56, 0.41),
    ];
    let side_length = side as f32;
    let corners = CORNERS.map(|(x, y)| (x * side_length, y * side_length));
    shape(side, side, &[&corners])
}

/// The world, for the languages.
pub fn globe(side: usize) -> Picture {
    /// How wide the lines are.
    const LINE: f32 = 1.5;
    let middle = side as f32 / 2.0;
    let radius = middle - LINE / 2.0;
    Picture::paint(side, side, |x, y| {
        let (across, down) = (x - middle, y - middle);
        let line = |away: f32| (LINE / 2.0 + 0.5 - away.abs()).clamp(0.0, 1.0);
        let away = across.hypot(down);
        let edge = line(away - radius);
        // The meridians get closer to each other towards the sides.
        let round = |width: f32| {
            let half = width * (radius * radius - down * down).max(0.0).sqrt();
            line(across.abs() - half)
        };
        let lines = line(down).max(line(across)).max(round(0.55));
        let inside = (radius - away + 0.5).clamp(0.0, 1.0);
        white(edge.max(lines.min(inside)))
    })
}

pub fn bin(side: usize) -> Picture {
    drawn(&BIN, side)
}

pub fn order(side: usize) -> Picture {
    drawn(&ORDER, side)
}

pub fn disk(side: usize) -> Picture {
    drawn(&DISK, side)
}

pub fn sliders(side: usize) -> Picture {
    drawn(&SLIDERS, side)
}

pub fn star(side: usize) -> Picture {
    let middle = side as f32 / 2.0;
    let corners: [(f32, f32); 10] = std::array::from_fn(|at| {
        let away = if at % 2 == 0 { middle } else { middle * 0.45 };
        let angle = at as f32 * std::f32::consts::PI / 5.0;
        // It looks higher than it is, as nothing is below its lower corners.
        (
            middle + away * angle.sin(),
            middle * 1.05 - away * angle.cos(),
        )
    });
    shape(side, side, &[&corners])
}

/// A wheel with teeth, for the settings.
pub fn gear(side: usize) -> Picture {
    const TEETH: f32 = 8.0;
    let middle = side as f32 / 2.0;
    Picture::paint(side, side, |x, y| {
        let (across, down) = (x - middle, y - middle);
        let away = across.hypot(down);
        let tooth = (across.atan2(down) * TEETH).cos() * 2.0 + 0.5;
        let edge = middle * 0.72 + middle * 0.28 * tooth.clamp(0.0, 1.0);
        let inside = (edge - away + 0.5).clamp(0.0, 1.0);
        white(inside.min((away - middle * 0.34 + 0.5).clamp(0.0, 1.0)))
    })
}

/// What is behind everything, and the triangles on it.
pub const PAPER: Rgb = [29.0 / 31.0; 3];
const FOLD: Rgb = [30.0 / 31.0; 3];

/// The same on both screens. Few colors in a short pattern, so it takes next to no room.
pub fn paper(x: usize, y: usize) -> Rgb {
    const SIDE: usize = 8;
    let shift = if (y / SIDE).is_multiple_of(2) {
        0
    } else {
        SIDE
    };
    let across = ((x + shift) % (2 * SIDE)).abs_diff(SIDE);
    if across <= y % SIDE { FOLD } else { PAPER }
}

/// What is around a game, with its shadow and with white inside for the icons that do
/// not fill it. `width` is that of the frame.
pub fn frame(side: usize, radius: usize, width: usize) -> Picture {
    let (length, margin, width) = (side as f32, SHADOW as f32, width as f32);
    Picture::paint(side + 2 * SHADOW, side + 2 * SHADOW, |x, y| {
        let (x, y) = (x - margin, y - margin);
        let radius = radius as f32;
        let (below, _) = distance(x, y - 1.0, length, length, radius);
        let fade = (1.0 - (below + 1.0).max(0.0) / margin).clamp(0.0, 1.0);
        let shadow = [0.18, 0.19, 0.24, 0.30 * fade * fade];
        let part = |away: f32| (0.5 - away).clamp(0.0, 1.0);
        let edge = distance(x, y, length, length, radius).0;
        // A little darker where it ends.
        let light = 0.875 - 0.05 * y / length - 0.07 * part(edge.abs() - 0.5);
        let solid = over(shadow, [light, light, light + 0.012, part(edge)]);
        let (inner, radius) = (length - 2.0 * width, radius - width);
        let inside = distance(x - width, y - width, inner, inner, radius).0;
        over(solid, [0.985, 0.985, 0.99, part(inside)])
    })
}

/// A clock, for when a game was played.
pub fn clock(side: usize) -> Picture {
    let length = side as f32;
    let middle = length / 2.0;
    Picture::paint(side, side, |x, y| {
        let (across, down) = (x - middle, y - middle);
        let face = (middle - across.hypot(down) + 0.5).clamp(0.0, 1.0);
        let hand = |from: (f32, f32), to: (f32, f32)| {
            let inside = (from.0..=to.0).contains(&across) && (from.1..=to.1).contains(&down);
            f32::from(u8::from(inside))
        };
        let long = hand((-0.5, 0.6 - middle * 0.72), (0.5, 0.5));
        let short = hand((-0.5, -0.5), (middle * 0.55, 0.5));
        white(face - long.max(short))
    })
}

/// Kept saves, on their way to other devices.
pub fn cloud(width: usize) -> Picture {
    // In a drawing that is 15 wide and 10 tall.
    const CIRCLES: [(f32, f32, f32); 3] = [(3.5, 6.5, 3.5), (7.5, 4.0, 4.0), (11.75, 6.75, 3.25)];
    let scale = 15.0 / width as f32;
    let height = (10.0 / scale).round() as usize;
    Picture::paint(width, height, |x, y| {
        let (x, y) = (x * scale, y * scale);
        let below = distance(x - 3.5, y - 5.0, 8.25, 5.0, 0.0).0;
        let edges = CIRCLES.map(|(cx, cy, r)| (x - cx).hypot(y - cy) - r);
        let edge = edges.into_iter().fold(below, f32::min);
        white(0.5 - edge / scale)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn alpha(picture: &Picture, x: usize, y: usize) -> u8 {
        picture.rgba[(y * picture.width + x) * 4 + 3]
    }

    #[test]
    fn cards_are_solid_and_rings_are_hollow() {
        let card = card(44, 30, 10.0);
        assert_eq!((card.width, card.height), (56, 42));
        assert_eq!((alpha(&card, 28, 21), alpha(&card, 0, 0)), (255, 0));
        assert!((40..120).contains(&alpha(&card, 28, SHADOW + 30)));
        let shadow = shadow(30, 10.0);
        assert_eq!((shadow.width, alpha(&shadow, 0, 0)), (42, 0));
        assert!((40..120).contains(&alpha(&shadow, 21, SHADOW + 30)));
        let halo = halo(30, 10.0);
        assert_eq!((alpha(&halo, 23, 23), alpha(&halo, 0, 0)), (0, 0));
        assert_eq!(alpha(&halo, 23, GLOW - 1), 255);
    }

    #[test]
    fn consoles_have_screens() {
        for place in 0..2 {
            let console = console(place, 100);
            // Their screens are holes.
            let screen = if place == 0 { (50, 26) } else { (50, 48) };
            assert_eq!(alpha(&console, screen.0, screen.1), 0);
            assert_eq!(alpha(&console, 25, 35), 255);
        }
    }

    #[test]
    fn the_other_signs_have_holes_and_fill_their_side() {
        let half = |picture: &Picture| {
            let solid = picture.rgba.chunks(4).filter(|p| p[3] > 127).count();
            solid as f32 / (picture.width * picture.height) as f32
        };
        for (sign, name) in [
            (folder(20), "folder"),
            (info(20), "info"),
            (pad(20), "pad"),
            (wide(20), "wide"),
            (bolt(20), "bolt"),
            (globe(20), "globe"),
        ] {
            assert_eq!((sign.width, sign.height), (20, 20));
            assert_eq!(alpha(&sign, 0, 0), 0, "{name}");
            assert!((0.2..0.8).contains(&half(&sign)), "{name}: {}", half(&sign));
        }
        assert_eq!(alpha(&pad(21), 10, 10), 0);
    }

    #[test]
    fn clouds_are_round_above_and_flat_below() {
        let cloud = cloud(15);
        assert_eq!((cloud.width, cloud.height), (15, 10));
        assert_eq!((alpha(&cloud, 0, 0), alpha(&cloud, 7, 9)), (0, 255));
    }
}
