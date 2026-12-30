//! Paints shapes, which are tinted when they are drawn.
//!
//! The console does not smooth their edges. So everything is painted once, when the launcher
//! starts.

use crate::picture::Picture;

/// Distance from a rounded rectangle, negative inside, and the direction in
/// which it grows.
pub(crate) fn distance(x: f32, y: f32, width: f32, height: f32, radius: f32) -> (f32, [f32; 2]) {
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
pub(crate) fn over(bottom: [f32; 4], top: [f32; 4]) -> [f32; 4] {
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
    fn shapes_have_smooth_edges_and_holes() {
        let square = |from, to| [(from, from), (to, from), (to, to), (from, to)];
        let shape = shape(8, 8, &[&square(0.5, 7.0), &square(3.0, 5.0)]);
        assert_eq!(alpha(&shape, 1, 1), 255);
        assert_eq!(alpha(&shape, 3, 3), 0);
        assert_eq!(alpha(&shape, 7, 1), 0);
        assert!((120..136).contains(&alpha(&shape, 0, 2)));
    }
}
