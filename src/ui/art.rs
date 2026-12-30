//! Everything painted when the launcher starts, and the pictures of the games.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::{self, JoinHandle};

use conchiglia_3ds::config::{cover_file, small_cover_file};
use conchiglia_3ds::consoles::{self, CONSOLES};
use conchiglia_3ds::covers;
use conchiglia_3ds::glass;
use conchiglia_3ds::keyboard::{self, KEY};
use conchiglia_3ds::pages::MARK;
use conchiglia_3ds::pastel::{self, GLOW, SHADOW};
use conchiglia_3ds::picture::Picture;
use conchiglia_3ds::text::initials;
use conchiglia_core::library::Game;
use conchiglia_core::nds::{ICON_SIZE, Language};

use super::draw::{Align, Area, Canvas, Color, FAINT, Font, Texture, WHITE, run_when_idle};
use super::tools::Tool;

/// The frame of a game in the grid, and what can be seen of the game in it.
pub const TILE: (f32, f32) = (40.0, 40.0);
const BORDER: f32 = 3.0;
const INSIDE: f32 = TILE.0 - 2.0 * BORDER;
pub const ROW: (f32, f32) = (296.0, 34.0);
pub const DIALOG: (f32, f32) = (288.0, 162.0);
/// The largest side of a cover on the screen, and that of an icon there.
pub const COVER: f32 = covers::SIDE as f32;
pub const LARGE_ICON: f32 = 96.0;
const SMALL_ICON: f32 = 32.0;

/// Something in one piece, with what it casts around itself.
pub struct Piece {
    texture: Texture,
}

impl Piece {
    pub fn draw(&self, canvas: &Canvas, x: f32, y: f32) {
        let margin = SHADOW as f32;
        canvas.image(&self.texture, x - margin, y - margin);
    }
}

/// How round the corners of something are.
#[derive(Clone, Copy)]
pub enum Round {
    Small,
    Medium,
    Large,
}

const RADII: [f32; 3] = [8.0, 13.0, 16.0];
/// What cards cast on the paper.
const SHADE: Color = Color::rgb(34, 38, 62);

/// What anything with corners of one radius is made of. Each is only as large as its corners.
struct Corners {
    radius: f32,
    card: Texture,
    shadow: Texture,
    halo: Texture,
}

impl Corners {
    fn new(radius: f32) -> Self {
        let side = 2 * radius as usize;
        Self {
            radius,
            card: texture(&glass::solid(side, side, radius)),
            shadow: texture(&pastel::shadow(side, radius)),
            halo: texture(&pastel::halo(side, radius)),
        }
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

/// Two colors for each cartridge, light and deep.
const PLASTIC: [[[u8; 3]; 2]; 6] = [
    [[255, 176, 128], [226, 96, 104]],
    [[104, 206, 196], [36, 128, 146]],
    [[176, 160, 255], [108, 88, 200]],
    [[132, 196, 255], [58, 112, 204]],
    [[164, 220, 132], [66, 146, 92]],
    [[255, 214, 122], [208, 136, 56]],
];

/// A cartridge for the GBA, with its shoulders. The height is what [`CARTRIDGE`] says.
fn cartridge(width: f32) -> Texture {
    const CORNERS: [(f32, f32); 12] = [
        (0.04, 0.0),
        (0.96, 0.0),
        (1.0, 0.04),
        (1.0, 0.46),
        (0.94, 0.52),
        (0.94, 0.62),
        (0.90, 0.66),
        (0.10, 0.66),
        (0.06, 0.62),
        (0.06, 0.52),
        (0.0, 0.46),
        (0.0, 0.04),
    ];
    let corners = CORNERS.map(|(x, y)| (x * width, y * width));
    let height = (width * CARTRIDGE).ceil();
    texture(&glass::shape(width as usize, height as usize, &[&corners]))
}

/// The height of a cartridge, for one pixel of width.
const CARTRIDGE: f32 = 0.66;
/// The width of one in the grid, and on the upper screen.
const CARTRIDGES: [f32; 2] = [28.0, 76.0];

fn symbol(outlines: &[&[(f32, f32)]]) -> Texture {
    texture(&glass::shape(SYMBOL, SYMBOL, outlines))
}

/// What is drawn on the tiles of the settings, in a square of its color.
#[derive(Clone, Copy, PartialEq)]
pub enum Emblem {
    Folder,
    Ds,
    Gba,
    Cloud,
    Star,
    Globe,
    Info,
    Bolt,
    Pad,
    Wide,
}

impl Emblem {
    const SIDE: usize = 20;
    const ALL: [Self; 10] = [
        Self::Folder,
        Self::Ds,
        Self::Gba,
        Self::Cloud,
        Self::Star,
        Self::Globe,
        Self::Info,
        Self::Bolt,
        Self::Pad,
        Self::Wide,
    ];

    fn paint(self) -> Texture {
        let side = Self::SIDE;
        texture(&match self {
            Self::Folder => pastel::folder(side),
            Self::Ds => pastel::console(0, side),
            Self::Gba => pastel::console(1, side + 2),
            Self::Cloud => pastel::cloud(side + 2),
            Self::Star => pastel::star(side + 2),
            Self::Globe => pastel::globe(side),
            Self::Info => pastel::info(side),
            Self::Bolt => pastel::bolt(side),
            Self::Pad => pastel::pad(side),
            Self::Wide => pastel::wide(side),
        })
    }

    /// From the top to the bottom.
    fn colors(self) -> [Color; 2] {
        let [top, bottom] = match self {
            Self::Folder => [[255, 178, 62], [240, 134, 24]],
            Self::Ds => [[244, 92, 92], [214, 44, 58]],
            Self::Gba => [[124, 116, 240], [82, 74, 206]],
            Self::Cloud => [[56, 200, 226], [0, 150, 190]],
            Self::Star => [[202, 108, 236], [158, 62, 202]],
            Self::Globe => [[84, 168, 255], [28, 112, 232]],
            Self::Info => [[82, 204, 128], [26, 154, 82]],
            Self::Bolt => [[255, 200, 60], [236, 146, 12]],
            Self::Pad => [[128, 134, 150], [86, 90, 104]],
            Self::Wide => [[82, 204, 128], [26, 154, 82]],
        };
        [top, bottom].map(|[r, g, b]| Color::rgb(r, g, b))
    }
}

/// Where a row leads: beside it, or to more below it.
const ONWARD: [(f32, f32); 6] = [
    (2.0, 1.6),
    (3.6, 0.0),
    (9.6, 6.0),
    (3.6, 12.0),
    (2.0, 10.4),
    (6.4, 6.0),
];
/// What is in use, among everything that something can be.
const CHECK: [(f32, f32); 6] = [
    (0.5, 6.5),
    (2.5, 4.5),
    (5.0, 7.0),
    (11.5, 0.5),
    (13.5, 2.5),
    (5.0, 11.0),
];
/// The size of a switch, and of what moves in it.
pub const SWITCH: (f32, f32) = (36.0, 20.0);
pub const KNOB: f32 = 16.0;

/// What is drawn on the tools.
struct Signs {
    consoles: [Texture; 2],
    clock: Texture,
    order: Texture,
    cloud: Texture,
    disk: Texture,
    star: Texture,
    sliders: Texture,
    bin: Texture,
    gear: Texture,
}

pub struct Art {
    /// Behind everything.
    pub paper: Texture,
    corners: [Corners; 3],
    /// Around each game in the grid.
    pub frame: Piece,
    /// What a frame is full of, if there is no picture.
    inside: Texture,
    /// The drawings of [`CONSOLES`].
    pub consoles: [Texture; 2],
    signs: Signs,
    emblems: [Texture; 10],
    pub switch: Texture,
    pub knob: Texture,
    pub onward: Texture,
    pub below: Texture,
    pub check: Texture,
    pub dot: Texture,
    /// The mark of a page.
    pub mark: Texture,
    pub wide_key: Texture,
    pub bar: Texture,
    /// The keys of the keyboard, by the columns they take.
    pub keys: [Piece; 3],
    pub shift: Texture,
    pub erase: Texture,
    pub left: Texture,
    pub right: Texture,
    pub bolt: Texture,
    pub battery: Texture,
    unknown: Texture,
    /// See [`CARTRIDGES`].
    cartridges: [Texture; 2],
    /// By [`Game::key`]. `None` if the game has no icon.
    icons: RefCell<HashMap<String, Option<Icon>>>,
}

enum Icon {
    Picture(Rc<Texture>),
    /// GBA games have no picture, so they get one with their initials.
    Cartridge {
        initials: String,
        plastic: [[u8; 3]; 2],
    },
}

impl Icon {
    fn cartridge(game: &Game) -> Self {
        // Always the same for a game.
        let number = |sum: u32, byte: u8| sum.wrapping_mul(31).wrapping_add(byte.into());
        let number = game.key().bytes().fold(0, number);
        Self::Cartridge {
            initials: initials(&game.title(Language::English)),
            plastic: PLASTIC[number as usize % PLASTIC.len()],
        }
    }
}

pub const BAR: (f32, f32) = (280.0, 10.0);

impl Art {
    pub fn paint() -> Self {
        /// The signs are in the middle of the tools.
        const SIGN: usize = 16;
        const PAPER: usize = 128;
        let paper = Picture::paint(PAPER, PAPER, |x, y| {
            let [red, green, blue] = pastel::paper(x as usize, y as usize);
            [red, green, blue, 1.0]
        });
        let card = |(width, height): (f32, f32), radius| Piece {
            texture: texture(&pastel::card(width as usize, height as usize, radius)),
        };
        let radius = RADII[Round::Small as usize];
        Self {
            paper: texture(&paper),
            corners: RADII.map(Corners::new),
            frame: Piece {
                texture: texture(&pastel::frame(
                    TILE.0 as usize,
                    radius as usize,
                    BORDER as usize,
                )),
            },
            inside: {
                let side = INSIDE as usize;
                texture(&glass::solid(side, side, radius - BORDER))
            },
            consoles: CONSOLES.map(|console| texture(&consoles::icon(console, COVER as usize))),
            signs: Signs {
                consoles: [0, 1].map(|place| texture(&pastel::console(place, SIGN))),
                clock: texture(&pastel::clock(SIGN)),
                order: texture(&pastel::order(SIGN)),
                cloud: texture(&pastel::cloud(SIGN + 1)),
                disk: texture(&pastel::disk(SIGN)),
                star: texture(&pastel::star(SIGN + 2)),
                sliders: texture(&pastel::sliders(SIGN)),
                bin: texture(&pastel::bin(SIGN)),
                gear: texture(&pastel::gear(SIGN + 2)),
            },
            emblems: Emblem::ALL.map(Emblem::paint),
            switch: texture(&glass::pill(SWITCH.0 as usize, SWITCH.1 as usize)),
            knob: texture(&glass::pill(KNOB as usize, KNOB as usize)),
            onward: texture(&glass::shape(11, 12, &[&ONWARD])),
            below: texture(&glass::shape(12, 11, &[&ONWARD.map(|(x, y)| (y, x))])),
            check: texture(&glass::shape(14, 12, &[&CHECK])),
            dot: texture(&glass::pill(8, 8)),
            mark: texture(&glass::solid(MARK as usize, MARK as usize, 2.0)),
            wide_key: texture(&glass::pill(48, 16)),
            bar: texture(&glass::pill(BAR.0 as usize, BAR.1 as usize)),
            keys: [1, 2, 3].map(|columns| card((keyboard::width(columns), KEY.1), radius)),
            shift: symbol(&[&SHIFT]),
            erase: symbol(&[&TAG, &CROSS]),
            left: symbol(&[&ARROW]),
            right: symbol(&[&ARROW.map(|(x, y)| (SYMBOL as f32 - x, y))]),
            bolt: symbol(&[&BOLT]),
            battery: battery(),
            // Stands in for missing icons.
            unknown: texture(&glass::pill(ICON_SIZE, ICON_SIZE / 2)),
            cartridges: CARTRIDGES.map(cartridge),
            icons: RefCell::default(),
        }
    }

    // ---- Cards ----------------------------------------------------------------------------

    /// Something with rounded corners, without a shadow.
    pub fn flat(&self, canvas: &Canvas, round: Round, area: Area, colors: [Color; 2]) {
        let Corners { radius, card, .. } = &self.corners[round as usize];
        canvas.patch(card, *radius, area, colors);
    }

    /// The same with one.
    pub fn raised(&self, canvas: &Canvas, round: Round, area: Area, colors: [Color; 2]) {
        let Corners { radius, shadow, .. } = &self.corners[round as usize];
        let margin = SHADOW as f32;
        canvas.patch(shadow, radius + margin, area.grown(margin), [SHADE; 2]);
        self.flat(canvas, round, area, colors);
    }

    /// The ring around something.
    pub fn halo(&self, canvas: &Canvas, round: Round, area: Area, colors: [Color; 2]) {
        let Corners { radius, halo, .. } = &self.corners[round as usize];
        let margin = GLOW as f32;
        canvas.patch(halo, radius + margin, area.grown(margin), colors);
    }

    /// What is on a tool, and its color. `by_title` is the order of the games.
    pub fn sign(&self, tool: Tool, by_title: bool) -> (&Texture, Color) {
        let signs = &self.signs;
        match tool {
            Tool::Games(console) => {
                let colors = [Color::rgb(218, 44, 52), Color::rgb(82, 74, 206)];
                let place = consoles::place(console);
                (&signs.consoles[place], colors[place])
            }
            // The order that it changes to.
            Tool::Sort if by_title => (&signs.clock, Color::rgb(236, 132, 16)),
            Tool::Sort => (&signs.order, Color::rgb(236, 132, 16)),
            Tool::Sync => (&signs.cloud, Color::rgb(0, 160, 196)),
            Tool::Slots => (&signs.disk, Color::rgb(34, 160, 72)),
            Tool::Cheats => (&signs.star, Color::rgb(168, 66, 208)),
            Tool::Tweaks => (&signs.sliders, Color::rgb(86, 90, 104)),
            Tool::Delete => (&signs.bin, super::draw::WARN),
            Tool::Settings => (&signs.gear, Color::rgb(52, 53, 60)),
        }
    }

    /// Something for a tile, in the middle of its square.
    pub fn emblem(&self, canvas: &Canvas, emblem: Emblem, area: Area) {
        let radius = RADII[Round::Small as usize];
        let square = &self.corners[Round::Small as usize].card;
        canvas.patch(square, radius, area, emblem.colors());
        let sign = &self.emblems[emblem as usize];
        let (size, (x, y)) = (sign.size(), area.middle());
        let (left, top) = ((x - size.0 / 2.0).round(), (y - size.1 / 2.0).round());
        canvas.stencil(sign, left, top, size, [WHITE; 2]);
    }

    pub fn cloud(&self) -> &Texture {
        &self.signs.cloud
    }

    // ---- Games ----------------------------------------------------------------------------

    /// Makes the texture of an icon ready to be drawn.
    pub fn load_icon(&self, game: &Game) {
        let mut icons = self.icons.borrow_mut();
        icons.entry(game.key()).or_insert_with(|| {
            if game.is_gba() {
                return Some(Icon::cartridge(game));
            }
            let picture = Picture {
                width: ICON_SIZE,
                height: ICON_SIZE,
                rgba: game.info.icon.as_ref()?.to_rgba(),
            };
            Some(Icon::Picture(Rc::new(Texture::pixelated(&picture)?)))
        });
    }

    /// A game in its frame, in the grid. `cover` is a picture that fills it.
    pub fn tile(&self, canvas: &Canvas, key: &str, cover: Option<&Texture>, (x, y): (f32, f32)) {
        self.frame.draw(canvas, x, y);
        let area = Area::new(x + BORDER, y + BORDER, INSIDE, INSIDE);
        match cover {
            Some(cover) => canvas.image(cover, area.x, area.y),
            None => self.icon(canvas, key, area, false),
        }
    }

    /// What stands for a game without a cover, in the space inside its frame.
    pub fn icon(&self, canvas: &Canvas, key: &str, area: Area, is_large: bool) {
        let icons = self.icons.borrow();
        let (x, y) = area.middle();
        let side = if is_large { LARGE_ICON } else { SMALL_ICON };
        match icons.get(key) {
            Some(Some(Icon::Picture(texture))) => {
                let (left, top) = (x - side / 2.0, y - side / 2.0);
                if is_large {
                    self.flat(canvas, Round::Small, area, [WHITE; 2]);
                }
                canvas.image_in(texture, left, top, (side, side), 1.0);
            }
            // Its frame is full of its color.
            Some(Some(Icon::Cartridge { initials, plastic })) => {
                let colors = plastic.map(|[r, g, b]| Color::rgb(r, g, b));
                if is_large {
                    self.flat(canvas, Round::Small, area, colors);
                } else {
                    canvas.fill(&self.inside, area, colors);
                }
                let texture = &self.cartridges[usize::from(is_large)];
                let (width, height) = texture.size();
                let (left, top) = ((x - width / 2.0).round(), (y - height / 2.0).round());
                canvas.stencil(texture, left, top, (width, height), [WHITE; 2]);
                let font = if is_large { Font::Title } else { Font::Small };
                // Above the shoulders, where the label is.
                let y = top + height * 0.42 - font.middle();
                canvas.text(font, x, y, colors[1], Align::Center, initials);
            }
            _ => {
                let (left, top) = (x - side / 2.0, y - side / 4.0);
                let size = (side, side / 2.0);
                canvas.stencil(&self.unknown, left, top, size, [FAINT; 2]);
            }
        }
    }
}

struct Request {
    game: String,
    /// The picture and its small copy.
    files: Option<(PathBuf, PathBuf)>,
}

/// A cover that has been read, if there is one, and the [`Game::key`] it belongs to.
pub struct Answer {
    pub game: String,
    /// For the upper screen, and for the grid.
    pub pictures: Option<(Picture, Picture)>,
}

/// Reads the covers while the interface keeps moving.
pub struct CoverReader {
    root: PathBuf,
    /// `None` once the launcher is closing.
    wanted: Option<Sender<Request>>,
    read: Receiver<Answer>,
    thread: Option<JoinHandle<()>>,
    /// Only one at a time, so that old requests do not pile up.
    busy: bool,
}

impl CoverReader {
    pub fn new(root: PathBuf) -> Self {
        let (wanted, requests) = mpsc::channel::<Request>();
        let (answers, read) = mpsc::channel();
        let thread = thread::spawn(move || {
            run_when_idle();
            for Request { game, files } in requests {
                let cover = files.and_then(|(file, copy)| covers::read(&file, &copy).ok());
                let pictures = cover.map(|cover| {
                    let corner = RADII[Round::Small as usize] - BORDER;
                    let tile = cover.tile(INSIDE as usize, corner);
                    (cover, tile)
                });
                if answers.send(Answer { game, pictures }).is_err() {
                    break;
                }
            }
        });
        Self {
            root,
            wanted: Some(wanted),
            read,
            thread: Some(thread),
            busy: false,
        }
    }

    pub fn is_busy(&self) -> bool {
        self.busy
    }

    /// Does nothing while another cover is being read: ask again later.
    pub fn ask(&mut self, game: &Game) {
        if let Some(wanted) = self.wanted.as_ref().filter(|_| !self.busy) {
            let request = Request {
                game: game.key(),
                files: cover_file(&self.root, game).zip(small_cover_file(&self.root, game)),
            };
            self.busy = wanted.send(request).is_ok();
        }
    }

    /// Forgets what was asked for, which may have changed on the card.
    pub fn forget(&mut self) {
        if std::mem::take(&mut self.busy) {
            let _ = self.read.recv();
        }
    }

    /// The cover that was asked for.
    pub fn answer(&mut self) -> Option<Answer> {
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
