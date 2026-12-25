//! The interface. The games are on the lower screen, where they can be touched,
//! and what is selected is presented on the upper one.

mod art;
mod audio;
mod camera;
mod draw;
mod input;
mod net;
mod short_name;
mod system;

use std::cell::RefCell;
use std::collections::HashMap;
use std::fmt::Display;
use std::fs;
use std::io;
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant, SystemTime};

use ctru::services::ac::{Ac, NetworkStatus};
use ctru::services::am::Am;
use ctru::services::apt::{Apt, Chainloader};
use ctru::services::cfgu;
use ctru::services::fs::MediaType;
use ctru::services::gfx::Gfx;
use ctru::services::hid::Hid;
use ctru::services::soc::Soc;

use conchiglia_3ds::address;
use conchiglia_3ds::bootstrap::{self, Package, Title};
use conchiglia_3ds::browser::{Browser, on_card};
use conchiglia_3ds::cheats::{self, Cheats, Combo, Entry, Source, Trigger, WriteError};
use conchiglia_3ds::cloud::{self, Shared};
use conchiglia_3ds::compat::{Compat, Table};
use conchiglia_3ds::config::{self, Config, copies_folder, index_file, stats_file};
use conchiglia_3ds::grid::{Direction, Grid};
use conchiglia_3ds::homebrew;
use conchiglia_3ds::http::Http;
use conchiglia_3ds::keyboard::{self, KEY, KEYS as KEYBOARD_KEYS, Key, Keyboard, Page};
use conchiglia_3ds::library::Library;
use conchiglia_3ds::qr;
use conchiglia_3ds::text::{self, LANGUAGES, Text, fill, fold, wrap};
use conchiglia_3ds::tls::Distrust;
use conchiglia_3ds::tweaks::{
    self, AllTweaks, AsyncRead, DsiMode, GameLanguage, KEYS, Region, Row, Tweaks,
};
use conchiglia_3ds::widescreen::{self, Outcome};
use conchiglia_core::cloud::sync::{self, Difference, Item, Local, Report, State};
use conchiglia_core::cloud::{Account, Cheats as Answer, Client, Error, key as shared_key};
use conchiglia_core::index::Index;
use conchiglia_core::library::{Game, SortMode, unix_seconds};
use conchiglia_core::nds::Language;
use conchiglia_core::slots::{self, Names, Slot, Slots};
use conchiglia_core::store::{self, Stats};

use art::{
    Art, BAR, BATTERY, CHARGE, CHARGE_AT, COVER, CoverReader, DIALOG, PANEL, ROW, SYMBOL, TILE,
};
use audio::{Player, Sound};
use camera::{Camera, CodeReader};
use draw::{
    Align, Canvas, Color, Font, GOOD, HEIGHT, MUTED, PEACH, ROSE, Screen, TEXT, Texture, WARN,
};
use input::{Action, Input};
use short_name::short_name;
use system::Battery;

const ROOT: &str = "sdmc:/";
/// Where the hints begin on the lower screen.
const HINTS_TOP: f32 = 207.0;
/// The middle of what is written in some places: see [`Canvas::label`].
const HEADER_MIDDLE: f32 = 21.5;
const FOOTER_MIDDLE: f32 = 225.5;
const HINTS_MIDDLE: f32 = 223.5;
/// From the top of a row.
const ROW_MIDDLE: f32 = 16.5;
/// From the side of a row to what is in it.
const ROW_MARGIN: f32 = 14.0;

const GAMES: Grid = Grid {
    columns: 6,
    visible_rows: 4,
    origin: (15.0, 8.0),
    cell: TILE,
    gap: 5.0,
};
const LIST: Grid = Grid {
    columns: 1,
    visible_rows: 5,
    origin: (12.0, 9.0),
    cell: ROW,
    gap: 5.0,
};
/// Where the windows are.
const DIALOG_AT: (f32, f32) = (16.0, 40.0);
/// How long X must be held to delete a game or a save.
const DELETE_FRAMES: u32 = 90;
/// Where the hints begin in the windows that ask something, and their middle.
const DIALOG_HINTS: f32 = 162.0;
const DIALOG_MIDDLE: f32 = 175.5;
/// The buttons in the hints, and those that do something else because L is held.
const KEY_COLOR: Color = Color::rgba(252, 246, 240, 234);
const LIT: Color = PEACH;
/// How often to ask for the charge of the battery.
const BATTERY_PACE: Duration = Duration::from_secs(5);

pub fn run() {
    let apt = Apt::new().expect("APT");
    let mut hid = Hid::new().expect("HID");
    let gfx = Gfx::new().expect("GFX");
    let canvas = Canvas::new(&gfx);
    let mut app = App::new(&apt, &canvas, PathBuf::from(ROOT));
    app.open_library();
    // What was played since the last time, and what other devices have sent.
    app.sync_all(false);

    let mut input = Input::default();
    while apt.main_loop() {
        let was_typing = matches!(app.view, View::Typing(_));
        let action = input.read(&mut hid, was_typing);
        app.l_held = input.l_held();
        if let Some(action) = action {
            match app.act(action) {
                Flow::Stay => {}
                Flow::Quit => break,
                Flow::Launch => {
                    // The console switches to the game when this program ends.
                    app.say_goodbye();
                    break;
                }
            }
        }
        if was_typing && !matches!(app.view, View::Typing(_)) {
            // Lifting it must not select what was behind the keyboard.
            input.forget_stylus();
        }
        app.hold(&mut input);
        app.animate();
        app.draw(0.0);
    }
    app.free();
}

enum Flow {
    Stay,
    Quit,
    Launch,
}

enum View {
    /// Choosing the one of the games, also before anything else, or a database of cheats.
    Folders(Browser),
    Games,
    Settings,
    /// Those of the selected game.
    Tweaks(Vec<Row>),
    /// What its buttons do.
    Keys,
    Cheats(CheatList),
    /// Its saves.
    Slots(SlotList),
    /// Sharing the saves.
    Cloud,
    /// Reading the QR code that sets that up.
    Scan(Scan),
    /// Or typing it.
    Typing(Typing),
}

struct Scan {
    camera: Camera,
    reader: CodeReader,
    /// What the camera sees.
    seen: Option<Texture>,
    /// The last code was not ours.
    wrong: bool,
}

#[derive(Clone, Copy)]
enum Typed {
    /// By its place in [`CLOUD_ROWS`].
    Cloud(usize),
    /// The name of a slot, which may be a new one. The rest is as in [`SlotList`].
    Slot { number: u8, playing: bool },
}

struct Typing {
    what: Typed,
    keyboard: Keyboard,
    /// What fits around the caret on the lower screen.
    near: [String; 2],
    /// Everything, for the upper screen.
    lines: Vec<String>,
}

impl Typing {
    /// Room for the text on each screen.
    const NEAR: f32 = ROW.0 - 32.0;
    const LINE: f32 = PANEL.0 - 44.0;

    fn new(canvas: &Canvas, what: Typed, text: &str) -> Self {
        let mut keyboard = Keyboard::new(text, keyboard::MAX);
        if let Typed::Slot { .. } = what {
            keyboard = Keyboard::new(text, slots::MAX_NAME);
            if text.is_empty() {
                keyboard.page = Page::Capital;
            }
        }
        let mut typing = Self {
            what,
            keyboard,
            near: Default::default(),
            lines: Vec::new(),
        };
        typing.measure(canvas);
        typing
    }

    /// Only when something changes, since measuring text is slow.
    fn measure(&mut self, canvas: &Canvas) {
        let width = |text: &str| canvas.width(Font::Body, text);
        let near = self.keyboard.around_caret(Self::NEAR, width);
        self.near = near.map(str::to_owned);
        self.lines = fold(&self.keyboard.text(), Self::LINE, width);
    }
}

/// The save slots of the selected game.
struct SlotList {
    slots: Vec<Slot>,
    /// The number of the next new one, if there is room.
    free: Option<u8>,
    /// The game starts with the one that is chosen.
    playing: bool,
}

impl SlotList {
    /// With a row to add one.
    fn len(&self) -> usize {
        self.slots.len() + usize::from(self.free.is_some())
    }
}

/// Whether there is anything to delete. The first slot is always there.
fn can_delete(slot: &Slot) -> bool {
    slot.number > 0 || slot.is_used() || slot.name.is_some()
}

/// Which saves to share.
#[derive(Clone, Copy)]
enum Share {
    All,
    /// All those of the selected game.
    Game,
    /// One of them.
    Slot(u8),
    /// Only the names that the user has changed.
    Names,
}

type Online = Client<Http<fn(SocketAddr) -> io::Result<TcpStream>>>;

/// The cheats of the selected game.
struct CheatList {
    cheats: Cheats,
    source: Source,
    /// The open folder, by its place in the list.
    folder: Option<usize>,
    /// Opened from the games and not from the settings of this one.
    direct: bool,
}

impl CheatList {
    /// Whether to offer newer ones. The folders are left alone, since they may change.
    fn can_update(&self) -> bool {
        self.source == Source::Cloud && self.folder.is_none()
    }

    fn len(&self) -> usize {
        match self.folder.map(|at| &self.cheats.entries[at]) {
            Some(Entry::Folder(folder)) => folder.cheats.len(),
            _ => self.cheats.entries.len(),
        }
    }

    fn entry(&self, index: usize) -> Option<CheatRow<'_>> {
        let cheat = |c| CheatRow::Cheat(c);
        match self.folder.map(|at| &self.cheats.entries[at]) {
            Some(Entry::Folder(folder)) => folder.cheats.get(index).map(cheat),
            _ => self.cheats.entries.get(index).map(|entry| match entry {
                Entry::Folder(folder) => CheatRow::Folder(folder),
                Entry::Cheat(c) => cheat(c),
            }),
        }
    }

    /// What there is to say about a row. `None` for a folder without a note.
    fn about(&self, index: usize) -> Option<About<'_>> {
        Some(match self.entry(index)? {
            CheatRow::Folder(folder) if folder.note.is_empty() => return None,
            CheatRow::Folder(folder) => About {
                name: &folder.name,
                notes: [&folder.note, ""],
                trigger: None,
            },
            CheatRow::Cheat(cheat) => {
                let folder = match self.folder.map(|at| &self.cheats.entries[at]) {
                    Some(Entry::Folder(folder)) if folder.note != cheat.note => &folder.note,
                    _ => "",
                };
                About {
                    name: &cheat.name,
                    notes: [&cheat.note, folder],
                    trigger: Some(cheat.trigger()),
                }
            }
        })
    }
}

/// A cheat, or a folder of them, on the upper screen.
struct About<'a> {
    name: &'a str,
    /// Its own and the one of its folder. Either may be empty.
    notes: [&'a str; 2],
    trigger: Option<Trigger>,
}

enum CheatRow<'a> {
    Folder(&'a cheats::Folder),
    Cheat(&'a cheats::Cheat),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Setting {
    Folder,
    Language,
    Sounds,
    Homebrew,
    Cheats,
    Cloud,
    Reload,
}

/// The rows of [`View::Settings`].
const SETTINGS: [Setting; 7] = [
    Setting::Folder,
    Setting::Language,
    Setting::Sounds,
    Setting::Homebrew,
    Setting::Cheats,
    Setting::Cloud,
    Setting::Reload,
];

/// The rows of [`View::Cloud`].
#[derive(Clone, Copy)]
enum CloudRow {
    Enabled,
    Scan,
    Now,
    Server,
    /// HTTP or HTTPS.
    Method,
    User,
    Token,
}

const CLOUD_ROWS: [CloudRow; 7] = [
    CloudRow::Enabled,
    CloudRow::Scan,
    CloudRow::Now,
    CloudRow::Server,
    CloudRow::Method,
    CloudRow::User,
    CloudRow::Token,
];

/// See [`address`].
const METHODS: [&str; 2] = ["HTTP", "HTTPS"];

/// A position in a grid, and how it moves.
#[derive(Default)]
struct Place {
    selected: usize,
    scroll: f32,
    /// Where the scroll is going, unless the stylus is in charge.
    target: f32,
    speed: f32,
    /// Position of the ring, relative to the content. `None` puts it straight on
    /// the selection.
    ring: Option<(f32, f32)>,
}

impl Place {
    fn select(&mut self, grid: &Grid, index: usize) {
        self.selected = index;
        self.speed = 0.0;
        self.target = grid.reveal(index, self.target);
    }

    fn drag(&mut self, grid: &Grid, len: usize, by: f32) {
        self.scroll = (self.scroll - by).clamp(0.0, grid.max_scroll(len));
        self.target = self.scroll;
        self.speed = 0.0;
    }

    fn animate(&mut self, grid: &Grid, len: usize) {
        if self.speed.abs() > 0.3 {
            let speed = self.speed;
            self.drag(grid, len, speed);
            self.speed = speed * 0.94;
        } else {
            self.speed = 0.0;
            self.scroll = approach(self.scroll, self.target, 0.28);
        }
        let to = grid.position(self.selected, 0.0);
        self.ring = Some(match self.ring {
            Some(at) => (approach(at.0, to.0, 0.38), approach(at.1, to.1, 0.38)),
            None => to,
        });
    }
}

/// The program that runs a game.
fn title_for(game: &Game) -> &'static Title {
    if game.info.is_game() {
        &bootstrap::TITLE
    } else {
        &homebrew::TITLE
    }
}

/// What the hint at `x` does.
fn tapped(hints: &[(Hint, f32, f32)], x: f32) -> Option<Action> {
    let mut hints = hints.iter();
    let (hint, ..) = hints.find(|(_, left, right)| (*left..*right).contains(&x))?;
    Some(hint.action)
}

/// By the clock of the console, which shows the local time.
fn now() -> u64 {
    unix_seconds(SystemTime::now())
}

fn approach(from: f32, to: f32, by: f32) -> f32 {
    if (to - from).abs() < 0.4 {
        to
    } else {
        from + (to - from) * by
    }
}

struct Cover {
    /// [`Game::key`]
    game: String,
    picture: Option<(Texture, [u8; 3])>,
}

type Lines = Rc<Vec<String>>;

struct App<'a> {
    apt: &'a Apt,
    canvas: &'a Canvas<'a>,
    art: Art,
    player: Option<Player>,
    root: PathBuf,
    config: Config,
    console_language: Language,
    stats: Stats,
    tweaks: AllTweaks,
    shared: Shared,
    library: Library,
    view: View,
    games: Place,
    list: Place,
    /// This changes what the other buttons do: see [`App::has_more`].
    l_held: bool,
    /// The selected game or slot is about to be deleted, and for how many frames that
    /// has been confirmed. Any other may be selected only after answering.
    deleting: Option<u32>,
    /// The save of the selected game is another on the server, so the user has to say
    /// what to do before it starts.
    asking_sync: Option<Difference>,
    /// nds-bootstrap has to be installed to start the selected game.
    asking_install: bool,
    /// Something long that is going on, and how much of it is done, up to 1.
    working: Option<(&'static str, f32)>,
    /// Sharing the saves has failed, so games start without trying again.
    cloud_down: bool,
    /// A problem to read before going on.
    message: Option<String>,
    cover: Option<Cover>,
    covers: CoverReader,
    battery: Option<Battery>,
    battery_read: Instant,
    /// Frames since the selected game or cheat changed.
    still: u32,
    glow: [f32; 3],
    started: Instant,
    /// Lines already broken, since measuring text is slow.
    wrapped: RefCell<HashMap<(Font, String, u32), Lines>>,
}

struct Hint {
    key: &'static str,
    label: &'static str,
    action: Action,
}

impl<'a> App<'a> {
    fn new(apt: &'a Apt, canvas: &'a Canvas<'a>, root: PathBuf) -> Self {
        // A restart that was never carried out must not start a game later.
        // And DS cartridges must have their usual picture again.
        let message = config::adopt(&root)
            .and_then(|()| bootstrap::forget_restart(&root))
            .and(widescreen::restore(&root))
            .err()
            .map(|e| e.to_string());
        Self {
            apt,
            canvas,
            art: Art::paint(),
            player: Player::new(),
            config: Config::load(&root),
            console_language: console_language(),
            stats: store::load(&stats_file(&root)),
            tweaks: AllTweaks::load(&root),
            shared: Shared::load(&root),
            library: Library::default(),
            view: View::Games,
            games: Place::default(),
            list: Place::default(),
            l_held: false,
            deleting: None,
            asking_sync: None,
            asking_install: false,
            working: None,
            cloud_down: false,
            message,
            cover: None,
            covers: CoverReader::new(root.clone()),
            battery: Battery::read(),
            battery_read: Instant::now(),
            still: 0,
            glow: [124.0, 92.0, 255.0],
            started: Instant::now(),
            wrapped: RefCell::default(),
            root,
        }
    }

    fn language(&self) -> Language {
        self.config.language.unwrap_or(self.console_language)
    }

    fn text(&self) -> &'static Text {
        text::of(self.language())
    }

    fn play(&mut self, sound: Sound) {
        if let Some(player) = self.player.as_mut().filter(|_| self.config.sounds) {
            player.play(sound);
        }
    }

    fn complain(&mut self, message: String) {
        self.play(Sound::Error);
        self.message = Some(message);
    }

    fn time(&self) -> f32 {
        self.started.elapsed().as_secs_f32()
    }

    fn show(&mut self, view: View) {
        let old = std::mem::replace(&mut self.view, view);
        if let View::Scan(Scan {
            seen: Some(seen), ..
        }) = old
        {
            self.canvas.retire(seen);
        }
        self.list = Place::default();
    }

    /// Reads the games in the chosen folder, or asks for one.
    fn open_library(&mut self) {
        let Some(folder) = self.config.folder.clone() else {
            return self.choose_folder();
        };
        let folder = on_card(&self.root, &folder);
        let mut index = Index::load(index_file(&self.root));
        let mut found = Vec::new();
        let mut drawn: Option<Instant> = None;
        let loaded = Library::load(
            &folder,
            self.config.homebrew,
            &mut index,
            |done, total, game| {
                if let Some(game) = game {
                    self.art.load_icon(game);
                    found.push(game.key());
                }
                // Drawing every single game would slow the reading down.
                if done == total || drawn.is_none_or(|d| d.elapsed() > Duration::from_millis(40)) {
                    self.draw_loading(&found, done, total);
                    drawn = Some(Instant::now());
                }
            },
        );
        match loaded {
            Ok(library) => {
                self.library = library;
                self.sort(0);
                self.games = Place::default();
                self.show(View::Games);
                self.play(Sound::Ready);
                if !self.library.unreadable.is_empty() {
                    let count = self.library.unreadable.len();
                    self.message = Some(fill(self.text().unreadable, count));
                }
            }
            Err(_) => {
                self.choose_folder();
                self.complain(self.text().folder_missing.to_owned());
            }
        }
    }

    fn sort(&mut self, selected: usize) {
        let language = self.language();
        let selected = self
            .library
            .sort(self.config.sort, &self.stats, language, selected);
        self.games.select(&GAMES, selected);
    }

    fn choose_folder(&mut self) {
        match Browser::open(&self.root, self.config.folder.as_deref()) {
            Ok(browser) => self.show(View::Folders(browser)),
            Err(error) => self.complain(fill(self.text().folder_failed, error)),
        }
    }

    /// The database of cheats, from where it is now.
    fn choose_cheats(&mut self) {
        let chosen = self.config.cheats.as_deref();
        let database = cheats::database(&self.root, chosen);
        let start = database
            .as_ref()
            .and_then(|d| d.strip_prefix(&self.root).ok());
        match Browser::open_files(&self.root, start, "dat") {
            Ok(browser) => {
                let selected = browser.selected;
                self.show(View::Folders(browser));
                self.select_at_once(selected);
            }
            Err(error) => self.complain(fill(self.text().folder_failed, error)),
        }
    }

    /// `None` to look for it in the usual places.
    fn use_cheats(&mut self, file: Option<PathBuf>) {
        if file
            .as_ref()
            .is_some_and(|f| !cheats::is_database(&self.root.join(f)))
        {
            return self.complain(self.text().cheats_wrong.to_owned());
        }
        self.config.cheats = file;
        self.play(Sound::Click);
        self.show_settings(Setting::Cheats);
        self.save_config();
    }

    fn show_settings(&mut self, at: Setting) {
        self.show(View::Settings);
        let at = SETTINGS.iter().position(|s| *s == at);
        self.select_at_once(at.unwrap_or(0));
    }

    fn save_config(&mut self) {
        if let Err(error) = self.config.save(&self.root) {
            self.complain(fill(self.text().not_saved, error));
        }
    }

    /// The grid on the lower screen and the number of its cells.
    fn cells(&self) -> (&'static Grid, usize) {
        match &self.view {
            View::Games => (&GAMES, self.library.games.len()),
            View::Settings => (&LIST, SETTINGS.len()),
            View::Tweaks(rows) => (&LIST, rows.len()),
            // And one to put them all back.
            View::Keys => (&LIST, KEYS.len() + 1),
            View::Cheats(list) => (&LIST, list.len()),
            View::Slots(list) => (&LIST, list.len()),
            View::Cloud => (&LIST, CLOUD_ROWS.len()),
            View::Scan(_) | View::Typing(_) => (&LIST, 0),
            View::Folders(browser) => (&LIST, browser.len()),
        }
    }

    /// Whether the buttons do something else now, because L is held. Not in the windows, nor
    /// where there is nothing to move through.
    fn has_more(&self) -> bool {
        let is_asking = self.message.is_some()
            || self.deleting.is_some()
            || self.asking_sync.is_some()
            || self.asking_install
            || self.working.is_some();
        self.l_held && !is_asking && self.cells().1 > 0
    }

    /// Whether the initials of the games are in order.
    fn has_letters(&self) -> bool {
        matches!(self.view, View::Games) && self.config.sort == SortMode::Title
    }

    fn place(&mut self) -> &mut Place {
        match self.view {
            View::Games => &mut self.games,
            _ => &mut self.list,
        }
    }

    fn act(&mut self, action: Action) -> Flow {
        if self.message.is_some() {
            if matches!(action, Action::Confirm | Action::Back | Action::Tap(..)) {
                self.message = None;
                self.play(Sound::Close);
            }
            return Flow::Stay;
        }
        if self.deleting.is_some() {
            // Only holding deletes: see `hold`. A is ignored, as it could have
            // been pressed by habit.
            let on_cancel = |x, y| y >= DIALOG_HINTS && x < self.delete_hold_left();
            if match action {
                Action::Back | Action::Select | Action::Quit => true,
                Action::Tap(x, y) => on_cancel(x, y),
                _ => false,
            } {
                self.deleting = None;
                self.play(Sound::Close);
            }
            return Flow::Stay;
        }
        if self.asking_sync.is_some() {
            return self.answer_sync(action);
        }
        if self.asking_install {
            // A is ignored, as when deleting.
            let tapped_right = |x, y| y >= DIALOG_HINTS && x >= self.install_left();
            let tapped_left = |x, y| y >= DIALOG_HINTS && x < self.install_left();
            match action {
                Action::X => return self.install_and_launch(),
                Action::Tap(x, y) if tapped_right(x, y) => return self.install_and_launch(),
                Action::Tap(x, y) if !tapped_left(x, y) => {}
                Action::Tap(..) | Action::Back | Action::Select | Action::Quit => {
                    self.asking_install = false;
                    self.play(Sound::Close);
                }
                _ => {}
            }
            return Flow::Stay;
        }
        // The hints are tapped as everywhere else, and the keys act before the stylus
        // leaves them: see `hold`.
        if matches!(self.view, View::Typing(_)) && !matches!(action, Action::Tap(..)) {
            self.type_with_buttons(action);
            return Flow::Stay;
        }
        let (grid, len) = self.cells();
        match action {
            Action::Quit => return Flow::Quit,
            Action::Go(direction) => {
                let selected = self.place().selected;
                let to = match direction {
                    Direction::LetterBefore | Direction::LetterAfter if self.has_letters() => {
                        let after = direction == Direction::LetterAfter;
                        self.library.letter(self.language(), selected, after)
                    }
                    _ => grid.step(selected, len, direction),
                };
                self.select(to);
            }
            Action::Drag(by) => self.place().drag(grid, len, by),
            Action::Fling(speed) => self.place().speed = speed,
            Action::Tap(x, y) if y >= HINTS_TOP => {
                if let Some(action) = tapped(&self.hints(), x) {
                    return self.act(action);
                }
            }
            Action::Tap(x, y) => {
                let scroll = self.place().scroll;
                if let Some(index) = grid.at(x, y, scroll, len) {
                    // Tapping a game only selects it, however many times, so that
                    // none is started by mistake.
                    if matches!(self.view, View::Games) {
                        self.select(index);
                    } else {
                        self.place().select(grid, index);
                        return self.act(Action::Confirm);
                    }
                }
            }
            Action::Confirm | Action::Back | Action::X | Action::Y | Action::Select => {
                return self.press(action);
            }
        }
        Flow::Stay
    }

    fn select(&mut self, index: usize) {
        let (grid, _) = self.cells();
        if self.place().selected == index {
            return;
        }
        self.place().select(grid, index);
        if matches!(self.view, View::Games | View::Cheats(_)) {
            self.still = 0;
        }
        self.play(Sound::Move);
    }

    fn press(&mut self, action: Action) -> Flow {
        match (&self.view, action) {
            (View::Games, Action::Confirm) => return self.launch(self.l_held),
            (View::Games, Action::X) if self.l_held => self.sync_game(),
            (View::Games, Action::Back) if self.l_held => self.open_cheats(true),
            (View::Games, Action::X) => {
                self.play(Sound::Open);
                self.show(View::Settings);
            }
            (View::Games, Action::Y) => {
                self.play(Sound::Click);
                self.config.sort = match self.config.sort {
                    SortMode::Title => SortMode::Recent,
                    _ => SortMode::Title,
                };
                self.sort(0);
                self.games = Place::default();
                self.still = 0;
                self.save_config();
            }
            (View::Games, Action::Select) if !self.library.games.is_empty() => {
                self.play(Sound::Open);
                self.deleting = Some(0);
            }
            (View::Games, Action::Back) => self.open_tweaks(),
            (View::Settings, Action::Confirm) => self.change_setting(),
            (View::Settings, Action::Back | Action::X) => {
                self.play(Sound::Close);
                self.show(View::Games);
            }
            (View::Scan(_), Action::Back) => {
                self.play(Sound::Close);
                self.show(View::Cloud);
            }
            (View::Tweaks(_), Action::Confirm) => self.change_tweak(),
            (View::Tweaks(_), Action::Back) => {
                self.play(Sound::Close);
                self.show(View::Games);
            }
            (View::Keys, Action::Confirm) => {
                let key = self.list.selected;
                self.play(Sound::Click);
                self.edit_tweaks(|tweaks| {
                    if key < KEYS.len() {
                        tweaks.keys.cycle(key);
                    } else {
                        tweaks.keys = Default::default();
                    }
                });
            }
            (View::Keys, Action::Back) => {
                self.play(Sound::Close);
                self.show_tweaks(Some(Row::Keys));
            }
            (View::Cheats(_), Action::Confirm) => self.change_cheat(),
            (View::Cheats(list), Action::Y) if list.can_update() => self.update_cheats(),
            (View::Cheats(list), Action::Back) => {
                let direct = list.direct;
                self.play(Sound::Close);
                if let View::Cheats(list) = &mut self.view
                    && let Some(folder) = list.folder.take()
                {
                    self.list = Place::default();
                    self.still = 0;
                    self.select_at_once(folder);
                } else if direct {
                    self.show(View::Games);
                } else {
                    self.show_tweaks(Some(Row::Cheats));
                }
            }
            (View::Slots(_), Action::Confirm) => return self.choose_slot(),
            (View::Slots(list), Action::X) => {
                if let Some(slot) = list.slots.get(self.list.selected) {
                    let (number, playing) = (slot.number, list.playing);
                    let name = slot.name.clone().unwrap_or_default();
                    self.type_name(number, playing, &name);
                }
            }
            (View::Slots(list), Action::Select) => {
                if list.slots.get(self.list.selected).is_some_and(can_delete) {
                    self.play(Sound::Open);
                    self.deleting = Some(0);
                }
            }
            (View::Slots(list), Action::Back) => {
                let playing = list.playing;
                self.play(Sound::Close);
                if playing {
                    self.show(View::Games);
                } else {
                    self.show_tweaks(Some(Row::SaveSlot));
                }
            }
            (View::Cloud, Action::Confirm) => self.change_cloud(),
            (View::Cloud, Action::Back) => {
                self.play(Sound::Close);
                self.show(View::Settings);
            }
            (View::Folders(_), _) => self.browse(action),
            _ => {}
        }
        Flow::Stay
    }

    fn browse(&mut self, action: Action) {
        let selected = self.list.selected;
        let View::Folders(browser) = &mut self.view else {
            return;
        };
        let is_for_files = browser.is_for_files();
        if is_for_files && action == Action::X {
            return self.use_cheats(None);
        }
        if action == Action::Confirm
            && let Some(file) = browser.file(selected)
        {
            return self.use_cheats(Some(file));
        }
        if action == Action::X {
            self.config.folder = Some(browser.current().to_owned());
            self.play(Sound::Click);
            self.save_config();
            let problem = self.message.take();
            self.open_library();
            self.message = self.message.take().or(problem);
            return;
        }
        browser.selected = selected;
        let (sound, moved) = match action {
            Action::Confirm if browser.folders.is_empty() => return,
            Action::Confirm => (Sound::Open, browser.enter().map(|()| true)),
            Action::Back => (Sound::Close, browser.leave()),
            _ => return,
        };
        let selected = browser.selected;
        match moved {
            Ok(true) => {
                self.list = Place::default();
                self.list.select(&LIST, selected);
                self.list.scroll = self.list.target;
                self.play(sound);
            }
            // Nothing above the card: back to the settings, if we came from there.
            Ok(false) if is_for_files => {
                self.play(sound);
                self.show_settings(Setting::Cheats);
            }
            Ok(false) if self.config.folder.is_some() => {
                self.play(sound);
                self.show(View::Settings);
            }
            Ok(false) => {}
            Err(error) => self.complain(fill(self.text().folder_failed, error)),
        }
    }

    fn change_setting(&mut self) {
        match SETTINGS[self.list.selected] {
            Setting::Folder => {
                self.play(Sound::Open);
                self.choose_folder();
            }
            Setting::Language => {
                // Automatic, then each language, then automatic again.
                let next = self.config.language.map_or(0, |now| {
                    LANGUAGES
                        .iter()
                        .position(|l| *l == now)
                        .map_or(0, |i| i + 1)
                });
                self.config.language = LANGUAGES.get(next).copied();
                self.play(Sound::Click);
                self.save_config();
                // The titles change too, and with them their order.
                self.sort(self.games.selected);
            }
            Setting::Sounds => {
                self.config.sounds = !self.config.sounds;
                self.play(Sound::Click);
                self.save_config();
            }
            Setting::Homebrew => {
                self.config.homebrew = !self.config.homebrew;
                self.play(Sound::Click);
                self.save_config();
                self.open_library();
            }
            Setting::Cheats => {
                self.play(Sound::Open);
                self.choose_cheats();
            }
            Setting::Cloud => {
                self.play(Sound::Open);
                self.show(View::Cloud);
            }
            Setting::Reload => {
                self.play(Sound::Click);
                // Without the index, every game is read again.
                let _ = fs::remove_file(index_file(&self.root));
                self.open_library();
            }
        }
    }

    fn change_cloud(&mut self) {
        let text = self.text();
        let account = &self.config.cloud;
        let row = self.list.selected;
        let now = match CLOUD_ROWS[row] {
            CloudRow::Enabled => {
                let on = !account.enabled;
                if on && !account.is_complete() {
                    return self.complain(text.cloud_missing.to_owned());
                }
                self.config.cloud.enabled = on;
                self.play(Sound::Click);
                self.save_config();
                self.cloud_down = false;
                return;
            }
            CloudRow::Now if !account.is_complete() => {
                return self.complain(text.cloud_missing.to_owned());
            }
            CloudRow::Now => {
                self.config.cloud.enabled = true;
                self.save_config();
                self.cloud_down = false;
                return self.sync_all(true);
            }
            CloudRow::Scan => {
                match Camera::new() {
                    Ok(camera) => {
                        self.play(Sound::Open);
                        self.show(View::Scan(Scan {
                            camera,
                            reader: CodeReader::new(),
                            seen: None,
                            wrong: false,
                        }));
                    }
                    Err(error) => self.complain(fill(text.cloud_camera, error)),
                }
                return;
            }
            CloudRow::Method => {
                let config = &mut self.config;
                address::switch(&mut config.cloud.server, &mut config.other_server);
                self.play(Sound::Click);
                self.save_config();
                self.cloud_down = false;
                return;
            }
            CloudRow::Server => address::shown(&account.server),
            CloudRow::User => account.user.clone(),
            CloudRow::Token => account.token.clone(),
        };
        let typing = Typing::new(self.canvas, Typed::Cloud(row), &now);
        self.play(Sound::Open);
        self.show(View::Typing(typing));
    }

    fn type_with_buttons(&mut self, action: Action) {
        let sound = match action {
            Action::Go(_) => Sound::Move,
            _ => Sound::Click,
        };
        self.change_typed(sound, |keyboard| match action {
            Action::Go(Direction::PageUp) => keyboard.press(Key::Left),
            Action::Go(Direction::PageDown) => keyboard.press(Key::Right),
            Action::Go(direction) => keyboard.step(direction),
            Action::Confirm => keyboard.press(keyboard.key(keyboard.selected)),
            Action::Y => keyboard.press(Key::Delete),
            Action::Select => keyboard.press(Key::Shift),
            _ => false,
        });
        match action {
            Action::Back => self.stop_typing(false),
            Action::X | Action::Quit => self.stop_typing(true),
            _ => {}
        }
    }

    /// `change` returns whether anything did.
    fn change_typed(&mut self, sound: Sound, change: impl FnOnce(&mut Keyboard) -> bool) {
        let View::Typing(typing) = &mut self.view else {
            return;
        };
        if change(&mut typing.keyboard) {
            typing.measure(self.canvas);
            self.play(sound);
        }
    }

    /// Puts the keyboard away, and keeps what was typed only if asked.
    fn stop_typing(&mut self, keep: bool) {
        let View::Typing(Typing { what, keyboard, .. }) = &self.view else {
            return;
        };
        let (what, typed) = (*what, keyboard.text().trim().to_owned());
        self.play(Sound::Close);
        let row = match what {
            Typed::Cloud(row) => row,
            Typed::Slot { number, playing } => {
                if keep {
                    self.name_slot(number, &typed);
                }
                return self.show_slots(playing, keep.then_some(number));
            }
        };
        self.show(View::Cloud);
        self.select_at_once(row);
        if !keep {
            return;
        }
        let account = &mut self.config.cloud;
        match CLOUD_ROWS[row] {
            CloudRow::Server => {
                account.server = address::typed(&typed, address::is_secure(&account.server));
            }
            CloudRow::User => account.user = typed,
            _ => account.token = typed,
        }
        // Typing all of it is reason enough to turn it on.
        account.enabled = account.is_complete();
        self.cloud_down = false;
        self.save_config();
    }

    /// Shows the next picture of the camera, and looks for a QR code in it.
    fn scan(&mut self) {
        let View::Scan(scan) = &mut self.view else {
            return;
        };
        if let Some(code) = scan.reader.answer() {
            if let Some(account) = Account::from_code(&code) {
                self.config.cloud = account;
                self.cloud_down = false;
                self.show(View::Cloud);
                self.save_config();
                return self.sync_all(true);
            }
            scan.wrong = true;
        }
        let photo = match scan.camera.look() {
            Ok(Some(photo)) => photo,
            Ok(None) => return,
            Err(error) => {
                self.show(View::Cloud);
                return self.complain(fill(self.text().cloud_camera, error));
            }
        };
        scan.reader.ask(photo);
        let seen = Texture::new(&qr::preview(photo));
        if let Some(old) = std::mem::replace(&mut scan.seen, seen) {
            self.canvas.retire(old);
        }
    }

    /// Shares the saves of all the games. Without `asked`, only what matters is said.
    fn sync_all(&mut self, asked: bool) {
        if self.config.cloud.is_ready() && !self.library.games.is_empty() {
            self.share(Share::All, asked);
        }
    }

    /// Shares the saves of the selected game, because the user has asked.
    fn sync_game(&mut self) {
        if self.selected_game().is_none() {
            return;
        }
        let text = self.text();
        if !self.has_slots() {
            self.complain(text.sync_never.to_owned());
        } else if !self.config.cloud.is_complete() {
            self.complain(text.cloud_missing.to_owned());
        } else {
            self.share(Share::Game, true);
        }
    }

    fn share(&mut self, what: Share, asked: bool) {
        // Not over a problem that is already there.
        match self.sync(what) {
            Ok(report) => {
                let message = self.summary(&report);
                if asked || message.is_some() {
                    let same = self.text().cloud_same;
                    let message = message.unwrap_or_else(|| same.to_owned());
                    self.play(Sound::Ready);
                    self.message.get_or_insert(message);
                }
            }
            Err(problem) => {
                self.play(Sound::Error);
                self.message.get_or_insert(problem);
            }
        }
    }

    /// Shares something small that the user has just changed. If that is not possible now,
    /// it will be the next time.
    fn share_quietly(&mut self, what: Share) {
        if self.config.cloud.is_ready() && !self.cloud_down {
            let _ = self.sync(what);
            // Whoever asks for more has to hear about the problem.
            self.cloud_down = false;
        }
    }

    /// Makes saves the same here and on the server.
    fn sync(&mut self, what: Share) -> Result<Report, String> {
        let text = self.text();
        self.show_work(text.cloud_working, 0.0);
        let result = self.online(|app, client, local| {
            // Only one of these borrows it at a time.
            let app = RefCell::new(app);
            let mut drawn: Option<Instant> = None;
            let items = |state: &State, names: &Names| app.borrow().items(what, state, names);
            Ok(sync::sync(client, local, items, |done, total| {
                if drawn.is_none_or(|d| d.elapsed() > Duration::from_millis(40)) {
                    let part = done as f32 / total.max(1) as f32;
                    app.borrow_mut().show_work(text.cloud_working, part);
                    drawn = Some(Instant::now());
                }
                !system::wants_to_stop()
            }))
        });
        self.working = None;
        let result = result.and_then(|report| {
            self.follow(&report);
            if let Some(error) = &report.error {
                return Err(self.explain(error));
            }
            if let Some((path, error)) = report.failed.first() {
                let name = path.file_name().unwrap_or_default();
                return Err(format!("{}: {error}", name.to_string_lossy()));
            }
            if report.stopped {
                return Err(text.cloud_stopped.to_owned());
            }
            Ok(report)
        });
        self.cloud_down = result.is_err();
        result.map_err(|problem| fill(text.cloud_failed, problem))
    }

    /// Does something with the server.
    fn online<T>(
        &mut self,
        work: impl FnOnce(&mut Self, &Online, Local) -> Result<T, Error>,
    ) -> Result<T, String> {
        let text = self.text();
        // Nothing else tells quickly that there is no connection.
        let status = Ac::new().and_then(|ac| ac.wifi_status());
        if matches!(status, Ok(NetworkStatus::None | NetworkStatus::Idle)) {
            return Err(text.cloud_offline.to_owned());
        }
        let _soc = Soc::new().map_err(|e| fill(text.cloud_unreachable, e))?;
        let _awake = system::Awake::new();
        let client = Client::new(&self.config.cloud, Http::new(net::open as _));
        let copies = copies_folder(&self.root);
        let mut shared = std::mem::take(&mut self.shared);
        let local = Local {
            state: &mut shared.state,
            names: &mut shared.names,
            copies: &copies,
        };
        let result = work(self, &client, local);
        self.shared = shared;
        // Without it, the next time there only is more to compare.
        let _ = self.shared.save(&self.root);
        result.map_err(|error| self.explain(&error))
    }

    fn explain(&self, error: &Error) -> String {
        let text = self.text();
        // The address may be the problem.
        let unreachable = |problem: &dyn Display| {
            let url = self.config.cloud.url();
            let address = url.strip_prefix("http://").unwrap_or(&url);
            fill(text.cloud_unreachable, format!("{address}: {problem}"))
        };
        match error {
            Error::Unreachable(error) => match Distrust::of(error) {
                Some(Distrust::Certificate) => text.cloud_certificate.to_owned(),
                Some(Distrust::Date) => text.cloud_date.to_owned(),
                None => unreachable(error),
            },
            Error::Failed(status) => unreachable(status),
            Error::Full => text.cloud_full.to_owned(),
            Error::Denied => text.cloud_denied.to_owned(),
            Error::Untrusted => text.cloud_untrusted.to_owned(),
            Error::OldServer => text.cloud_old_server.to_owned(),
            Error::OldClient => text.cloud_old_app.to_owned(),
            Error::File(error) => error.to_string(),
        }
    }

    fn items(&self, what: Share, state: &State, names: &Names) -> Vec<Item> {
        let known = Slots {
            names,
            state,
            stats: &self.stats,
        };
        let of = |game| cloud::items(known, game, &self.tweaks);
        let selected = self.library.games.get(self.games.selected);
        match (what, selected) {
            (Share::All, _) => self.library.games.iter().flat_map(of).collect(),
            (Share::Game, Some(game)) => of(game),
            (Share::Slot(number), Some(game)) => {
                let key = slots::key(&shared_key(game), number);
                of(game).into_iter().filter(|i| i.key == key).collect()
            }
            _ => Vec::new(),
        }
    }

    /// Takes note of the saves that have changed here.
    fn follow(&mut self, report: &Report) {
        for game in &mut self.library.games {
            let folder = game.path.parent();
            let near = |save: &PathBuf| {
                save.file_stem() == game.path.file_stem()
                    && (save.parent() == folder || save.parent().and_then(Path::parent) == folder)
            };
            let changed = report.downloaded.iter().chain(&report.removed);
            if changed.into_iter().any(near) {
                game.refresh_saves();
            }
            // Deleted on another device, so the first one is in use again.
            let mut tweaks = self.tweaks.get(&game.key());
            let slot = tweaks.slot_file(&game.path);
            if slot.is_some_and(|file| report.removed.contains(&file)) {
                tweaks.save_slot = 0;
                self.tweaks.set(game.key(), tweaks);
            }
        }
        if !report.removed.is_empty() {
            self.save_tweaks();
        }
    }

    /// What has changed, if anything has.
    fn summary(&self, report: &Report) -> Option<String> {
        let text = self.text();
        let (sent, received) = (report.sent(), report.received());
        if sent + received == 0 {
            return None;
        }
        let mut message = fill(&fill(text.cloud_done, sent), received);
        if !report.replaced.is_empty() {
            let kept = fill(text.cloud_replaced, report.replaced.len());
            message = format!("{message} {kept}");
        }
        Some(message)
    }

    fn selected_game(&self) -> Option<&Game> {
        self.library.games.get(self.games.selected)
    }

    /// The settings of the selected game.
    fn selected_tweaks(&self) -> Tweaks {
        let game = self.selected_game();
        game.map(|g| self.tweaks.get(&g.key())).unwrap_or_default()
    }

    /// Whether the selected game has saves that can be chosen and shared.
    fn has_slots(&self) -> bool {
        self.selected_game()
            .is_some_and(|g| g.info.is_game() && !bootstrap::is_dsiware(&g.path).unwrap_or(false))
    }

    /// The saves of the selected game, from the one in slot `at` or from the one in use.
    fn show_slots(&mut self, playing: bool, at: Option<u8>) {
        let chosen = self.selected_tweaks().save_slot;
        let slots = match self.selected_game() {
            Some(game) => self.shared.slots(game, chosen, &self.stats),
            None => return,
        };
        let at = at.unwrap_or(chosen);
        let at = slots.iter().position(|s| s.number == at).unwrap_or(0);
        self.show(View::Slots(SlotList {
            free: slots::free(&slots),
            slots,
            playing,
        }));
        self.select_at_once(at);
    }

    fn choose_slot(&mut self) -> Flow {
        let View::Slots(list) = &self.view else {
            return Flow::Stay;
        };
        let playing = list.playing;
        let Some(slot) = list.slots.get(self.list.selected) else {
            if let Some(free) = list.free {
                self.type_name(free, playing, "");
            }
            return Flow::Stay;
        };
        let number = slot.number;
        self.edit_tweaks(|tweaks| tweaks.save_slot = number);
        if playing {
            self.show(View::Games);
            return self.compare_and_start();
        }
        self.play(Sound::Click);
        Flow::Stay
    }

    fn type_name(&mut self, number: u8, playing: bool, name: &str) {
        let what = Typed::Slot { number, playing };
        let typing = Typing::new(self.canvas, what, name);
        self.play(Sound::Open);
        self.show(View::Typing(typing));
    }

    /// Gives a slot its name. A new one also becomes the one in use, or it would be gone
    /// without a name.
    fn name_slot(&mut self, number: u8, name: &str) {
        let chosen = self.selected_tweaks().save_slot;
        let Some(game) = self.selected_game() else {
            return;
        };
        let slots = self.shared.slots(game, chosen, &self.stats);
        let key = slots::key(&shared_key(game), number);
        self.shared.names.set(&key, name);
        if let Err(error) = self.shared.save(&self.root) {
            self.complain(fill(self.text().not_saved, error));
        }
        match slots.iter().find(|s| s.number == number) {
            None => self.edit_tweaks(|tweaks| tweaks.save_slot = number),
            Some(slot) if slot.there.is_some() => self.share_quietly(Share::Names),
            Some(_) => {}
        }
    }

    /// Deletes the selected slot, after the user has confirmed.
    fn delete_slot(&mut self) {
        let View::Slots(list) = &self.view else {
            return;
        };
        let playing = list.playing;
        let Some(slot) = list.slots.get(self.list.selected).cloned() else {
            return;
        };
        let Shared { names, state, .. } = &mut self.shared;
        let result = slots::delete(&slot, names, state).map(|_| ());
        let result = result.and_then(|()| self.shared.save(&self.root));
        if let Err(error) = result {
            self.complain(fill(self.text().slot_delete_failed, error));
        } else {
            self.play(Sound::Close);
        }
        if let Some(game) = self.library.games.get_mut(self.games.selected) {
            game.refresh_saves();
        }
        if self.selected_tweaks().save_slot == slot.number {
            self.edit_tweaks(|tweaks| tweaks.save_slot = 0);
        }
        if slot.there.is_some() {
            self.share_quietly(Share::Slot(slot.number));
        }
        self.show_slots(playing, None);
    }

    /// What the user calls a slot.
    fn slot_name(&self, number: u8, name: Option<&str>) -> String {
        let text = self.text();
        match (name, number) {
            (Some(name), _) => name.to_owned(),
            (None, 0) => text.slot_main.to_owned(),
            (None, _) => fill(text.slot_number, number),
        }
    }

    fn open_tweaks(&mut self) {
        let Some(game) = self.library.games.get(self.games.selected) else {
            return;
        };
        // They would have no effect.
        if !game.info.is_game() {
            self.complain(self.text().tweaks_homebrew.to_owned());
        } else {
            self.play(Sound::Open);
            self.show_tweaks(None);
        }
    }

    /// Shows the settings of the selected game, from the one at `row`.
    fn show_tweaks(&mut self, row: Option<Row>) {
        let game = self.library.games.get(self.games.selected);
        let dsiware = game.is_some_and(|g| bootstrap::is_dsiware(&g.path).unwrap_or(false));
        let rows = tweaks::rows(dsiware);
        let at = rows.iter().position(|r| Some(*r) == row).unwrap_or(0);
        self.show(View::Tweaks(rows));
        self.select_at_once(at);
    }

    /// Without moving there.
    fn select_at_once(&mut self, index: usize) {
        self.list.select(&LIST, index);
        self.list.scroll = self.list.target;
    }

    /// See [`CheatList::direct`].
    fn open_cheats(&mut self, direct: bool) {
        let text = self.text();
        let Some(game) = self.library.games.get(self.games.selected) else {
            return;
        };
        if !game.info.is_game() {
            return self.complain(text.tweaks_homebrew.to_owned());
        }
        let chosen = self.config.cheats.as_deref();
        let found = cheats::find(&self.root, chosen, &game.path);
        let found = match found.map_err(|e| fill(text.cheats_failed, e)) {
            Ok(None) => self.ask_cheats().map(|cheats| (cheats, Source::Cloud)),
            Ok(Some(found)) => Ok(found),
            Err(problem) => Err(problem),
        };
        match found {
            Ok((cheats, source)) => {
                self.play(Sound::Open);
                self.still = 0;
                self.show(View::Cheats(CheatList {
                    cheats,
                    source,
                    folder: None,
                    direct,
                }));
            }
            Err(problem) => self.complain(problem),
        }
    }

    /// Gets the cheats of the selected game from the server, and keeps them.
    fn ask_cheats(&mut self) -> Result<Cheats, String> {
        let text = self.text();
        let failed = |error: &dyn Display| fill(text.cheats_failed, error);
        if !self.config.cloud.is_complete() {
            let chosen = self.config.cheats.as_deref();
            let is_there = cheats::database(&self.root, chosen).is_some();
            let problem = if is_there {
                text.cheats_none
            } else {
                text.cheats_missing
            };
            return Err(problem.to_owned());
        }
        let game = self.selected_game().ok_or_else(String::new)?;
        let name = cheats::name(&game.path).map_err(|e| failed(&e))?;
        self.show_work(text.cheats_asking, 0.0);
        let answer = self.online(|_, client, _| client.cheats(&name));
        self.working = None;
        let section = match answer.map_err(|problem| failed(&problem))? {
            Answer::Found(section) => section,
            Answer::None => return Err(text.cheats_none.to_owned()),
            Answer::NoDatabase => return Err(text.cheats_server.to_owned()),
        };
        let kept = cheats::keep(&self.root, &name, &section).map_err(|e| failed(&e))?;
        kept.ok_or_else(|| text.cheats_none.to_owned())
    }

    /// The server may have a newer database by now.
    fn update_cheats(&mut self) {
        match self.ask_cheats() {
            Ok(cheats) => {
                if let View::Cheats(list) = &mut self.view {
                    list.cheats = cheats;
                }
                self.list = Place::default();
                self.play(Sound::Ready);
                self.message = Some(self.text().cheats_updated.to_owned());
            }
            Err(problem) => self.complain(problem),
        }
    }

    /// Opens a folder, or turns a cheat on or off.
    fn change_cheat(&mut self) {
        let selected = self.selected_tweaks().cheats;
        let index = self.list.selected;
        let View::Cheats(list) = &mut self.view else {
            return;
        };
        let after = match list.entry(index) {
            Some(CheatRow::Cheat(cheat)) => list.cheats.toggle(&selected, cheat.id),
            Some(CheatRow::Folder(folder)) if !folder.cheats.is_empty() => {
                list.folder = Some(index);
                self.list = Place::default();
                self.still = 0;
                return self.play(Sound::Open);
            }
            _ => return,
        };
        self.play(Sound::Click);
        self.edit_tweaks(|tweaks| tweaks.cheats = after);
    }

    fn change_tweak(&mut self) {
        let View::Tweaks(rows) = &self.view else {
            return;
        };
        let row = rows[self.list.selected];
        match row {
            Row::Keys => {
                self.play(Sound::Open);
                return self.show(View::Keys);
            }
            Row::Cheats => return self.open_cheats(false),
            Row::SaveSlot => {
                self.play(Sound::Open);
                return self.show_slots(false, None);
            }
            Row::Sync => return self.sync_game(),
            _ => {}
        }
        self.play(Sound::Click);
        // Forcing the DSi mode is only offered when it surely makes sense.
        let game = self.library.games.get(self.games.selected);
        let for_dsi = game.is_none_or(|g| tweaks::is_for_dsi(&g.path).unwrap_or(true));
        self.edit_tweaks(|tweaks| tweaks.cycle(row, for_dsi));
    }

    /// Changes the settings of the selected game and writes them.
    fn edit_tweaks(&mut self, edit: impl FnOnce(&mut Tweaks)) {
        let Some(game) = self.library.games.get(self.games.selected) else {
            return;
        };
        let key = game.key();
        let mut tweaks = self.tweaks.get(&key);
        edit(&mut tweaks);
        self.tweaks.set(key, tweaks);
        self.save_tweaks();
    }

    fn save_tweaks(&mut self) {
        if let Err(error) = self.tweaks.save(&self.root) {
            self.complain(fill(self.text().not_saved, error));
        }
    }

    /// For what does not wait until the stylus or a button is lifted: the keyboard, and
    /// deleting something once that has been confirmed for long enough.
    fn hold(&mut self, input: &mut Input) {
        self.change_typed(Sound::Click, |k| k.touch(input.stylus_held()));
        let Some(held) = self.deleting else {
            return;
        };
        let on_delete = |(x, y)| y >= DIALOG_HINTS && x >= self.delete_hold_left();
        if !input.x_held() && !input.stylus_held().is_some_and(on_delete) {
            self.deleting = Some(0);
            return;
        }
        self.deleting = Some(held + 1);
        if held + 1 < DELETE_FRAMES {
            return;
        }
        self.deleting = None;
        // Lifting it must not select what is behind the window.
        input.forget_stylus();
        if matches!(self.view, View::Slots(_)) {
            return self.delete_slot();
        }
        let selected = self.games.selected;
        if let Err(error) = self.library.delete(selected) {
            return self.complain(fill(self.text().delete_failed, error));
        }
        self.play(Sound::Close);
        self.still = 0;
        let left = self.library.games.len();
        let games = &mut self.games;
        games.select(&GAMES, selected.min(left.saturating_sub(1)));
        games.target = games.target.min(GAMES.max_scroll(left));
    }

    /// Starts the selected game, unless there is something to ask before. With `choosing`,
    /// that is the slot even if only one is in use.
    fn launch(&mut self, choosing: bool) -> Flow {
        if let Some(game) = self.selected_game().filter(|_| self.has_slots()) {
            let chosen = self.selected_tweaks().save_slot;
            let slots = self.shared.slots(game, chosen, &self.stats);
            if choosing || slots::is_choice(&slots, chosen) {
                self.play(Sound::Open);
                self.show_slots(true, None);
                return Flow::Stay;
            }
        }
        self.compare_and_start()
    }

    /// Asks what to do if the save in use is another on the server.
    fn compare_and_start(&mut self) -> Flow {
        match self.difference() {
            Ok(None) => return self.start_game(),
            Ok(difference) => {
                self.play(Sound::Open);
                self.asking_sync = difference;
            }
            Err(problem) => self.complain_once(&problem),
        }
        Flow::Stay
    }

    /// The user may start the game all the same, by trying again.
    fn complain_once(&mut self, problem: &str) {
        self.complain(format!("{problem} {}", self.text().cloud_anyway));
    }

    fn difference(&mut self) -> Result<Option<Difference>, String> {
        if !self.config.cloud.is_ready() || self.cloud_down || !self.has_slots() {
            return Ok(None);
        }
        let slot = Share::Slot(self.selected_tweaks().save_slot);
        let items = self.items(slot, &self.shared.state, &self.shared.names);
        let Some(item) = items.first() else {
            return Ok(None);
        };
        let text = self.text();
        self.show_work(text.checking, 0.0);
        let result = self.online(|_, client, local| sync::compare(client, local, item));
        self.working = None;
        self.cloud_down = result.is_err();
        result.map_err(|problem| fill(text.cloud_failed, problem))
    }

    fn answer_sync(&mut self, action: Action) -> Flow {
        let action = match action {
            Action::Tap(x, y) if y >= HINTS_TOP => tapped(&self.hints(), x),
            action => Some(action),
        };
        match action {
            Some(Action::Confirm) => {
                self.asking_sync = None;
                return self.sync_and_start();
            }
            Some(Action::X) => {
                self.asking_sync = None;
                return self.start_game();
            }
            Some(Action::Back | Action::Select | Action::Quit) => {
                self.asking_sync = None;
                self.play(Sound::Close);
            }
            _ => {}
        }
        Flow::Stay
    }

    fn sync_and_start(&mut self) -> Flow {
        let slot = self.selected_tweaks().save_slot;
        match self.sync(Share::Slot(slot)) {
            Ok(report) if report.removed.is_empty() => return self.start_game(),
            // The user should know which save the game begins with.
            Ok(_) => self.complain(self.text().slot_gone.to_owned()),
            Err(problem) => self.complain_once(&problem),
        }
        Flow::Stay
    }

    fn start_game(&mut self) -> Flow {
        let selected = self.games.selected;
        let Some(game) = self.library.games.get(selected) else {
            return Flow::Stay;
        };
        let slow = self.starts_slowly(game);
        if slow {
            self.show_work(self.text().preparing, 0.0);
            self.working = None;
        }
        let game = &self.library.games[selected];
        match self.start(game) {
            Ok(true) => {}
            Ok(false) => {
                self.play(Sound::Open);
                self.asking_install = true;
                return Flow::Stay;
            }
            Err(problem) => {
                self.complain(problem);
                return Flow::Stay;
            }
        }
        // How long it is played is unknown: the launcher will not be running.
        let slot = self.selected_tweaks().save_slot;
        let game = &self.library.games[selected];
        slots::record(&mut self.stats, game, slot, now(), Duration::ZERO);
        // Not worth stopping the game for.
        let _ = store::save(&stats_file(&self.root), &self.stats);
        self.play(Sound::Play);
        Flow::Launch
    }

    /// Prepares the program that runs DS games and makes it the next application.
    /// Returns false when that has to be installed first.
    fn start(&self, game: &Game) -> Result<bool, String> {
        let text = self.text();
        let failed = |error: &dyn Display| fill(text.launch_failed, error);
        let title = title_for(game);
        let cia = system::package(title).map_err(|e| failed(&e))?;
        let package = Package::read(&cia, title).ok_or_else(|| failed(&title.package))?;
        let installed = system::installed_version(title.id).map_err(|e| failed(&e))?;
        // A newer one is left alone.
        if installed.is_none_or(|version| version < package.version) {
            return Ok(false);
        }
        if game.info.is_game() {
            self.prepare(game, package.program)?;
        } else {
            homebrew::prepare(&self.root, &game.path, package.program).map_err(|e| failed(&e))?;
        }
        let result = self.jump(title);
        if result.is_err() {
            // The game will not start: the console must not stay changed.
            let _ = widescreen::restore(&self.root);
        }
        result.map(|()| true)
    }

    fn jump(&self, wanted: &Title) -> Result<(), String> {
        let failed = |error: &dyn Display| fill(self.text().launch_failed, error);
        let am = Am::new().map_err(|e| failed(&e))?;
        let titles = am.title_list(MediaType::Nand).map_err(|e| failed(&e))?;
        let title = titles
            .iter()
            .find(|t| t.id() == wanted.id)
            .ok_or_else(|| failed(&wanted.package))?;
        Chainloader::new(self.apt).set(title);
        Ok(())
    }

    /// Writes all that nds-bootstrap needs to know about a game.
    fn prepare(&self, game: &Game, program: &[u8]) -> Result<(), String> {
        let failed = |error: &dyn Display| fill(self.text().launch_failed, error);
        let compat = self.compat(game).map_err(|e| failed(&e))?;
        let tweaks = self.tweaks.get(&game.key());
        let language = self.language();
        bootstrap::prepare(
            &self.root, game, language, program, compat, &tweaks, short_name,
        )
        .map_err(|e| failed(&e))?;
        // After that, which removes those of the game before.
        let result = self.add_patches(game, &tweaks);
        if result.is_err() {
            let _ = widescreen::restore(&self.root);
        }
        result
    }

    fn add_patches(&self, game: &Game, tweaks: &Tweaks) -> Result<(), String> {
        let text = self.text();
        let failed = |error: &dyn Display| fill(text.launch_failed, error);
        let (code, crc) = (&game.info.game_code, game.info.header_crc);
        match widescreen::apply(&self.root, code, crc, tweaks.widescreen) {
            Ok(Outcome::On | Outcome::Off) => {}
            Ok(Outcome::NoPatch) => return Err(text.wide_no_patch.to_owned()),
            Ok(Outcome::LumaOff) => return Err(text.wide_luma.to_owned()),
            Ok(Outcome::NoModule) => return Err(text.wide_module.to_owned()),
            Err(error) => return Err(failed(&error)),
        }
        if tweaks.cheats.is_empty() {
            return Ok(());
        }
        let chosen = self.config.cheats.as_deref();
        let found = cheats::find(&self.root, chosen, &game.path);
        let codes = match found.map_err(|e| fill(text.cheats_failed, e))? {
            Some((cheats, _)) => cheats.codes(&tweaks.cheats),
            // Another database than the one they were chosen from.
            None if cheats::database(&self.root, chosen).is_some() => Vec::new(),
            None => return Err(text.cheats_missing.to_owned()),
        };
        let dsiware = bootstrap::is_dsiware(&game.path).map_err(|e| failed(&e))?;
        match cheats::write(&self.root, &codes, cheats::room(&self.root, dsiware)) {
            Ok(()) => Ok(()),
            Err(WriteError::TooLarge { .. }) => Err(text.cheats_many.to_owned()),
            Err(error) => Err(failed(&error)),
        }
    }

    fn compat(&self, game: &Game) -> io::Result<Compat> {
        let table = Table::parse(&system::compat_lists()?);
        let table = table.ok_or_else(|| io::Error::other("compat.txt"))?;
        Ok(table.game(&game.info.game_code))
    }

    /// Whether a save has to be created that is so large that the screen stops.
    fn starts_slowly(&self, game: &Game) -> bool {
        const LARGE: u64 = 1024 * 1024;
        let save = bootstrap::save_file(&game.path, &self.tweaks.get(&game.key()));
        let has_save = fs::metadata(save).is_ok_and(|s| s.len() >= LARGE);
        !has_save && self.compat(game).is_ok_and(|c| c.save_len >= Some(LARGE))
    }

    /// Shows how a long operation goes on.
    fn show_work(&mut self, what: &'static str, done: f32) {
        self.working = Some((what, done));
        self.draw(0.0);
    }

    fn install_and_launch(&mut self) -> Flow {
        let result = self.install();
        self.asking_install = false;
        self.working = None;
        match result {
            // Everything else has been asked before.
            Ok(()) => self.start_game(),
            Err(problem) => {
                self.complain(problem);
                Flow::Stay
            }
        }
    }

    /// Installs what the selected game needs, after the user has agreed.
    fn install(&mut self) -> Result<(), String> {
        let text = self.text();
        let failed = |error: &dyn Display| fill(text.install_failed, error);
        let Some(game) = self.library.games.get(self.games.selected) else {
            return Ok(());
        };
        let title = title_for(game);
        let cia = system::package(title).map_err(|e| failed(&e))?;
        let package = Package::read(&cia, title).ok_or_else(|| failed(&title.package))?;
        let version = package.version;
        let result = system::install(&cia, |done| self.show_work(text.installing, done));
        result.map_err(|e| failed(&e))?;
        match system::installed_version(title.id) {
            Ok(Some(installed)) if installed == version => Ok(()),
            Ok(installed) => Err(failed(&format!("{installed:?}"))),
            Err(error) => Err(failed(&error)),
        }
    }

    /// Fades out while the last sound plays.
    fn say_goodbye(&mut self) {
        const FRAMES: u32 = 48;
        for frame in 1..=FRAMES {
            self.animate();
            self.draw(frame as f32 / FRAMES as f32);
        }
    }

    fn animate(&mut self) {
        self.scan();
        if self.battery_read.elapsed() > BATTERY_PACE {
            self.battery = Battery::read();
            self.battery_read = Instant::now();
        }
        let (grid, len) = self.cells();
        self.place().animate(grid, len);
        for index in GAMES.visible(self.library.games.len(), self.games.scroll, HINTS_TOP) {
            self.art.load_icon(&self.library.games[index]);
        }

        // Covers are read once the selection rests, to keep scrolling smooth.
        self.still = self.still.saturating_add(1);
        let Some(game) = self.library.games.get(self.games.selected) else {
            return;
        };
        let key = game.key();
        let ready = self.cover.as_ref().is_some_and(|c| c.game == key);
        if !ready && self.still > 14 {
            self.covers.ask(game);
        }
        // It may come too late, when another game is selected.
        if let Some((_, picture)) = self.covers.answer().filter(|a| a.0 == key) {
            let picture = picture.and_then(|(p, glow)| Some((Texture::new(&p)?, glow)));
            self.set_cover(Some(Cover {
                game: key.clone(),
                picture,
            }));
        } else if !ready && self.cover.is_some() {
            self.set_cover(None);
        }
        let cover = self.cover.as_ref().and_then(|c| c.picture.as_ref());
        let glow = cover.map(|c| c.1).or_else(|| self.art.glow(&key));
        for (now, to) in self.glow.iter_mut().zip(glow.unwrap_or([64, 168, 178])) {
            *now += (f32::from(to) - *now) * 0.07;
        }
    }

    fn set_cover(&mut self, cover: Option<Cover>) {
        let old = std::mem::replace(&mut self.cover, cover);
        if let Some((texture, _)) = old.and_then(|c| c.picture) {
            self.canvas.retire(texture);
        }
    }

    /// Waits until the GPU is done with our textures. Call it before dropping.
    fn free(&mut self) {
        self.set_cover(None);
        self.show(View::Games);
        self.canvas.frame(|| {});
    }

    fn glow_color(&self) -> Color {
        let [r, g, b] = self.glow.map(|c| c as u8);
        Color::rgb(r, g, b)
    }

    /// `dark` goes from 0 to 1, when nothing is visible.
    fn draw(&self, dark: f32) {
        self.canvas.frame(|| {
            for screen in [Screen::Top, Screen::Bottom] {
                self.canvas.select(screen);
                self.art
                    .backdrop(self.canvas, screen, self.time(), self.glow_color());
                match screen {
                    Screen::Top => self.draw_top(),
                    Screen::Bottom => self.draw_bottom(),
                }
                if dark > 0.0 {
                    let black = Color::rgb(5, 10, 13).fade(dark * dark);
                    self.canvas
                        .rect(0.0, 0.0, screen.width(), HEIGHT, [black; 4]);
                }
            }
        });
    }

    fn draw_top(&self) {
        let text = self.text();
        if let View::Scan(scan) = &self.view {
            if let Some(seen) = &scan.seen {
                let left = (Screen::Top.width() - seen.size().0) / 2.0;
                self.canvas.image(seen, left, 0.0);
            }
            return;
        }
        let title = match &self.view {
            View::Games if self.config.sort == SortMode::Recent => text.by_recent,
            View::Games => text.by_title,
            View::Settings => text.settings,
            View::Tweaks(_) => text.tweaks,
            View::Keys => text.buttons,
            View::Cheats(_) => text.cheats,
            View::Slots(list) if list.playing => text.slot_ask,
            View::Slots(_) => text.slots,
            View::Typing(Typing {
                what: Typed::Slot { .. },
                ..
            }) => text.slots,
            View::Cloud | View::Scan(_) | View::Typing(_) => text.cloud,
            View::Folders(browser) if browser.is_for_files() => text.cheats_choose,
            View::Folders(_) => text.choose_folder,
        };
        self.draw_header(title);
        let (x, y) = (14.0, 42.0);
        self.art.panel.draw(self.canvas, x, y);
        match &self.view {
            View::Folders(browser) => {
                let mut y = y + 22.0;
                let width = PANEL.0 - 44.0;
                let folder = shown(browser.current());
                y = self.paragraph(Font::Title, x + 22.0, y, width, 2, TEXT, &folder) + 6.0;
                let (count, here, help) = if browser.is_for_files() {
                    (browser.files.len(), text.cheats_here, text.cheats_help)
                } else {
                    (browser.roms, text.roms_here, text.folder_help)
                };
                let color = if count > 0 { GOOD } else { MUTED };
                let here = fill(here, count);
                y = self.paragraph(Font::Body, x + 22.0, y, width, 1, color, &here) + 10.0;
                self.paragraph(Font::Body, x + 22.0, y, width, 4, MUTED, help);
            }
            View::Typing(typing) => {
                let (x, y) = (x + 22.0, y + 22.0);
                let label = self.label(typing);
                self.canvas
                    .text(Font::Title, x, y, TEXT, Align::Left, label);
                for (i, line) in typing.lines.iter().take(6).enumerate() {
                    let y = y + 32.0 + i as f32 * Font::Body.line();
                    self.canvas.text(Font::Body, x, y, PEACH, Align::Left, line);
                }
            }
            View::Slots(list) => {
                if let Some(game) = self.selected_game() {
                    self.draw_cover(game, x, y);
                    self.draw_slot(game, list.slots.get(self.list.selected), x, y);
                }
            }
            View::Cloud if matches!(CLOUD_ROWS[self.list.selected], CloudRow::Method) => {
                self.draw_methods(x + 22.0, y + 16.0);
            }
            View::Cheats(list) if let Some(about) = list.about(self.list.selected) => {
                self.draw_about(&about, x, y);
            }
            // The settings do not hide the game: it is still there behind them.
            _ => match self.library.games.get(self.games.selected) {
                Some(game) => self.draw_game(game, x, y),
                None => {
                    let width = PANEL.0 - 44.0;
                    self.paragraph(
                        Font::Body,
                        x + 22.0,
                        y + 24.0,
                        width,
                        5,
                        TEXT,
                        text.no_games,
                    );
                }
            },
        }
        let has_games = matches!(self.view, View::Games) && !self.library.games.is_empty();
        if has_games {
            let light = if self.has_more() { LIT } else { KEY_COLOR };
            let left = (Screen::Top.width() - self.hint_width("L", text.more)) / 2.0;
            self.draw_hint_in(light, "L", text.more, left, HEADER_MIDDLE);
        }
        if self.has_more() {
            for (hint, left, _) in self.spread(self.moves(), 8.0, 392.0) {
                self.draw_hint_in(LIT, hint.key, hint.label, left, FOOTER_MIDDLE);
            }
            return;
        }
        if has_games {
            let count = format!("{} / {}", self.games.selected + 1, self.library.games.len());
            let (middle, center) = (FOOTER_MIDDLE, Align::Center);
            self.canvas
                .label(Font::Small, 200.0, middle, MUTED, center, &count);
            self.draw_hint("B", text.tweaks, 18.0, middle);
        }
        let deletes = match &self.view {
            View::Games => !self.library.games.is_empty(),
            View::Slots(list) => {
                let slot = list.slots.get(self.list.selected);
                slot.is_some_and(can_delete)
            }
            _ => false,
        };
        if deletes {
            let left = 382.0 - self.hint_width("SELECT", text.delete);
            self.draw_hint("SELECT", text.delete, left, FOOTER_MIDDLE);
        }
    }

    /// What a cheat does and the buttons it wants. Notes too long for the panel are shown
    /// one page after another.
    fn draw_about(&self, about: &About, x: f32, y: f32) {
        /// Frames for each page, enough to read it.
        const TURN: usize = 8 * 60;
        const NAME_GAP: f32 = 6.0;
        /// Far more than any note, and different for each font as [`Self::lines`] wants.
        const MOST: usize = 15;
        let width = PANEL.0 - 44.0;
        let (x, top, bottom) = (x + 22.0, y + 16.0, y + PANEL.1 - 14.0);
        let is_short = self.canvas.width(Font::Title, about.name) <= width;
        let (font, max, color) = if is_short {
            (Font::Title, 1, TEXT)
        } else {
            (Font::Body, 2, PEACH)
        };
        let y = self.paragraph(font, x, top, width, max, color, about.name) + NAME_GAP;

        let middle = bottom - Font::Body.line() / 2.0;
        let room = middle - Font::Body.line() / 2.0 - NAME_GAP - y;
        let lines_in = |font: Font| {
            let notes = about.notes.into_iter().filter(|note| !note.is_empty());
            let lines = notes.map(|note| self.lines(font, note, width, MOST));
            let lines: Vec<String> = lines.flat_map(|lines| lines.to_vec()).collect();
            ((room / font.line()) as usize, lines)
        };
        let mut font = Font::Body;
        let (mut fit, mut lines) = lines_in(font);
        if lines.len() > fit {
            font = Font::Small;
            (fit, lines) = lines_in(font);
        }
        let pages = lines.len().div_ceil(fit).max(1);
        let page = self.still as usize / TURN % pages;
        for (i, line) in lines.iter().skip(page * fit).take(fit).enumerate() {
            let y = y + i as f32 * font.line();
            self.canvas.text(font, x, y, TEXT, Align::Left, line);
        }

        let mut right = x + width;
        if pages > 1 {
            let count = format!("{} / {pages}", page + 1);
            self.canvas
                .label(Font::Small, right, middle, MUTED, Align::Right, &count);
            right -= self.canvas.width(Font::Small, &count) + 12.0;
        }
        match &about.trigger {
            Some(Trigger::None) => {
                let alone = self.text().cheats_alone;
                self.canvas
                    .label(Font::Body, x, middle, MUTED, Align::Left, alone);
            }
            Some(Trigger::Combos(combos)) => self.draw_combos(combos, x, right, middle),
            Some(Trigger::Unknown) | None => {}
        }
    }

    /// The buttons to hold, up to `right`. An ellipsis stands for those that do not fit.
    fn draw_combos(&self, combos: &[Combo], x: f32, right: f32, middle: f32) {
        let write = |x: f32, color, text: &str| {
            self.canvas
                .label(Font::Body, x, middle, color, Align::Left, text);
            self.canvas.width(Font::Body, text)
        };
        let mut x = x + write(x, MUTED, self.text().buttons) + 12.0;
        const BETWEEN: f32 = 5.0;
        let [plus, or, more] = ["+", "/", "…"].map(|sign| self.canvas.width(Font::Body, sign));
        for (i, combo) in combos.iter().enumerate() {
            let buttons = Vec::from_iter(combo.buttons());
            let keys: f32 = buttons.iter().map(|key| Self::key_width(key)).sum();
            let width = keys + (buttons.len() - 1) as f32 * (plus + 2.0 * BETWEEN);
            let is_last = i + 1 == combos.len();
            let after = if is_last {
                0.0
            } else {
                or + more + 4.0 * BETWEEN
            };
            if x + width + after > right {
                write(x, MUTED, "…");
                return;
            }
            for (i, key) in buttons.into_iter().enumerate() {
                if i > 0 {
                    x += BETWEEN + write(x + BETWEEN, MUTED, "+") + BETWEEN;
                }
                x += self.draw_button(KEY_COLOR, key, x, middle);
            }
            if !is_last {
                x += 2.0 * BETWEEN + write(x + 2.0 * BETWEEN, MUTED, "/") + 2.0 * BETWEEN;
            }
        }
    }

    /// What HTTP and HTTPS are good for, with the chosen one in evidence.
    fn draw_methods(&self, x: f32, y: f32) {
        let text = self.text();
        let secure = address::is_secure(&self.config.cloud.server);
        let width = PANEL.0 - 44.0;
        let title = text.cloud_method;
        let mut y = self.paragraph(Font::Title, x, y, width, 1, TEXT, title) + 6.0;
        let (left, width) = (x + 16.0, width - 16.0);
        for (i, help) in [text.cloud_http, text.cloud_https].into_iter().enumerate() {
            let (name, about) = if secure == (i == 1) {
                (PEACH, TEXT)
            } else {
                (MUTED, MUTED)
            };
            self.draw_dot(x, y + Font::Body.middle(), [name; 2]);
            y = self.paragraph(Font::Body, left, y, width, 1, name, METHODS[i]);
            y = self.paragraph(Font::Small, left, y, width, 2, about, help) + 8.0;
        }
    }

    fn draw_header(&self, title: &str) {
        let middle = HEADER_MIDDLE;
        self.draw_dot(18.0, middle, [PEACH, ROSE]);
        let write = |x, align, text: &str| {
            self.canvas.label(Font::Body, x, middle, TEXT, align, text);
        };
        write(32.0, Align::Left, title);
        let mut right = 382.0;
        if let Some(battery) = self.battery {
            self.draw_battery(battery, right - BATTERY.0, middle);
            right -= BATTERY.0 + 5.0;
            let percent = format!("{}%", battery.percent);
            write(right, Align::Right, &percent);
            right -= self.canvas.width(Font::Body, &percent).ceil() + 14.0;
        }
        let minutes = now() / 60;
        let clock = format!("{:02}:{:02}", minutes / 60 % 24, minutes % 60);
        write(right, Align::Right, &clock);
    }

    /// Lightning while it is charging.
    fn draw_battery(&self, battery: Battery, x: f32, middle: f32) {
        if battery.is_charging {
            let side = SYMBOL as f32;
            let (x, y) = (x + (BATTERY.0 - side) / 2.0, middle - side / 2.0);
            let size = (side, side);
            let (x, y) = (x.round(), y.round());
            return self
                .canvas
                .stencil(&self.art.bolt, x, y, size, [WARN, PEACH]);
        }
        let y = (middle - BATTERY.1 / 2.0).round();
        self.canvas
            .stencil(&self.art.battery, x, y, BATTERY, [TEXT; 2]);
        let color = if battery.percent <= 20 { WARN } else { GOOD };
        // Something is always there, as long as the console is on.
        let width = (CHARGE.0 * f32::from(battery.percent) / 100.0).max(1.0);
        let (x, y) = (x + CHARGE_AT.0, y + CHARGE_AT.1);
        self.canvas.rect(x, y, width.round(), CHARGE.1, [color; 4]);
    }

    /// A dot beside a text with the same middle.
    fn draw_dot(&self, x: f32, middle: f32, colors: [Color; 2]) {
        const SIDE: f32 = 8.0;
        let y = (middle - SIDE / 2.0).round();
        self.canvas
            .stencil(&self.art.dot, x, y, (SIDE, SIDE), colors);
    }

    fn draw_cover(&self, game: &Game, x: f32, y: f32) {
        let key = game.key();
        let center = (x + 20.0 + COVER / 2.0, y + PANEL.1 / 2.0);
        let cover = self.cover.as_ref().filter(|c| c.game == key);
        if let Some((texture, _)) = cover.and_then(|c| c.picture.as_ref()) {
            let (w, h) = texture.size();
            let (left, top) = (center.0 - w / 2.0, center.1 - h / 2.0);
            self.canvas.image(texture, left.round(), top.round());
        } else {
            let bob = (self.time() * 1.6).sin() * 2.5;
            self.art
                .icon(self.canvas, &key, (center.0, center.1 + bob), 96.0, 1.0);
        }
    }

    /// The left side and the width of what is beside the cover.
    fn beside_cover(x: f32) -> (f32, f32) {
        let left = x + COVER + 40.0;
        (left, x + PANEL.0 - 16.0 - left)
    }

    fn draw_game(&self, game: &Game, x: f32, y: f32) {
        self.draw_cover(game, x, y);
        let text = self.text();
        let language = self.language();
        let (left, width) = Self::beside_cover(x);
        let title = game.title(language);
        let publisher = game.info.publisher(language).unwrap_or_default();
        // Long titles get smaller letters rather than being cut.
        let large = self.lines(Font::Title, &title, width, 4);
        let font = if large.len() > 3 {
            Font::Body
        } else {
            Font::Title
        };
        let titles = self.lines(font, &title, width, 3).len() as f32 * font.line() + 3.0;
        let publishers = if publisher.is_empty() {
            0.0
        } else {
            Font::Body.line()
        };
        let height = titles + publishers + 9.0 + 2.0 * Font::Small.line() + 4.0;
        let top = y + ((PANEL.1 - height) / 2.0).max(12.0);
        self.paragraph(font, left, top, width, 3, TEXT, &title);
        let mut y = top + titles;
        if !publisher.is_empty() {
            self.paragraph(Font::Body, left, y, width, 1, MUTED, &publisher);
        }
        y += publishers + 9.0;
        let facts = format!(
            "{} · {} MB",
            game.info.game_code,
            game.size.div_ceil(1 << 20)
        );
        y = self.paragraph(Font::Small, left, y, width, 1, MUTED, &facts) + 4.0;
        let (color, save) = match game.save {
            Some(_) => (GOOD, text.save_yes),
            None => (MUTED, text.save_no),
        };
        self.draw_state(left, y, color, save);
    }

    /// Something short with a dot in its color.
    fn draw_state(&self, x: f32, y: f32, color: Color, text: &str) {
        self.draw_dot(x, y + Font::Small.middle(), [color; 2]);
        self.canvas
            .text(Font::Small, x + 13.0, y, color, Align::Left, text);
    }

    /// What is in a slot, or what a new one is for.
    fn draw_slot(&self, game: &Game, slot: Option<&Slot>, x: f32, y: f32) {
        let text = self.text();
        let (left, width) = Self::beside_cover(x);
        let name = match slot {
            Some(slot) => self.slot_name(slot.number, slot.name.as_deref()),
            None => text.slot_new.to_owned(),
        };
        let mut lines = Vec::new();
        match slot {
            None => lines.push((MUTED, text.slot_new_help.to_owned())),
            Some(slot) => {
                lines.push((TEXT, fill(text.here, self.date(slot.here))));
                if slot.there.is_some() || self.config.cloud.is_ready() {
                    lines.push((TEXT, fill(text.there, self.date(slot.there))));
                }
            }
        }
        let shared = slot.is_some_and(|s| s.is_shared);
        let small = |line: &str| self.lines(Font::Small, line, width, 5).len() as f32;
        let height = Font::Small.line()
            + self.lines(Font::Title, &name, width, 2).len() as f32 * Font::Title.line()
            + 6.0
            + lines.iter().map(|(_, l)| small(l)).sum::<f32>() * Font::Small.line()
            + if shared {
                6.0 + Font::Small.line()
            } else {
                0.0
            };
        let mut y = y + ((PANEL.1 - height) / 2.0).round();
        let title = game.title(self.language());
        y = self.paragraph(Font::Small, left, y, width, 1, MUTED, &title);
        y = self.paragraph(Font::Title, left, y, width, 2, TEXT, &name) + 6.0;
        for (color, line) in &lines {
            y = self.paragraph(Font::Small, left, y, width, 5, *color, line);
        }
        if shared {
            self.draw_state(left, y + 6.0, GOOD, text.slot_shared);
        }
    }

    /// When a save was made, if there is one.
    fn date(&self, seconds: Option<u64>) -> String {
        match seconds {
            Some(seconds) => text::date(self.language(), seconds, now()),
            None => self.text().nothing.to_owned(),
        }
    }

    fn draw_bottom(&self) {
        match &self.view {
            View::Games => self.draw_grid(),
            View::Settings => self.draw_settings(),
            View::Tweaks(rows) => self.draw_tweaks(rows),
            View::Keys => self.draw_keys(),
            View::Cheats(list) => self.draw_cheats(list),
            View::Slots(list) => self.draw_slots(list),
            View::Cloud => self.draw_cloud(),
            View::Scan(scan) => self.draw_scan(scan),
            View::Typing(typing) => self.draw_typing(typing),
            View::Folders(browser) => self.draw_folders(browser),
        }
        self.draw_hints();
        if let Some(held) = self.deleting {
            self.draw_deletion(held);
        }
        if let Some(difference) = &self.asking_sync {
            self.draw_difference(difference);
        }
        if self.asking_install || self.working.is_some() {
            self.draw_work();
        }
        if let Some(message) = &self.message {
            let (x, y) = self.draw_dialog();
            self.draw_warning(x, y);
            let (left, width) = (x + 36.0, DIALOG.0 - 54.0);
            // Long ones get smaller letters rather than being cut.
            let is_long = self.lines(Font::Body, message, width, 7).len() > 6;
            let font = if is_long { Font::Small } else { Font::Body };
            self.paragraph(font, left, y + 14.0, width, 8, TEXT, message);
            let width = self.hint_width("A", self.text().close);
            let left = x + (DIALOG.0 - width) / 2.0;
            self.draw_hint("A", self.text().close, left, DIALOG_MIDDLE);
        }
    }

    /// An empty window over everything else, and where it is.
    fn draw_dialog(&self) -> (f32, f32) {
        let shade = Color::rgba(6, 14, 18, 170);
        self.canvas.rect(0.0, 0.0, 320.0, HEIGHT, [shade; 4]);
        let (x, y) = DIALOG_AT;
        let dark = Color::rgba(16, 28, 38, 225);
        self.canvas
            .stencil(&self.art.shade, x, y, DIALOG, [dark; 2]);
        self.art.dialog.draw(self.canvas, x, y);
        (x, y)
    }

    /// Beside the first line of a window.
    fn draw_warning(&self, x: f32, y: f32) {
        self.draw_dot(x + 18.0, y + 14.0 + Font::Body.middle(), [WARN; 2]);
    }

    /// Asks whether to share the save before the game starts.
    fn draw_difference(&self, difference: &Difference) {
        let text = self.text();
        let (x, y) = self.draw_dialog();
        self.draw_warning(x, y);
        let (left, width) = (x + 36.0, DIALOG.0 - 54.0);
        let mut y = y + 14.0;
        y = self.paragraph(Font::Body, left, y, width, 2, WARN, text.sync_ask) + 6.0;
        // The one that stays is green.
        let sides = [
            (text.here, difference.here, difference.is_newer_here),
            (text.there, difference.there, !difference.is_newer_here),
        ];
        for (label, date, stays) in sides {
            let color = if stays { GOOD } else { TEXT };
            let line = fill(label, self.date(date));
            y = self.paragraph(Font::Small, left, y, width, 1, color, &line);
        }
        let what = match difference {
            Difference {
                is_newer_here: false,
                there: None,
                ..
            } => text.sync_gone,
            Difference {
                is_conflict: true, ..
            } => text.sync_both,
            Difference {
                is_newer_here: true,
                ..
            } => text.sync_sends,
            _ => text.sync_replaces,
        };
        self.paragraph(Font::Small, left, y + 6.0, width, 4, MUTED, what);
        // These are for the window.
        self.draw_hints();
    }

    /// Where the hint to install begins, after the one to cancel.
    fn install_left(&self) -> f32 {
        304.0 - 16.0 - self.hint_width("X", self.text().install)
    }

    fn draw_work(&self) {
        let text = self.text();
        let (x, y) = self.draw_dialog();
        let (left, width) = (x + 18.0, DIALOG.0 - 36.0);
        let top = y + 14.0;
        match self.working {
            None => {
                let line =
                    self.paragraph(Font::Body, left, top, width, 1, TEXT, text.install_ask) + 6.0;
                self.paragraph(Font::Small, left, line, width, 4, MUTED, text.install_why);
                self.draw_hint("B", text.cancel, x + 16.0, DIALOG_MIDDLE);
                self.draw_hint("X", text.install, self.install_left(), DIALOG_MIDDLE);
            }
            Some((what, done)) => {
                self.paragraph(Font::Body, left, top, width, 3, TEXT, what);
                self.draw_bar(done, PEACH);
            }
        }
    }

    /// The bar in a window.
    fn draw_bar(&self, done: f32, color: Color) {
        let (width, height) = (DIALOG.0 - 36.0, 6.0);
        let (x, y) = (DIALOG_AT.0 + 18.0, DIALOG_AT.1 + DIALOG.1 - 38.0);
        let bar = |width, color| {
            self.canvas
                .stencil(&self.art.bar, x, y, (width, height), [color; 2]);
        };
        bar(width, TEXT.fade(0.16));
        if done > 0.0 {
            bar(height.max(width * done.min(1.0)), color);
        }
    }

    /// Where the hint to delete begins, after the one to cancel.
    fn delete_hold_left(&self) -> f32 {
        304.0 - 16.0 - self.hint_width("X", self.text().delete_hold)
    }

    /// Asks whether to delete the selected game, or the selected slot.
    fn draw_deletion(&self, held: u32) {
        let Some(game) = self.selected_game() else {
            return;
        };
        let text = self.text();
        let (ask, name, facts) = match &self.view {
            View::Slots(list) => {
                let Some(slot) = list.slots.get(self.list.selected) else {
                    return;
                };
                let name = self.slot_name(slot.number, slot.name.as_deref());
                let mut facts = Vec::new();
                if slot.there.is_some() {
                    facts.push((MUTED, text.slot_delete_all.to_owned()));
                }
                if slot.here.is_some() {
                    facts.push((GOOD, text.slot_delete_keeps.to_owned()));
                }
                (text.slot_delete_ask, name, facts)
            }
            _ => {
                let frees = fill(text.delete_frees, game.size.div_ceil(1 << 20));
                let mut facts = vec![(MUTED, frees)];
                if game.save.is_some() {
                    facts.push((GOOD, text.delete_keeps.to_owned()));
                }
                (text.delete_ask, game.title(self.language()), facts)
            }
        };
        let (x, y) = self.draw_dialog();
        self.draw_warning(x, y);
        let (left, width) = (x + 36.0, DIALOG.0 - 54.0);
        let mut line = y + 14.0;
        line = self.paragraph(Font::Body, left, line, width, 1, WARN, ask) + 2.0;
        line = self.paragraph(Font::Body, left, line, width, 2, TEXT, &name) + 4.0;
        for (color, fact) in &facts {
            line = self.paragraph(Font::Small, left, line, width, 2, *color, fact);
        }

        // Fills up while it is held.
        self.draw_bar(held as f32 / DELETE_FRAMES as f32, WARN);
        self.draw_hint("B", text.cancel, x + 16.0, DIALOG_MIDDLE);
        let left = self.delete_hold_left();
        self.draw_hint("X", text.delete_hold, left, DIALOG_MIDDLE);
    }

    fn draw_grid(&self) {
        let place = &self.games;
        let games = &self.library.games;
        for index in GAMES.visible(games.len(), place.scroll, HINTS_TOP) {
            let (x, y) = GAMES.position(index, place.scroll);
            self.draw_tile(&games[index].key(), x, y);
        }
        if let Some((x, y)) = place.ring.filter(|_| !games.is_empty()) {
            self.art
                .tile_ring
                .draw(self.canvas, x.round(), (y - place.scroll).round());
        }
        self.draw_scroll_bar(&GAMES, games.len(), place.scroll);
    }

    /// Shows how much more there is, if not everything fits.
    fn draw_scroll_bar(&self, grid: &Grid, len: usize, scroll: f32) {
        let hidden = grid.max_scroll(len);
        if hidden > 0.0 {
            // Taller when there is less to scroll.
            let track = HINTS_TOP - 16.0;
            let bar = (track * track / (track + hidden)).max(24.0);
            let y = 8.0 + (track - bar) * scroll / hidden;
            let color = TEXT.fade(0.35);
            self.canvas.rect(313.0, y, 3.0, bar, [color; 4]);
        }
    }

    fn draw_tile(&self, key: &str, x: f32, y: f32) {
        let (x, y) = (x.round(), y.round());
        self.art.tile.draw(self.canvas, x, y);
        let center = (x + TILE.0 / 2.0, y + TILE.1 / 2.0);
        self.art.icon(self.canvas, key, center, 32.0, 1.0);
    }

    fn draw_settings(&self) {
        let text = self.text();
        let folder = self.config.folder.as_deref().unwrap_or(Path::new(""));
        let language = self.config.language.map_or(text.automatic, Language::label);
        let sounds = if self.config.sounds {
            text.on
        } else {
            text.off
        };
        let homebrew = if self.config.homebrew {
            text.on
        } else {
            text.off
        };
        let rows: Vec<_> = SETTINGS
            .into_iter()
            .map(|setting| match setting {
                Setting::Folder => (text.folder, shown(folder)),
                Setting::Language => (text.language, language.to_owned()),
                Setting::Sounds => (text.sounds, sounds.to_owned()),
                Setting::Homebrew => (text.homebrew, homebrew.to_owned()),
                Setting::Cheats => {
                    let chosen = self.config.cheats.as_deref();
                    (text.cheats, chosen.map_or(text.auto.to_owned(), shown))
                }
                Setting::Cloud => {
                    let on = self.config.cloud.is_ready();
                    (text.cloud, if on { text.on } else { text.off }.to_owned())
                }
                Setting::Reload => (text.reload, String::new()),
            })
            .collect();
        self.draw_rows(&rows);
    }

    fn draw_cloud(&self) {
        let text = self.text();
        let account = &self.config.cloud;
        let rows = CLOUD_ROWS.map(|row| match row {
            CloudRow::Enabled => {
                let on = if account.enabled { text.on } else { text.off };
                (text.cloud, on.to_owned())
            }
            CloudRow::Server => (text.cloud_server, address::shown(&account.server)),
            CloudRow::Method => {
                let secure = address::is_secure(&account.server);
                (text.cloud_method, METHODS[usize::from(secure)].to_owned())
            }
            CloudRow::User => (text.cloud_user, account.user.clone()),
            CloudRow::Token => {
                // Others may be looking at the screen.
                let hidden = if account.token.is_empty() { "" } else { "****" };
                (text.cloud_token, hidden.to_owned())
            }
            CloudRow::Scan => (text.cloud_scan, String::new()),
            CloudRow::Now => (text.cloud_now, String::new()),
        });
        self.draw_rows(&rows);
    }

    fn draw_scan(&self, scan: &Scan) {
        let text = self.text();
        let (x, y) = (16.0, 30.0);
        self.art.dialog.draw(self.canvas, x, y);
        let (left, width) = (x + 18.0, DIALOG.0 - 36.0);
        let how = text.cloud_scan_how;
        let y = self.paragraph(Font::Body, left, y + 18.0, width, 4, TEXT, how) + 8.0;
        let (color, more) = if scan.wrong {
            (WARN, text.cloud_scan_wrong)
        } else {
            (MUTED, text.cloud_scan_focus)
        };
        self.paragraph(Font::Small, left, y, width, 2, color, more);
    }

    fn label(&self, typing: &Typing) -> &'static str {
        let text = self.text();
        match typing.what {
            Typed::Slot { .. } => text.slot_name,
            Typed::Cloud(row) => match CLOUD_ROWS[row] {
                CloudRow::Server => text.cloud_server,
                CloudRow::User => text.cloud_user,
                _ => text.cloud_token,
            },
        }
    }

    fn draw_typing(&self, typing: &Typing) {
        let (x, y) = LIST.position(0, 0.0);
        self.art.row.draw(self.canvas, x, y);
        let (left, middle) = (x + ROW_MARGIN, y + ROW_MIDDLE);
        let write = |x, color, text: &str| {
            self.canvas
                .label(Font::Body, x, middle, color, Align::Left, text);
        };
        let [before, after] = &typing.near;
        let caret = left + self.canvas.width(Font::Body, before).round();
        write(left, TEXT, before);
        write(caret, TEXT, after);
        if typing.lines.iter().all(String::is_empty) {
            write(left + 6.0, MUTED, self.label(typing));
        }
        if self.time() % 1.0 < 0.6 {
            let height = 18.0;
            let y = (middle - height / 2.0).round();
            self.canvas.rect(caret, y, 2.0, height, [PEACH; 4]);
        }

        let keyboard = &typing.keyboard;
        for index in 0..KEYBOARD_KEYS {
            let (x, y, columns) = keyboard::position(index);
            self.art.keys[columns - 1].0.draw(self.canvas, x, y);
            let middle = (x + keyboard::width(columns) / 2.0).round();
            self.draw_key(keyboard, keyboard.key(index), middle, y);
        }
        let (x, y, columns) = keyboard::position(keyboard.selected);
        self.art.keys[columns - 1].1.draw(self.canvas, x, y);
    }

    /// What is written on a key. `x` is its middle, and `y` its top.
    fn draw_key(&self, keyboard: &Keyboard, key: Key, x: f32, y: f32) {
        let write = |text: &str| {
            let middle = y + KEY.1 / 2.0;
            self.canvas
                .label(Font::Body, x, middle, TEXT, Align::Center, text);
        };
        let draw = |symbol: &Texture, color| {
            let side = SYMBOL as f32;
            let (x, y) = (x - side / 2.0, y + ((KEY.1 - side) / 2.0).floor());
            self.canvas.stencil(symbol, x, y, (side, side), [color; 2]);
        };
        match key {
            Key::Char(' ') => {
                self.canvas.rect(x - 14.0, y + 17.0, 28.0, 2.0, [MUTED; 4]);
            }
            Key::Char(c) => write(c.encode_utf8(&mut [0; 4])),
            Key::Symbols if keyboard.page == Page::Symbols => write("abc"),
            Key::Symbols => write("#+="),
            Key::Shift => {
                let color = match keyboard.page {
                    Page::Small => TEXT,
                    Page::Capital | Page::Capitals => PEACH,
                    Page::Symbols => MUTED,
                };
                draw(&self.art.shift, color);
                if keyboard.page == Page::Capitals {
                    self.canvas.rect(x - 7.0, y + 22.0, 14.0, 2.0, [PEACH; 4]);
                }
            }
            Key::Delete => draw(&self.art.erase, TEXT),
            Key::Left => draw(&self.art.left, TEXT),
            Key::Right => draw(&self.art.right, TEXT),
        }
    }

    fn draw_tweaks(&self, rows: &[Row]) {
        let text = self.text();
        let tweaks = self.selected_tweaks();
        let switch = |value: Option<bool>| match value {
            None => text.auto,
            Some(true) => text.on,
            Some(false) => text.off,
        };
        let rows = rows.iter().map(|row| match row {
            Row::Language => {
                let language = match tweaks.language {
                    None => text.auto,
                    Some(GameLanguage::Japanese) => Language::Japanese.label(),
                    Some(GameLanguage::English) => Language::English.label(),
                    Some(GameLanguage::French) => Language::French.label(),
                    Some(GameLanguage::German) => Language::German.label(),
                    Some(GameLanguage::Italian) => Language::Italian.label(),
                    Some(GameLanguage::Spanish) => Language::Spanish.label(),
                    // The font of the console may lack their own names.
                    Some(GameLanguage::Chinese) => text.chinese,
                    Some(GameLanguage::Korean) => text.korean,
                };
                (text.language, language.to_owned())
            }
            Row::Region => {
                let region = match tweaks.region {
                    None => text.auto,
                    Some(Region::Console) => text.region_console,
                    Some(Region::Japan) => text.japan,
                    Some(Region::Usa) => text.usa,
                    Some(Region::Europe) => text.europe,
                    Some(Region::Australia) => text.australia,
                    Some(Region::China) => text.china,
                    Some(Region::Korea) => text.korea,
                };
                (text.region, region.to_owned())
            }
            Row::DsiMode => {
                let mode = match tweaks.dsi_mode {
                    None => text.auto,
                    Some(DsiMode::Off) => text.off,
                    Some(DsiMode::Forced) => text.forced,
                };
                (text.dsi_mode, mode.to_owned())
            }
            Row::BoostCpu => (text.boost_cpu, switch(tweaks.boost_cpu).to_owned()),
            Row::BoostVram => (text.boost_vram, switch(tweaks.boost_vram).to_owned()),
            Row::CardReadDma => (text.card_read_dma, switch(tweaks.card_read_dma).to_owned()),
            Row::AsyncCardRead => {
                let read = match tweaks.async_card_read {
                    None => text.auto,
                    Some(AsyncRead::Off) => text.off,
                    Some(AsyncRead::Minimal) => text.minimal,
                    Some(AsyncRead::Full) => text.full,
                };
                (text.async_card_read, read.to_owned())
            }
            Row::SaveSlot => {
                let slot = tweaks.save_slot;
                let game = self.selected_game().map(shared_key).unwrap_or_default();
                let name = self.shared.names.get(&slots::key(&game, slot));
                (text.save_slot, self.slot_name(slot, name))
            }
            Row::Sync => (text.sync_game, String::new()),
            Row::Keys => {
                let usual = tweaks.keys == Default::default();
                let keys = if usual { text.auto } else { text.changed };
                (text.buttons, keys.to_owned())
            }
            Row::Widescreen => {
                let wide = if tweaks.widescreen { text.on } else { text.off };
                (text.widescreen, wide.to_owned())
            }
            Row::Cheats => {
                let count = tweaks.cheats.len();
                let none = text.off.to_owned();
                (
                    text.cheats,
                    if count > 0 { count.to_string() } else { none },
                )
            }
            Row::Reset => (text.tweaks_reset, String::new()),
        });
        self.draw_rows(&rows.collect::<Vec<_>>());
    }

    /// Cheats and their folders, with how many are on in each.
    fn draw_cheats(&self, list: &CheatList) {
        let text = self.text();
        let selected = self.selected_tweaks().cheats;
        let is_on = |cheat: &&cheats::Cheat| selected.contains(&cheat.id);
        for index in LIST.visible(list.len(), self.list.scroll, HINTS_TOP) {
            let (name, value) = match list.entry(index) {
                Some(CheatRow::Folder(folder)) => {
                    let on = folder.cheats.iter().filter(is_on).count();
                    (&folder.name, format!("{on} / {}", folder.cheats.len()))
                }
                Some(CheatRow::Cheat(cheat)) => {
                    let on = if is_on(&cheat) { text.on } else { text.off };
                    (&cheat.name, on.to_owned())
                }
                None => continue,
            };
            self.draw_choice(self.draw_row(index), ROW_MARGIN, name, &value);
        }
        self.draw_row_ring();
        self.draw_scroll_bar(&LIST, list.len(), self.list.scroll);
    }

    /// A row where the value matters more than the whole name.
    fn draw_choice(&self, (x, y): (f32, f32), margin: f32, name: &str, value: &str) {
        let right = ROW.0 - ROW_MARGIN;
        let room = right - margin - 14.0 - self.canvas.width(Font::Small, value);
        let name = &self.lines(Font::Body, name, room, 1)[0];
        let middle = y + ROW_MIDDLE;
        self.canvas
            .label(Font::Body, x + margin, middle, TEXT, Align::Left, name);
        self.canvas
            .label(Font::Small, x + right, middle, PEACH, Align::Right, value);
    }

    /// The save slots with their dates, and one to add another. A dot marks the one in use.
    fn draw_slots(&self, list: &SlotList) {
        const MARGIN: f32 = ROW_MARGIN + 18.0;
        let text = self.text();
        let chosen = self.selected_tweaks().save_slot;
        for index in LIST.visible(list.len(), self.list.scroll, HINTS_TOP) {
            let (x, y) = self.draw_row(index);
            let middle = y + ROW_MIDDLE;
            let Some(slot) = list.slots.get(index) else {
                // A plus sign.
                let (left, top) = (x + ROW_MARGIN - 1.0, (middle - 5.0).round());
                self.canvas.rect(left, top + 4.0, 10.0, 2.0, [PEACH; 4]);
                self.canvas.rect(left + 4.0, top, 2.0, 10.0, [PEACH; 4]);
                let (x, new) = (x + MARGIN, text.slot_new);
                self.canvas
                    .label(Font::Body, x, middle, PEACH, Align::Left, new);
                continue;
            };
            if slot.number == chosen {
                self.draw_dot(x + ROW_MARGIN, middle, [GOOD; 2]);
            }
            let value = match (slot.here, slot.there) {
                (Some(_), _) => self.date(slot.here),
                (None, Some(_)) => text.slot_there_only.to_owned(),
                (None, None) => text.slot_empty.to_owned(),
            };
            let name = self.slot_name(slot.number, slot.name.as_deref());
            self.draw_choice((x, y), MARGIN, &name, &value);
        }
        self.draw_row_ring();
        self.draw_scroll_bar(&LIST, list.len(), self.list.scroll);
    }

    /// Each button of the console, and the one it presses in the game.
    fn draw_keys(&self) {
        let text = self.text();
        let keys = self.selected_tweaks().keys;
        let name = |key: usize| match KEYS[key] {
            "UP" => text.up,
            "DOWN" => text.down,
            "LEFT" => text.left,
            "RIGHT" => text.right,
            key => key,
        };
        let mut rows: Vec<_> = (0..KEYS.len())
            .map(|key| (name(key), name(keys.get(key)).to_owned()))
            .collect();
        rows.push((text.buttons_reset, String::new()));
        self.draw_rows(&rows);
    }

    /// Settings with their values.
    fn draw_rows(&self, rows: &[(&str, String)]) {
        for index in LIST.visible(rows.len(), self.list.scroll, HINTS_TOP) {
            let (name, value) = &rows[index];
            let (x, y) = self.draw_row(index);
            let middle = y + ROW_MIDDLE;
            self.canvas
                .label(Font::Body, x + ROW_MARGIN, middle, TEXT, Align::Left, name);
            let room = ROW.0 - 3.0 * ROW_MARGIN - self.canvas.width(Font::Body, name);
            let value = &self.lines(Font::Small, value, room, 1)[0];
            let right = x + ROW.0 - ROW_MARGIN;
            self.canvas
                .label(Font::Small, right, middle, PEACH, Align::Right, value);
        }
        self.draw_row_ring();
        self.draw_scroll_bar(&LIST, rows.len(), self.list.scroll);
    }

    fn draw_folders(&self, browser: &Browser) {
        if browser.is_empty() {
            let text = self.text().no_folders;
            self.canvas
                .text(Font::Body, 160.0, 90.0, MUTED, Align::Center, text);
            return;
        }
        for index in LIST.visible(browser.len(), self.list.scroll, HINTS_TOP) {
            let (x, y) = self.draw_row(index);
            let middle = y + ROW_MIDDLE;
            let (left, top) = (x + ROW_MARGIN, (middle - 7.0).round());
            let [light, deep] = [PEACH.fade(0.9), ROSE.fade(0.9)];
            let name = if let Some(name) = browser.folders.get(index) {
                // A folder with its tab.
                self.canvas.rect(left, top, 8.0, 4.0, [light; 4]);
                self.canvas
                    .rect(left, top + 3.0, 18.0, 11.0, [light, light, deep, deep]);
                name
            } else {
                // A sheet with some lines.
                self.canvas
                    .rect(left + 3.0, top, 12.0, 14.0, [TEXT.fade(0.9); 4]);
                for line in [3.0, 6.0, 9.0] {
                    self.canvas
                        .rect(left + 5.0, top + line, 8.0, 1.0, [deep; 4]);
                }
                &browser.files[index - browser.folders.len()]
            };
            let name = &self.lines(Font::Body, name, ROW.0 - 56.0, 1)[0];
            self.canvas
                .label(Font::Body, x + 42.0, middle, TEXT, Align::Left, name);
        }
        self.draw_row_ring();
        self.draw_scroll_bar(&LIST, browser.len(), self.list.scroll);
    }

    fn draw_row(&self, index: usize) -> (f32, f32) {
        let (x, y) = LIST.position(index, self.list.scroll);
        let (x, y) = (x.round(), y.round());
        self.art.row.draw(self.canvas, x, y);
        (x, y)
    }

    fn draw_row_ring(&self) {
        if let Some((x, y)) = self.list.ring {
            self.art
                .row_ring
                .draw(self.canvas, x.round(), (y - self.list.scroll).round());
        }
    }

    /// Where the buttons go while L is held.
    fn moves(&self) -> Vec<Hint> {
        let text = self.text();
        let go = |key, label, to| Hint {
            key,
            label,
            action: Action::Go(to),
        };
        let mut moves = vec![
            go("UP", text.first, Direction::First),
            go("DOWN", text.last, Direction::Last),
            go("R", text.page_up, Direction::PageUp),
        ];
        if self.has_letters() {
            moves.insert(2, go("SIDES", text.letter, Direction::LetterAfter));
        }
        moves
    }

    /// What the buttons do now, and where that is written.
    fn hints(&self) -> Vec<(Hint, f32, f32)> {
        let text = self.text();
        let hint = |key, label, action| Hint { key, label, action };
        let sort = match self.config.sort {
            SortMode::Title => text.by_recent,
            _ => text.by_title,
        };
        let hints = match &self.view {
            _ if self.asking_sync.is_some() => vec![
                hint("A", text.synchronize, Action::Confirm),
                hint("X", text.carry_on, Action::X),
                hint("B", text.cancel, Action::Back),
            ],
            View::Games if self.has_more() => vec![
                hint("A", text.slot_pick, Action::Confirm),
                hint("X", text.synchronize, Action::X),
                hint("B", text.cheats, Action::Back),
            ],
            View::Games => vec![
                hint("A", text.play, Action::Confirm),
                hint("Y", sort, Action::Y),
                hint("X", text.settings, Action::X),
            ],
            View::Cheats(list) if list.can_update() => vec![
                hint("A", text.change, Action::Confirm),
                hint("Y", text.update, Action::Y),
                hint("B", text.back, Action::Back),
            ],
            View::Settings | View::Tweaks(_) | View::Keys | View::Cheats(_) | View::Cloud => vec![
                hint("A", text.change, Action::Confirm),
                hint("B", text.back, Action::Back),
                hint("START", text.quit, Action::Quit),
            ],
            View::Scan(_) => vec![hint("B", text.back, Action::Back)],
            View::Typing(_) => vec![
                hint("B", text.cancel, Action::Back),
                hint("Y", text.delete, Action::Y),
                hint("X", text.done, Action::X),
            ],
            View::Slots(list) => {
                let back = hint("B", text.back, Action::Back);
                match list.slots.get(self.list.selected) {
                    None => vec![hint("A", text.create, Action::Confirm), back],
                    Some(_) => {
                        let start = if list.playing {
                            text.play
                        } else {
                            text.use_slot
                        };
                        vec![
                            hint("A", start, Action::Confirm),
                            hint("X", text.rename, Action::X),
                            back,
                        ]
                    }
                }
            }
            View::Folders(browser) if browser.is_for_files() => {
                let is_file = browser.file(self.list.selected).is_some();
                let open = if is_file { text.use_slot } else { text.open };
                vec![
                    hint("A", open, Action::Confirm),
                    hint("B", text.back, Action::Back),
                    hint("X", text.auto, Action::X),
                ]
            }
            View::Folders(_) => vec![
                hint("A", text.open, Action::Confirm),
                hint("B", text.back, Action::Back),
                hint("X", text.use_folder, Action::X),
            ],
        };
        self.spread(hints, 0.0, Screen::Bottom.width())
    }

    /// Puts hints at the same distance from each other and from both sides.
    fn spread(&self, hints: Vec<Hint>, left: f32, right: f32) -> Vec<(Hint, f32, f32)> {
        let widths: Vec<_> = hints
            .iter()
            .map(|h| self.hint_width(h.key, h.label))
            .collect();
        let gap = (right - left - widths.iter().sum::<f32>()) / (hints.len() + 1) as f32;
        let mut x = left + gap;
        hints
            .into_iter()
            .zip(widths)
            .map(|(hint, width)| {
                let left = x;
                x += width + gap;
                (hint, left, left + width)
            })
            .collect()
    }

    fn draw_hints(&self) {
        // What scrolls behind them must not be read through them.
        let [above, below] = [Color::rgba(14, 28, 35, 246), Color::rgba(8, 18, 24, 252)];
        let height = HEIGHT - HINTS_TOP;
        self.canvas
            .rect(0.0, HINTS_TOP, 320.0, height, [above, above, below, below]);
        // Only the games have other buttons here while L is held.
        let is_lit = matches!(self.view, View::Games) && self.has_more();
        let (edge, height, light) = if is_lit {
            ([PEACH, ROSE, PEACH, ROSE], 2.0, LIT)
        } else {
            ([TEXT.fade(0.22); 4], 1.0, KEY_COLOR)
        };
        self.canvas.rect(0.0, HINTS_TOP, 320.0, height, edge);
        for (hint, left, _) in self.hints() {
            self.draw_hint_in(light, hint.key, hint.label, left, HINTS_MIDDLE);
        }
    }

    /// The symbol of a button, or of two. The others have their name written on them.
    fn symbol(key: &str) -> Option<&'static str> {
        Some(match key {
            "A" => "\u{E0A0}",
            "B" => "\u{E0A1}",
            "X" => "\u{E0A2}",
            "Y" => "\u{E0A3}",
            "UP" => "\u{E0B9}",
            "DOWN" => "\u{E0BA}",
            "LEFT" => "\u{E0BB}",
            "RIGHT" => "\u{E0BC}",
            "SIDES" => "\u{E0BB}\u{E0BC}",
            "L" => "\u{E0C0}",
            "R" => "\u{E0C1}",
            _ => return None,
        })
    }

    fn key_width(key: &str) -> f32 {
        match Self::symbol(key) {
            Some(symbol) => 17.0 * symbol.chars().count() as f32,
            None => 48.0,
        }
    }

    fn hint_width(&self, key: &str, label: &str) -> f32 {
        Self::key_width(key) + 6.0 + self.canvas.width(Font::Body, label)
    }

    fn draw_hint(&self, key: &str, label: &str, x: f32, middle: f32) {
        self.draw_hint_in(KEY_COLOR, key, label, x, middle);
    }

    fn draw_hint_in(&self, light: Color, key: &str, label: &str, x: f32, middle: f32) {
        let x = x.round();
        let x = x + self.draw_button(light, key, x, middle) + 6.0;
        self.canvas
            .label(Font::Body, x, middle, TEXT, Align::Left, label);
    }

    /// Returns its width.
    fn draw_button(&self, light: Color, key: &str, x: f32, middle: f32) -> f32 {
        let width = Self::key_width(key);
        let x = x.round();
        if let Some(symbol) = Self::symbol(key) {
            let y = middle - Font::Keys.middle();
            self.canvas
                .text(Font::Keys, x, y, light, Align::Left, symbol);
        } else {
            let height = 16.0;
            let y = (middle - height / 2.0).round();
            self.canvas
                .stencil(&self.art.wide_key, x, y, (width, height), [light; 2]);
            let ink = Color::rgb(22, 36, 44);
            let (x, y) = (x + width / 2.0, y + height / 2.0 - Font::Small.middle());
            self.canvas.text(Font::Small, x, y, ink, Align::Center, key);
        }
        width
    }

    /// Shows the games as they are found.
    fn draw_loading(&self, found: &[String], done: usize, total: usize) {
        let text = self.text();
        self.canvas.frame(|| {
            self.canvas.select(Screen::Top);
            self.art
                .backdrop(self.canvas, Screen::Top, self.time(), self.glow_color());
            self.draw_header("Conchiglia");
            self.art.panel.draw(self.canvas, 14.0, 42.0);
            self.canvas
                .text(Font::Title, 200.0, 88.0, TEXT, Align::Center, text.reading);
            let part = done as f32 / total.max(1) as f32;
            self.art
                .progress(self.canvas, 200.0 - BAR.0 / 2.0, 132.0, part);
            let count = format!("{done} / {total}");
            self.canvas
                .text(Font::Body, 200.0, 152.0, MUTED, Align::Center, &count);

            self.canvas.select(Screen::Bottom);
            self.art
                .backdrop(self.canvas, Screen::Bottom, self.time(), self.glow_color());
            let page = GAMES.columns * GAMES.visible_rows;
            let first = found.len().saturating_sub(1) / page * page;
            for (cell, key) in found[first..].iter().enumerate() {
                let (x, y) = GAMES.position(cell, 0.0);
                self.draw_tile(key, x, y);
            }
        });
    }

    fn lines(&self, font: Font, text: &str, width: f32, max: usize) -> Lines {
        let key = (font, text.to_owned(), width as u32 * 16 + max as u32);
        if let Some(lines) = self.wrapped.borrow().get(&key) {
            return lines.clone();
        }
        let lines = Rc::new(wrap(text, width, max, |t| self.canvas.width(font, t)));
        let mut wrapped = self.wrapped.borrow_mut();
        if wrapped.len() > 100 {
            wrapped.clear();
        }
        wrapped.insert(key, lines.clone());
        lines
    }

    /// Returns where the next line would be.
    #[expect(clippy::too_many_arguments, reason = "they all are plain values")]
    fn paragraph(
        &self,
        font: Font,
        x: f32,
        mut y: f32,
        width: f32,
        max: usize,
        color: Color,
        text: &str,
    ) -> f32 {
        for line in self.lines(font, text, width, max).iter() {
            self.canvas.text(font, x, y, color, Align::Left, line);
            y += font.line();
        }
        y
    }
}

fn console_language() -> Language {
    use cfgu::Language as Console;
    match cfgu::Cfgu::new().and_then(|c| c.language()) {
        Ok(Console::Italian) => Language::Italian,
        Ok(Console::French) => Language::French,
        Ok(Console::German) => Language::German,
        Ok(Console::Spanish) => Language::Spanish,
        _ => Language::English,
    }
}

/// A path relative to the root of the card, as shown to the user.
fn shown(folder: &Path) -> String {
    format!("SD:/{}", folder.display())
}
