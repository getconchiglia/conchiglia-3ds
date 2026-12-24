//! Everything painted when the launcher starts, and the pictures of the games.

use std::cell::RefCell;
use std::collections::HashMap;
use std::fs::File;
use std::io::BufReader;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::{self, JoinHandle};

use conchiglia_3ds::config::cover_file;
use conchiglia_3ds::glass::{self, GLOW, SHADOW};
use conchiglia_3ds::keyboard::{self, KEY};
use conchiglia_3ds::picture::Picture;
use conchiglia_core::library::Game;
use conchiglia_core::nds::ICON_SIZE;

use super::draw::{Canvas, Color, PEACH, ROSE, Screen, TEXT, Texture, run_when_idle};

pub const TILE: (f32, f32) = (44.0, 44.0);
pub const ROW: (f32, f32) = (296.0, 34.0);
pub const PANEL: (f32, f32) = (372.0, 168.0);
pub const DIALOG: (f32, f32) = (288.0, 150.0);
/// The largest side of a cover on the screen.
pub const COVER: f32 = 128.0;

/// A slab of glass or a ring, with what it casts around itself.
pub struct Piece {
    texture: Texture,
    margin: f32,
}

impl Piece {
    fn slab(size: (f32, f32), radius: f32) -> Self {
        let picture = glass::slab(size.0 as usize, size.1 as usize, radius);
        Self {
            texture: texture(&picture),
            margin: SHADOW as f32,
        }
    }

    fn ring(size: (f32, f32), radius: f32) -> Self {
        let picture = glass::ring(size.0 as usize, size.1 as usize, radius);
        Self {
            texture: texture(&picture),
            margin: GLOW as f32,
        }
    }

    pub fn draw(&self, canvas: &Canvas, x: f32, y: f32) {
        canvas.image(&self.texture, x - self.margin, y - self.margin);
    }
}

/// For what is made at the start, when memory cannot be short.
fn texture(picture: &Picture) -> Texture {
    Texture::new(picture).expect("memory for the interface")
}

/// The side of what is drawn on some keys, and its corners.
pub const SYMBOL: usize = 16;
const SHIFT: [(f32, f32); 7] = [
    (8.0, 1.5),
    (15.0, 8.5),
    (11.0, 8.5),
    (11.0, 14.5),
    (5.0, 14.5),
    (5.0, 8.5),
    (1.0, 8.5),
];
const TAG: [(f32, f32); 5] = [
    (5.5, 2.5),
    (15.5, 2.5),
    (15.5, 13.5),
    (5.5, 13.5),
    (0.5, 8.0),
];
const CROSS: [(f32, f32); 12] = [
    (10.0, 6.9),
    (11.6, 5.3),
    (12.7, 6.4),
    (11.1, 8.0),
    (12.7, 9.6),
    (11.6, 10.7),
    (10.0, 9.1),
    (8.4, 10.7),
    (7.3, 9.6),
    (8.9, 8.0),
    (7.3, 6.4),
    (8.4, 5.3),
];
const ARROW: [(f32, f32); 3] = [(4.0, 8.0), (11.0, 3.5), (11.0, 12.5)];

/// Lightning, while the battery is charging.
const BOLT: [(f32, f32); 6] = [
    (10.5, 0.5),
    (3.0, 9.0),
    (7.3, 9.0),
    (5.5, 15.5),
    (13.0, 6.5),
    (8.7, 6.5),
];

/// The size of a battery, and of what is in it.
pub const BATTERY: (f32, f32) = (22.0, 12.0);
pub const CHARGE: (f32, f32) = (14.0, 6.0);
/// From the upper left corner of the battery to what is in it.
pub const CHARGE_AT: (f32, f32) = (3.0, 3.0);

/// An empty battery.
fn battery() -> Texture {
    let case = |inset: f32, corner: f32| {
        let (left, top) = (inset, inset);
        let (right, bottom) = (20.0 - inset, 12.0 - inset);
        [
            (left + corner, top),
            (right - corner, top),
            (right, top + corner),
            (right, bottom - corner),
            (right - corner, bottom),
            (left + corner, bottom),
            (left, bottom - corner),
            (left, top + corner),
        ]
    };
    let tip = [(20.5, 4.0), (22.0, 4.5), (22.0, 7.5), (20.5, 8.0)];
    let (width, height) = (BATTERY.0 as usize, BATTERY.1 as usize);
    let outlines: [&[_]; 3] = [&case(0.0, 2.0), &case(1.5, 1.0), &tip];
    texture(&glass::shape(width, height, &outlines))
}

fn symbol(outlines: &[&[(f32, f32)]]) -> Texture {
    texture(&glass::shape(SYMBOL, SYMBOL, outlines))
}

pub struct Art {
    pub tile: Piece,
    pub tile_ring: Piece,
    pub row: Piece,
    pub row_ring: Piece,
    pub panel: Piece,
    pub dialog: Piece,
    /// Behind a dialog, so that nothing is read through it.
    pub shade: Texture,
    pub dot: Texture,
    pub wide_key: Texture,
    pub bar: Texture,
    /// The keys of the keyboard and the ring around them, by the columns they take.
    pub keys: [(Piece, Piece); 3],
    pub shift: Texture,
    pub erase: Texture,
    pub left: Texture,
    pub right: Texture,
    pub bolt: Texture,
    pub battery: Texture,
    light: Texture,
    unknown: Texture,
    /// By [`Game::key`]. `None` if the game has no icon.
    icons: RefCell<HashMap<String, Option<Icon>>>,
}

pub struct Icon {
    pub texture: Rc<Texture>,
    pub glow: [u8; 3],
}

pub const BAR: (f32, f32) = (280.0, 10.0);

impl Art {
    pub fn paint() -> Self {
        // Stands in for missing icons.
        let unknown = glass::pill(ICON_SIZE, ICON_SIZE / 2);
        Self {
            tile: Piece::slab(TILE, 11.0),
            tile_ring: Piece::ring(TILE, 11.0),
            row: Piece::slab(ROW, 13.0),
            row_ring: Piece::ring(ROW, 13.0),
            panel: Piece::slab(PANEL, 20.0),
            dialog: Piece::slab(DIALOG, 18.0),
            shade: texture(&glass::solid(DIALOG.0 as usize, DIALOG.1 as usize, 18.0)),
            dot: texture(&glass::pill(8, 8)),
            wide_key: texture(&glass::pill(48, 16)),
            bar: texture(&glass::pill(BAR.0 as usize, BAR.1 as usize)),
            keys: [1, 2, 3].map(|columns| {
                let size = (keyboard::width(columns), KEY.1);
                (Piece::slab(size, 8.0), Piece::ring(size, 8.0))
            }),
            shift: symbol(&[&SHIFT]),
            erase: symbol(&[&TAG, &CROSS]),
            left: symbol(&[&ARROW]),
            right: symbol(&[&ARROW.map(|(x, y)| (SYMBOL as f32 - x, y))]),
            bolt: symbol(&[&BOLT]),
            battery: battery(),
            light: texture(&glass::light(64)),
            unknown: texture(&unknown),
            icons: RefCell::default(),
        }
    }

    /// Makes the texture of an icon ready to be drawn.
    pub fn load_icon(&self, game: &Game) {
        let mut icons = self.icons.borrow_mut();
        icons.entry(game.key()).or_insert_with(|| {
            let picture = Picture {
                width: ICON_SIZE,
                height: ICON_SIZE,
                rgba: game.info.icon.as_ref()?.to_rgba(),
            };
            Some(Icon {
                glow: picture.glow(),
                texture: Rc::new(Texture::pixelated(&picture)?),
            })
        });
    }

    pub fn glow(&self, key: &str) -> Option<[u8; 3]> {
        Some(self.icons.borrow().get(key)?.as_ref()?.glow)
    }

    /// Draws the icon of a game, `size` pixels wide, around a point.
    pub fn icon(&self, canvas: &Canvas, key: &str, (x, y): (f32, f32), size: f32, alpha: f32) {
        let icons = self.icons.borrow();
        let (left, top) = ((x - size / 2.0).round(), (y - size / 2.0).round());
        match icons.get(key) {
            Some(Some(icon)) => {
                canvas.image_in(&icon.texture, left, top, (size, size), alpha);
            }
            _ => canvas.stencil(
                &self.unknown,
                left,
                top + size / 4.0,
                (size, size / 2.0),
                [PEACH.fade(0.5 * alpha), ROSE.fade(0.5 * alpha)],
            ),
        }
    }

    /// The sky behind everything: a dark gradient with slow lights.
    pub fn backdrop(&self, canvas: &Canvas, screen: Screen, time: f32, glow: Color) {
        let width = screen.width();
        canvas.rect(
            0.0,
            0.0,
            width,
            super::draw::HEIGHT,
            [
                Color::rgb(28, 84, 96),
                Color::rgb(18, 56, 78),
                Color::rgb(10, 24, 32),
                Color::rgb(98, 48, 60),
            ],
        );
        // The two screens show parts of the same sky, one above the other.
        let below = if screen == Screen::Top { 0.0 } else { 240.0 };
        for (color, side, x, y, pace) in [
            (glow.fade(0.62), 330.0, 0.24, 110.0, 0.21),
            (PEACH.fade(0.30), 260.0, 0.86, 40.0, 0.17),
            (ROSE.fade(0.38), 300.0, 0.70, 330.0, 0.13),
            (glow.fade(0.42), 280.0, 0.12, 420.0, 0.19),
        ] {
            let sway = (time * pace).sin() * 26.0;
            let bob = (time * pace * 1.31 + x * 9.0).cos() * 18.0;
            canvas.stencil(
                &self.light,
                x * width - side / 2.0 + sway,
                y - below - side / 2.0 + bob,
                (side, side),
                [color; 2],
            );
        }
    }

    /// A progress bar, from 0 to 1.
    pub fn progress(&self, canvas: &Canvas, x: f32, y: f32, done: f32) {
        canvas.stencil(&self.bar, x, y, BAR, [TEXT.fade(0.16); 2]);
        // Never shorter than it is tall, or its ends would be squashed.
        let width = BAR.1.max(BAR.0 * done.clamp(0.0, 1.0));
        canvas.stencil(&self.bar, x, y, (width, BAR.1), [PEACH, ROSE]);
    }
}

/// A cover that has been read, and the color of its light.
pub type Cover = Option<(Picture, [u8; 3])>;

/// Reads the covers while the interface keeps moving.
pub struct CoverReader {
    /// `None` once the launcher is closing.
    wanted: Option<Sender<(String, String)>>,
    read: Receiver<(String, Cover)>,
    thread: Option<JoinHandle<()>>,
    /// Only one at a time, so that old requests do not pile up.
    busy: bool,
}

impl CoverReader {
    pub fn new(root: PathBuf) -> Self {
        let (wanted, requests) = mpsc::channel::<(String, String)>();
        let (answers, read) = mpsc::channel();
        let thread = thread::spawn(move || {
            run_when_idle();
            for (key, code) in requests {
                if answers.send((key, read_cover(&root, &code))).is_err() {
                    break;
                }
            }
        });
        Self {
            wanted: Some(wanted),
            read,
            thread: Some(thread),
            busy: false,
        }
    }

    /// Does nothing while another cover is being read: ask again later.
    pub fn ask(&mut self, game: &Game) {
        if let Some(wanted) = self.wanted.as_ref().filter(|_| !self.busy) {
            let request = (game.key(), game.info.game_code.clone());
            self.busy = wanted.send(request).is_ok();
        }
    }

    /// The cover that was asked for, with the [`Game::key`] it belongs to.
    pub fn answer(&mut self) -> Option<(String, Cover)> {
        let answer = self.read.try_recv().ok()?;
        self.busy = false;
        Some(answer)
    }
}

impl Drop for CoverReader {
    fn drop(&mut self) {
        // The card must not be in use when the services close.
        self.wanted = None;
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// The picture on the card.
fn read_cover(root: &Path, game_code: &str) -> Cover {
    if game_code.is_empty() {
        return None;
    }
    let file = File::open(cover_file(root, game_code)).ok()?;
    let picture = Picture::from_png(BufReader::new(file)).ok()?;
    let picture = picture.fit(COVER as usize);
    let glow = picture.glow();
    Some((picture, glow))
}
