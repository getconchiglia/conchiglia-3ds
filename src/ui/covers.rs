//! Getting the covers of the GBA games, which have no picture of their own.

use std::path::PathBuf;
use std::time::Instant;

use conchiglia_3ds::boxart;
use conchiglia_3ds::config::{cover_file, small_cover_file};
use conchiglia_3ds::consoles;
use conchiglia_3ds::covers;
use conchiglia_3ds::http::Http;
use conchiglia_3ds::text::fill;
use conchiglia_core::nds::Console;

use super::audio::Sound;
use super::{App, Wait, Web, Work, net, system};

/// A cover that is not on the card.
struct Wanted {
    code: String,
    title: String,
    /// Where it goes, and its small copy.
    files: (PathBuf, PathBuf),
}

/// How it went.
#[derive(Default)]
struct Outcome {
    added: usize,
    /// Nobody has them.
    unknown: usize,
    was_stopped: bool,
}

impl App<'_> {
    /// Gets those that are missing, because the user has asked. Those on the card stay as they
    /// are.
    pub(super) fn download_covers(&mut self) {
        let text = self.text();
        if self.config.folder_of(Console::Gba).is_none() {
            self.play(Sound::Open);
            return self.choose_folder(Console::Gba);
        }
        let shown = self.console;
        if self.bring(Console::Gba).is_err() {
            let console = consoles::short(Console::Gba);
            return self.complain(fill(text.folder_missing, console));
        }
        let wanted = self.missing_covers();
        match shown {
            // It has just been in the list, so this does not read anything.
            Some(console) => _ = self.bring(console),
            None => self.park(),
        }
        if wanted.is_empty() {
            return self.announce(text.covers_same.to_owned());
        }

        let mut outcome = Outcome::default();
        let result = self.fetch_covers(&wanted, &mut outcome);
        self.working = None;
        self.forget_covers();
        let mut said = Vec::new();
        if outcome.added > 0 {
            said.push(fill(text.covers_added, outcome.added));
        }
        if outcome.unknown > 0 {
            said.push(fill(text.covers_unknown, outcome.unknown));
        }
        if let Err(problem) = &result {
            said.push(fill(text.covers_failed, problem));
        } else if outcome.was_stopped {
            said.push(text.cloud_stopped.to_owned());
        }
        let said = said.join(" ");
        if result.is_ok() {
            self.announce(said);
        } else {
            self.play(Sound::Error);
            self.message.get_or_insert(said);
        }
    }

    fn missing_covers(&self) -> Vec<Wanted> {
        let mut wanted = Vec::<Wanted>::new();
        for game in &self.library.games {
            let files = cover_file(&self.root, game).zip(small_cover_file(&self.root, game));
            let Some(files) = files.filter(|(file, _)| !file.exists()) else {
                continue;
            };
            // The same game may be there twice.
            if wanted.iter().all(|other| other.files.0 != files.0) {
                wanted.push(Wanted {
                    code: game.info.game_code.clone(),
                    title: game.title(self.language()),
                    files,
                });
            }
        }
        wanted
    }

    fn fetch_covers(&mut self, wanted: &[Wanted], outcome: &mut Outcome) -> Result<(), String> {
        let text = self.text();
        let codes: Vec<_> = wanted.iter().map(|cover| &*cover.code).collect();
        let list = system::carried(boxart::LIST);
        let names = list.and_then(|list| boxart::names(&*list, &codes));
        let names = names.map_err(|error| format!("{}: {error}", boxart::LIST))?;

        let _network = self.network()?;
        let http: Web = Http::new(net::open as _);
        let total = wanted.len();
        let started = Instant::now();
        for (done, cover) in wanted.iter().enumerate() {
            // They are all about as large.
            let left = (done > 0).then(|| started.elapsed() * (total - done) as u32 / done as u32);
            self.working = Some(Work {
                what: text.covers_working,
                done: done as f32 / total as f32,
                wait: Some(Wait {
                    line: format!("{}/{total} · {}", done + 1, cover.title),
                    why: text.covers_from,
                    left,
                    can_stop: true,
                }),
                is_game: false,
            });
            self.draw(0.0);
            if system::wants_to_stop() {
                outcome.was_stopped = true;
                break;
            }
            let (file, copy) = &cover.files;
            let is_there = match names.get(&cover.code) {
                Some(name) => boxart::download(&http, boxart::SITE, name, file)
                    .map_err(|error| self.explain_transfer(&error))?,
                None => false,
            };
            if is_there {
                outcome.added += 1;
                // It takes a while, so better now than when the user goes through the games.
                let _ = covers::read(file, copy);
            } else {
                outcome.unknown += 1;
            }
        }
        Ok(())
    }

    /// Reads them again from the card.
    fn forget_covers(&mut self) {
        self.covers.forget();
        self.retire_covers();
    }
}
