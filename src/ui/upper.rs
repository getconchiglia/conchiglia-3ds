//! The upper screen: what is selected, or what goes on.

use conchiglia_3ds::cheats::{Combo, Trigger};
use conchiglia_3ds::gba_titles::READY;
use conchiglia_3ds::text::Text;

use super::art::{BAR, BATTERY, CHARGE, CHARGE_AT, COVER, LARGE_ICON, Round, SYMBOL};
use super::draw::{ACCENT, Area, FAINT, WHITE};
use super::settings::{Credits, End, Item};
use super::*;

/// Around a picture, and how much of it can be seen on every side.
const FRAME: [Color; 2] = [Color::rgb(224, 224, 229), Color::rgb(206, 207, 214)];
const BORDER: f32 = 5.0;
/// From the sides of the screen to what is in the first line, and its middle.
const EDGE: f32 = 14.0;
const STATUS_MIDDLE: f32 = 19.0;
/// Where everything else is, and where a text begins there.
const PANE: Area = Area::new(24.0, 38.0, 352.0, 174.0);
const FIRST_LINE: f32 = 56.0;

/// Where the next line goes.
pub struct Column {
    pub x: f32,
    pub y: f32,
    pub width: f32,
}

impl Column {
    pub fn new(x: f32, y: f32, width: f32) -> Self {
        Self { x, y, width }
    }

    /// Puts something this tall in the middle.
    fn center(&mut self, height: f32) {
        self.y = PANE.y + ((PANE.height - height) / 2.0).max(0.0).round();
    }
}

/// What is said about a game.
struct Facts {
    title: String,
    publisher: String,
    /// Its code, and how much room it takes.
    size: String,
    has_save: bool,
    /// Whether there is one, or which slot is in use.
    save: String,
    /// When that was the last time, if ever.
    played: Option<String>,
}

impl App<'_> {
    pub fn draw_upper(&self) {
        let text = self.text();
        if let View::Scan(Scan {
            seen: Some(seen), ..
        }) = &self.view
        {
            return self.draw_viewfinder(seen);
        }
        self.draw_status(&self.title(text));
        let page = || Column::new(PANE.x, FIRST_LINE, PANE.width);
        if let Some(restart) = &self.restart {
            let back = fill(text.after_back, restart.button.name());
            return self.draw_after(text.after_save, &back, page());
        }
        if self.working.as_ref().is_some_and(|work| work.is_game) {
            return self.draw_after(text.after_home, text.after_open, page());
        }
        let game = self.selected_game();
        match &self.view {
            View::Folders(FolderList { browser, .. }) => {
                let mut column = page();
                let folder = shown(browser.current());
                self.write(&mut column, Font::Title, 2, TEXT, &folder);
                column.y += 4.0;
                let (count, here, help) = match browser.console() {
                    Some(_) => (browser.roms, text.roms_here, text.folder_help),
                    None => (browser.files.len(), text.cheats_here, text.cheats_help),
                };
                let color = if count > 0 { GOOD } else { MUTED };
                self.write(&mut column, Font::Body, 1, color, &fill(here, count));
                column.y += 8.0;
                self.write(&mut column, Font::Body, 4, MUTED, help);
            }
            View::Typing(typing) => {
                let mut column = page();
                self.write(&mut column, Font::Title, 1, TEXT, self.typed(typing));
                column.y += 6.0;
                for line in typing.lines.iter().take(6) {
                    let (x, y) = (column.x, column.y);
                    self.canvas
                        .text(Font::Body, x, y, ACCENT, Align::Left, line);
                    column.y += Font::Body.line();
                }
            }
            View::Slots(list) => {
                if let Some(game) = game {
                    self.draw_slot(game, list.slots.get(self.list.selected));
                }
            }
            View::Settings(section) => self.draw_setting(*section, page()),
            View::Cheats(list) if let Some(about) = list.about(self.list.selected) => {
                self.draw_about(&about);
            }
            // Its settings do not hide the game: it is still there behind them.
            _ => match game {
                Some(game) => {
                    self.draw_game(game);
                    if matches!(self.view, View::Games) {
                        self.draw_count();
                    }
                }
                None => self.draw_console(),
            },
        }
    }

    fn title(&self, text: &Text) -> String {
        let title = match &self.view {
            View::Games => consoles::name(self.console_shown()),
            View::Settings(section) => self.section_name(*section),
            View::Tweaks(part, _) => self.part_name(*part),
            View::Keys => text.buttons,
            View::Cheats(_) => text.cheats,
            View::Slots(_) => text.slot_ask,
            View::Typing(Typing {
                what: Typed::Slot(_),
                ..
            }) => text.slots,
            View::Scan(_) | View::Typing(_) => text.cloud,
            View::Folders(list) => match list.browser.console() {
                Some(console) => return fill(text.choose_folder, consoles::short(console)),
                None => text.cheats_choose,
            },
        };
        title.to_owned()
    }

    // ---- What everything is made of -------------------------------------------------------

    /// Writes in a column, on no more than `max` lines.
    pub fn write(&self, column: &mut Column, font: Font, max: usize, color: Color, text: &str) {
        for line in self.lines(font, text, column.width, max).iter() {
            self.canvas
                .text(font, column.x, column.y, color, Align::Left, line);
            column.y += font.line();
        }
    }

    /// How tall it would be.
    fn height(&self, font: Font, max: usize, width: f32, text: &str) -> f32 {
        self.lines(font, text, width, max).len() as f32 * font.line()
    }

    /// One line, in smaller letters if there is no room otherwise.
    pub fn fitted(&self, room: f32, text: &str) -> (Font, Lines) {
        let font = if self.canvas.width(Font::Body, text) <= room {
            Font::Body
        } else {
            Font::Small
        };
        (font, self.lines(font, text, room, 1))
    }

    /// A dot beside a text with the same middle.
    pub fn draw_dot(&self, x: f32, middle: f32, color: Color) {
        const SIDE: f32 = 8.0;
        let y = (middle - SIDE / 2.0).round();
        self.canvas
            .stencil(&self.art.dot, x, y, (SIDE, SIDE), [color; 2]);
    }

    /// Something short with a dot in its color.
    fn draw_state(&self, column: &mut Column, color: Color, text: &str) {
        self.draw_dot(column.x, column.y + Font::Small.middle(), color);
        let mut beside = Column::new(column.x + 13.0, column.y, column.width - 13.0);
        self.write(&mut beside, Font::Small, 1, color, text);
        column.y = beside.y;
    }

    // ---- The first line -------------------------------------------------------------------

    /// What this is, the clock and the state of everything.
    fn draw_status(&self, title: &str) {
        const APART: f32 = 9.0;
        let middle = STATUS_MIDDLE;
        let write = |x, text: &str| {
            self.canvas
                .label(Font::Body, x, middle, TEXT, Align::Right, text);
            x - self.canvas.width(Font::Body, text).ceil()
        };
        let minutes = now() / 60;
        let clock = format!("{:02}:{:02}", minutes / 60 % 24, minutes % 60);
        let mut x = write(400.0 - EDGE, &clock) - APART - 2.0;
        if let Some(battery) = self.battery {
            x -= BATTERY.0;
            self.draw_battery(battery, x, middle);
            x = write(x - 5.0, &format!("{}%", battery.percent)) - APART - 2.0;
        }
        if self.config.cloud.is_ready() {
            let cloud = self.art.cloud();
            let (width, height) = cloud.size();
            x -= width;
            let color = match self.link {
                Link::Unknown => MUTED,
                Link::Good => ACCENT,
                Link::Down => WARN,
            };
            let y = (middle - height / 2.0).round();
            self.canvas
                .stencil(cloud, x, y, (width, height), [color; 2]);
            x -= APART;
        }
        let (font, lines) = self.fitted(x - EDGE, title);
        self.canvas
            .label(font, EDGE, middle, TEXT, Align::Left, &lines[0]);
    }

    /// Lightning while it is charging.
    fn draw_battery(&self, battery: Battery, x: f32, middle: f32) {
        if battery.is_charging {
            let side = SYMBOL as f32;
            let (x, y) = (x + (BATTERY.0 - side) / 2.0, middle - side / 2.0);
            let bolt = &self.art.bolt;
            return self
                .canvas
                .stencil(bolt, x.round(), y.round(), (side, side), [GOOD; 2]);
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

    /// Where the selected game is among the others, and their order.
    fn draw_count(&self) {
        const MIDDLE: f32 = 225.5;
        let text = self.text();
        let sort = match self.config.sort {
            SortMode::Recent => text.by_recent,
            _ => text.by_title,
        };
        let (at, len) = (self.games.selected + 1, self.library.games.len());
        let (count, right) = (format!("{at} / {len} · {sort}"), 400.0 - EDGE);
        self.canvas
            .label(Font::Small, right, MIDDLE, MUTED, Align::Right, &count);
    }

    // ---- Games ----------------------------------------------------------------------------

    /// The cover or the icon of a game in a frame. Returns the column beside it.
    fn draw_picture(&self, game: &Game) -> Column {
        let left = PANE.x - BORDER;
        let (_, middle) = PANE.middle();
        let key = game.key();
        let cover = self.cover_of(&key).and_then(|cover| cover.whole.as_ref());
        let (width, height) = cover.map_or((LARGE_ICON + 8.0, LARGE_ICON + 8.0), Texture::size);
        // Taller ones leave more room beside them.
        let column = (width + 2.0 * BORDER).max(LARGE_ICON + 8.0 + 2.0 * BORDER);
        let area = Area::new(
            left + ((column - width) / 2.0).round(),
            (middle - height / 2.0).round(),
            width,
            height,
        );
        self.art
            .raised(self.canvas, Round::Small, area.grown(BORDER), FRAME);
        match cover {
            Some(cover) => self.canvas.image(cover, area.x, area.y),
            None => self.art.icon(self.canvas, &key, area, true),
        }
        let x = left + column + 18.0;
        Column::new(x, 0.0, 400.0 - EDGE - x)
    }

    fn facts(&self, game: &Game) -> Facts {
        let (text, language) = (self.text(), self.language());
        let slot = self.selected_tweaks().save_slot;
        let has_save = match slots::file(&game.path, slot) {
            None => game.save.is_some(),
            Some(file) => game.sidecars.contains(&file),
        };
        let save = match slot {
            0 if has_save => text.save_yes.to_owned(),
            0 => text.save_no.to_owned(),
            _ => {
                let shared = game.shared_key.as_ref();
                let key = shared.map(|shared| slots::key(shared, slot));
                let name = key.and_then(|key| self.shared.names.get(&key));
                self.slot_name(slot, name)
            }
        };
        let megabytes = format!("{} MB", game.size.div_ceil(1 << 20));
        let mut size = vec![&*game.info.game_code, &megabytes];
        size.retain(|fact| !fact.is_empty());
        let played = self.stats.get(&game.key());
        let played = played.map(|stats| text::date(language, stats.last_played, now()));
        Facts {
            title: game.title(language),
            publisher: game.info.publisher(language).unwrap_or_default(),
            size: size.join(" · "),
            has_save,
            save,
            // The date stays in one piece.
            played: played.map(|date| fill(text.played, date.replace(' ', "\u{A0}"))),
        }
    }

    fn draw_game(&self, game: &Game) {
        let facts = self.facts(game);
        let mut column = self.draw_picture(game);
        let width = column.width;
        let (title, publisher) = (&facts.title, &facts.publisher);
        // Long titles get smaller letters rather than being cut.
        let font = if self.lines(Font::Title, title, width, 4).len() > 3 {
            Font::Body
        } else {
            Font::Title
        };
        let small = Font::Small;
        let mut height = self.height(font, 3, width, title) + 3.0 + 9.0 + 2.0 * small.line();
        if !publisher.is_empty() {
            height += Font::Body.line();
        }
        if let Some(played) = &facts.played {
            height += self.height(small, 2, width, played);
        }
        column.center(height);
        self.write(&mut column, font, 3, TEXT, title);
        column.y += 3.0;
        if !publisher.is_empty() {
            self.write(&mut column, Font::Body, 1, MUTED, publisher);
        }
        column.y += 9.0;
        self.write(&mut column, small, 1, MUTED, &facts.size);
        if let Some(played) = &facts.played {
            self.write(&mut column, small, 2, MUTED, played);
        }
        let color = if facts.has_save { GOOD } else { MUTED };
        self.draw_state(&mut column, color, &facts.save);
    }

    /// What is in a slot, or what a new one is for.
    fn draw_slot(&self, game: &Game, slot: Option<&Slot>) {
        let text = self.text();
        let mut column = self.draw_picture(game);
        let width = column.width;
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
        let is_shared = slot.is_some_and(|s| s.is_shared);
        let small = Font::Small;
        let mut height = small.line() + self.height(Font::Title, 2, width, &name) + 6.0;
        for (_, line) in &lines {
            height += self.height(small, 5, width, line);
        }
        if is_shared {
            height += 6.0 + small.line();
        }
        column.center(height);
        let title = game.title(self.language());
        self.write(&mut column, small, 1, MUTED, &title);
        self.write(&mut column, Font::Title, 2, TEXT, &name);
        column.y += 6.0;
        for (color, line) in &lines {
            self.write(&mut column, small, 5, *color, line);
        }
        if is_shared {
            column.y += 6.0;
            self.draw_state(&mut column, GOOD, text.slot_shared);
        }
    }

    /// A console whose games are not there, and how to choose them.
    fn draw_console(&self) {
        let text = self.text();
        let console = self.console_shown();
        let icon = &self.art.consoles[consoles::place(console)];
        let y = PANE.y + (PANE.height - COVER) / 2.0;
        self.canvas.image(icon, PANE.x, y.round());
        let x = PANE.x + COVER + 20.0;
        let mut column = Column::new(x, 0.0, 400.0 - EDGE - x);
        let width = column.width;
        let folder = self.config.folder_of(console).map(shown);
        let (font, what) = match &folder {
            Some(folder) => (Font::Body, &**folder),
            None => (Font::Title, consoles::name(console)),
        };
        let help = match &folder {
            Some(_) => fill(text.no_games, consoles::short(console)),
            None => text.folder_none.to_owned(),
        };
        let small = Font::Small;
        column
            .center(self.height(font, 3, width, what) + 8.0 + self.height(small, 6, width, &help));
        self.write(&mut column, font, 3, TEXT, what);
        column.y += 8.0;
        self.write(&mut column, small, 6, MUTED, &help);
    }

    /// What to know before the launcher is gone.
    fn draw_after(&self, save: &str, back: &str, mut column: Column) {
        let text = self.text();
        if let Some(game) = self.selected_game() {
            let title = game.title(self.language());
            self.write(&mut column, Font::Small, 1, MUTED, &title);
            column.y += 2.0;
        }
        self.write(&mut column, Font::Title, 1, TEXT, text.after_title);
        column.y += 4.0;
        self.write(&mut column, Font::Body, 3, TEXT, save);
        column.y += 6.0;
        self.write(&mut column, Font::Small, 2, MUTED, back);
        if self.config.cloud.is_ready() && self.has_slots() {
            self.write(&mut column, Font::Small, 1, MUTED, text.after_cloud);
        }
    }

    // ---- Everything else ------------------------------------------------------------------

    /// The selected setting: what it is now, and what there is to know about it.
    fn draw_setting(&self, section: Section, mut column: Column) {
        let text = self.text();
        let Some(setting) = self.setting() else {
            return;
        };
        // While choosing, the one that would be chosen.
        let chosen = self.choice.as_ref().map(|choice| choice.place.selected);
        match setting {
            Setting::Method => {
                let now = usize::from(address::is_secure(&self.config.cloud.server));
                let now = chosen.unwrap_or(now);
                let ways = [
                    (METHODS[0], text.cloud_http, now == 0),
                    (METHODS[1], text.cloud_https, now == 1),
                ];
                return self.draw_ways(column, text.cloud_method, ways);
            }
            Setting::Start => {
                let title = fill(text.gba_title, READY);
                let mut ways = GbaStart::ALL.map(|way| {
                    let help = match way {
                        GbaStart::Title => &title,
                        GbaStart::Restart => text.gba_restart,
                    };
                    (way.name(), help, way == self.config.gba_start)
                });
                if let Some(chosen) = chosen {
                    for (at, way) in ways.iter_mut().enumerate() {
                        way.2 = at == chosen;
                    }
                }
                return self.draw_ways(column, text.gba_start, ways);
            }
            Setting::Open(Section::Cloud) => return self.draw_account(column),
            Setting::Open(Section::Updates) | Setting::Look => return self.draw_versions(column),
            _ if matches!(section, Section::Cloud | Section::Account) => {
                return self.draw_account(column);
            }
            // What is behind a tile.
            Setting::Open(section) => {
                self.write(
                    &mut column,
                    Font::Title,
                    1,
                    TEXT,
                    self.section_name(section),
                );
                column.y += 6.0;
                let mut items = Vec::new();
                for setting in self.settings_of(section) {
                    let Item { name, value, end } = self.item(setting);
                    let value = match end {
                        End::Switch(true) => text.on.to_owned(),
                        End::Switch(false) if value.is_empty() => text.off.to_owned(),
                        _ => value,
                    };
                    if !value.is_empty() {
                        items.push((name, value));
                    }
                }
                // They have to fit.
                let apart = if items.len() > 3 { 0.0 } else { 5.0 };
                for (name, value) in &items {
                    self.write(&mut column, Font::Small, 1, MUTED, name);
                    self.write(&mut column, Font::Body, 1, TEXT, value);
                    column.y += apart;
                }
                return;
            }
            _ => {}
        }
        let Item { name, value, end } = self.item(setting);
        let (color, value) = match end {
            End::Switch(true) => (GOOD, text.on.to_owned()),
            End::Switch(false) if value.is_empty() => (MUTED, text.off.to_owned()),
            End::Switch(false) => (WARN, value),
            _ => (ACCENT, value),
        };
        self.write(&mut column, Font::Title, 2, TEXT, &name);
        column.y += 6.0;
        if !value.is_empty() {
            self.write(&mut column, Font::Body, 2, color, &value);
            column.y += 8.0;
        }
        if let Some(about) = self.about(setting) {
            self.write(&mut column, Font::Body, 5, MUTED, about);
        }
        if let Some(credits) = self.credits(setting) {
            let Credits {
                what,
                license,
                address,
            } = credits;
            self.write(&mut column, Font::Body, 3, TEXT, what);
            column.y += 8.0;
            let license = fill(text.license, license);
            self.write(&mut column, Font::Small, 1, MUTED, &license);
            self.write(&mut column, Font::Small, 2, MUTED, address);
        }
    }

    /// This version and the last one.
    fn draw_versions(&self, mut column: Column) {
        let text = self.text();
        let updates = &self.config.updates;
        self.write(&mut column, Font::Title, 1, TEXT, text.updates);
        column.y += 6.0;
        let yours = fill(text.update_yours, update::current());
        self.write(&mut column, Font::Body, 1, TEXT, &yours);
        column.y += 4.0;
        match updates.newer() {
            Some(version) => {
                let there = fill(text.update_there, version);
                self.draw_state(&mut column, ACCENT, &there);
            }
            None if updates.checked > 0 => self.draw_state(&mut column, GOOD, text.update_none),
            None => self.draw_state(&mut column, MUTED, text.update_never),
        }
        if updates.checked > 0 {
            self.write(&mut column, Font::Small, 1, MUTED, &self.last_look());
        }
        column.y += 8.0;
        self.write(&mut column, Font::Small, 4, MUTED, text.update_from);
    }

    /// Two ways to do something and what they are good for, with the chosen one in evidence.
    fn draw_ways(&self, mut column: Column, title: &str, ways: [(&str, &str, bool); 2]) {
        self.write(&mut column, Font::Title, 1, TEXT, title);
        column.y += 6.0;
        for (name, help, is_chosen) in ways {
            let (color, about) = if is_chosen {
                (ACCENT, TEXT)
            } else {
                (MUTED, MUTED)
            };
            self.draw_dot(column.x, column.y + Font::Body.middle(), color);
            let mut beside = Column::new(column.x + 16.0, column.y, column.width - 16.0);
            self.write(&mut beside, Font::Body, 1, color, name);
            self.write(&mut beside, Font::Small, 2, about, help);
            column.y = beside.y + 8.0;
        }
    }

    /// Where the saves are shared, or what is needed for it.
    fn draw_account(&self, mut column: Column) {
        let text = self.text();
        let account = &self.config.cloud;
        self.write(&mut column, Font::Title, 2, TEXT, text.cloud);
        column.y += 6.0;
        if !account.is_complete() {
            return self.write(&mut column, Font::Body, 5, MUTED, text.cloud_missing);
        }
        let server = address::shown(&account.server);
        self.write(&mut column, Font::Body, 2, ACCENT, &server);
        self.write(&mut column, Font::Small, 1, MUTED, &account.user);
        column.y += 6.0;
        match self.link {
            _ if !account.enabled => self.draw_state(&mut column, MUTED, text.off),
            Link::Good => self.draw_state(&mut column, GOOD, text.slot_shared),
            _ => {}
        }
    }

    /// What the camera sees, and where the code should be.
    fn draw_viewfinder(&self, seen: &Texture) {
        const SIDE: f32 = 200.0;
        const ARM: f32 = 30.0;
        const WIDTH: f32 = 4.0;
        let (width, height) = seen.size();
        let (x, y) = ((400.0 - width) / 2.0, (HEIGHT - height) / 2.0);
        self.canvas.image(seen, x, y);
        let (left, top) = ((400.0 - SIDE) / 2.0, (HEIGHT - SIDE) / 2.0);
        // The dark edge keeps them visible over something white.
        for (more, color) in [(1.0, TEXT.fade(0.5)), (0.0, WHITE)] {
            let fill = |x: f32, y: f32, width: f32, height: f32| {
                let more = 2.0 * more;
                let (x, y) = (x - more / 2.0, y - more / 2.0);
                self.canvas
                    .rect(x, y, width + more, height + more, [color; 4]);
            };
            for (x, along) in [(left, left), (left + SIDE - WIDTH, left + SIDE - ARM)] {
                for (y, down) in [(top, top), (top + SIDE - WIDTH, top + SIDE - ARM)] {
                    fill(along, y, ARM, WIDTH);
                    fill(x, down, WIDTH, ARM);
                }
            }
        }
    }

    /// What a cheat does and the buttons it wants. Notes too long for the screen are shown
    /// one page after another.
    fn draw_about(&self, about: &About) {
        /// Frames for each page, enough to read it.
        const TURN: usize = 8 * 60;
        const NAME_GAP: f32 = 6.0;
        /// Far more than any note, and different for each font as [`Self::lines`] wants.
        const MOST: usize = 15;
        let mut column = Column::new(PANE.x, PANE.y + 10.0, PANE.width);
        let is_short = self.canvas.width(Font::Title, about.name) <= column.width;
        let (font, max, color) = if is_short {
            (Font::Title, 1, TEXT)
        } else {
            (Font::Body, 2, ACCENT)
        };
        self.write(&mut column, font, max, color, about.name);
        column.y += NAME_GAP;

        let middle = 225.5;
        let room = middle - Font::Body.line() / 2.0 - NAME_GAP - column.y;
        let lines_in = |font: Font| {
            let notes = about.notes.into_iter().filter(|note| !note.is_empty());
            let lines = notes.map(|note| self.lines(font, note, PANE.width, MOST));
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
        for line in lines.iter().skip(page * fit).take(fit) {
            self.canvas
                .text(font, column.x, column.y, TEXT, Align::Left, line);
            column.y += font.line();
        }

        let mut right = PANE.x + PANE.width;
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
                    .label(Font::Body, PANE.x, middle, MUTED, Align::Left, alone);
            }
            Some(Trigger::Combos(combos)) => self.draw_combos(combos, right, middle),
            Some(Trigger::Unknown) | None => {}
        }
    }

    /// The buttons to hold, up to `right`. An ellipsis stands for those that do not fit.
    fn draw_combos(&self, combos: &[Combo], right: f32, middle: f32) {
        let write = |x: f32, text: &str| {
            self.canvas
                .label(Font::Body, x, middle, MUTED, Align::Left, text);
            self.canvas.width(Font::Body, text)
        };
        let mut x = PANE.x + write(PANE.x, self.text().buttons) + 12.0;
        const BETWEEN: f32 = 5.0;
        let [plus, or, more] = ["+", "/", "…"].map(|sign| self.canvas.width(Font::Body, sign));
        for (i, combo) in combos.iter().enumerate() {
            let buttons = Vec::from_iter(combo.buttons());
            let keys: f32 = buttons.iter().map(|key| hints::key_width(key)).sum();
            let width = keys + (buttons.len() - 1) as f32 * (plus + 2.0 * BETWEEN);
            let is_last = i + 1 == combos.len();
            let after = if is_last {
                0.0
            } else {
                or + more + 4.0 * BETWEEN
            };
            if x + width + after > right {
                write(x, "…");
                return;
            }
            for (i, key) in buttons.into_iter().enumerate() {
                if i > 0 {
                    x += BETWEEN + write(x + BETWEEN, "+") + BETWEEN;
                }
                x += self.draw_button(TEXT, key, x, middle);
            }
            if !is_last {
                x += 2.0 * BETWEEN + write(x + 2.0 * BETWEEN, "/") + 2.0 * BETWEEN;
            }
        }
    }

    /// How far reading the games is.
    pub fn draw_reading(&self, done: usize, total: usize) {
        self.draw_status(consoles::name(self.console_shown()));
        let what = self.text().reading;
        self.canvas
            .text(Font::Title, 200.0, 82.0, TEXT, Align::Center, what);
        let (x, y) = ((400.0 - BAR.0) / 2.0, 124.0);
        self.draw_bar(x, y, BAR, done as f32 / total.max(1) as f32, draw::DONE);
        if total > 0 {
            let count = format!("{done} / {total}");
            self.canvas
                .text(Font::Body, 200.0, 144.0, MUTED, Align::Center, &count);
        }
    }

    /// A bar that is full up to `done`, from 0 to 1.
    pub fn draw_bar(&self, x: f32, y: f32, size: (f32, f32), done: f32, colors: [Color; 2]) {
        let bar = &self.art.bar;
        self.canvas.stencil(bar, x, y, size, [FAINT.fade(0.5); 2]);
        if done > 0.0 {
            // Never shorter than it is tall, or its ends would be squashed.
            let width = size.1.max(size.0 * done.min(1.0));
            self.canvas.stencil(bar, x, y, (width, size.1), colors);
        }
    }
}
