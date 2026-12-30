//! New versions of the launcher: looking for one, and putting it in the place of this one.

use std::io;
use std::time::{Duration, Instant};

use conchiglia_3ds::http::Http;
use conchiglia_3ds::text::fill;
use conchiglia_3ds::tls::Distrust;
use conchiglia_3ds::update::{self, Form};
use conchiglia_core::update::{Asset, Release, Version, latest};
use ctru::services::am::Am;
use ctru::services::fs::MediaType;

use super::audio::Sound;
use super::input::Action;
use super::{App, Flow, Link, Wait, Web, Work, net, now, system};

/// How often the progress is drawn. More would slow the download down.
const DRAWN_EVERY: Duration = Duration::from_millis(100);

/// A new version that the user has not accepted yet.
#[derive(Clone)]
pub struct Offer {
    pub version: Version,
    pub file: Asset,
}

/// As people say it.
pub fn megabytes(bytes: u64) -> String {
    let tenths = bytes.div_ceil((1 << 20) / 10);
    format!("{}.{} MB", tenths / 10, tenths % 10)
}

impl App<'_> {
    /// What went wrong with the network, for the user.
    pub fn explain_transfer(&self, error: &io::Error) -> String {
        let text = self.text();
        match Distrust::of(error) {
            Some(Distrust::Certificate) => text.cloud_certificate.to_owned(),
            Some(Distrust::Date) => text.cloud_date.to_owned(),
            None => error.to_string(),
        }
    }

    /// Asks for the last release, and remembers its number.
    fn last_release(&mut self) -> Result<Release, String> {
        self.show_work(self.text().update_looking, 0.0);
        let answer = self.network().and_then(|_network| {
            let http: Web = Http::new(net::open as _);
            let release = update::look(&http, &latest("conchiglia-3ds"), &self.form);
            release.map_err(|error| self.explain_transfer(&error))
        });
        self.working = None;
        if let Ok(release) = &answer {
            self.config.updates.checked = now();
            self.config.updates.latest = release.version.to_string();
            self.save_config();
        }
        answer
    }

    /// Looks for a new version, because the user has asked.
    pub fn look_for_updates(&mut self) -> Flow {
        self.play(Sound::Click);
        let text = self.text();
        match self.last_release() {
            Ok(release) if release.version > update::current() => self.offer(release),
            Ok(_) => self.announce(text.update_none.to_owned()),
            Err(problem) => self.complain(fill(text.update_failed, problem)),
        }
        Flow::Stay
    }

    /// The same when the launcher opens, if the user wants that. Only says something if there is
    /// a version that was not known yet: a problem with the network is not worth a window.
    pub fn look_at_start(&mut self) {
        if !self.config.updates.is_due(now()) || self.link == Link::Down {
            return;
        }
        let known = self.config.updates.newer();
        let Ok(release) = self.last_release() else {
            return;
        };
        let newer = self.config.updates.newer();
        if newer.is_some() && newer != known && self.message.is_none() {
            self.offer(release);
        }
    }

    fn offer(&mut self, Release { version, file }: Release) {
        let text = self.text();
        match file {
            None => self.complain(fill(text.update_by_hand, version)),
            Some(_) if !self.form.is_on_console() => {
                self.complain(text.update_elsewhere.to_owned());
            }
            Some(file) => {
                self.play(Sound::Open);
                self.asking_update = Some(Offer { version, file });
            }
        }
    }

    pub fn answer_update(&mut self, action: Action) -> Flow {
        match action {
            Action::Confirm => {
                if let Some(offer) = self.asking_update.take() {
                    return self.update(&offer);
                }
            }
            Action::Back | Action::Select | Action::Quit => {
                self.asking_update = None;
                self.play(Sound::Close);
            }
            _ => {}
        }
        Flow::Stay
    }

    /// Puts a new version in the place of this one. The one in the HOME menu starts by itself.
    fn update(&mut self, Offer { version, file }: &Offer) -> Flow {
        let text = self.text();
        self.play(Sound::Click);
        let mut is_stopped = false;
        let result = self.get(file, &mut is_stopped);
        self.working = None;
        match (result, &self.form) {
            (Err(_), _) if is_stopped => self.play(Sound::Close),
            (Err(problem), _) => self.complain(fill(text.update_failed, problem)),
            (Ok(()), Form::Title) if system::start_again() => {
                self.play(Sound::Ready);
                return Flow::Launch;
            }
            (Ok(()), _) => self.announce(fill(text.update_ready, version)),
        }
        Flow::Stay
    }

    /// Downloads and installs it. `is_stopped` tells whether the user has changed their mind.
    fn get(&mut self, file: &Asset, is_stopped: &mut bool) -> Result<(), String> {
        let started = Instant::now();
        let mut drawn = None;
        self.show_download(0, file.size, started);
        let _network = self.network()?;
        let http: Web = Http::new(net::open as _);
        let form = self.form.clone();
        let mut each = |done: u64| {
            if done < file.size && drawn.is_some_and(|at: Instant| at.elapsed() < DRAWN_EVERY) {
                return true;
            }
            self.show_download(done, file.size, started);
            drawn = Some(Instant::now());
            *is_stopped = done < file.size && system::wants_to_stop();
            !*is_stopped
        };
        match form {
            Form::File(place) => update::replace(&http, file, &place, each)
                .map_err(|error| self.explain_transfer(&error)),
            Form::Title => {
                let _am = Am::new().map_err(|error| error.to_string())?;
                let mut cia = system::Cia::start(MediaType::Sd)?;
                update::download(&http, file, &mut cia, &mut each)
                    .map_err(|error| self.explain_transfer(&error))?;
                let text = self.text();
                self.working = Some(Work {
                    what: text.update_installing,
                    done: 1.0,
                    wait: Some(Wait {
                        line: String::new(),
                        why: text.update_wait,
                        left: None,
                        can_stop: false,
                    }),
                    is_game: false,
                });
                self.draw(0.0);
                cia.finish()
            }
        }
    }

    fn show_download(&mut self, done: u64, size: u64, started: Instant) {
        let text = self.text();
        let passed = started.elapsed();
        // At first the pace says little.
        let is_known = done > 0 && passed > Duration::from_secs(1);
        let left = is_known.then(|| passed.mul_f64((size - done) as f64 / done as f64));
        self.working = Some(Work {
            what: text.update_loading,
            done: done as f32 / size as f32,
            wait: Some(Wait {
                line: format!("{} / {}", megabytes(done), megabytes(size)),
                why: text.update_safe,
                left,
                can_stop: true,
            }),
            is_game: false,
        });
        self.draw(0.0);
    }
}
