//! Paints the parts of the interface that never change: slabs of glass, the ring
//! around the selection, and the lights behind them.
//!
//! The console could not compute this for every frame, and does not smooth the
//! edges of shapes. So everything is painted once, when the launcher starts.

use crate::picture::Picture;

/// Room around a slab for its shadow.
pub const SHADOW: usize = 6;
/// Room around the slab for the glow of [`ring`].
pub const GLOW: usize = 8;

const PEACH: [f32; 3] = [1.0, 0.75, 0.55];
const ROSE: [f32; 3] = [0.96, 0.44, 0.50];

/// Distance from a rounded rectangle, negative inside, and the direction in
/// which it grows.
fn distance(x: f32, y: f32, width: f32, height: f32, radius: f32) -> (f32, [f32; 2]) {
    let (dx, dy) = (x - width / 2.0, y - height / 2.0);
    let qx = dx.abs() - width / 2.0 + radius;
    let qy = dy.abs() - height / 2.0 + radius;
    if qx > 0.0 && qy > 0.0 {
        let length = qx.hypot(qy);
        let normal = [qx / length * dx.signum(), qy / length * dy.signum()];
        (length - radius, normal)
    } else if qx > qy {
        (qx - radius, [dx.signum(), 0.0])
    } else {
        (qy - radius, [0.0, dy.signum()])
    }
}

/// Paints `top` over `bottom`.
fn over(bottom: [f32; 4], top: [f32; 4]) -> [f32; 4] {
    let alpha = top[3] + bottom[3] * (1.0 - top[3]);
    if alpha <= 0.0 {
        return [0.0; 4];
    }
    let mix = |i: usize| (top[i] * top[3] + bottom[i] * bottom[3] * (1.0 - top[3])) / alpha;
    [mix(0), mix(1), mix(2), alpha]
}

fn white(alpha: f32) -> [f32; 4] {
    [1.0, 1.0, 1.0, alpha.clamp(0.0, 1.0)]
}

/// A slab of glass, with [`SHADOW`] pixels of shadow on every side. Light comes
/// from the upper left, and some of it leaves at the opposite corner.
pub fn slab(width: usize, height: usize, radius: f32) -> Picture {
    let margin = SHADOW as f32;
    let (w, h) = (width as f32, height as f32);
    Picture::paint(width + 2 * SHADOW, height + 2 * SHADOW, |x, y| {
        let (x, y) = (x - margin, y - margin);
        let (away, _) = distance(x, y - 1.5, w, h, radius);
        let fade = (1.0 - (away + 1.0) / margin).clamp(0.0, 1.0);
        let shadow = [0.0, 0.0, 0.0, 0.34 * fade * fade];

        let (edge, normal) = distance(x, y, w, h, radius);
        let inside = (0.5 - edge).clamp(0.0, 1.0);
        if inside == 0.0 {
            return shadow;
        }
        let depth = -edge;
        let down = y / h;
        // Thinner toward the top, where the light comes from.
        let mut glass = [0.10, 0.10, 0.19, 0.38 + 0.18 * down];
        // A soft reflection on the upper part.
        glass = over(glass, white(0.13 * (1.0 - down * 2.2)));
        // The rounded edge gathers light, like a lens.
        let lens = (1.0 - depth / 7.0).clamp(0.0, 1.0);
        glass = over(glass, white(0.13 * lens * lens));
        let facing = -(normal[0] * 0.55 + normal[1] * 0.835);
        let shine = if facing > 0.0 { 0.62 } else { 0.3 } * facing * facing;
        let rim = (1.0 - (depth - 0.9).abs() / 1.1).clamp(0.0, 1.0);
        glass = over(glass, white((0.12 + shine) * rim));
        // Where the slab ends, only part of the pixel is glass.
        glass[3] *= inside;
        over(shadow, glass)
    })
}

/// The ring around the selection, with [`GLOW`] pixels of glow on every side.
pub fn ring(width: usize, height: usize, radius: f32) -> Picture {
    let margin = GLOW as f32;
    let (w, h) = (width as f32, height as f32);
    Picture::paint(width + 2 * GLOW, height + 2 * GLOW, |x, y| {
        let (x, y) = (x - margin, y - margin);
        let along = ((x / w + y / h) / 2.0).clamp(0.0, 1.0);
        let color = |i: usize| PEACH[i] + (ROSE[i] - PEACH[i]) * along;
        // The ring sits just outside the slab.
        let away = (distance(x, y, w, h, radius).0 - 1.0).abs();
        let line = (1.9 - away).clamp(0.0, 1.0);
        let glow = (1.0 - away / (margin - 1.0)).clamp(0.0, 1.0);
        [color(0), color(1), color(2), line.max(0.55 * glow * glow)]
    })
}

/// A blurry light, to be tinted.
pub fn light(side: usize) -> Picture {
    let half = side as f32 / 2.0;
    Picture::paint(side, side, |x, y| {
        let away = (x - half).hypot(y - half) / half;
        let fade = (1.0 - away * away).max(0.0);
        white(fade * fade)
    })
}

/// A solid rectangle with rounded corners, to be tinted.
pub fn solid(width: usize, height: usize, radius: f32) -> Picture {
    let (w, h) = (width as f32, height as f32);
    Picture::paint(width, height, |x, y| {
        white(0.5 - distance(x, y, w, h, radius).0)
    })
}

/// The roundest one: buttons, bars and switches.
pub fn pill(width: usize, height: usize) -> Picture {
    solid(width, height, width.min(height) as f32 / 2.0)
}

/// A solid shape with these corners, to be tinted. An outline inside another is a hole.
pub fn shape(width: usize, height: usize, outlines: &[&[(f32, f32)]]) -> Picture {
    /// In each direction, for every pixel.
    const SAMPLES: usize = 4;
    let is_inside = |x: f32, y: f32| {
        let edges = outlines
            .iter()
            .flat_map(|o| o.iter().zip(o.iter().cycle().skip(1)));
        let crossed = edges.filter(|(a, b)| {
            (a.1 > y) != (b.1 > y) && x < a.0 + (y - a.1) / (b.1 - a.1) * (b.0 - a.0)
        });
        crossed.count() % 2 == 1
    };
    Picture::paint(width, height, |x, y| {
        let offset = |i: usize| (i as f32 + 0.5) / SAMPLES as f32 - 0.5;
        let samples = (0..SAMPLES * SAMPLES)
            .filter(|i| is_inside(x + offset(i % SAMPLES), y + offset(i / SAMPLES)));
        white(samples.count() as f32 / (SAMPLES * SAMPLES) as f32)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn alpha(picture: &Picture, x: usize, y: usize) -> u8 {
        picture.rgba[(y * picture.width + x) * 4 + 3]
    }

    #[test]
    fn slabs_are_translucent_with_a_bright_rim() {
        let slab = slab(44, 44, 10.0);
        assert_eq!((slab.width, slab.height), (56, 56));
        let middle = alpha(&slab, 28, 28);
        assert!((80..200).contains(&middle), "{middle}");
        assert_eq!(alpha(&slab, 0, 0), 0);
        let brightness = |x, y| slab.rgba[(y * slab.width + x) * 4];
        assert!(brightness(28, SHADOW + 1) > brightness(28, 28) + 60);
    }

    #[test]
    fn shapes_have_smooth_edges_and_holes() {
        let square = |from, to| [(from, from), (to, from), (to, to), (from, to)];
        let shape = shape(8, 8, &[&square(0.5, 7.0), &square(3.0, 5.0)]);
        assert_eq!(alpha(&shape, 1, 1), 255);
        assert_eq!(alpha(&shape, 3, 3), 0);
        assert_eq!(alpha(&shape, 7, 1), 0);
        assert!((120..136).contains(&alpha(&shape, 0, 2)));
    }

    #[test]
    fn rings_are_hollow() {
        let ring = ring(44, 44, 10.0);
        assert_eq!(alpha(&ring, 30, 30), 0);
        assert_eq!(alpha(&ring, 30, GLOW - 1), 255);
        assert_eq!(alpha(&ring, 0, 0), 0);
    }
}
