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
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant, SystemTime};

use ctru::applets::swkbd::{Button, ButtonConfig, Kind, SoftwareKeyboard};
use ctru::services::ac::{Ac, NetworkStatus};
use ctru::services::am::Am;
use ctru::services::apt::{Apt, Chainloader};
use ctru::services::cfgu;
use ctru::services::fs::MediaType;
use ctru::services::gfx::Gfx;
use ctru::services::hid::Hid;
use ctru::services::soc::Soc;

use conchiglia_3ds::bootstrap::{self, Package, Title};
use conchiglia_3ds::browser::{Browser, on_card};
use conchiglia_3ds::cheats::{self, Cheats, Entry, WriteError};
use conchiglia_3ds::cloud;
use conchiglia_3ds::compat::{Compat, Table};
use conchiglia_3ds::config::{self, Config, cloud_file, index_file, stats_file};
use conchiglia_3ds::grid::Grid;
use conchiglia_3ds::homebrew;
use conchiglia_3ds::http::Http;
use conchiglia_3ds::library::Library;
use conchiglia_3ds::qr;
use conchiglia_3ds::text::{self, LANGUAGES, Text, fill, wrap};
use conchiglia_3ds::tweaks::{
    self, AllTweaks, AsyncRead, DsiMode, GameLanguage, KEYS, Region, Row, Tweaks,
};
use conchiglia_3ds::widescreen::{self, Outcome};
use conchiglia_core::cloud::sync::{self, Item, State};
use conchiglia_core::cloud::{Account, Client, Error};
use conchiglia_core::index::Index;
use conchiglia_core::library::{Game, SortMode, unix_seconds};
use conchiglia_core::nds::Language;
use conchiglia_core::store::{self, Stats};

use art::{Art, BAR, COVER, CoverReader, DIALOG, PANEL, ROW, TILE};
use audio::{Player, Sound};
use camera::{Camera, CodeReader};
use draw::{
    Align, Canvas, Color, Font, GOOD, HEIGHT, MUTED, PEACH, ROSE, Screen, TEXT, Texture, WARN,
};
use input::{Action, Input};
use short_name::short_name;

const ROOT: &str = "sdmc:/";
/// Where the hints begin on the lower screen.
const HINTS_TOP: f32 = 207.0;

const GAMES: Grid = Grid {
    columns: 6,
    visible_rows: 4,
    origin: (15.0, 7.0),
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
/// How long X must be held to delete a game.
const DELETE_FRAMES: u32 = 90;
/// Where the hints begin in the window that asks about it.
const DELETE_HINTS: f32 = 162.0;

pub fn run() {
    let apt = Apt::new().expect("APT");
    let mut hid = Hid::new().expect("HID");
    let gfx = Gfx::new().expect("GFX");
    let canvas = Canvas::new(&gfx);
    let mut app = App::new(&apt, &gfx, &canvas, PathBuf::from(ROOT));
    app.open_library();
    // What was played since the last time, and what other devices have sent.
    app.sync_all(false);

    let mut input = Input::default();
    while apt.main_loop() {
        if let Some(action) = input.read(&mut hid) {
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
    /// Also shown before anything else, when no folder has been chosen.
    Folders(Browser),
    Games,
    Settings,
    /// Those of the selected game.
    Tweaks(Vec<Row>),
    /// What its buttons do.
    Keys,
    Cheats(CheatList),
    /// Sharing the saves.
    Cloud,
    /// Reading the QR code that sets that up.
    Scan(Scan),
}

struct Scan {
    camera: Camera,
    reader: CodeReader,
    /// What the camera sees.
    seen: Option<Texture>,
    /// The last code was not ours.
    wrong: bool,
}

/// The cheats of the selected game.
struct CheatList {
    cheats: Cheats,
    /// The open folder, by its place in the list.
    folder: Option<usize>,
}

impl CheatList {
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
}

enum CheatRow<'a> {
    Folder(&'a cheats::Folder),
    Cheat(&'a cheats::Cheat),
}

#[derive(Clone, Copy)]
enum Setting {
    Folder,
    Language,
    Sounds,
    Homebrew,
    Cloud,
    Reload,
}

/// The rows of [`View::Settings`].
const SETTINGS: [Setting; 6] = [
    Setting::Folder,
    Setting::Language,
    Setting::Sounds,
    Setting::Homebrew,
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
    User,
    Token,
}

const CLOUD_ROWS: [CloudRow; 6] = [
    CloudRow::Enabled,
    CloudRow::Scan,
    CloudRow::Now,
    CloudRow::Server,
    CloudRow::User,
    CloudRow::Token,
];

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
    gfx: &'a Gfx,
    canvas: &'a Canvas<'a>,
    art: Art,
    player: Option<Player>,
    root: PathBuf,
    config: Config,
    console_language: Language,
    stats: Stats,
    tweaks: AllTweaks,
    library: Library,
    view: View,
    games: Place,
    list: Place,
    /// The game about to be deleted, and for how many frames that has been
    /// confirmed. Any other game may be selected only after answering.
    deleting: Option<u32>,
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
    /// Frames since the selected game changed.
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
    fn new(apt: &'a Apt, gfx: &'a Gfx, canvas: &'a Canvas<'a>, root: PathBuf) -> Self {
        // A restart that was never carried out must not start a game later.
        // And DS cartridges must have their usual picture again.
        let message = config::adopt(&root)
            .and_then(|()| bootstrap::forget_restart(&root))
            .and(widescreen::restore(&root))
            .err()
            .map(|e| e.to_string());
        Self {
            apt,
            gfx,
            canvas,
            art: Art::paint(),
            player: Player::new(),
            config: Config::load(&root),
            console_language: console_language(),
            stats: store::load(&stats_file(&root)),
            tweaks: AllTweaks::load(&root),
            library: Library::default(),
            view: View::Games,
            games: Place::default(),
            list: Place::default(),
            deleting: None,
            asking_install: false,
            working: None,
            cloud_down: false,
            message,
            cover: None,
            covers: CoverReader::new(root.clone()),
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
            View::Cloud => (&LIST, CLOUD_ROWS.len()),
            View::Scan(_) => (&LIST, 0),
            View::Folders(browser) => (&LIST, browser.folders.len()),
        }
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
            let on_cancel = |x, y| y >= DELETE_HINTS && x < self.delete_hold_left();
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
        if self.asking_install {
            // A is ignored, as when deleting.
            let tapped_right = |x, y| y >= DELETE_HINTS && x >= self.install_left();
            let tapped_left = |x, y| y >= DELETE_HINTS && x < self.install_left();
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
        let (grid, len) = self.cells();
        match action {
            Action::Quit => return Flow::Quit,
            Action::Go(direction) => {
                let place = self.place();
                let to = grid.step(place.selected, len, direction);
                self.select(to);
            }
            Action::Drag(by) => self.place().drag(grid, len, by),
            Action::Fling(speed) => self.place().speed = speed,
            Action::Tap(x, y) if y >= HINTS_TOP => {
                let tapped = self
                    .hints()
                    .into_iter()
                    .find(|(_, left, right)| (*left..*right).contains(&x));
                if let Some((hint, ..)) = tapped {
                    return self.act(hint.action);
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
        if matches!(self.view, View::Games) {
            self.still = 0;
        }
        self.play(Sound::Move);
    }

    fn press(&mut self, action: Action) -> Flow {
        match (&self.view, action) {
            (View::Games, Action::Confirm) => return self.launch(),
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
            (View::Cheats(_), Action::Back) => {
                self.play(Sound::Close);
                if let View::Cheats(list) = &mut self.view
                    && let Some(folder) = list.folder.take()
                {
                    self.list = Place::default();
                    self.select_at_once(folder);
                } else {
                    self.show_tweaks(Some(Row::Cheats));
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
        let (label, now) = match CLOUD_ROWS[self.list.selected] {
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
            CloudRow::Server => (text.cloud_server, account.server.clone()),
            CloudRow::User => (text.cloud_user, account.user.clone()),
            CloudRow::Token => (text.cloud_token, account.token.clone()),
        };
        self.play(Sound::Open);
        let Some(typed) = self.type_text(label, now) else {
            return;
        };
        let account = &mut self.config.cloud;
        match CLOUD_ROWS[self.list.selected] {
            CloudRow::Server => account.server = typed,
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

    /// Asks for a line of text with the keyboard of the console. `None` if the user
    /// changes their mind.
    fn type_text(&self, label: &str, now: String) -> Option<String> {
        let mut keyboard = SoftwareKeyboard::new(Kind::Qwerty, ButtonConfig::LeftRight);
        keyboard.set_max_text_len(120);
        keyboard.set_hint_text(Some(label));
        keyboard.set_initial_text(Some(now.into()));
        match keyboard.launch(self.apt, self.gfx) {
            Ok((typed, Button::Right)) => Some(typed.trim().to_owned()),
            _ => None,
        }
    }

    /// Shares the saves of all the games. Without `asked`, only what matters is said.
    fn sync_all(&mut self, asked: bool) {
        if !self.config.cloud.is_ready() || self.library.games.is_empty() {
            return;
        }
        let games = self.library.games.iter();
        let items = games.flat_map(|g| cloud::items(g, &self.tweaks, &self.stats));
        match self.sync(items.collect()) {
            Ok(message) => {
                let same = self.text().cloud_same;
                if asked || message.is_some() {
                    // Not over a problem that is already there.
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

    /// Shares some saves, and tells what has changed or what went wrong.
    fn sync(&mut self, items: Vec<Item>) -> Result<Option<String>, String> {
        let text = self.text();
        self.show_work(text.cloud_working, 0.0);
        let result = self.exchange(items);
        self.working = None;
        self.cloud_down = result.is_err();
        result.map_err(|problem| fill(text.cloud_failed, problem))
    }

    fn exchange(&mut self, items: Vec<Item>) -> Result<Option<String>, String> {
        let text = self.text();
        // Nothing else tells quickly that there is no connection.
        let status = Ac::new().and_then(|ac| ac.wifi_status());
        if matches!(status, Ok(NetworkStatus::None | NetworkStatus::Idle)) {
            return Err(text.cloud_offline.to_owned());
        }
        let _soc = Soc::new().map_err(|e| fill(text.cloud_unreachable, e))?;
        let awake = system::Awake::new();
        let client = Client::new(&self.config.cloud, Http::new(net::open));
        let file = cloud_file(&self.root);
        let before: State = store::load(&file);
        let mut state = before.clone();
        let mut drawn: Option<Instant> = None;
        let report = sync::sync(&client, &mut state, items, |done, total| {
            if drawn.is_none_or(|d| d.elapsed() > Duration::from_millis(40)) {
                let part = done as f32 / total.max(1) as f32;
                self.show_work(text.cloud_working, part);
                drawn = Some(Instant::now());
            }
            !system::wants_to_stop()
        });
        // Without it, the next time there only is more to compare.
        if state != before {
            let _ = store::save(&file, &state);
        }
        drop(awake);

        for game in &mut self.library.games {
            let folder = game.path.parent();
            let near = |save: &PathBuf| {
                save.file_stem() == game.path.file_stem()
                    && (save.parent() == folder || save.parent().and_then(Path::parent) == folder)
            };
            if report.downloaded.iter().any(near) {
                game.refresh_saves();
            }
        }
        if let Some(error) = &report.error {
            return Err(match error {
                // Not a reason to stop a game from starting.
                Error::Full => return Ok(Some(text.cloud_full.to_owned())),
                Error::Unreachable(error) => fill(text.cloud_unreachable, error),
                Error::Failed(status) => fill(text.cloud_unreachable, status),
                Error::Denied => text.cloud_denied.to_owned(),
                Error::Untrusted => text.cloud_untrusted.to_owned(),
            });
        }
        if let Some((path, error)) = report.failed.first() {
            let name = path.file_name().unwrap_or_default();
            return Err(format!("{}: {error}", name.to_string_lossy()));
        }
        if report.stopped {
            return Err(text.cloud_stopped.to_owned());
        }
        let (sent, received) = (report.uploaded, report.downloaded.len());
        if sent + received == 0 {
            return Ok(None);
        }
        let mut message = fill(&fill(text.cloud_done, sent), received);
        if !report.replaced.is_empty() {
            let kept = fill(text.cloud_replaced, report.replaced.len());
            message = format!("{message} {kept}");
        }
        Ok(Some(message))
    }

    /// Gets the last save of the selected game before it starts. Returns false if
    /// that fails, once: the user may then start it all the same.
    fn sync_selected(&mut self) -> bool {
        let Some(game) = self.library.games.get(self.games.selected) else {
            return true;
        };
        if !self.config.cloud.is_ready() || self.cloud_down {
            return true;
        }
        let items = cloud::items(game, &self.tweaks, &self.stats);
        if items.is_empty() {
            return true;
        }
        if let Err(problem) = self.sync(items) {
            let anyway = self.text().cloud_anyway;
            self.complain(format!("{problem} {anyway}"));
            return false;
        }
        true
    }

    /// The settings of the selected game.
    fn selected_tweaks(&self) -> Tweaks {
        let game = self.library.games.get(self.games.selected);
        game.map(|g| self.tweaks.get(&g.key())).unwrap_or_default()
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

    fn open_cheats(&mut self) {
        let text = self.text();
        let Some(game) = self.library.games.get(self.games.selected) else {
            return;
        };
        let Some(database) = cheats::database(&self.root) else {
            return self.complain(text.cheats_missing.to_owned());
        };
        match Cheats::load(&database, &game.path) {
            Ok(Some(cheats)) if !cheats.entries.is_empty() => {
                self.play(Sound::Open);
                let folder = None;
                self.show(View::Cheats(CheatList { cheats, folder }));
            }
            Ok(_) => self.complain(text.cheats_none.to_owned()),
            Err(error) => self.complain(fill(text.cheats_failed, error)),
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
            Row::Cheats => return self.open_cheats(),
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
        if let Err(error) = self.tweaks.save(&self.root) {
            self.complain(fill(self.text().not_saved, error));
        }
    }

    /// Deletes the selected game once that has been confirmed for long enough.
    fn hold(&mut self, input: &mut Input) {
        let Some(held) = self.deleting else {
            return;
        };
        let on_delete = |(x, y)| y >= DELETE_HINTS && x >= self.delete_hold_left();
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

    fn launch(&mut self) -> Flow {
        if !self.sync_selected() {
            return Flow::Stay;
        }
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
        let now = unix_seconds(SystemTime::now());
        let key = self.library.games[selected].key();
        self.stats.record(&key, now, Duration::ZERO);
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
        // The database may have been removed since they were chosen.
        let Some(database) = cheats::database(&self.root) else {
            return Err(text.cheats_missing.to_owned());
        };
        let found = Cheats::load(&database, &game.path);
        let found = found.map_err(|e| fill(text.cheats_failed, e))?;
        let codes = found.map_or_else(Vec::new, |c| c.codes(&tweaks.cheats));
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
        let usual = self.tweaks.get(&game.key()).save_slot == 0;
        let has_save = usual && game.save.as_ref().is_some_and(|s| s.size >= LARGE);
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
            Ok(()) => self.launch(),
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
            View::Cloud | View::Scan(_) => text.cloud,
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
                let roms = fill(text.roms_here, browser.roms);
                let color = if browser.roms > 0 { GOOD } else { MUTED };
                y = self.paragraph(Font::Body, x + 22.0, y, width, 1, color, &roms) + 10.0;
                self.paragraph(Font::Body, x + 22.0, y, width, 3, MUTED, text.folder_help);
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
        if matches!(self.view, View::Games) && !self.library.games.is_empty() {
            let count = format!("{} / {}", self.games.selected + 1, self.library.games.len());
            self.canvas
                .text(Font::Small, 200.0, 220.0, MUTED, Align::Center, &count);
            self.draw_hint("B", text.tweaks, 18.0, 219.0);
            let left = 382.0 - self.hint_width("SELECT", text.delete);
            self.draw_hint("SELECT", text.delete, left, 219.0);
        }
    }

    fn draw_header(&self, title: &str) {
        self.canvas
            .stencil(&self.art.dot, 18.0, 17.0, (8.0, 8.0), [PEACH, ROSE]);
        self.canvas
            .text(Font::Body, 32.0, 12.0, TEXT, Align::Left, title);
        // The clock of the console already is in local time.
        let minutes = unix_seconds(SystemTime::now()) / 60;
        let clock = format!("{:02}:{:02}", minutes / 60 % 24, minutes % 60);
        self.canvas
            .text(Font::Body, 382.0, 12.0, TEXT, Align::Right, &clock);
    }

    fn draw_game(&self, game: &Game, x: f32, y: f32) {
        let text = self.text();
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

        let language = self.language();
        let left = x + COVER + 40.0;
        let width = x + PANEL.0 - 16.0 - left;
        let title = game.title(language);
        let publisher = game.info.publisher(language).unwrap_or_default();
        // Long titles get smaller letters rather than being cut.
        let large = self.lines(Font::Title, &title, width, 4);
        let font = if large.len() > 3 {
            Font::Body
        } else {
            Font::Title
        };
        let height = self.lines(font, &title, width, 3).len() as f32 * font.line() + 66.0;
        let mut y = y + ((PANEL.1 - height) / 2.0).max(12.0);
        y = self.paragraph(font, left, y, width, 3, TEXT, &title) + 3.0;
        y = self.paragraph(Font::Body, left, y, width, 1, MUTED, &publisher) + 9.0;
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
        self.canvas
            .stencil(&self.art.dot, left, y + 3.0, (8.0, 8.0), [color; 2]);
        self.canvas
            .text(Font::Small, left + 13.0, y, color, Align::Left, save);
    }

    fn draw_bottom(&self) {
        match &self.view {
            View::Games => self.draw_grid(),
            View::Settings => self.draw_settings(),
            View::Tweaks(rows) => self.draw_tweaks(rows),
            View::Keys => self.draw_keys(),
            View::Cheats(list) => self.draw_cheats(list),
            View::Cloud => self.draw_cloud(),
            View::Scan(scan) => self.draw_scan(scan),
            View::Folders(browser) => self.draw_folders(browser),
        }
        self.draw_hints();
        if let Some(held) = self.deleting {
            self.draw_deletion(held);
        }
        if self.asking_install || self.working.is_some() {
            self.draw_work();
        }
        if let Some(message) = &self.message {
            let shade = Color::rgba(6, 14, 18, 170);
            self.canvas.rect(0.0, 0.0, 320.0, HEIGHT, [shade; 4]);
            let (x, y) = (16.0, 40.0);
            self.art.dialog.draw(self.canvas, x, y);
            self.canvas
                .stencil(&self.art.dot, x + 18.0, y + 23.0, (8.0, 8.0), [WARN; 2]);
            self.paragraph(
                Font::Body,
                x + 36.0,
                y + 18.0,
                DIALOG.0 - 54.0,
                5,
                TEXT,
                message,
            );
            let width = self.hint_width("A", self.text().close);
            let (x, y) = (160.0 - width / 2.0, y + DIALOG.1 - 28.0);
            self.draw_hint("A", self.text().close, x, y);
        }
    }

    /// Where the hint to delete begins, after the one to cancel.
    fn install_left(&self) -> f32 {
        304.0 - 16.0 - self.hint_width("X", self.text().install)
    }

    fn draw_work(&self) {
        let text = self.text();
        let shade = Color::rgba(6, 14, 18, 170);
        self.canvas.rect(0.0, 0.0, 320.0, HEIGHT, [shade; 4]);
        let (x, y) = (16.0, 40.0);
        self.art.dialog.draw(self.canvas, x, y);
        let (left, width) = (x + 18.0, DIALOG.0 - 36.0);
        let top = y + 16.0;
        match self.working {
            None => {
                let line =
                    self.paragraph(Font::Body, left, top, width, 1, TEXT, text.install_ask) + 6.0;
                self.paragraph(Font::Small, left, line, width, 4, MUTED, text.install_why);
                self.draw_hint("B", text.cancel, x + 16.0, DELETE_HINTS + 4.0);
                self.draw_hint("X", text.install, self.install_left(), DELETE_HINTS + 4.0);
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
        let (x, y) = (16.0 + 18.0, 40.0 + DIALOG.1 - 38.0);
        let bar = |width, color| {
            self.canvas
                .stencil(&self.art.bar, x, y, (width, height), [color; 2]);
        };
        bar(width, TEXT.fade(0.16));
        if done > 0.0 {
            bar(height.max(width * done.min(1.0)), color);
        }
    }

    fn delete_hold_left(&self) -> f32 {
        304.0 - 16.0 - self.hint_width("X", self.text().delete_hold)
    }

    fn draw_deletion(&self, held: u32) {
        let Some(game) = self.library.games.get(self.games.selected) else {
            return;
        };
        let text = self.text();
        let shade = Color::rgba(6, 14, 18, 170);
        self.canvas.rect(0.0, 0.0, 320.0, HEIGHT, [shade; 4]);
        let (x, y) = (16.0, 40.0);
        self.art.dialog.draw(self.canvas, x, y);
        self.canvas
            .stencil(&self.art.dot, x + 18.0, y + 19.0, (8.0, 8.0), [WARN; 2]);
        let (left, width) = (x + 36.0, DIALOG.0 - 54.0);
        let mut line = y + 14.0;
        line = self.paragraph(Font::Body, left, line, width, 1, WARN, text.delete_ask) + 2.0;
        let title = game.title(self.language());
        line = self.paragraph(Font::Body, left, line, width, 2, TEXT, &title) + 4.0;
        let frees = fill(text.delete_frees, game.size.div_ceil(1 << 20));
        line = self.paragraph(Font::Small, left, line, width, 1, MUTED, &frees);
        if game.save.is_some() {
            self.paragraph(Font::Small, left, line, width, 1, GOOD, text.delete_keeps);
        }

        // Fills up while it is held.
        self.draw_bar(held as f32 / DELETE_FRAMES as f32, WARN);
        self.draw_hint("B", text.cancel, x + 16.0, DELETE_HINTS + 4.0);
        let left = self.delete_hold_left();
        self.draw_hint("X", text.delete_hold, left, DELETE_HINTS + 4.0);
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
            CloudRow::Server => (text.cloud_server, account.server.clone()),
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
            Row::SaveSlot => (text.save_slot, tweaks.save_slot.to_string()),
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
            let (x, y) = self.draw_row(index);
            let room = ROW.0 - 42.0 - self.canvas.width(Font::Small, &value);
            let name = &self.lines(Font::Body, name, room, 1)[0];
            self.canvas
                .text(Font::Body, x + 14.0, y + 8.0, TEXT, Align::Left, name);
            let right = x + ROW.0 - 14.0;
            self.canvas
                .text(Font::Small, right, y + 10.0, PEACH, Align::Right, &value);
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
            self.canvas
                .text(Font::Body, x + 14.0, y + 8.0, TEXT, Align::Left, name);
            let room = ROW.0 - 42.0 - self.canvas.width(Font::Body, name);
            let value = &self.lines(Font::Small, value, room, 1)[0];
            let right = x + ROW.0 - 14.0;
            self.canvas
                .text(Font::Small, right, y + 10.0, PEACH, Align::Right, value);
        }
        self.draw_row_ring();
        self.draw_scroll_bar(&LIST, rows.len(), self.list.scroll);
    }

    fn draw_folders(&self, browser: &Browser) {
        if browser.folders.is_empty() {
            let text = self.text().no_folders;
            self.canvas
                .text(Font::Body, 160.0, 90.0, MUTED, Align::Center, text);
            return;
        }
        for index in LIST.visible(browser.folders.len(), self.list.scroll, HINTS_TOP) {
            let (x, y) = self.draw_row(index);
            // A folder with its tab.
            let (left, top) = (x + 14.0, y + 11.0);
            let [light, deep] = [PEACH.fade(0.9), ROSE.fade(0.9)];
            self.canvas.rect(left, top, 8.0, 4.0, [light; 4]);
            self.canvas
                .rect(left, top + 3.0, 18.0, 11.0, [light, light, deep, deep]);
            let name = &self.lines(Font::Body, &browser.folders[index], ROW.0 - 56.0, 1)[0];
            self.canvas
                .text(Font::Body, x + 42.0, y + 8.0, TEXT, Align::Left, name);
        }
        self.draw_row_ring();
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

    /// What the buttons do now, and where that is written.
    fn hints(&self) -> Vec<(Hint, f32, f32)> {
        let text = self.text();
        let hint = |key, label, action| Hint { key, label, action };
        let sort = match self.config.sort {
            SortMode::Title => text.by_recent,
            _ => text.by_title,
        };
        let hints = match &self.view {
            View::Games => vec![
                hint("A", text.play, Action::Confirm),
                hint("Y", sort, Action::Y),
                hint("X", text.settings, Action::X),
            ],
            View::Settings | View::Tweaks(_) | View::Keys | View::Cheats(_) | View::Cloud => vec![
                hint("A", text.change, Action::Confirm),
                hint("B", text.back, Action::Back),
                hint("START", text.quit, Action::Quit),
            ],
            View::Scan(_) => vec![hint("B", text.back, Action::Back)],
            View::Folders(_) => vec![
                hint("A", text.open, Action::Confirm),
                hint("B", text.back, Action::Back),
                hint("X", text.use_folder, Action::X),
            ],
        };
        let widths: Vec<_> = hints
            .iter()
            .map(|h| self.hint_width(h.key, h.label))
            .collect();
        let gap = (320.0 - widths.iter().sum::<f32>()) / (hints.len() + 1) as f32;
        let mut x = gap;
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
        let [above, below] = [Color::rgba(14, 28, 35, 205), Color::rgba(8, 18, 24, 235)];
        let height = HEIGHT - HINTS_TOP;
        self.canvas
            .rect(0.0, HINTS_TOP, 320.0, height, [above, above, below, below]);
        let edge = TEXT.fade(0.22);
        self.canvas.rect(0.0, HINTS_TOP, 320.0, 1.0, [edge; 4]);
        for (hint, left, _) in self.hints() {
            self.draw_hint(hint.key, hint.label, left, HINTS_TOP + 9.0);
        }
    }

    /// The symbol of a round button. The others have their name written on them.
    fn symbol(key: &str) -> Option<&'static str> {
        Some(match key {
            "A" => "\u{E0A0}",
            "B" => "\u{E0A1}",
            "X" => "\u{E0A2}",
            "Y" => "\u{E0A3}",
            _ => return None,
        })
    }

    fn key_width(key: &str) -> f32 {
        if Self::symbol(key).is_some() {
            17.0
        } else {
            48.0
        }
    }

    fn hint_width(&self, key: &str, label: &str) -> f32 {
        Self::key_width(key) + 6.0 + self.canvas.width(Font::Body, label)
    }

    fn draw_hint(&self, key: &str, label: &str, x: f32, y: f32) {
        let width = Self::key_width(key);
        let x = x.round();
        let light = TEXT.fade(0.92);
        if let Some(symbol) = Self::symbol(key) {
            self.canvas
                .text(Font::Keys, x, y, light, Align::Left, symbol);
        } else {
            self.canvas
                .stencil(&self.art.wide_key, x, y, (width, 16.0), [light; 2]);
            let ink = Color::rgb(22, 36, 44);
            self.canvas.text(
                Font::Small,
                x + width / 2.0,
                y + 1.0,
                ink,
                Align::Center,
                key,
            );
        }
        self.canvas.text(
            Font::Body,
            x + width + 6.0,
            y - 1.0,
            TEXT,
            Align::Left,
            label,
        );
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
