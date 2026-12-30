//! Writes the model and its animation as glTF, for `assets/banner.py`.
//!
//! What the HOME menu wants, or else it freezes: parts that move as a whole, each a mesh of its
//! own, that never shrink to nothing. Nothing is transparent, and all share one small picture.
//! See `shell.rs` for why there is no light, and `motion.rs` for why nothing turns.

use std::fs::{self, File};
use std::io;
use std::path::Path;

use serde_json::{Value, json};

use conchiglia_core::icon::shell::{MATERIALS, Material, Mesh};

use crate::motion::{LENGTH, parts};

/// Frames in a second.
const RATE: f32 = 60.0;
/// The picture has the colors of a material side by side, and the console mixes those that are
/// next to each other. Each material has some rows, so that they do not mix too.
const PICTURE: (usize, usize) = (8, 64);
const ROWS: usize = 12;
/// More than these may be too many for the HOME menu.
const MOST: usize = 6500;
/// Below the screen, where the parts that are not seen wait.
const AWAY: f32 = -40.0;
/// How close numbers must be to be the same: a tenth of a pixel of the screen.
const CLOSE: f32 = 0.006;

/// Where a color is in the picture, from 0 to 1.
fn place(material: Material, light: f32) -> [f32; 2] {
    let across = light.clamp(0.0, 1.0) * 4.0 + 0.5;
    let down = (material as usize * ROWS + ROWS / 2) as f32;
    [across / PICTURE.0 as f32, down / PICTURE.1 as f32]
}

fn picture() -> Vec<u8> {
    (0..PICTURE.0 * PICTURE.1)
        .flat_map(|i| {
            let row = (i / PICTURE.0 / ROWS).min(MATERIALS.len() - 1);
            let [red, green, blue] = MATERIALS[row].colors()[(i % PICTURE.0).min(4)];
            [red as u8, green as u8, blue as u8, u8::MAX]
        })
        .collect()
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

    fn mesh(&mut self, name: &str, mesh: &Mesh) -> Value {
        let corners = mesh.corners.iter();
        let points: Vec<_> = corners.clone().map(|corner| corner.at).collect();
        let normals: Vec<_> = corners.clone().map(|corner| corner.normal).collect();
        let places: Vec<_> = corners.map(|c| place(c.material, c.light)).collect();
        let triangles = mesh.triangles.as_flattened().iter();
        let triangles = triangles.flat_map(|i| (*i as u16).to_le_bytes()).collect();
        json!({"name": name, "primitives": [{
            "attributes": {
                "POSITION": self.floats(&points, "VEC3"),
                "NORMAL": self.floats(&normals, "VEC3"),
                "TEXCOORD_0": self.floats(&places, "VEC2"),
            },
            "indices": self.add(triangles, 5123, "SCALAR", 3 * mesh.triangles.len()),
            "material": 0,
        }]})
    }
}

/// The frames that are needed: those between two others are on the line that joins them.
fn needed<const N: usize>(values: &[[f32; N]]) -> Vec<usize> {
    fn split<const N: usize>(values: &[[f32; N]], from: usize, to: usize, needed: &mut Vec<usize>) {
        let away = |frame: usize| {
            let part = (frame - from) as f32 / (to - from) as f32;
            let away = |i: usize| {
                let line = values[from][i] + (values[to][i] - values[from][i]) * part;
                (values[frame][i] - line).abs()
            };
            (0..N).map(away).fold(0.0, f32::max)
        };
        let farthest = (from + 1..to).max_by(|a, b| away(*a).total_cmp(&away(*b)));
        if let Some(frame) = farthest.filter(|frame| away(*frame) > CLOSE) {
            split(values, from, frame, needed);
            needed.push(frame);
            split(values, frame, to, needed);
        }
    }
    let last = values.len() - 1;
    let mut needed = vec![0];
    if values.iter().any(|value| *value != values[0]) {
        split(values, 0, last, &mut needed);
    }
    needed.push(last);
    needed
}

/// Writes `banner.gltf` and the files it needs.
pub fn write(folder: &Path) -> io::Result<()> {
    let parts = parts();
    let triangles: usize = parts.iter().map(|part| part.mesh.triangles.len()).sum();
    println!("{} parts, {triangles} triangles", parts.len());
    assert!(triangles <= MOST, "{triangles} triangles are too many");

    let mut buffer = Buffer::default();
    let (mut nodes, mut meshes) = (Vec::new(), Vec::new());
    let (mut samplers, mut channels) = (Vec::new(), Vec::new());
    for (index, part) in parts.iter().enumerate() {
        let seen: Vec<_> = (0..=(LENGTH * RATE) as usize)
            .map(|frame| (part.place)(frame as f32 / RATE))
            .collect();
        let places: Vec<_> = seen
            .iter()
            .map(|place| [0.0, place.map_or(AWAY, |place| place.up), 0.0])
            .collect();
        // While it is not seen, it keeps the size that it had.
        let mut size = seen.iter().flatten().next().expect("it is seen").size;
        let sizes: Vec<_> = seen
            .iter()
            .map(|place| {
                size = place.map_or(size, |place| place.size);
                size
            })
            .collect();
        nodes.push(json!({
            "name": part.name, "mesh": index, "translation": places[0], "scale": sizes[0],
        }));
        meshes.push(buffer.mesh(&part.name, &part.mesh));
        for (path, values) in [("translation", places), ("scale", sizes)] {
            let frames = needed(&values);
            let times: Vec<_> = frames.iter().map(|frame| [*frame as f32 / RATE]).collect();
            let values: Vec<_> = frames.iter().map(|frame| values[*frame]).collect();
            channels.push(json!({
                "sampler": samplers.len(), "target": {"node": index, "path": path},
            }));
            samplers.push(json!({
                "input": buffer.floats(&times, "SCALAR"), "output": buffer.floats(&values, "VEC3"),
                "interpolation": "LINEAR",
            }));
        }
    }

    // What the HOME menu turns. Banners that work have it.
    let roots: Vec<_> = (0..parts.len()).collect();
    nodes.push(json!({"name": "Banner", "children": roots}));

    let model = json!({
        "asset": {"version": "2.0"},
        "scene": 0,
        "scenes": [{"nodes": [nodes.len() - 1]}],
        "nodes": nodes,
        "meshes": meshes,
        "materials": [{
            "name": "shell",
            "pbrMetallicRoughness": {"baseColorTexture": {"index": 0}, "roughnessFactor": 1.0},
        }],
        "textures": [{"source": 0, "sampler": 0}],
        // Smooth, and without repeating.
        "samplers": [{"magFilter": 9729, "minFilter": 9729, "wrapS": 33071, "wrapT": 33071}],
        "images": [{"name": "colors", "uri": "colors.png"}],
        "animations": [{"channels": channels, "samplers": samplers}],
        "buffers": [{"uri": "banner.bin", "byteLength": buffer.bytes.len()}],
        "bufferViews": buffer.views,
        "accessors": buffer.accessors,
    });

    fs::write(folder.join("banner.gltf"), model.to_string())?;
    fs::write(folder.join("banner.bin"), buffer.bytes)?;
    let file = File::create(folder.join("colors.png"))?;
    let mut encoder = png::Encoder::new(file, PICTURE.0 as u32, PICTURE.1 as u32);
    encoder.set_color(png::ColorType::Rgba);
    encoder.write_header()?.write_image_data(&picture())?;
    Ok(())
}
