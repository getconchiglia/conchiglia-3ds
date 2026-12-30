//! How the shell moves in the banner. It crouches, jumps with a turn, and opens when it lands.
//! The pearl leaps out among stars and falls back in. Then the shell breathes and lets out
//! bubbles, until it closes to start over.
//!
//! The HOME menu keeps turning the whole model around the vertical axis. `assets/banner.py`
//! tells it to keep each part toward the viewer, which works for parts on that axis that do not
//! turn by themselves. So a part only goes up and down here, and gets larger or smaller. What
//! turns is a flip book: every page is a part, and all but one wait below the screen.

use std::collections::HashMap;
use std::f32::consts::TAU;

use conchiglia_core::icon::render::EYE;
use conchiglia_core::icon::shell::{
    Detail, HINGE, LEAN, Material, Matrix, Mesh, OPEN, PEARL, PEARL_SIZE, Point, Pose, STILL, ball,
    joined, moved, rotation, shell, smooth, star,
};

/// How long it takes to start over, in seconds.
pub const LENGTH: f32 = 6.0;
/// When it jumps, lands and opens, and when the pearl is back.
pub const JUMP: f32 = 0.42;
pub const LANDING: f32 = 0.92;
pub const OPENING: f32 = 1.0;
pub const RETURN: f32 = 1.66;
/// When it closes.
const CLOSING: f32 = 5.1;

/// What it stands on. It is what does not move when the shell crouches.
const GROUND: f32 = -4.5;
/// The pages of the upper half: how open they are, where 1 is as it stays.
const OPENED: [f32; 12] = [
    0.0, 0.12, 0.28, 0.46, 0.66, 0.86, 0.95, 1.0, 1.05, 1.1, 1.15, 1.2,
];
/// The pages of the turn in the air.
const TURNS: usize = 12;

/// Where a part is on the vertical axis, and its size, while it is seen.
#[derive(Clone, Copy, PartialEq)]
pub struct Place {
    pub up: f32,
    pub size: Point,
}

impl Place {
    pub fn matrix(&self) -> Matrix {
        let pose = Pose {
            place: [0.0, self.up, 0.0],
            size: self.size,
            ..STILL
        };
        pose.matrix()
    }
}

pub struct Part {
    pub name: String,
    pub mesh: Mesh,
    pub place: Box<dyn Fn(f32) -> Option<Place>>,
}

/// Swings around 0, less and less, from 1 when it starts.
fn swing(time: f32, speed: f32, end: f32) -> f32 {
    if time < 0.0 {
        0.0
    } else {
        (-time * end).exp() * (time * speed * TAU).cos()
    }
}

/// How much of the time in which it is open it is in the middle of, to start and end slowly.
fn calm(time: f32) -> f32 {
    smooth(1.7, 2.6, time) * (1.0 - smooth(CLOSING - 0.7, CLOSING, time))
}

/// A breath, from -1 to 1.
fn breath(time: f32) -> f32 {
    calm(time) * ((time - 1.7) * TAU / 1.7).sin()
}

/// How much higher the shell is than when nothing squeezes it.
fn squeeze(time: f32) -> f32 {
    let crouch = -0.24 * smooth(0.14, 0.36, time) * (1.0 - smooth(JUMP - 0.02, JUMP + 0.07, time));
    let stretch =
        0.13 * smooth(JUMP, JUMP + 0.08, time) * (1.0 - smooth(JUMP + 0.1, LANDING - 0.05, time));
    let land = -0.27 * swing(time - LANDING, 2.9, 5.5) * smooth(LANDING - 0.01, LANDING, time);
    // The pearl weighs too.
    let pearl = -0.07 * swing(time - RETURN, 3.4, 7.0) * smooth(RETURN - 0.01, RETURN, time);
    let closed = CLOSING + 0.34;
    let close = -0.10 * swing(time - closed, 3.2, 7.5) * smooth(closed - 0.01, closed, time);
    let close = close * (1.0 - smooth(LENGTH - 0.2, LENGTH, time));
    crouch + stretch + land + pearl + close + 0.018 * breath(time)
}

/// Where the whole shell is.
fn body(time: f32) -> Place {
    const HIGH: f32 = 3.9;
    let along = ((time - JUMP) / (LANDING - JUMP)).clamp(0.0, 1.0);
    let high = 1.0 + squeeze(time);
    // What gets lower gets wider.
    let wide = 1.0 / high.sqrt();
    Place {
        up: GROUND + HIGH * 4.0 * along * (1.0 - along),
        size: [wide, high, wide],
    }
}

/// The page of the turn, where 0 is the shell from the front.
fn turn(time: f32) -> usize {
    (smooth(JUMP - 0.02, LANDING, time) * TURNS as f32).round() as usize % TURNS
}

/// How open the shell is, where 1 is as it stays.
fn open(time: f32) -> f32 {
    let opened = if time < OPENING {
        0.0
    } else {
        1.0 - swing(time - OPENING, 2.0, 6.5)
    };
    // It opens a little more before it closes.
    let ready = 0.05 * smooth(CLOSING - 0.1, CLOSING + 0.1, time);
    let closing = ((time - CLOSING - 0.1) / 0.24).clamp(0.0, 1.0).powi(2);
    (opened + ready) * (1.0 - closing)
}

/// The page that is the most like it.
fn opened(time: f32) -> usize {
    let open = open(time);
    let away = |i: &usize| (OPENED[*i] - open).abs();
    let near = (0..OPENED.len()).min_by(|a, b| away(a).total_cmp(&away(b)));
    near.expect("there are pages")
}

/// Where the pearl is above its place.
fn leap(time: f32) -> f32 {
    let hop = |from: f32, to: f32, high: f32| {
        let along = ((time - from) / (to - from)).clamp(0.0, 1.0);
        high * 4.0 * along * (1.0 - along)
    };
    hop(OPENING + 0.03, RETURN, 5.4) + hop(RETURN, RETURN + 0.27, 0.8) + 0.10 * breath(time)
}

/// Only what is seen from the front, since no part ever turns.
fn front(mesh: Mesh, origin: f32) -> Mesh {
    /// Parts are also squeezed, and each eye is a little on its side.
    const ENOUGH: f32 = -0.12;
    let mut front = Mesh::default();
    let mut places = HashMap::new();
    for triangle in &mesh.triangles {
        let [a, b, c] = triangle.map(|i| mesh.corners[i as usize].at);
        let from = |to: Point| [0, 1, 2].map(|i| to[i] - a[i]);
        let (u, v, eye) = (from(b), from(c), from([EYE[0], EYE[1] - origin, EYE[2]]));
        let normal = [
            u[1] * v[2] - u[2] * v[1],
            u[2] * v[0] - u[0] * v[2],
            u[0] * v[1] - u[1] * v[0],
        ];
        let long = |a: Point| a.iter().map(|v| v * v).sum::<f32>().sqrt();
        let toward: f32 = normal.iter().zip(eye).map(|(a, b)| a * b).sum();
        if toward > ENOUGH * long(normal) * long(eye) {
            front.triangles.push(triangle.map(|i| {
                *places.entry(i).or_insert_with(|| {
                    front.corners.push(mesh.corners[i as usize]);
                    front.corners.len() as u32 - 1
                })
            }));
        }
    }
    front
}

/// Both in one.
fn together(mut one: Mesh, other: &Mesh) -> Mesh {
    let first = one.corners.len() as u32;
    one.corners.extend(&other.corners);
    let triangles = other.triangles.iter();
    one.triangles
        .extend(triangles.map(|triangle| triangle.map(|i| i + first)));
    one
}

/// The outside, which is all there is to see of a closed shell.
fn outside(mut mesh: Mesh) -> Mesh {
    let is_outside = |i: &u32| mesh.corners[*i as usize].material == Material::Outside;
    mesh.triangles
        .retain(|triangle| triangle.iter().all(is_outside));
    mesh
}

/// A star that flies out of the shell when it opens. Its pages are where it ends: as the part
/// gets larger, they move away from the middle.
fn flight(name: &str, angle: f32, far: f32, size: f32, spin: f32, wait: f32) -> Vec<Part> {
    const LIFE: f32 = 1.25;
    const FROM: f32 = 0.7;
    /// Until when each page is seen, how much of the turn it has done, and its size.
    const PAGES: [(f32, f32, f32); 4] = [
        (0.13, 0.4, 1.0),
        (0.9, 1.0, 1.0),
        (1.08, 1.0, 0.65),
        (LIFE, 1.0, 0.32),
    ];
    let star = star(Detail::Low);
    let (x, y) = angle.sin_cos();
    let page = |(i, (until, turned, share)): (usize, (f32, f32, f32))| {
        let from = if i == 0 { 0.0 } else { PAGES[i - 1].0 };
        let end = Pose {
            place: [x * far * 1.15, y * far, 2.0],
            axis: 2,
            angle: spin * turned,
            size: [size * share; 3],
        };
        let place = move |time: f32| {
            let time = time - OPENING - 0.03 - wait;
            (from..until).contains(&time).then(|| Place {
                up: FROM - 0.9 * time * time,
                // The HOME menu freezes when something is nearly gone.
                size: [(1.0 - (-time * 6.5).exp()).max(0.15); 3],
            })
        };
        Part {
            name: format!("{name}_{i}"),
            mesh: front(star.at(&end.matrix()), FROM),
            place: Box::new(place),
        }
    };
    PAGES.into_iter().enumerate().map(page).collect()
}

/// A bubble that comes out of the shell and rises, away from the middle as it grows.
fn bubble(name: &str, from: f32, side: f32, size: f32) -> Part {
    const LIFE: f32 = 1.9;
    const FROM: f32 = -1.6;
    let end = Pose {
        place: [side, 0.0, 2.4],
        size: [size; 3],
        ..STILL
    };
    let place = move |time: f32| {
        let along = (time - from) / LIFE;
        (0.0..1.0).contains(&along).then(|| Place {
            up: FROM + 8.6 * along.powf(1.15),
            size: [0.35 + 0.65 * smooth(0.0, 0.6, along); 3],
        })
    };
    Part {
        name: name.to_owned(),
        mesh: front(ball(Material::Bubble, 1.0, 10, 6).at(&end.matrix()), 0.0),
        place: Box::new(place),
    }
}

/// Everything there is.
pub fn parts() -> Vec<Part> {
    let leaning = Pose {
        place: [HINGE[0], HINGE[1] - GROUND, HINGE[2]],
        axis: 0,
        angle: LEAN,
        ..STILL
    };
    let leaning = leaning.matrix();
    let (lower, upper) = (shell(Detail::Low, false), shell(Detail::Low, true));
    let mut parts = vec![Part {
        name: "Lower".to_owned(),
        mesh: front(lower.at(&leaning), GROUND),
        place: Box::new(|time| (turn(time) == 0).then(|| body(time))),
    }];
    for (page, open) in OPENED.into_iter().enumerate() {
        let hinge = joined(&leaning, &rotation(0, -open * OPEN));
        let mesh = front(upper.at(&hinge), GROUND);
        parts.push(Part {
            name: format!("Upper_{page}"),
            mesh: if page == 0 { outside(mesh) } else { mesh },
            place: Box::new(move |time| {
                (turn(time) == 0 && opened(time) == page).then(|| body(time))
            }),
        });
    }
    let [lower, upper] = [false, true].map(|is_upper| outside(shell(Detail::Least, is_upper)));
    let closed = together(lower, &upper);
    for page in 1..TURNS {
        let side = joined(&rotation(1, page as f32 / TURNS as f32 * TAU), &leaning);
        parts.push(Part {
            name: format!("Turn_{page}"),
            mesh: front(closed.at(&side), GROUND),
            place: Box::new(move |time| (turn(time) == page).then(|| body(time))),
        });
    }
    let middle = moved(&leaning, PEARL);
    let pearl = Pose {
        place: middle,
        ..STILL
    };
    parts.push(Part {
        name: "Pearl".to_owned(),
        mesh: front(
            ball(Material::Pearl, PEARL_SIZE, 14, 8).at(&pearl.matrix()),
            GROUND,
        ),
        place: Box::new(move |time| {
            // It cannot be seen in the closed shell, where there is no room for all of it.
            let open = open(time);
            (open > 0.05).then(|| {
                let size = 0.72 + 0.28 * smooth(0.0, 0.45, open);
                let body = body(time);
                let down = (1.0 - size) * middle[1] - PEARL[1] * (1.0 - smooth(0.0, 0.45, open));
                Place {
                    up: body.up + body.size[1] * (leap(time) + down),
                    size: body.size.map(|side| side * size),
                }
            })
        }),
    });
    for (name, angle, far, size, spin, wait) in [
        ("Star1", -1.12, 7.6, 1.15, -2.2, 0.0),
        ("Star2", 1.02, 7.9, 0.95, 2.6, 0.03),
        ("Star3", -0.52, 6.9, 0.75, 1.9, 0.06),
        ("Star4", 0.50, 6.5, 1.05, -1.7, 0.02),
        ("Star5", 1.62, 7.7, 0.70, -2.4, 0.07),
        ("Star6", -1.70, 7.4, 0.85, 2.1, 0.05),
    ] {
        parts.extend(flight(name, angle, far, size, spin, wait));
    }
    for (name, from, side, size) in [
        ("Bubble1", 2.15, -5.6, 0.72),
        ("Bubble2", 2.75, 5.3, 0.95),
        ("Bubble3", 3.35, -4.4, 0.55),
    ] {
        parts.push(bubble(name, from, side, size));
    }
    parts
}
