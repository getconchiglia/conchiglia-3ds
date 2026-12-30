//! Starts GBA games as titles of the console, which takes no restart.
//!
//! The first time, the title of the game has to be made: see
//! [`gba_title`](conchiglia_3ds::gba_title). What is kept of them between one time and the
//! next is in [`gba_titles`](conchiglia_3ds::gba_titles).

use std::fs::File;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use conchiglia_3ds::config::GbaStart;
use conchiglia_3ds::gba;
use conchiglia_3ds::gba_save::is_blank;
use conchiglia_3ds::gba_title::{
    Kit, PIECE, Plan, Prints, Reading, SaveKind, TEMPLATE, is_ours, title_for,
};
use conchiglia_3ds::gba_titles::{Forecast, rescue, save_for};
use conchiglia_3ds::text::fill;
use conchiglia_core::index::Stamp;
use conchiglia_core::library::Game;
use conchiglia_core::nds::Console;
use ctru::services::am::Am;
use ctru::services::fs::MediaType;

use super::audio::Sound;
use super::draw::run_when_idle;
use super::system::{self, Awake, Cia, check};
use super::vault::Vault;
use super::{App, Flow, Setting, View, Wait, Work};

const SD: u8 = MediaType::Sd as u8;
/// Another title is tried if the first does not work.
const TRIES: usize = 2;
/// Drawing waits for the screen, so every time would take much longer.
const DRAWN_EVERY: Duration = Duration::from_millis(150);
/// The system needs some room for itself too.
const SPARE: u64 = 2 << 20;

#[repr(C)]
#[derive(Default)]
struct Resource {
    sector: u32,
    cluster: u32,
    clusters: u32,
    free: u32,
}

unsafe extern "C" {
    fn aptSetChainloader(title: u64, media: u8);
    fn AM_DeleteTitle(media: u8, title: u64) -> i32;
    fn AM_DeleteTicket(title: u64) -> i32;
    fn AM_QueryAvailableExternalTitleDatabase(available: *mut bool) -> i32;
    fn FSUSER_GetSdmcArchiveResource(resource: *mut Resource) -> i32;
}

/// The titles that we have made, and their sizes.
fn installed(am: &Am) -> Result<Vec<(u64, u64)>, String> {
    let titles = am.title_list(MediaType::Sd).map_err(|e| e.to_string())?;
    let ours = titles.iter().filter(|t| is_ours(t.id()));
    Ok(ours.map(|t| (t.id(), t.size())).collect())
}

fn is_installed(am: &Am, title: u64) -> Result<bool, String> {
    Ok(installed(am)?.iter().any(|t| t.0 == title))
}

fn delete(_am: &Am, title: u64) -> Result<(), String> {
    // SAFETY: the service is open, and the title is ours.
    check(unsafe { AM_DeleteTitle(SD, title) })?;
    let mut available = false;
    // SAFETY: as above. The system then has to look at the list of titles again, or it says
    // that the next one is already there. There may be no ticket.
    unsafe {
        AM_DeleteTicket(title);
        AM_QueryAvailableExternalTitleDatabase(&mut available);
    }
    Ok(())
}

/// How much more fits on the SD card, if the system tells.
fn free_space() -> Option<u64> {
    let mut resource = Resource::default();
    // SAFETY: the place is large enough, and lives through the call.
    check(unsafe { FSUSER_GetSdmcArchiveResource(&mut resource) }).ok()?;
    Some(u64::from(resource.free) * u64::from(resource.cluster))
}

/// Puts a save in a title, unless it is already there.
fn fill_title(title: u64, save: &[u8]) -> Result<(), String> {
    if save.is_empty() {
        return Ok(());
    }
    let vault = match Vault::open(title)? {
        Some(vault) => {
            // This way the console also keeps the clock that some games have.
            if vault.get()?.is_some_and(|f| f.is_whole && f.save == save) {
                return Ok(());
            }
            vault
        }
        // The system makes it by itself.
        None if is_blank(save) => return Ok(()),
        None => Vault::create(title)?,
    };
    vault.put(save)
}

type Answer = (Reading<File>, io::Result<Option<Prints>>);

/// Reads a game a little at a time, while the interface keeps moving. It never goes on by
/// itself, so that nothing is being read when the launcher is suspended or closes.
struct Reader {
    /// `None` once the launcher is closing.
    wanted: Option<Sender<Reading<File>>>,
    read: Receiver<Answer>,
    thread: Option<JoinHandle<()>>,
}

impl Reader {
    /// Takes less than a frame.
    const PIECE: usize = 64 * 1024;

    fn new(kit: Arc<Kit>) -> Self {
        let (wanted, requests) = mpsc::channel::<Reading<File>>();
        let (answers, read) = mpsc::channel();
        let thread = thread::spawn(move || {
            run_when_idle();
            for mut reading in requests {
                let found = reading.step(&kit, Self::PIECE);
                if answers.send((reading, found)).is_err() {
                    break;
                }
            }
        });
        Self {
            wanted: Some(wanted),
            read,
            thread: Some(thread),
        }
    }
}

impl Drop for Reader {
    fn drop(&mut self) {
        // The card must not be in use when the services close.
        self.wanted = None;
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// The game that is being read before the user starts it.
struct Target {
    rom: PathBuf,
    stamp: Stamp,
    /// `None` while the reader has it.
    reading: Option<Reading<File>>,
}

/// What it takes to make titles, once one is needed.
#[derive(Default)]
pub struct Maker {
    kit: Option<Arc<Kit>>,
    reader: Option<Reader>,
    target: Option<Target>,
    is_reading: bool,
}

impl Maker {
    fn kit(&mut self) -> io::Result<Arc<Kit>> {
        if let Some(kit) = &self.kit {
            return Ok(kit.clone());
        }
        let kit = Kit::new(system::carried(TEMPLATE)?, system::carried(gba::DATABASE)?);
        let kit = Arc::new(kit.ok_or_else(|| io::Error::other(TEMPLATE))?);
        self.kit = Some(kit.clone());
        Ok(kit)
    }

    /// Takes what the reader is done with. Returns what is known of a game now.
    fn collect(&mut self, answer: Answer) -> Option<(PathBuf, Stamp, Prints)> {
        self.is_reading = false;
        let (reading, found) = answer;
        // It may be of a game that was selected before.
        let target = self.target.as_mut().filter(|t| t.reading.is_none())?;
        match found {
            Ok(None) => target.reading = Some(reading),
            // If there is a problem, the user hears of it when starting the game.
            Err(_) => self.target = None,
            Ok(Some(prints)) => {
                let target = self.target.take()?;
                return Some((target.rom, target.stamp, prints));
            }
        }
        None
    }
}

/// How the making of a title ends.
enum Made {
    Title(Prints),
    /// The user has stopped it.
    Stopped,
    /// The system did not accept it. Another title may do.
    Refused(String),
}

impl App<'_> {
    /// Starts the selected GBA game. It begins when the launcher ends.
    pub fn start_title(&mut self) -> Flow {
        match self.ready_title() {
            Ok(Some(title)) => {
                self.record();
                self.play(Sound::Play);
                // SAFETY: APT is open as long as the launcher runs.
                unsafe { aptSetChainloader(title, SD) };
                return Flow::Launch;
            }
            Ok(None) => self.play(Sound::Close),
            Err(problem) => self.complain(problem),
        }
        Flow::Stay
    }

    /// The title of the selected game, with the save of the slot in use. `None` if the user
    /// has stopped it.
    fn ready_title(&mut self) -> Result<Option<u64>, String> {
        self.withdraw()?;
        let text = self.text();
        let failed = |error: String| fill(text.title_failed, error);
        let Some(game) = self.selected_game().cloned() else {
            return Ok(None);
        };
        let home = match self.save_place() {
            Some(place) => place.file(&game.path, self.selected_tweaks().save_slot),
            None => self.library.first_save(&game),
        };
        let _awake = Awake::new();
        let result = self.make_ready(&game);
        self.working = None;
        let Some((title, kind)) = result? else {
            return Ok(None);
        };
        let (save, file) = save_for(&home, kind).map_err(|e| failed(e.to_string()))?;
        if let Err(problem) = fill_title(title, &save) {
            // The next time, it is made again. The save is still in its file.
            if let Ok(am) = Am::new() {
                let _ = self.remove_title(&am, title);
            }
            return Err(failed(problem));
        }
        let noted = self.titles.start(title, &home, &save, file.as_deref());
        noted.map_err(|e| failed(e.to_string()))?;
        self.is_prepared = true;
        Ok(Some(title))
    }

    fn make_ready(&mut self, game: &Game) -> Result<Option<(u64, SaveKind)>, String> {
        let text = self.text();
        let failed = |error: String| fill(text.title_failed, error);
        let am = Am::new().map_err(|e| failed(e.to_string()))?;
        if let Some(ready) = self.titles.find(&game.path) {
            let (title, kind) = (ready.title, ready.save);
            if is_installed(&am, title).map_err(failed)? {
                return Ok(Some((title, kind)));
            }
        }
        let kit = self.maker.kit().map_err(|e| failed(e.to_string()))?;
        self.wait_for_reader();
        let stamp = Stamp::dated(&game.path).map_err(|e| failed(e.to_string()))?;
        let known = self.prints.get(&game.path, stamp);
        let mut known = known.filter(|prints| kit.knows(prints));
        let name = game.path.to_string_lossy();
        let mut tried = Vec::new();
        let mut problem = String::new();
        for other in 0.. {
            let title = match &known {
                Some(prints) => prints.title,
                None => title_for(&name, other),
            };
            let own = self.titles.to_remove(&game.path);
            let is_of_another = self.titles.is_known(title) && !own.contains(&title);
            if is_of_another || tried.contains(&title) {
                known = None;
                continue;
            }
            match self.make_title(&am, &kit, game, stamp, title, known.take())? {
                Made::Title(prints) => return Ok(Some((prints.title, prints.save))),
                Made::Stopped => return Ok(None),
                Made::Refused(error) => problem = error,
            }
            tried.push(title);
            if tried.len() == TRIES {
                break;
            }
        }
        Err(failed(problem))
    }

    /// Makes the title of a game, while telling how it goes. The message of the error is for
    /// the user.
    fn make_title(
        &mut self,
        am: &Am,
        kit: &Kit,
        game: &Game,
        stamp: Stamp,
        title: u64,
        known: Option<Prints>,
    ) -> Result<Made, String> {
        let text = self.text();
        let failed = |error: &dyn std::fmt::Display| fill(text.title_failed, error);
        let mut rom = File::open(&game.path).map_err(|e| failed(&e))?;
        self.check_space(am, game, stamp.size)?;
        let started = Instant::now();
        let mut shown = None;

        let mut forecast = Forecast::new(stamp.size, 0.0);
        let prints = match known {
            Some(prints) => prints,
            None => {
                let ahead = self.take_ahead(&game.path, stamp, title);
                let mut reading = match ahead {
                    Some(reading) => reading,
                    None => {
                        let rom = File::open(&game.path).map_err(|e| failed(&e))?;
                        Reading::new(rom, title).map_err(|e| failed(&e))?
                    }
                };
                let (before, total) = reading.progress();
                let to_read = total - before;
                forecast = Forecast::new(stamp.size, to_read as f32 / total as f32);
                loop {
                    let done = (reading.progress().0 - before) as f32 / to_read as f32;
                    self.show_making(game, &forecast, (done, 0.0), started, &mut shown);
                    if system::wants_to_stop() {
                        // Less is left the next time.
                        self.maker.target = Some(Target {
                            rom: game.path.clone(),
                            stamp,
                            reading: Some(reading),
                        });
                        return Ok(Made::Stopped);
                    }
                    if let Some(prints) = reading.step(kit, PIECE).map_err(|e| failed(&e))? {
                        let path = game.path.clone();
                        self.prints.insert(path, stamp, prints.clone());
                        break prints;
                    }
                }
            }
        };

        for old in self.titles.to_remove(&game.path) {
            self.remove_title(am, old).map_err(|e| failed(&e))?;
        }
        self.remove_title(am, title).map_err(|e| failed(&e))?;
        let plan = Plan::new(kit, stamp.size, &prints);
        let mut cia = match Cia::start(MediaType::Sd) {
            Ok(cia) => cia,
            Err(error) => return Ok(Made::Refused(error)),
        };
        let is_whole = plan.write(&mut rom, &mut cia, |written| {
            let written = written as f32 / stamp.size as f32;
            self.show_making(game, &forecast, (1.0, written), started, &mut shown);
            !system::wants_to_stop()
        });
        match is_whole {
            Ok(true) => {}
            Ok(false) => return Ok(Made::Stopped),
            Err(error) => return Ok(Made::Refused(error.to_string())),
        }
        if let Err(error) = cia.finish() {
            return Ok(Made::Refused(error));
        }
        self.titles
            .add(&game.path, &prints)
            .map_err(|e| failed(&e))?;
        Ok(Made::Title(prints))
    }

    /// Before the user waits for nothing.
    fn check_space(&self, am: &Am, game: &Game, len: u64) -> Result<(), String> {
        let text = self.text();
        let titles = installed(am).map_err(|error| fill(text.title_failed, error))?;
        let old = self.titles.to_remove(&game.path);
        let old = titles.iter().filter(|(title, _)| old.contains(title));
        let freed: u64 = old.map(|(_, size)| size).sum();
        let needed = len + SPARE;
        if free_space().is_some_and(|free| free + freed < needed) {
            return Err(fill(text.title_full, needed.div_ceil(1 << 20)));
        }
        Ok(())
    }

    /// `parts` is how much has been read, and how much has been written.
    fn show_making(
        &mut self,
        game: &Game,
        forecast: &Forecast,
        parts: (f32, f32),
        started: Instant,
        shown: &mut Option<Instant>,
    ) {
        if shown.is_some_and(|s: Instant| s.elapsed() < DRAWN_EVERY) {
            return;
        }
        let text = self.text();
        let done = forecast.done(parts.0, parts.1);
        self.working = Some(Work {
            what: text.title_making,
            done,
            wait: Some(Wait {
                line: game.title(self.language()),
                why: text.title_why,
                left: forecast.left(done, started.elapsed()),
                can_stop: true,
            }),
            is_game: true,
        });
        self.draw(0.0);
        *shown = Some(Instant::now());
    }

    /// Removes a title of ours, if it is there. No save is lost: that of the last game has
    /// been taken back before, and those of titles that we do not remember are kept.
    fn remove_title(&mut self, am: &Am, title: u64) -> Result<(), String> {
        if is_installed(am, title)? {
            if !self.titles.is_known(title)
                && let Some(vault) = Vault::open(title)?
                && let Some(found) = vault.get()?
            {
                rescue(&self.root, title, &found.save).map_err(|e| e.to_string())?;
            }
            delete(am, title)?;
        }
        self.titles.remove(title).map_err(|e| e.to_string())
    }

    /// Closes the file of the game that is being read, if any.
    pub fn stop_reading(&mut self) {
        self.wait_for_reader();
        self.maker.target = None;
    }

    /// Removes the title of a game that has been deleted.
    pub fn remove_title_of(&mut self, rom: &Path) -> Result<(), String> {
        let Some(title) = self.titles.of(rom) else {
            return Ok(());
        };
        self.withdraw()?;
        let am = Am::new().map_err(|e| e.to_string())?;
        self.remove_title(&am, title)
    }

    /// How many games are ready, and how many bytes they take.
    pub fn count_titles(&mut self) {
        let titles = Am::new().ok().and_then(|am| installed(&am).ok());
        let titles = titles.unwrap_or_default();
        self.ready = (titles.len(), titles.iter().map(|t| t.1).sum());
    }

    /// Removes the games that are ready, after the user has agreed.
    pub fn remove_titles(&mut self) {
        let result = self.withdraw().and_then(|()| {
            let text = self.text();
            let failed = |error: String| fill(text.delete_failed, error);
            let am = Am::new().map_err(|e| failed(e.to_string()))?;
            let _awake = Awake::new();
            for (title, _) in installed(&am).map_err(failed)? {
                self.remove_title(&am, title).map_err(failed)?;
            }
            Ok(())
        });
        self.show_settings(Setting::Start);
        match result {
            Ok(()) => self.play(Sound::Close),
            Err(problem) => self.complain(problem),
        }
    }

    /// Puts the save of the game played last in the file of its slot, which is returned if it
    /// has changed.
    pub fn take_back(&mut self) -> Result<Option<PathBuf>, String> {
        let Some(lent) = self.titles.lent().cloned() else {
            return Ok(None);
        };
        let am = Am::new().map_err(|e| e.to_string())?;
        let mut found = None;
        // If the user has removed it, there is nothing to take.
        if is_installed(&am, lent.title)?
            && let Some(vault) = Vault::open(lent.title)?
        {
            found = vault.get()?;
        }
        let text = |error: io::Error| error.to_string();
        let mut changed = None;
        let mut aside = None;
        match found {
            Some(found) if found.is_whole => {
                changed = lent.give_back(&found.save).map_err(text)?;
            }
            Some(found) => aside = Some(lent.set_aside(&found.save).map_err(text)?),
            None => {}
        }
        self.titles.settle().map_err(text)?;
        // The user hears of it once, since the file of the slot is as it was.
        aside.map_or(Ok(changed), |file| Err(file.display().to_string()))
    }

    /// Once the selection rests on a GBA game, reads it for when the user starts it.
    pub fn read_ahead(&mut self) {
        /// In frames.
        const REST: u32 = 45;
        if self.maker.is_reading {
            let answer = self.maker.reader.as_ref().map(|r| r.read.try_recv());
            let Some(Ok(answer)) = answer else {
                return;
            };
            if let Some((rom, stamp, prints)) = self.maker.collect(answer) {
                self.prints.insert(rom, stamp, prints);
            }
        }
        let is_shown = matches!(self.view, View::Games) && self.console == Some(Console::Gba);
        if !is_shown || self.config.gba_start != GbaStart::Title || self.still < REST {
            return;
        }
        if self.still == REST {
            self.choose_target();
        }
        let selected = self.library.games.get(self.games.selected);
        let maker = &mut self.maker;
        let target = maker.target.as_mut();
        let Some(target) = target.filter(|t| selected.is_some_and(|g| g.path == t.rom)) else {
            return;
        };
        if let Some(wanted) = maker.reader.as_ref().and_then(|r| r.wanted.as_ref())
            && let Some(reading) = target.reading.take()
        {
            maker.is_reading = wanted.send(reading).is_ok();
        }
    }

    /// Decides whether there is anything to read of the selected game.
    fn choose_target(&mut self) {
        let Some(game) = self.library.games.get(self.games.selected) else {
            return;
        };
        let rom = game.path.clone();
        if self.maker.target.as_ref().is_some_and(|t| t.rom == rom) {
            return;
        }
        if self.maker.is_reading || self.titles.find(&rom).is_some() {
            return;
        }
        let (Ok(kit), Ok(stamp)) = (self.maker.kit(), Stamp::dated(&rom)) else {
            return;
        };
        let known = self.prints.get(&rom, stamp);
        if known.is_some_and(|prints| kit.knows(&prints)) {
            return;
        }
        let title = title_for(&rom.to_string_lossy(), 0);
        let reading = File::open(&rom).and_then(|file| Reading::new(file, title));
        self.maker.target = reading.ok().map(|reading| Target {
            rom,
            stamp,
            reading: Some(reading),
        });
        let reader = &mut self.maker.reader;
        reader.get_or_insert_with(|| Reader::new(kit));
    }

    /// It is about to be done.
    fn wait_for_reader(&mut self) {
        if !self.maker.is_reading {
            return;
        }
        let answer = self.maker.reader.as_ref().map(|r| r.read.recv());
        if let Some(Ok(answer)) = answer
            && let Some((rom, stamp, prints)) = self.maker.collect(answer)
        {
            self.prints.insert(rom, stamp, prints);
        }
    }

    /// What has already been read of a game for this title.
    fn take_ahead(&mut self, rom: &Path, stamp: Stamp, title: u64) -> Option<Reading<File>> {
        let target = self.maker.target.take()?;
        let is_same = target.rom == rom && target.stamp == stamp;
        target
            .reading
            .filter(|reading| is_same && reading.title() == title)
    }
}
