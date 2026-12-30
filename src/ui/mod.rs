//! The interface. The games are on the lower screen, where they can be touched,
//! and what is selected is presented on the upper one.

mod art;
mod audio;
mod camera;
mod covers;
mod draw;
mod hints;
mod input;
mod lower;
mod net;
mod place;
mod settings;
mod short_name;
mod system;
mod titles;
mod tools;
mod updates;
mod upper;
mod vault;

use std::cell::RefCell;
use std::collections::HashMap;
use std::fmt::Display;
use std::fs;
use std::io;
use std::net::{SocketAddr, TcpStream};
use std::ops::Range;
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
use conchiglia_3ds::cheats::{self, Cheats, Entry, Source, Trigger, WriteError};
use conchiglia_3ds::cloud::Shared;
use conchiglia_3ds::compat::{Compat, Table};
use conchiglia_3ds::config::{
    self, Config, GbaStart, copies_folder, index_file, keys_file, playing_file, stats_file,
};
use conchiglia_3ds::consoles::{self, CONSOLES};
use conchiglia_3ds::gba::{self, Button, Presence};
use conchiglia_3ds::gba_title::Prints;
use conchiglia_3ds::gba_titles::{self, Titles};
use conchiglia_3ds::grid::{Direction, Grid};
use conchiglia_3ds::homebrew;
use conchiglia_3ds::http::Http;
use conchiglia_3ds::keyboard::{self, Key, Keyboard, Page};
use conchiglia_3ds::library::Library;
use conchiglia_3ds::qr;
use conchiglia_3ds::text::{self, LANGUAGES, Text, fill, fold, wrap};
use conchiglia_3ds::tls::Distrust;
use conchiglia_3ds::tweaks::{self, AllTweaks, KEYS, Part, Row, Tweaks};
use conchiglia_3ds::update::{self, Form};
use conchiglia_3ds::widescreen::{self, Outcome};
use conchiglia_core::cloud::sync::{self, Difference, Item, Local, Report, State};
use conchiglia_core::cloud::{Account, Cheats as Answer, Client, Error};
use conchiglia_core::index::Index;
use conchiglia_core::keys::{self, Keys, Unread};
use conchiglia_core::library::{Game, SortMode, unix_seconds};
use conchiglia_core::nds::{Console, Language};
use conchiglia_core::playing::{self, Held};
use conchiglia_core::slots::{self, Names, Place as SavePlace, Slot, Slots};
use conchiglia_core::store::{self, Stats};

use art::{Answer as CoverAnswer, Art, CoverReader, DIALOG, ROW, TILE};
use audio::{Player, Sound};
use camera::{Camera, CodeReader};
use draw::{Align, Canvas, Color, Font, GOOD, HEIGHT, MUTED, Screen, TEXT, Texture, WARN};
use input::{Action, Input};
use place::Place;
use settings::{Choice, Section, Setting};
use short_name::short_name;
use system::Battery;
use titles::Maker;
use tools::Tool;
use updates::Offer;

const ROOT: &str = "sdmc:/";
/// Where the hints begin on the lower screen.
const HINTS_TOP: f32 = 207.0;
/// From the top of a row.
const ROW_MIDDLE: f32 = 16.5;
/// From the side of a row to what is in it.
const ROW_MARGIN: f32 = 14.0;

/// The games, on pages beside each other.
const GAMES: Grid = Grid {
    columns: 6,
    visible_rows: 4,
    origin: (14.0, 32.0),
    cell: TILE,
    gap: 2.0,
    pages: Some(268.0),
};
/// The same when one page is enough: in the middle.
const GAMES_ALONE: Grid = Grid {
    origin: (35.0, GAMES.origin.1),
    ..GAMES
};
const LIST: Grid = Grid {
    columns: 1,
    visible_rows: 5,
    origin: (12.0, 9.0),
    cell: ROW,
    gap: 5.0,
    pages: None,
};
/// The settings, on large tiles or on rows with room for two lines.
const TILES: Grid = Grid {
    columns: 2,
    visible_rows: 3,
    origin: (12.0, 9.0),
    cell: (145.0, 60.0),
    gap: 6.0,
    pages: None,
};
const ROWS: Grid = Grid {
    columns: 1,
    visible_rows: 4,
    cell: (296.0, 44.0),
    ..TILES
};
/// What the buttons do.
const BUTTONS: Grid = Grid {
    columns: 3,
    visible_rows: 4,
    cell: (95.0, 44.0),
    gap: 5.0,
    ..TILES
};
/// Where the windows are.
const DIALOG_AT: (f32, f32) = (16.0, 36.0);
/// How long X must be held to delete a game or a save.
const DELETE_FRAMES: u32 = 90;
/// How long to wait for the console to restart. It usually takes a moment.
const RESTART_PATIENCE: Duration = Duration::from_secs(15);
/// How often to ask for the charge of the battery.
const BATTERY_PACE: Duration = Duration::from_secs(5);

pub fn run() {
    let apt = Apt::new().expect("APT");
    let mut hid = Hid::new().expect("HID");
    let gfx = Gfx::new().expect("GFX");
    let canvas = Canvas::new(&gfx);
    let mut app = App::new(&apt, &canvas, PathBuf::from(ROOT));
    app.open_games(app.config.console);
    app.look_at_start();

    let mut input = Input::default();
    while apt.main_loop() {
        let was_typing = matches!(app.view, View::Typing(_));
        input.is_sideways = app.cells().0.pages.is_some();
        let action = input.read(&mut hid);
        (app.stylus, app.key_held) = (input.stylus_held(), input.key_held());
        if let Some(restart) = &mut app.restart {
            restart.is_held = input.holds(restart.button);
        }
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
    /// Choosing the one with the games of a console, or a database of cheats.
    Folders(FolderList),
    Games,
    Settings(Section),
    /// Those of the selected game.
    Tweaks(Part, Vec<Row>),
    /// What its buttons do.
    Keys,
    Cheats(CheatList),
    /// Its saves.
    Slots(SlotList),
    /// Reading the QR code that sets up sharing the saves.
    Scan(Scan),
    /// Or typing it.
    Typing(Typing),
}

struct FolderList {
    browser: Browser,
    /// Where to go back to. Otherwise, that is the games.
    from_settings: bool,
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
    /// How to reach the server.
    Account(Setting),
    /// The name of a slot, which may be a new one.
    Slot(u8),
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
    const LINE: f32 = 352.0;

    fn new(canvas: &Canvas, what: Typed, text: &str) -> Self {
        let mut keyboard = Keyboard::new(text, keyboard::MAX);
        if let Typed::Slot(_) = what {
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

type Web = Http<fn(SocketAddr) -> io::Result<TcpStream>>;
type Online = Client<Web>;

/// The cheats of the selected game.
struct CheatList {
    cheats: Cheats,
    source: Source,
    /// The open folder, by its place in the list.
    folder: Option<usize>,
    /// Where to go back to. Otherwise, that is the games.
    from_tweaks: bool,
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

/// See [`address`].
const METHODS: [&str; 2] = ["HTTP", "HTTPS"];

/// The program that runs a game, if it is not for the GBA.
fn title_for(game: &Game) -> &'static Title {
    if game.info.is_game() {
        &bootstrap::TITLE
    } else {
        &homebrew::TITLE
    }
}

/// By the clock of the console, which shows the local time.
fn now() -> u64 {
    unix_seconds(SystemTime::now())
}

/// What the card has for a game. Without a cover, there are no textures.
struct Cover {
    /// [`Game::key`]
    game: String,
    /// For the upper screen.
    whole: Option<Texture>,
    /// For the grid.
    tile: Option<Texture>,
}

impl Cover {
    fn into_textures(self) -> impl Iterator<Item = Texture> {
        self.whole.into_iter().chain(self.tile)
    }
}

/// The games of a console while those of the other are shown.
struct Parked {
    console: Console,
    library: Library,
    games: Place,
}

type Lines = Rc<Vec<String>>;

/// How it went the last time with the server.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Link {
    Unknown,
    Good,
    /// Games start without trying again.
    Down,
}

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
    /// Whose games are in `library`. `None` if they are not there: see
    /// [`App::console_shown`].
    console: Option<Console>,
    library: Library,
    /// Those already read, so that going back to them is quick.
    parked: Vec<Parked>,
    view: View,
    games: Place,
    list: Place,
    /// The tool that the buttons act on, instead of the games.
    tool: Option<Tool>,
    /// Where the stylus has been resting since it touched the screen.
    stylus: Option<(f32, f32)>,
    /// The name of a button that is being held.
    key_held: Option<&'static str>,
    /// The selected game or slot is about to be deleted, and for how many frames that
    /// has been confirmed. Any other may be selected only after answering.
    deleting: Option<u32>,
    /// The save of the selected game is another on the server, so the user has to say
    /// what to do before it starts.
    asking_sync: Option<Difference>,
    asking_install: Option<Missing>,
    asking_update: Option<Offer>,
    /// How the launcher is on the console.
    form: Form,
    /// The window with everything that a setting can be.
    choice: Option<Choice>,
    restart: Option<Restart>,
    /// Something long that is going on.
    working: Option<Work>,
    /// The keys of the GBA games.
    keys: Rc<Keys>,
    /// The consoles whose saves have been shared once since the launcher opened.
    synced: Vec<Console>,
    /// The GBA games that start without a restart, and what is known of the others.
    titles: Titles,
    prints: Index<Prints>,
    maker: Maker,
    /// How many of them are ready, and how many bytes they take.
    ready: (usize, u64),
    /// A GBA game may be ready to start, with its save in place: see [`App::withdraw`].
    is_prepared: bool,
    link: Link,
    /// A problem to read before going on.
    message: Option<String>,
    /// It is not a problem at all.
    is_good_news: bool,
    /// Those already read, from the oldest.
    known_covers: Vec<Cover>,
    covers: CoverReader,
    battery: Option<Battery>,
    battery_read: Instant,
    /// Frames since the selected game or cheat changed.
    still: u32,
    started: Instant,
    /// Lines already broken, since measuring text is slow.
    wrapped: RefCell<HashMap<(Font, String, u32), Lines>>,
}

/// The program that runs the selected game, which has to be installed first.
#[derive(Clone, Copy)]
enum Missing {
    /// nds-bootstrap.
    Bootstrap,
    /// open_agb_firm, for this button.
    Agb(Button),
}

/// What the user is waiting for.
struct Work {
    what: &'static str,
    /// How much of it is done, up to 1.
    done: f32,
    /// The rest, if it may take long.
    wait: Option<Wait>,
    /// A game starts at the end.
    is_game: bool,
}

struct Wait {
    /// What it is at.
    line: String,
    why: &'static str,
    /// `None` as long as nobody can tell.
    left: Option<Duration>,
    /// Whether the user can.
    can_stop: bool,
}

/// What it takes to play the selected GBA game: the console restarts while the user holds a
/// button. Everything else is ready.
struct Restart {
    button: Button,
    is_held: bool,
    /// The user has done that, and it is about to happen.
    is_going: bool,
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
        let config = Config::load(&root);
        let mut app = Self {
            apt,
            canvas,
            art: Art::paint(),
            player: Player::new(),
            config,
            console_language: console_language(),
            stats: store::load(&stats_file(&root)),
            tweaks: AllTweaks::load(&root),
            shared: Shared::load(&root),
            console: None,
            library: Library::default(),
            parked: Vec::new(),
            view: View::Games,
            games: Place::default(),
            list: Place::default(),
            tool: None,
            stylus: None,
            key_held: None,
            deleting: None,
            asking_sync: None,
            asking_install: None,
            asking_update: None,
            form: system::form(),
            choice: None,
            restart: None,
            working: None,
            keys: Rc::new(Keys::load(keys_file(&root))),
            synced: Vec::new(),
            titles: Titles::load(&root),
            prints: gba_titles::prints(&root),
            maker: Maker::default(),
            ready: (0, 0),
            is_prepared: true,
            link: Link::Unknown,
            message,
            is_good_news: false,
            known_covers: Vec::new(),
            covers: CoverReader::new(root.clone()),
            battery: Battery::read(),
            battery_read: Instant::now(),
            still: 0,
            started: Instant::now(),
            wrapped: RefCell::default(),
            root,
        };
        // The game that was played last may have used the save of another slot.
        if let Err(problem) = app.withdraw() {
            app.message.get_or_insert(problem);
        }
        app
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
        self.is_good_news = false;
        self.message = Some(message);
    }

    /// Says that something went well, but not over a problem that is already there.
    fn announce(&mut self, message: String) {
        self.play(Sound::Ready);
        if self.message.is_none() {
            self.is_good_news = true;
            self.message = Some(message);
        }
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

    /// Shows the games of a console. If they are gone, asks where they are.
    fn open_games(&mut self, console: Console) {
        if self.config.console != console {
            self.config.console = console;
            self.save_config();
        }
        self.still = 0;
        if self.config.folder_of(console).is_none() {
            self.park();
            return self.show(View::Games);
        }
        if self.bring(console).is_err() {
            self.park();
            self.choose_folder(console);
            let missing = self.text().folder_missing;
            return self.complain(fill(missing, consoles::short(console)));
        }
        self.show(View::Games);
        // What was played since the last time, and what other devices have sent.
        let is_ready = self.config.cloud.is_ready() && self.link != Link::Down;
        if is_ready && !self.synced.contains(&console) {
            self.synced.push(console);
            if !self.library.games.is_empty() {
                let result = self.sync(Share::All);
                self.tell(result, false);
            }
        }
    }

    /// Whose games are shown, even if there are none.
    fn console_shown(&self) -> Console {
        self.config.console
    }

    /// Puts the games of a console in the list. They are read only the first time. If that
    /// fails, nothing changes.
    fn bring(&mut self, console: Console) -> io::Result<()> {
        if self.console == Some(console) {
            return Ok(());
        }
        let known = self.parked.iter().position(|p| p.console == console);
        let (library, games) = match known {
            Some(at) => {
                let parked = self.parked.swap_remove(at);
                (parked.library, Some(parked.games))
            }
            None => (self.read(console)?, None),
        };
        self.park();
        self.console = Some(console);
        self.library = library;
        let is_new = games.is_none();
        self.games = games.unwrap_or_default();
        // The language or the order may have changed meanwhile.
        self.sort(self.games.selected);
        if is_new {
            self.games = Place::default();
        }
        Ok(())
    }

    /// Puts the games in the list aside.
    fn park(&mut self) {
        if let Some(console) = self.console.take() {
            self.parked.push(Parked {
                console,
                library: std::mem::take(&mut self.library),
                games: std::mem::take(&mut self.games),
            });
        }
    }

    /// Makes [`Self::bring`] read the games of a console again.
    fn forget(&mut self, console: Console) {
        self.parked.retain(|p| p.console != console);
        if self.console == Some(console) {
            self.console = None;
            self.library = Library::default();
            self.games = Place::default();
        }
    }

    /// The same for all. Shows again those that were in the list, if any.
    fn read_again(&mut self) {
        let shown = self.console;
        for console in CONSOLES {
            self.forget(console);
        }
        if let Some(console) = shown {
            self.open_games(console);
        }
    }

    /// Reads the games in the folder of a console, while showing them.
    fn read(&mut self, console: Console) -> io::Result<Library> {
        let folder = self.config.folder_of(console);
        let folder = folder.ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))?;
        // Looking into every folder takes a moment, before the first game.
        self.draw_loading(&[], 0, 0);
        let mut index = Index::load(index_file(&self.root));
        let mut found = Vec::new();
        let mut drawn: Option<Instant> = None;
        let library = Library::load(
            &self.root,
            &on_card(&self.root, folder),
            console,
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
        )?;
        self.play(Sound::Ready);
        if !library.unreadable.is_empty() {
            let problem = fill(self.text().unreadable, library.unreadable.len());
            self.message.get_or_insert(problem);
        }
        Ok(library)
    }

    fn sort(&mut self, selected: usize) {
        let language = self.language();
        let selected = self
            .library
            .sort(self.config.sort, &self.stats, language, selected);
        self.games.select(self.games_grid(), selected);
    }

    fn choose_folder(&mut self, console: Console) {
        let from_settings = matches!(self.view, View::Settings(_));
        let start = self.config.folder_to_open(console);
        match Browser::open(&self.root, start, console) {
            Ok(browser) => self.show(View::Folders(FolderList {
                browser,
                from_settings,
            })),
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
                self.show(View::Folders(FolderList {
                    browser,
                    from_settings: true,
                }));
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

    fn save_config(&mut self) {
        if let Err(error) = self.config.save(&self.root) {
            self.complain(fill(self.text().not_saved, error));
        }
    }

    /// The grid on the lower screen and the number of its cells.
    fn cells(&self) -> (&'static Grid, usize) {
        match &self.view {
            View::Games => (self.games_grid(), self.library.games.len()),
            View::Settings(Section::All) => (&TILES, self.settings().len()),
            View::Settings(_) => (&ROWS, self.settings().len()),
            View::Tweaks(Part::All, rows) => (&TILES, rows.len()),
            View::Tweaks(_, rows) => (&ROWS, rows.len()),
            View::Keys => (&BUTTONS, KEYS.len()),
            View::Cheats(list) => (&LIST, list.len()),
            View::Slots(list) => (&LIST, list.len()),
            View::Scan(_) | View::Typing(_) => (&LIST, 0),
            View::Folders(list) => (&LIST, list.browser.len()),
        }
    }

    /// Where the games are.
    fn games_grid(&self) -> &'static Grid {
        Self::grid_for(self.library.games.len())
    }

    /// The same for this many games.
    fn grid_for(games: usize) -> &'static Grid {
        if GAMES.count(games) > 1 {
            &GAMES
        } else {
            &GAMES_ALONE
        }
    }

    /// Where the stylus rests, if that is not over a window.
    fn stylus_on_view(&self) -> Option<(f32, f32)> {
        let is_asking = self.message.is_some()
            || self.deleting.is_some()
            || self.asking_sync.is_some()
            || self.asking_install.is_some()
            || self.asking_update.is_some()
            || self.choice.is_some()
            || self.restart.is_some()
            || self.working.is_some();
        self.stylus.filter(|_| !is_asking)
    }

    fn place(&mut self) -> &mut Place {
        match self.view {
            View::Games => &mut self.games,
            _ => &mut self.list,
        }
    }

    fn act(&mut self, action: Action) -> Flow {
        // The hints are buttons too.
        let action = match action {
            Action::Tap(x, y) => self.hints().at(x, y).unwrap_or(action),
            action => action,
        };
        if self.message.is_some() {
            if matches!(action, Action::Confirm | Action::Back | Action::Tap(..)) {
                self.message = None;
                self.is_good_news = false;
                self.play(Sound::Close);
            }
            return Flow::Stay;
        }
        let is_no = matches!(action, Action::Back | Action::Select | Action::Quit);
        if self.deleting.is_some() {
            // Only holding deletes: see `hold`. A is ignored, as it could have
            // been pressed by habit.
            if is_no {
                self.deleting = None;
                self.play(Sound::Close);
            }
            return Flow::Stay;
        }
        if self.asking_sync.is_some() {
            return self.answer_sync(action);
        }
        if self.restart.is_some() {
            return self.answer_restart(action);
        }
        if self.asking_install.is_some() {
            // A is ignored, as when deleting.
            if action == Action::X {
                return self.install_and_launch();
            }
            if is_no {
                self.asking_install = None;
                self.play(Sound::Close);
            }
            return Flow::Stay;
        }
        if self.asking_update.is_some() {
            return self.answer_update(action);
        }
        if self.choice.is_some() {
            self.answer_choice(action);
            return Flow::Stay;
        }
        // The keys act before the stylus leaves them: see `hold`.
        if matches!(self.view, View::Typing(_)) {
            self.type_with_buttons(action);
            return Flow::Stay;
        }
        match action {
            Action::Tap(x, y) if let Some(tool) = self.tool_at(x, y) => {
                return self.use_tool(tool);
            }
            Action::Tap(x, y) if y < HINTS_TOP && self.turn_page(x, y) => return Flow::Stay,
            Action::Go(direction) if self.go_through_tools(direction) => return Flow::Stay,
            _ => {}
        }
        if let Some(tool) = self.tool_selected() {
            match action {
                Action::Confirm => return self.use_tool(tool),
                Action::Back => {
                    self.leave_tools();
                    return Flow::Stay;
                }
                _ => {}
            }
        }
        let (grid, len) = self.cells();
        match action {
            Action::Quit => return Flow::Quit,
            Action::Go(direction) => {
                let selected = self.place().selected;
                self.select(grid.step(selected, len, direction));
            }
            Action::Drag(by) => self.place().drag(grid, len, by),
            Action::Fling(speed) => self.place().fling(grid, len, speed),
            Action::Tap(_, y) if y >= HINTS_TOP => {}
            Action::Tap(x, y) => {
                let scroll = self.place().scroll;
                let Some(index) = grid.at(x, y, scroll, len) else {
                    return Flow::Stay;
                };
                // Tapping a game only selects it, however many times, so that none is
                // started by mistake.
                if matches!(self.view, View::Games) {
                    self.tool = None;
                    self.select(index);
                } else {
                    self.place().select(grid, index);
                    return self.press(Action::Confirm);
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
        let has_games = !self.library.games.is_empty();
        match (&self.view, action) {
            (View::Games, Action::X) => {
                self.play(Sound::Open);
                self.show_section(Section::All);
            }
            (View::Games, Action::Confirm) if !has_games => {
                self.play(Sound::Open);
                self.choose_folder(self.console_shown());
            }
            (View::Games, _) if !has_games => {}
            (View::Games, Action::Confirm) => return self.launch(false),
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
            (View::Games, Action::Select) => {
                self.play(Sound::Open);
                self.deleting = Some(0);
            }
            (View::Games, Action::Back) => self.open_tweaks(),
            (View::Settings(_), Action::Confirm) => return self.change_setting(),
            (View::Settings(_), Action::Back) => self.leave_settings(),
            (View::Settings(_), Action::X) => {
                self.play(Sound::Close);
                self.show(View::Games);
            }
            (View::Scan(_), Action::Back) => {
                self.play(Sound::Close);
                self.show_settings(Setting::Scan);
            }
            (View::Tweaks(..), Action::Confirm) => self.change_tweak(),
            (View::Tweaks(..) | View::Keys, Action::Y) if self.can_reset() => self.reset(),
            (View::Tweaks(part, _), Action::Back) => {
                let part = *part;
                self.play(Sound::Close);
                match part {
                    Part::All => self.show(View::Games),
                    _ => self.show_tweaks(Part::All, Some(Row::Open(part))),
                }
            }
            (View::Keys, Action::Confirm) => self.change_key(),
            (View::Keys, Action::Back) => {
                self.play(Sound::Close);
                self.show_tweaks(Part::All, Some(Row::Keys));
            }
            (View::Cheats(_), Action::Confirm) => self.change_cheat(),
            (View::Cheats(list), Action::Y) if list.can_update() => self.update_cheats(),
            (View::Cheats(_), Action::Back) => {
                self.play(Sound::Close);
                if let View::Cheats(list) = &mut self.view
                    && let Some(folder) = list.folder.take()
                {
                    self.list = Place::default();
                    self.still = 0;
                    self.select_at_once(folder);
                } else if matches!(&self.view, View::Cheats(list) if list.from_tweaks) {
                    self.show_tweaks(Part::All, Some(Row::Cheats));
                } else {
                    self.show(View::Games);
                }
            }
            (View::Slots(_), Action::Confirm) => return self.choose_slot(),
            (View::Slots(list), Action::X) => {
                if let Some(slot) = list.slots.get(self.list.selected) {
                    let (number, name) = (slot.number, slot.name.clone().unwrap_or_default());
                    self.type_name(number, &name);
                }
            }
            (View::Slots(list), Action::Y) => {
                if list.slots.get(self.list.selected).is_some_and(can_delete) {
                    self.play(Sound::Open);
                    self.deleting = Some(0);
                }
            }
            (View::Slots(_), Action::Back) => {
                self.play(Sound::Close);
                self.show(View::Games);
            }
            (View::Folders(_), _) => self.browse(action),
            _ => {}
        }
        Flow::Stay
    }

    fn browse(&mut self, action: Action) {
        let selected = self.list.selected;
        let View::Folders(FolderList {
            browser,
            from_settings,
        }) = &mut self.view
        else {
            return;
        };
        let (console, from_settings) = (browser.console(), *from_settings);
        if action == Action::X {
            let Some(console) = console else {
                return self.use_cheats(None);
            };
            self.config
                .set_folder(console, browser.current().to_owned());
            self.play(Sound::Click);
            self.save_config();
            self.forget(console);
            return self.open_games(console);
        }
        if action == Action::Confirm
            && let Some(file) = browser.file(selected)
        {
            return self.use_cheats(Some(file));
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
                self.select_at_once(selected);
                self.play(sound);
            }
            // Nothing above the card: back to where we came from.
            Ok(false) => {
                self.play(sound);
                if from_settings {
                    self.show_settings(console.map_or(Setting::Cheats, Setting::Folder));
                } else {
                    self.show(View::Games);
                }
            }
            Err(error) => self.complain(fill(self.text().folder_failed, error)),
        }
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
        let setting = match what {
            Typed::Account(setting) => setting,
            Typed::Slot(number) => {
                if keep {
                    self.name_slot(number, &typed);
                }
                return self.show_slots(keep.then_some(number));
            }
        };
        self.show_settings(setting);
        if !keep {
            return;
        }
        let account = &mut self.config.cloud;
        match setting {
            Setting::Server => {
                account.server = address::typed(&typed, address::is_secure(&account.server));
            }
            Setting::User => account.user = typed,
            _ => account.token = typed,
        }
        // Typing all of it is reason enough to turn it on.
        account.enabled = account.is_complete();
        self.link = Link::Unknown;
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
                self.link = Link::Unknown;
                self.show_settings(Setting::Scan);
                self.save_config();
                return self.sync_all();
            }
            scan.wrong = true;
        }
        let photo = match scan.camera.look() {
            Ok(Some(photo)) => photo,
            Ok(None) => return,
            Err(error) => {
                self.show_settings(Setting::Scan);
                return self.complain(fill(self.text().cloud_camera, error));
            }
        };
        scan.reader.ask(photo);
        let seen = Texture::new(&qr::preview(photo));
        if let Some(old) = std::mem::replace(&mut scan.seen, seen) {
            self.canvas.retire(old);
        }
    }

    /// Shares the saves of the games for both consoles, because the user has asked.
    fn sync_all(&mut self) {
        let has_folder = |console: &Console| self.config.folder_of(*console).is_some();
        let consoles: Vec<_> = CONSOLES.into_iter().filter(has_folder).collect();
        if consoles.is_empty() {
            // Choosing it shares them too.
            return self.choose_folder(self.console_shown());
        }
        let shown = self.console;
        let mut all = Report::default();
        let mut problem = None;
        for console in consoles {
            if self.bring(console).is_err() {
                let missing = self.text().folder_missing;
                problem = Some(fill(missing, consoles::short(console)));
                continue;
            }
            self.synced.push(console);
            if self.library.games.is_empty() {
                continue;
            }
            match self.sync(Share::All) {
                Ok(report) => {
                    all.uploaded += report.uploaded;
                    all.deleted += report.deleted;
                    all.downloaded.extend(report.downloaded);
                    all.removed.extend(report.removed);
                    all.replaced.extend(report.replaced);
                }
                Err(failure) => {
                    problem = Some(failure);
                    break;
                }
            }
        }
        match shown {
            // It has just been in the list, so this does not read anything.
            Some(console) => _ = self.bring(console),
            None => self.park(),
        }
        self.tell(problem.map_or(Ok(all), Err), true);
    }

    /// Shares the saves of the selected game, because the user has asked.
    fn sync_game(&mut self) {
        let Some(game) = self.selected_game() else {
            return;
        };
        let text = self.text();
        if !self.has_slots() {
            self.complain(self.why_no_slots(game).to_owned());
        } else if !self.config.cloud.is_complete() {
            self.complain(text.cloud_missing.to_owned());
        } else {
            let result = self.sync(Share::Game);
            self.tell(result, true);
        }
    }

    /// Says how it went. Without `asked`, only what matters.
    fn tell(&mut self, result: Result<Report, String>, asked: bool) {
        // Not over a problem that is already there.
        match result {
            Ok(report) => {
                let message = self.summary(&report);
                if asked || message.is_some() {
                    let same = self.text().cloud_same;
                    self.announce(message.unwrap_or_else(|| same.to_owned()));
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
        if self.config.cloud.is_ready() && self.link != Link::Down {
            let before = self.link;
            let _ = self.sync(what);
            // Whoever asks for more has to hear about the problem.
            self.link = before;
        }
    }

    /// Makes saves the same here and on the server.
    fn sync(&mut self, what: Share) -> Result<Report, String> {
        let text = self.text();
        self.withdraw()?;
        self.show_work(text.cloud_working, 0.0);
        let result = self.online(|app, client, local| {
            // Only one of these borrows it at a time.
            let app = RefCell::new(app);
            let mut drawn: Option<Instant> = None;
            let mut unread = Unread::default();
            let items = |state: &State, names: &Names| {
                let mut app = app.borrow_mut();
                unread = app.recognize(what, state);
                app.show_work(text.cloud_working, 0.0);
                app.items(what, state, names)
            };
            let mut report = sync::sync(client, local, items, |done, total| {
                if drawn.is_none_or(|d| d.elapsed() > Duration::from_millis(40)) {
                    let part = done as f32 / total.max(1) as f32;
                    app.borrow_mut().show_work(text.cloud_working, part);
                    drawn = Some(Instant::now());
                }
                !system::wants_to_stop()
            });
            report.stopped |= unread.stopped;
            report.failed.append(&mut unread.failed);
            Ok(report)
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
        self.link = match result {
            Ok(_) => Link::Good,
            Err(_) => Link::Down,
        };
        result.map_err(|problem| fill(text.cloud_failed, problem))
    }

    /// The network, for as long as this is kept. The console does not go to sleep meanwhile.
    fn network(&self) -> Result<(Soc, system::Awake), String> {
        let text = self.text();
        // Nothing else tells quickly that there is no connection.
        let status = Ac::new().and_then(|ac| ac.wifi_status());
        if matches!(status, Ok(NetworkStatus::None | NetworkStatus::Idle)) {
            return Err(text.cloud_offline.to_owned());
        }
        let soc = Soc::new().map_err(|e| fill(text.cloud_unreachable, e))?;
        Ok((soc, system::Awake::new()))
    }

    /// Does something with the server.
    fn online<T>(
        &mut self,
        work: impl FnOnce(&mut Self, &Online, Local) -> Result<T, Error>,
    ) -> Result<T, String> {
        let _network = self.network()?;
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

    /// The saves to share. Those of GBA games have to be recognized before.
    fn items(&self, what: Share, state: &State, names: &Names) -> Vec<Item> {
        let known = Slots {
            names,
            state,
            stats: &self.stats,
        };
        let of = |game: &Game| {
            let chosen = self.tweaks.get(&game.key()).save_slot;
            let items = |place| known.items(game, &place, chosen);
            self.library.place(game).map(items).unwrap_or_default()
        };
        let selected = self.selected_game();
        match (what, selected) {
            (Share::All, _) => self.library.games.iter().flat_map(of).collect(),
            (Share::Game, Some(game)) => of(game),
            (Share::Slot(number), Some(game)) => {
                let shared = game.shared_key.as_deref().unwrap_or_default();
                let key = slots::key(shared, number);
                of(game).into_iter().filter(|i| i.key == key).collect()
            }
            _ => Vec::new(),
        }
    }

    /// Reads the GBA games whose saves cannot be shared otherwise. `state` tells what the
    /// server has.
    fn recognize(&mut self, what: Share, state: &State) -> Unread {
        let is_unknown = |g: &&Game| g.shared_key.is_none() && self.library.place(g).is_some();
        let unknown: Vec<_> = match what {
            Share::All => {
                let games = self.library.games.iter().filter(is_unknown);
                games.filter(|g| keys::is_needed(g, state)).collect()
            }
            Share::Game | Share::Slot(_) => self
                .selected_game()
                .into_iter()
                .filter(is_unknown)
                .collect(),
            Share::Names => Vec::new(),
        };
        let mut unknown: Vec<_> = unknown.into_iter().cloned().collect();
        let (keys, language) = (self.keys.clone(), self.language());
        let (recognizing, why) = (self.text().recognizing, self.text().recognize_why);
        let mut drawn: Option<Instant> = None;
        let unread = keys.recognize(&mut unknown, |reading, game| {
            // Drawing waits for the screen, so every time would take much longer.
            if drawn.is_none_or(|d| d.elapsed() > Duration::from_millis(150)) {
                self.working = Some(Work {
                    what: recognizing,
                    done: reading.fraction(),
                    wait: Some(Wait {
                        line: match reading.games {
                            0 | 1 => game.title(language),
                            games => {
                                format!("{}/{games} · {}", reading.game, game.title(language))
                            }
                        },
                        why,
                        left: reading.left,
                        can_stop: true,
                    }),
                    is_game: false,
                });
                self.draw(0.0);
                drawn = Some(Instant::now());
            }
            !system::wants_to_stop()
        });
        self.working = None;
        for known in unknown.into_iter().filter(|g| g.shared_key.is_some()) {
            let mut games = self.library.games.iter_mut();
            if let Some(game) = games.find(|g| g.path == known.path) {
                game.shared_key = known.shared_key;
            }
        }
        unread
    }

    /// The same for the selected game, before showing its slots. Returns whether it is
    /// known now. If not, the user has heard why, or has stopped it.
    fn recognize_selected(&mut self) -> bool {
        let _awake = system::Awake::new();
        let unread = self.recognize(Share::Game, &State::default());
        if let Some((path, error)) = unread.failed.first() {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            self.complain(format!("{name}: {error}"));
        } else if unread.stopped {
            self.play(Sound::Close);
        }
        unread.failed.is_empty() && !unread.stopped
    }

    /// Takes note of the saves that have changed here.
    fn follow(&mut self, report: &Report) {
        let changed = report.downloaded.iter().chain(&report.removed);
        self.library.refresh_saves(changed);
        if report.removed.is_empty() {
            return;
        }
        for game in &self.library.games {
            // Deleted on another device, so the first one is in use again.
            let mut tweaks = self.tweaks.get(&game.key());
            let slot = tweaks.save_slot;
            if slot == 0 {
                continue;
            }
            let place = self.library.place(game);
            if place.is_some_and(|p| report.removed.contains(&p.file(&game.path, slot))) {
                tweaks.save_slot = 0;
                self.tweaks.set(game.key(), tweaks);
            }
        }
        self.save_tweaks();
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

    /// Where the selected game has its saves, if they can be chosen and shared.
    fn save_place(&self) -> Option<SavePlace> {
        let game = self.selected_game()?;
        let is_ds = !game.is_gba();
        let is_dsiware = is_ds && bootstrap::is_dsiware(&game.path).unwrap_or(false);
        let place = self.library.place(game);
        place.filter(|_| !is_dsiware)
    }

    fn has_slots(&self) -> bool {
        self.save_place().is_some()
    }

    fn why_no_slots(&self, game: &Game) -> &'static str {
        if game.is_gba() {
            self.text().agb_same_name
        } else {
            self.text().sync_never
        }
    }

    /// Why the selected game has no settings, if so: for other programs they would have no
    /// effect.
    fn lacks_tweaks(&self) -> Option<&'static str> {
        let game = self.selected_game()?;
        (!game.info.is_game()).then_some(self.text().tweaks_homebrew)
    }

    /// The slots of the selected game. None if they cannot be told apart, or as long as it is
    /// not recognized.
    fn slots(&self) -> Vec<Slot> {
        let chosen = self.selected_tweaks().save_slot;
        let known = self.selected_game().zip(self.save_place());
        let slots = |(game, place)| self.shared.slots(game, &place, chosen, &self.stats);
        known.map(slots).unwrap_or_default()
    }

    /// The saves of the selected game, from the one in slot `at` or from the one in use.
    fn show_slots(&mut self, at: Option<u8>) {
        let slots = self.slots();
        let at = at.unwrap_or(self.selected_tweaks().save_slot);
        let at = slots.iter().position(|s| s.number == at).unwrap_or(0);
        self.show(View::Slots(SlotList {
            free: slots::free(&slots),
            slots,
        }));
        self.select_at_once(at);
    }

    /// The same, after making sure that they are known and in their places.
    fn open_slots(&mut self) {
        if let Err(problem) = self.withdraw() {
            return self.complain(problem);
        }
        if self.recognize_selected() {
            self.play(Sound::Open);
            self.show_slots(None);
        }
    }

    /// Starts the game with the selected slot, or adds a new one.
    fn choose_slot(&mut self) -> Flow {
        let View::Slots(list) = &self.view else {
            return Flow::Stay;
        };
        let Some(slot) = list.slots.get(self.list.selected) else {
            if let Some(free) = list.free {
                self.type_name(free, "");
            }
            return Flow::Stay;
        };
        let number = slot.number;
        self.edit_tweaks(|tweaks| tweaks.save_slot = number);
        self.show(View::Games);
        self.compare_and_start()
    }

    fn type_name(&mut self, number: u8, name: &str) {
        let typing = Typing::new(self.canvas, Typed::Slot(number), name);
        self.play(Sound::Open);
        self.show(View::Typing(typing));
    }

    /// Gives a slot its name. A new one also becomes the one in use, or it would be gone
    /// without a name.
    fn name_slot(&mut self, number: u8, name: &str) {
        let slots = self.slots();
        let game = self.selected_game();
        let Some(shared) = game.and_then(|game| game.shared_key.as_ref()) else {
            return;
        };
        self.shared.names.set(&slots::key(shared, number), name);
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
        self.library.refresh_saves([&slot.path]);
        if self.selected_tweaks().save_slot == slot.number {
            self.edit_tweaks(|tweaks| tweaks.save_slot = 0);
        }
        if slot.there.is_some() {
            self.share_quietly(Share::Slot(slot.number));
        }
        self.show_slots(None);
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

    /// For the GBA there is nothing but the save to choose, which has a tool of its own.
    fn open_tweaks(&mut self) {
        if self.selected_game().is_none_or(Game::is_gba) {
            return;
        }
        if let Some(why) = self.lacks_tweaks() {
            return self.complain(why.to_owned());
        }
        self.play(Sound::Open);
        self.show_tweaks(Part::All, None);
    }

    /// Shows a page of the settings of the selected game, from the one at `row`.
    fn show_tweaks(&mut self, part: Part, row: Option<Row>) {
        let game = self.selected_game();
        let is_dsiware = |g: &Game| bootstrap::is_dsiware(&g.path).unwrap_or(false);
        let rows = tweaks::rows(part, game.is_some_and(is_dsiware));
        let at = rows.iter().position(|r| Some(*r) == row).unwrap_or(0);
        self.show(View::Tweaks(part, rows));
        self.select_at_once(at);
    }

    /// Without moving there.
    fn select_at_once(&mut self, index: usize) {
        let (grid, _) = self.cells();
        self.list.select(grid, index);
        self.list.settle();
    }

    fn open_cheats(&mut self) {
        let text = self.text();
        if let Some(why) = self.lacks_tweaks() {
            return self.complain(why.to_owned());
        }
        let Some(game) = self.selected_game() else {
            return;
        };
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
                let from_tweaks = matches!(self.view, View::Tweaks(..));
                self.show(View::Cheats(CheatList {
                    cheats,
                    source,
                    folder: None,
                    from_tweaks,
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
        let touched = input.stylus_held().and_then(|(x, y)| self.hints().at(x, y));
        if !input.x_held() && touched != Some(Action::X) {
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
        match self.view {
            View::Slots(_) => return self.delete_slot(),
            View::Settings(_) => return self.remove_titles(),
            _ => {}
        }
        let selected = self.games.selected;
        let rom = self.selected_game().map(|game| game.path.clone());
        self.stop_reading();
        if let Err(error) = self.library.delete(selected) {
            return self.complain(fill(self.text().delete_failed, error));
        }
        if let Some(problem) = rom.and_then(|rom| self.remove_title_of(&rom).err()) {
            self.complain(fill(self.text().delete_failed, problem));
        }
        self.play(Sound::Close);
        self.still = 0;
        let (grid, left) = self.cells();
        self.games
            .select(grid, selected.min(left.saturating_sub(1)));
        self.games.limit(grid, left);
    }

    /// Starts the selected game, unless there is something to ask before. With `choosing`,
    /// that is the slot even if only one is in use.
    fn launch(&mut self, choosing: bool) -> Flow {
        if let Some(game) = self.selected_game().filter(|_| self.has_slots()) {
            // Reading it takes a moment, so only if there may be something to choose from.
            let is_slot = |path: &PathBuf| slots::number(path).is_some();
            let may_have = game.sidecars.iter().any(is_slot) || self.shared.state.may_have(game);
            let is_unknown = game.shared_key.is_none();
            if is_unknown && may_have && !choosing && !self.recognize_selected() {
                return Flow::Stay;
            }
            let chosen = self.selected_tweaks().save_slot;
            if choosing || slots::is_choice(&self.slots(), chosen) {
                self.open_slots();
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
        let is_shared = self.config.cloud.is_ready() && self.link != Link::Down;
        if !is_shared || !self.has_slots() {
            return Ok(None);
        }
        self.withdraw()?;
        let slot = Share::Slot(self.selected_tweaks().save_slot);
        let text = self.text();
        self.show_work(text.checking, 0.0);
        let result = self.online(|app, client, local| {
            let mut unread = app.recognize(slot, local.state);
            if unread.stopped {
                return Err(Error::File(io::Error::other(text.cloud_stopped)));
            }
            if let Some((_, error)) = unread.failed.pop() {
                return Err(Error::File(error));
            }
            app.show_work(text.checking, 0.0);
            let items = app.items(slot, local.state, local.names);
            let compare = |item| sync::compare(client, local, item);
            items.first().map_or(Ok(None), compare)
        });
        self.working = None;
        self.link = match result {
            Ok(_) => Link::Good,
            Err(_) => Link::Down,
        };
        result.map_err(|problem| fill(text.cloud_failed, problem))
    }

    fn answer_sync(&mut self, action: Action) -> Flow {
        match action {
            Action::Confirm => {
                self.asking_sync = None;
                return self.sync_and_start();
            }
            Action::X => {
                self.asking_sync = None;
                return self.start_game();
            }
            Action::Back | Action::Select | Action::Quit => {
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
        if game.is_gba() {
            if self.config.gba_start == GbaStart::Title {
                return self.start_title();
            }
            self.ask_restart();
            return Flow::Stay;
        }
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
                self.asking_install = Some(Missing::Bootstrap);
                return Flow::Stay;
            }
            Err(problem) => {
                self.complain(problem);
                return Flow::Stay;
            }
        }
        self.record();
        self.play(Sound::Play);
        Flow::Launch
    }

    /// Remembers that the selected game is played now.
    fn record(&mut self) {
        let slot = self.selected_tweaks().save_slot;
        if let Some(game) = self.library.games.get(self.games.selected) {
            // How long is unknown: the launcher will not be running.
            slots::record(&mut self.stats, game, slot, now(), Duration::ZERO);
        }
        // Not worth stopping the game for.
        let _ = store::save(&stats_file(&self.root), &self.stats);
    }

    /// Prepares the selected GBA game, and shows how to go on.
    fn ask_restart(&mut self) {
        let text = self.text();
        let failed = |error: io::Error| fill(text.launch_failed, error);
        let button = match gba::look(&self.root) {
            Ok(Presence::Installed(button)) => button,
            Ok(Presence::Missing(button)) => {
                self.play(Sound::Open);
                self.asking_install = Some(Missing::Agb(button));
                return;
            }
            Ok(Presence::NoRoom) => return self.complain(text.agb_no_room.to_owned()),
            Err(error) => return self.complain(failed(error)),
        };
        if let Ok(firm) = system::carried(gba::FIRM)
            && let Err(error) = gba::mend(&self.root, button, &firm)
        {
            return self.complain(fill(text.agb_failed, error));
        }
        if let Err(problem) = self.withdraw() {
            return self.complain(problem);
        }
        let Some(game) = self.selected_game() else {
            return;
        };
        // First the save, so that the game never starts with that of another slot.
        let slot = self.selected_tweaks().save_slot;
        let result = match self.save_place().filter(|_| slot > 0) {
            Some(place) => {
                let (notes, home) = (playing_file(&self.root), place.file(&game.path, slot));
                playing::begin::<()>(&notes, &game.key(), slot, &place.first, &home)
            }
            None => Ok(()),
        };
        let result = result.and_then(|()| gba::prepare(&self.root, &game.path));
        self.is_prepared = true;
        if let Err(error) = result {
            // If this fails too, it is tried again before anything else is done.
            let _ = self.withdraw();
            return self.complain(if error.kind() == io::ErrorKind::AlreadyExists {
                fill(text.agb_taken, gba::REQUEST)
            } else {
                failed(error)
            });
        }
        self.play(Sound::Open);
        self.restart = Some(Restart {
            button,
            is_held: false,
            is_going: false,
        });
    }

    /// Makes sure that no GBA game is ready to start, and that every save is where it belongs.
    /// Nothing may be done with them otherwise: that of one slot would be taken for another.
    fn withdraw(&mut self) -> Result<(), String> {
        if !self.is_prepared {
            return Ok(());
        }
        let stuck = |error: io::Error| fill(self.text().slot_stuck, error);
        // In this order, so that the game never starts with that of another slot.
        gba::forget(&self.root).map_err(stuck)?;
        let mut changed = match playing::put_back::<()>(&playing_file(&self.root)) {
            Ok(changed) => changed,
            Err(Held::Failed(error)) => return Err(stuck(error)),
            Err(Held::Running) => unreachable!("it takes the place of the launcher"),
        };
        let taken = self.take_back();
        changed.extend(taken.map_err(|e| fill(self.text().slot_stuck, e))?);
        self.is_prepared = false;
        self.library.refresh_saves(&changed);
        for parked in &mut self.parked {
            parked.library.refresh_saves(&changed);
        }
        Ok(())
    }

    fn answer_restart(&mut self, action: Action) -> Flow {
        let is_held = self.restart.as_ref().is_some_and(|r| r.is_held);
        match action {
            Action::Confirm if is_held => return self.restart_console(),
            // Without the button, the console would go to the HOME menu.
            Action::Confirm => self.play(Sound::Error),
            Action::Back | Action::Select | Action::Quit => {
                self.restart = None;
                self.play(Sound::Close);
                if let Err(problem) = self.withdraw() {
                    self.complain(problem);
                }
            }
            _ => {}
        }
        Flow::Stay
    }

    /// Does not come back, unless something goes wrong.
    fn restart_console(&mut self) -> Flow {
        let Some(restart) = &mut self.restart else {
            return Flow::Stay;
        };
        restart.is_going = true;
        let button = restart.button;
        self.record();
        self.play(Sound::Play);
        // The console may stop with this on the screen.
        self.draw(0.0);
        let text = self.text();
        let _awake = system::Awake::new();
        let problem = match system::restart() {
            Ok(()) => {
                let asked = Instant::now();
                while asked.elapsed() < RESTART_PATIENCE {
                    if !self.apt.main_loop() {
                        return Flow::Quit;
                    }
                    self.animate();
                    self.draw(0.0);
                }
                String::new()
            }
            Err(problem) => format!(" ({problem})"),
        };
        self.restart = None;
        // The game is still ready to start: the user can do the rest.
        let how = fill(text.restart_failed, button.name());
        self.complain(how + &problem);
        Flow::Stay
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
        self.working = Some(Work {
            what,
            done,
            wait: None,
            is_game: false,
        });
        self.draw(0.0);
    }

    fn install_and_launch(&mut self) -> Flow {
        let result = match self.asking_install {
            Some(Missing::Agb(button)) => self.install_agb(button),
            _ => self.install(),
        };
        self.asking_install = None;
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

    /// For GBA games, after the user has agreed.
    fn install_agb(&mut self, button: Button) -> Result<(), String> {
        let text = self.text();
        self.show_work(text.installing, 0.0);
        let _awake = system::Awake::new();
        system::agb_program()
            .and_then(|(firm, list)| gba::install(&self.root, button, &firm, &list))
            .map_err(|e| fill(text.agb_failed, e))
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
        if let Some(choice) = &mut self.choice {
            choice.place.animate(&choice.grid, choice.names.len());
        }
        let shown = self.shown_games();
        for index in shown.clone() {
            self.art.load_icon(&self.library.games[index]);
        }

        self.still = self.still.saturating_add(1);
        self.read_ahead();
        self.follow_covers(shown);
    }

    /// The games in the grid that can be seen, or are about to be.
    fn shown_games(&self) -> Range<usize> {
        let (grid, len) = (self.games_grid(), self.library.games.len());
        grid.visible(len, self.games.scroll, HINTS_TOP)
    }

    /// Gets the cover of the selected game, then those of the games in the grid. So they are
    /// ready when the selection moves.
    fn follow_covers(&mut self, shown: Range<usize>) {
        if let Some(CoverAnswer { game, pictures }) = self.covers.answer() {
            // More than those in the grid at any time. Together they take 5 MB.
            const MOST: usize = 64;
            if self.known_covers.len() == MOST {
                let oldest = self.known_covers.remove(0);
                self.canvas.retire_all(oldest.into_textures());
            }
            let (whole, tile) = pictures.unzip();
            self.known_covers.push(Cover {
                game,
                whole: whole.and_then(|picture| Texture::new(&picture)),
                tile: tile.and_then(|picture| Texture::new(&picture)),
            });
        }
        if self.covers.is_busy() {
            return;
        }
        let first = self.selected_game().into_iter();
        let mut games = first.chain(&self.library.games[shown]);
        let missing = games.find(|game| self.cover_of(&game.key()).is_none());
        if let Some(game) = missing.cloned() {
            self.covers.ask(&game);
        }
    }

    /// What is known of the cover of a game, by [`Game::key`].
    fn cover_of(&self, key: &str) -> Option<&Cover> {
        self.known_covers.iter().find(|cover| cover.game == key)
    }

    fn retire_covers(&mut self) {
        let covers = std::mem::take(&mut self.known_covers);
        self.canvas
            .retire_all(covers.into_iter().flat_map(Cover::into_textures));
    }

    /// Waits until the GPU is done with our textures. Call it before dropping.
    fn free(&mut self) {
        self.retire_covers();
        self.show(View::Games);
        self.canvas.frame(|| {});
    }

    /// `dark` goes from 0 to 1, when nothing is visible.
    fn draw(&self, dark: f32) {
        self.canvas.frame(|| {
            for screen in [Screen::Top, Screen::Bottom] {
                self.canvas.select(screen);
                self.canvas.pattern(&self.art.paper, screen, 0.0);
                match screen {
                    Screen::Top => self.draw_upper(),
                    Screen::Bottom => self.draw_lower(),
                }
                if dark > 0.0 {
                    let black = Color::rgb(5, 10, 13).fade(dark * dark);
                    self.canvas
                        .rect(0.0, 0.0, screen.width(), HEIGHT, [black; 4]);
                }
            }
        });
    }

    /// When a save was made, if there is one.
    fn date(&self, seconds: Option<u64>) -> String {
        match seconds {
            Some(seconds) => text::date(self.language(), seconds, now()),
            None => self.text().nothing.to_owned(),
        }
    }

    /// Shows the games as they are found.
    fn draw_loading(&self, found: &[String], done: usize, total: usize) {
        self.canvas.frame(|| {
            for screen in [Screen::Top, Screen::Bottom] {
                self.canvas.select(screen);
                self.canvas.pattern(&self.art.paper, screen, 0.0);
                match screen {
                    Screen::Top => self.draw_reading(done, total),
                    Screen::Bottom => self.draw_found(found, total),
                }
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
