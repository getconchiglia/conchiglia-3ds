//! The model of the shell, as glTF: two halves of few flat triangles with a pearl inside.
//! It trembles, opens, and stays open.

use std::f32::consts::{PI, TAU};
use std::fs;
use std::io;
use std::path::Path;

use serde_json::{Value, json};

type Point = [f32; 3];

const RIBS: usize = 5;
const RADIUS: f32 = 9.5;
const HEIGHT: f32 = 3.6;
/// Distance from the hinge, where 1 is the rim, and how high the shell is there.
const PROFILE: [(f32, f32); 5] = [
    (0.0, 0.0),
    (0.22, 0.72),
    (0.5, 1.0),
    (0.8, 0.74),
    (1.0, 0.0),
];
/// Where the hinge is on the screen.
const PLACE: Point = [0.0, -2.7, -3.5];
/// Seen slightly from above.
const LEAN: f32 = 0.3;
/// How far the upper half opens.
const OPEN: f32 = 1.72;
/// When it opens, in seconds, and when it has stopped moving.
pub const OPENING: f32 = 1.0;
const REST: f32 = 2.6;
/// The HOME menu starts over at the end of an animation. This is far enough that it opens
/// only once.
const END: f32 = 600.0;

/// Triangles that do not share corners, so that each is flat.
#[derive(Default)]
struct Mesh {
    positions: Vec<Point>,
    normals: Vec<Point>,
}

impl Mesh {
    /// The corners go counterclockwise seen from outside.
    fn triangle(&mut self, corners: [Point; 3]) {
        let [a, b, c] = corners;
        let to = |p: Point| -> Point { std::array::from_fn(|i| p[i] - a[i]) };
        let (u, v) = (to(b), to(c));
        let normal: Point = std::array::from_fn(|i| {
            let (j, k) = ((i + 1) % 3, (i + 2) % 3);
            u[j] * v[k] - u[k] * v[j]
        });
        let length = normal.iter().map(|n| n * n).sum::<f32>().sqrt();
        // The halves end in a line, where some have no area.
        if length > 1e-3 {
            self.positions.extend(corners);
            self.normals.extend([normal.map(|n| n / length); 3]);
        }
    }

    fn square(&mut self, [a, b, c, d]: [Point; 4]) {
        self.triangle([a, b, c]);
        self.triangle([a, c, d]);
    }
}

/// Half a shell, outside and inside. `up` is 1 for the upper one and -1 for the lower one.
/// The hinge is in the origin, and the rim lies flat around it, toward the viewer.
fn half(up: f32) -> [Mesh; 2] {
    const STEPS: usize = RIBS * 2;
    let point = |step: usize, ring: usize, inside: bool| -> Point {
        let (away, height) = PROFILE[ring];
        let angle = step as f32 * PI / STEPS as f32;
        // The top of a rib, or the groove between two.
        let (long, high) = if step % 2 == 1 {
            (1.0, 1.0)
        } else {
            (0.9, 0.8)
        };
        let (wide, thin) = if inside { (0.93, 0.8) } else { (1.0, 1.0) };
        let radius = RADIUS * away * (1.0 + (long - 1.0) * away) * wide;
        // The halves meet at the sides too.
        let height = HEIGHT * height * high * thin * angle.sin().max(0.0).sqrt();
        [radius * angle.cos(), up * height, radius * angle.sin()]
    };
    let turned = |mut corners: [Point; 4], turn: bool| {
        if turn {
            corners.reverse();
        }
        corners
    };
    let (mut outside, mut inner) = (Mesh::default(), Mesh::default());
    for step in 0..STEPS {
        for ring in 0..PROFILE.len() - 1 {
            let corners = |inside| {
                [(0, 0), (0, 1), (1, 1), (1, 0)]
                    .map(|(across, out)| point(step + across, ring + out, inside))
            };
            outside.square(turned(corners(false), up > 0.0));
            inner.square(turned(corners(true), up < 0.0));
        }
        let rim = PROFILE.len() - 1;
        let lip = [(0, false), (1, false), (1, true), (0, true)]
            .map(|(across, inside)| point(step + across, rim, inside));
        inner.square(turned(lip, up < 0.0));
    }
    [outside, inner]
}

/// A ball with 80 faces.
fn pearl(center: Point, radius: f32) -> Mesh {
    let long = (1.0 + 5f32.sqrt()) / 2.0;
    let mut corners = Vec::new();
    for (a, b) in [(1.0, long), (-1.0, long), (1.0, -long), (-1.0, -long)] {
        corners.extend([[0.0, a, b], [a, b, 0.0], [b, 0.0, a]]);
    }
    let place = |p: Point| -> Point {
        let length = p.iter().map(|x| x * x).sum::<f32>().sqrt();
        std::array::from_fn(|i| center[i] + p[i] / length * radius)
    };
    let middle = |a: Point, b: Point| -> Point { std::array::from_fn(|i| (a[i] + b[i]) / 2.0) };
    let is_near = |a: Point, b: Point| {
        let squared: f32 = (0..3).map(|i| (a[i] - b[i]).powi(2)).sum();
        squared < 4.1
    };
    let mut mesh = Mesh::default();
    let count = corners.len();
    for i in 0..count {
        for j in i + 1..count {
            for k in j + 1..count {
                let [a, mut b, mut c] = [corners[i], corners[j], corners[k]];
                if !(is_near(a, b) && is_near(b, c) && is_near(c, a)) {
                    continue;
                }
                let volume: f32 = (0..3)
                    .map(|i| {
                        let (j, k) = ((i + 1) % 3, (i + 2) % 3);
                        a[i] * (b[j] * c[k] - b[k] * c[j])
                    })
                    .sum();
                if volume < 0.0 {
                    (b, c) = (c, b);
                }
                let (ab, bc, ca) = (middle(a, b), middle(b, c), middle(c, a));
                for face in [[a, ab, ca], [ab, b, bc], [ca, bc, c], [ab, bc, ca]] {
                    mesh.triangle(face.map(place));
                }
            }
        }
    }
    mesh
}

/// Where the shell is moved to by its trembling, and how open it is.
fn pose(time: f32) -> ([f32; 2], f32) {
    let wave = |speed: f32| (time * TAU * speed).sin();
    if time < OPENING {
        // More and more, as if something pushed from inside.
        let force = (time / OPENING).powi(2);
        let shake = [0.16 * force * wave(13.0), 0.08 * force * wave(17.0)];
        (shake, 0.13 * force * wave(9.0).powi(2))
    } else if time < REST {
        let since = time - OPENING;
        let left = (1.0 - since / (REST - OPENING)).min(1.0);
        let force = (-since * 3.5).exp() * left;
        let shake = [0.16 * force * wave(13.0), 0.08 * force * wave(17.0)];
        // A spring, which goes a little too far and comes back.
        let spring = (-since * 5.0).exp() * (since * TAU * 0.9).cos() * left;
        (shake, OPEN * (1.0 - spring) + 0.07 * force * wave(11.0))
    } else {
        ([0.0; 2], OPEN)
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
            let count = part.positions.len();
            let indices = (0..count as u16).flat_map(u16::to_le_bytes).collect();
            primitives.push(json!({
                "attributes": {
                    "POSITION": self.floats(&part.positions, "VEC3"),
                    "NORMAL": self.floats(&part.normals, "VEC3"),
                },
                "indices": self.add(indices, 5123, "SCALAR", count),
                "material": material,
            }));
        }
        json!({"name": name, "primitives": primitives})
    }
}

/// Writes `shell.gltf` and the file it needs.
pub fn write(folder: &Path) -> io::Result<()> {
    const OUTSIDE: usize = 0;
    const INSIDE: usize = 1;
    const PEARL: usize = 2;
    let mut buffer = Buffer::default();
    let [outside, inside] = half(-1.0);
    let ball = pearl([0.0, 0.2, 4.4], 2.0);
    let lower = buffer.mesh(
        "Lower",
        &[(outside, OUTSIDE), (inside, INSIDE), (ball, PEARL)],
    );
    let [outside, inside] = half(1.0);
    let upper = buffer.mesh("Upper", &[(outside, OUTSIDE), (inside, INSIDE)]);

    // A key for every frame of the console while it moves, then it waits.
    let frames = (REST * 60.0) as usize;
    let mut times: Vec<_> = (0..=frames).map(|frame| [frame as f32 / 60.0]).collect();
    times.push([END]);
    let poses: Vec<_> = times.iter().map(|[time]| pose(*time)).collect();
    let places: Vec<Point> = poses
        .iter()
        .map(|([x, y], _)| [PLACE[0] + x, PLACE[1] + y, PLACE[2]])
        .collect();
    let around_x = |angle: f32| [(angle / 2.0).sin(), 0.0, 0.0, (angle / 2.0).cos()];
    let turns: Vec<_> = poses.iter().map(|(_, open)| around_x(-open)).collect();
    let input = buffer.floats(&times, "SCALAR");
    let places = buffer.floats(&places, "VEC3");
    let turns = buffer.floats(&turns, "VEC4");

    let solid = |name: &str, color: [f32; 3], roughness: f32| {
        let [r, g, b] = color;
        json!({"name": name, "pbrMetallicRoughness": {
            "baseColorFactor": [r, g, b, 1.0], "roughnessFactor": roughness,
        }})
    };
    let model = json!({
        "asset": {"version": "2.0"},
        "scene": 0,
        "scenes": [{"nodes": [0]}],
        "nodes": [
            {"name": "Shell", "children": [1], "translation": PLACE},
            {"name": "Lower", "mesh": 0, "children": [2], "rotation": around_x(LEAN)},
            // Not quite closed: the converter would mark it as never turned.
            {"name": "Upper", "mesh": 1, "rotation": around_x(-0.01)},
        ],
        "meshes": [lower, upper],
        "materials": [
            solid("outside", [0.96, 0.46, 0.48], 0.7),
            solid("inside", [1.0, 0.85, 0.75], 0.6),
            solid("pearl", [1.0, 0.98, 0.95], 0.3),
        ],
        "animations": [{
            "channels": [
                {"sampler": 0, "target": {"node": 0, "path": "translation"}},
                {"sampler": 1, "target": {"node": 2, "path": "rotation"}},
            ],
            "samplers": [
                {"input": input, "output": places, "interpolation": "LINEAR"},
                {"input": input, "output": turns, "interpolation": "LINEAR"},
            ],
        }],
        "buffers": [{"uri": "shell.bin", "byteLength": buffer.bytes.len()}],
        "bufferViews": buffer.views,
        "accessors": buffer.accessors,
    });

    fs::create_dir_all(folder)?;
    fs::write(folder.join("shell.gltf"), model.to_string())?;
    fs::write(folder.join("shell.bin"), buffer.bytes)
}
