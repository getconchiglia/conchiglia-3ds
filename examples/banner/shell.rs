//! The model of the shell, as glTF: two smooth halves with a pearl inside. It trembles,
//! opens, and stays open.
//!
//! The HOME menu turns the whole model around the vertical axis. `assets/banner.py` tells it
//! to keep each part toward the viewer, which works for parts on that axis that do not turn
//! by themselves. So nothing here turns: the upper half is there many times, each more open
//! than the one before, and all but one wait below the screen. What cannot be seen from the
//! front is left out.

use std::f32::consts::{PI, TAU};
use std::fs::{self, File};
use std::io;
use std::path::Path;

use conchiglia_core::icon::paint;
use serde_json::{Value, json};

type Point = [f32; 3];

const RIBS: f32 = 5.0;
const RADIUS: f32 = 10.0;
const HEIGHT: f32 = 4.0;
/// How high the hinge is on the screen.
const PLACE: f32 = -2.5;
/// Seen slightly from above.
const LEAN: f32 = 0.45;
/// How far the upper half opens.
const OPEN: f32 = 1.85;
/// How far it is pushed open while it trembles.
const AJAR: f32 = 0.12;
/// Between closed and open.
const STEPS: usize = 7;
/// How long each of those is there, in frames.
const STEP: usize = 2;
/// Below the screen.
const AWAY: f32 = -40.0;
/// Where the HOME menu looks from.
const EYE: Point = [0.0, 1.0, 44.786];
/// Frames in a second.
const RATE: f32 = 60.0;
/// When it opens, in seconds, and when it has stopped moving.
pub const OPENING: f32 = 1.0;
const REST: f32 = 2.6;
/// The HOME menu starts over at the end of an animation. This is far enough that it opens
/// only once.
const END: f32 = 600.0;
/// The side of the picture with the colors of the shell, in pixels: the outside is in the
/// upper half, from the hinge down to the rim, and the inside in the lower one.
const PICTURE: usize = 128;
/// The materials.
const SHELL: usize = 0;
const PEARL: usize = 1;

#[derive(Default)]
struct Mesh {
    positions: Vec<Point>,
    normals: Vec<Point>,
    /// Where each corner is in the picture.
    colors: Vec<[f32; 2]>,
    triangles: Vec<u16>,
}

impl Mesh {
    /// Adds a curved surface. `point` gives its places from two numbers between 0 and 1,
    /// the first to the right and the second up, seen from outside. `color` gives those
    /// in the picture.
    fn surface(
        &mut self,
        (across, along): (usize, usize),
        point: impl Fn(f32, f32) -> Point,
        color: impl Fn(f32, f32) -> [f32; 2],
    ) {
        let first = self.positions.len();
        for row in 0..=along {
            for column in 0..=across {
                let (u, v) = (column as f32 / across as f32, row as f32 / along as f32);
                self.positions.push(point(u, v));
                self.normals.push(normal(&point, u, v));
                self.colors.push(color(u, v));
            }
        }
        let at = |column, row| first + row * (across + 1) + column;
        for row in 0..along {
            for column in 0..across {
                let (a, b) = (at(column, row), at(column + 1, row));
                let (c, d) = (at(column + 1, row + 1), at(column, row + 1));
                // Cut the same way on both sides, so that the edges look the same.
                let cut = if 2 * column >= across {
                    [[a, b, c], [a, c, d]]
                } else {
                    [[a, b, d], [b, c, d]]
                };
                for corners in cut {
                    // Where the surface ends in a point, some have no area.
                    let [a, b, c] = corners.map(|i| self.positions[i]);
                    if length(cross(minus(b, a), minus(c, a))) > 1e-4 {
                        self.triangles.extend(corners.map(|i| i as u16));
                    }
                }
            }
        }
    }

    /// Leaves out what cannot be seen from the front once the mesh is in its place.
    fn seen(self) -> Self {
        let mut seen = Self::default();
        let mut kept = vec![None; self.positions.len()];
        for corners in self.triangles.chunks(3) {
            let [a, b, c] = std::array::from_fn(|i| self.positions[corners[i] as usize]);
            let out = cross(minus(b, a), minus(c, a));
            let to_eye = minus(minus(EYE, [0.0, PLACE, 0.0]), a);
            let facing: f32 = out.iter().zip(to_eye).map(|(a, b)| a * b).sum();
            // Each eye sees a little more on its side.
            if facing < -0.1 * length(out) * length(to_eye) {
                continue;
            }
            for &corner in corners {
                let i = corner as usize;
                let new = *kept[i].get_or_insert_with(|| {
                    seen.positions.push(self.positions[i]);
                    seen.normals.push(self.normals[i]);
                    seen.colors.push(self.colors[i]);
                    seen.positions.len() as u16 - 1
                });
                seen.triangles.push(new);
            }
        }
        seen
    }
}

fn minus(a: Point, b: Point) -> Point {
    std::array::from_fn(|i| a[i] - b[i])
}

fn cross(a: Point, b: Point) -> Point {
    std::array::from_fn(|i| {
        let (j, k) = ((i + 1) % 3, (i + 2) % 3);
        a[j] * b[k] - a[k] * b[j]
    })
}

fn length(a: Point) -> f32 {
    a.iter().map(|x| x * x).sum::<f32>().sqrt()
}

/// What is at a right angle to a surface, from how it goes on around a place.
fn normal(point: impl Fn(f32, f32) -> Point, u: f32, v: f32) -> Point {
    const NEAR: f32 = 0.012;
    // Not at the very ends, where it may be a point or too steep.
    let (u, v) = (u.clamp(0.02, 0.98), v.clamp(0.04, 0.98));
    let right = minus(point(u + NEAR, v), point(u - NEAR, v));
    let up = minus(point(u, v + NEAR), point(u, v - NEAR));
    let normal = cross(right, up);
    let length = length(normal).max(1e-6);
    normal.map(|n| n / length)
}

fn lean([x, y, z]: Point, angle: f32) -> Point {
    let (sin, cos) = angle.sin_cos();
    [x, y * cos - z * sin, y * sin + z * cos]
}

/// How much a place across the shell is on a rib: 1 on its top, 0 in a groove.
fn rib(across: f32) -> f32 {
    (across * PI * RIBS).sin().abs().sqrt()
}

/// Half a shell. `up` is 1 for the upper one and -1 for the lower one. Before leaning, the
/// hinge is along the first axis, and the rim lies flat around it, toward the viewer.
/// `detail` is how many pieces it has across, and from the hinge to the rim.
fn half(up: f32, angle: f32, detail: (usize, usize)) -> Mesh {
    let point = |across: f32, away: f32, inside: bool| -> Point {
        let around = across * PI;
        let (wide, thin) = if inside { (0.94, 0.84) } else { (1.0, 1.0) };
        let rib = rib(across);
        let radius = RADIUS * away * (1.0 - 0.1 * away * (1.0 - rib)) * wide;
        // Steep at the hinge, then down to the rim. The halves meet at the sides too.
        let dome = 1.55 * away.sqrt() * (1.0 - away.powf(2.4));
        let side = around.sin().max(0.0).sqrt();
        let height = HEIGHT * dome * side * (0.88 + 0.12 * rib) * thin;
        let flat = [radius * around.cos(), up * height, radius * around.sin()];
        lean(flat, angle)
    };
    // Seen from the other side, the lower one goes the other way.
    let turn = |across: f32, is_upper: bool| if is_upper { across } else { 1.0 - across };
    let mut mesh = Mesh::default();
    for (inside, from) in [(false, 0.01), (true, 0.51)] {
        let is_upper = (up > 0.0) != inside;
        mesh.surface(
            detail,
            // More often near the hinge, where it bends more.
            |u, v| point(turn(u, is_upper), v.powf(1.3), inside),
            |u, v| [turn(u, is_upper), from + 0.48 * v.powf(1.3)],
        );
    }
    let is_upper = up < 0.0;
    mesh.surface(
        (detail.0, 1),
        |u, v| {
            let across = turn(u, is_upper);
            let [outer, inner] = [false, true].map(|inside| point(across, 1.0, inside));
            std::array::from_fn(|i| inner[i] + (outer[i] - inner[i]) * v)
        },
        |u, _| [turn(u, is_upper), 0.985],
    );
    mesh.seen()
}

fn pearl(center: Point, radius: f32) -> Mesh {
    let mut mesh = Mesh::default();
    mesh.surface(
        (16, 8),
        |u, v| {
            let (around, high) = (-u * TAU, (v - 0.5) * PI);
            let out = [
                around.cos() * high.cos(),
                high.sin(),
                around.sin() * high.cos(),
            ];
            std::array::from_fn(|i| center[i] + out[i] * radius)
        },
        |_, _| [0.0; 2],
    );
    mesh.seen()
}

/// The colors of the shell at a place in the picture.
fn color(x: f32, y: f32) -> [u8; 3] {
    let mix = |from: Point, to: Point, along: f32| -> Point {
        std::array::from_fn(|i| from[i] + (to[i] - from[i]) * along.clamp(0.0, 1.0))
    };
    let away = ((y % 0.5 - 0.01) / 0.48).clamp(0.0, 1.0);
    let color = if y < 0.5 {
        let base = mix([255.0, 222.0, 190.0], [240.0, 104.0, 112.0], away.powf(0.8));
        // The shell keeps a line for each time it has grown, closer and closer.
        let line = (away.powf(1.6) * TAU * 7.0).cos().max(0.0).powi(3);
        let groove = 1.0 - rib(x);
        base.map(|c| c * (1.0 - 0.1 * line * away) * (1.0 - 0.22 * groove))
    } else {
        let base = mix([255.0, 246.0, 236.0], [255.0, 196.0, 184.0], away.powf(2.2));
        // Mother-of-pearl: green and pink, depending on the place.
        let shine = (x * TAU * 1.5 + away * 7.0).sin() * 7.0 * (1.0 - away);
        let groove = 1.0 - rib(x);
        let base = base.map(|c| c * (1.0 - 0.07 * groove));
        [
            base[0] - shine,
            base[1] + shine * 0.6,
            base[2] + shine * 0.3,
        ]
    };
    color.map(|c| c.clamp(0.0, 255.0) as u8)
}

/// How open each of the upper halves is.
fn opened() -> Vec<f32> {
    // Fast, then slower and slower.
    let step = |i: usize| OPEN * (1.0 - (1.0 - i as f32 / STEPS as f32).powf(2.2));
    [0.0, AJAR]
        .into_iter()
        .chain((1..=STEPS).map(step))
        .collect()
}

/// Where the shell is moved to in a frame, and which of the upper halves is there.
fn pose(frame: usize) -> ([f32; 2], usize) {
    let time = frame as f32 / RATE;
    let wave = |speed: f32| (time * TAU * speed).sin();
    let shake = |force: f32| [0.18 * force * wave(13.0), 0.1 * force * wave(17.0)];
    if time < OPENING {
        // More and more, as if something pushed from inside.
        let force = (time / OPENING).powi(2);
        (shake(force), usize::from(force * wave(5.0).powi(2) > 0.35))
    } else {
        let since = time - OPENING;
        let left = (1.0 - since / (REST - OPENING)).max(0.0);
        let [x, y] = shake((-since * 3.5).exp() * left);
        // It hops when it opens, and comes to rest.
        let hop = 0.9 * (-since * 4.5).exp() * (since * TAU * 1.6).sin() * left;
        let opening = (since * RATE).round() as usize / STEP;
        ([x, y + hop], 2 + opening.min(STEPS - 1))
    }
}

/// Numbers in the shared buffer, and how to find them.
#[derive(Default)]
struct Buffer {
    bytes: Vec<u8>,
    views: Vec<Value>,
    accessors: Vec<Value>,
}

impl Buffer {
    fn add(&mut self, bytes: Vec<u8>, kind: u32, shape: &str, count: usize) -> usize {
        self.views.push(json!({
            "buffer": 0, "byteOffset": self.bytes.len(), "byteLength": bytes.len(),
        }));
        self.bytes.extend(bytes);
        self.bytes.resize(self.bytes.len().next_multiple_of(4), 0);
        self.accessors.push(json!({
            "bufferView": self.views.len() - 1, "componentType": kind, "type": shape,
            "count": count,
        }));
        self.accessors.len() - 1
    }

    fn floats<const N: usize>(&mut self, values: &[[f32; N]], shape: &str) -> usize {
        let bytes = values.iter().flatten().flat_map(|v| v.to_le_bytes());
        self.add(bytes.collect(), 5126, shape, values.len())
    }

    /// A mesh made of parts, each with the number of its material.
    fn mesh(&mut self, name: &str, parts: &[(Mesh, usize)]) -> Value {
        let mut primitives = Vec::new();
        for (part, material) in parts {
            let triangles = part.triangles.iter().flat_map(|i| i.to_le_bytes());
            let mut attributes = json!({
                "POSITION": self.floats(&part.positions, "VEC3"),
                "NORMAL": self.floats(&part.normals, "VEC3"),
            });
            // Only with a picture to use them for.
            if *material == SHELL {
                attributes["TEXCOORD_0"] = json!(self.floats(&part.colors, "VEC2"));
            }
            primitives.push(json!({
                "attributes": attributes,
                "indices": self.add(triangles.collect(), 5123, "SCALAR", part.triangles.len()),
                "material": material,
            }));
        }
        json!({"name": name, "primitives": primitives})
    }
}

/// Writes `shell.gltf` and the files it needs.
pub fn write(folder: &Path) -> io::Result<()> {
    let mut buffer = Buffer::default();
    let ball = pearl(lean([0.0, 0.1, 4.9], LEAN), 2.1);
    let lower = half(-1.0, LEAN, (40, 4));
    let mut nodes = vec![json!({"name": "Lower", "mesh": 0})];
    let mut meshes = vec![buffer.mesh("Lower", &[(lower, SHELL), (ball, PEARL)])];
    let opened = opened();
    for (i, open) in opened.iter().enumerate() {
        // Those that are there for an instant can do with less.
        let is_brief = i > 1 && i + 1 < opened.len();
        let detail = if is_brief { (20, 3) } else { (40, 4) };
        let name = format!("Upper{i}");
        nodes.push(json!({"name": name, "mesh": meshes.len()}));
        meshes.push(buffer.mesh(&name, &[(half(1.0, LEAN - open, detail), SHELL)]));
    }

    let poses: Vec<_> = (0..=(REST * RATE) as usize).map(pose).collect();
    let mut samplers = Vec::new();
    let mut channels = Vec::new();
    for (node, value) in nodes.iter_mut().enumerate() {
        let places: Vec<Point> = poses
            .iter()
            .map(|&([x, y], upper)| {
                let is_there = node == 0 || node == upper + 1;
                if is_there {
                    [x, PLACE + y, 0.0]
                } else {
                    [0.0, AWAY, 0.0]
                }
            })
            .collect();
        value["translation"] = json!(places[0]);
        // A key for every frame, but not while it stays where it is.
        let is_needed = |&i: &usize| {
            let near = i.saturating_sub(1)..=(i + 1).min(places.len() - 1);
            i == 0 || near.into_iter().any(|j| places[j] != places[i])
        };
        let needed: Vec<_> = (0..places.len()).filter(is_needed).collect();
        let mut times: Vec<_> = needed.iter().map(|&i| [i as f32 / RATE]).collect();
        let mut keys: Vec<_> = needed.iter().map(|&i| places[i]).collect();
        // Then it waits.
        times.push([END]);
        keys.push(places[places.len() - 1]);
        channels.push(json!({
            "sampler": node, "target": {"node": node, "path": "translation"},
        }));
        samplers.push(json!({
            "input": buffer.floats(&times, "SCALAR"), "output": buffer.floats(&keys, "VEC3"),
            "interpolation": "LINEAR",
        }));
    }

    // What the HOME menu turns. Banners that work have it.
    let parts: Vec<_> = (0..nodes.len()).collect();
    nodes.push(json!({"name": "Banner", "children": parts}));

    let model = json!({
        "asset": {"version": "2.0"},
        "scene": 0,
        "scenes": [{"nodes": [nodes.len() - 1]}],
        "nodes": nodes,
        "meshes": meshes,
        "materials": [
            {"name": "shell", "pbrMetallicRoughness": {
                "baseColorTexture": {"index": 0}, "roughnessFactor": 0.88,
            }},
            {"name": "pearl", "pbrMetallicRoughness": {
                "baseColorFactor": [1.0, 0.97, 0.93, 1.0], "roughnessFactor": 0.3,
            }},
        ],
        "textures": [{"source": 0, "sampler": 0}],
        // Smooth, and without repeating.
        "samplers": [{"magFilter": 9729, "minFilter": 9729, "wrapS": 33071, "wrapT": 33071}],
        "images": [{"name": "colors", "uri": "shell.png"}],
        "animations": [{"channels": channels, "samplers": samplers}],
        "buffers": [{"uri": "shell.bin", "byteLength": buffer.bytes.len()}],
        "bufferViews": buffer.views,
        "accessors": buffer.accessors,
    });

    fs::create_dir_all(folder)?;
    fs::write(folder.join("shell.gltf"), model.to_string())?;
    fs::write(folder.join("shell.bin"), buffer.bytes)?;
    let file = File::create(folder.join("shell.png"))?;
    let mut encoder = png::Encoder::new(file, PICTURE as u32, PICTURE as u32);
    encoder.set_color(png::ColorType::Rgba);
    let picture = paint(PICTURE, |x, y| Some(color(x, y)));
    encoder.write_header()?.write_image_data(&picture)?;
    Ok(())
}
