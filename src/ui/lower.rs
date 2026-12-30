//! The lower screen: the games and the tools, the lists, the keyboard and the windows.

use conchiglia_3ds::keyboard::{KEY, KEYS as KEYBOARD_KEYS, Key};
use conchiglia_3ds::pages::{self, MARK, TRACK};
use conchiglia_3ds::tweaks::Part;
use conchiglia_3ds::update::Form;

use super::art::{Emblem, KNOB, Round, SWITCH, SYMBOL};
use super::draw::{ACCENT, Area, FAINT, PAPER, PRESSED, RESTING_RING, RING, WHITE};
use super::hints::{GAP, Hint, Hints, key_width};
use super::settings::{End, Item, What};
use super::tools::{MARKS_TOP, SIDE, TOP, Tool};
use super::upper::Column;
use super::*;

const CARD: [Color; 2] = [WHITE; 2];
const WINDOW: Area = Area::new(DIALOG_AT.0, DIALOG_AT.1, DIALOG.0, DIALOG.1);
/// Over what is behind a window.
const BEHIND: Color = Color::rgba(52, 54, 62, 136);
/// What can be chosen in a window, and what is chosen now.
const OPTION: Color = Color::rgb(240, 241, 245);
const CHOSEN: Color = Color::rgb(224, 237, 255);
/// A switch that is on.
const SWITCHED: Color = Color::rgb(44, 178, 98);
/// From the sides of a window to what is in it, and from its top.
const MARGIN: f32 = 18.0;
/// Where the bar of a window is, and its size.
const BAR_TOP: f32 = DIALOG_AT.1 + DIALOG.1 - 38.0;
const BAR_SIZE: (f32, f32) = (DIALOG.0 - 2.0 * MARGIN, 6.0);
/// Where the page beside the one that is shown begins.
const NEXT: f32 = 273.0;

impl App<'_> {
    pub fn draw_lower(&self) {
        match &self.view {
            View::Games => self.draw_games(),
            View::Settings(section) => self.draw_settings(*section),
            View::Tweaks(part, rows) => self.draw_tweaks(*part, rows),
            View::Keys => self.draw_keys(),
            View::Cheats(list) => self.draw_cheats(list),
            View::Slots(list) => self.draw_slots(list),
            View::Scan(scan) => self.draw_scan(scan),
            View::Typing(typing) => self.draw_typing(typing),
            View::Folders(list) => self.draw_folders(&list.browser),
        }
        let hints = self.hints();
        if let Some(message) = &self.message {
            self.draw_message(message);
        } else if let Some(held) = self.deleting {
            self.draw_deletion(held);
        } else if let Some(difference) = &self.asking_sync {
            self.draw_difference(difference);
        } else if let Some(work) = &self.working {
            self.draw_work(work, &hints);
        } else if self.asking_install.is_some() {
            self.draw_install();
        } else if let Some(offer) = &self.asking_update {
            self.draw_offer(offer);
        } else if let Some(restart) = &self.restart {
            self.draw_restart(restart);
        } else if let Some(choice) = &self.choice {
            self.draw_choosing(choice);
        } else {
            const EDGE: f32 = 10.0;
            let width = Screen::Bottom.width() - 2.0 * EDGE;
            self.canvas.rect(EDGE, HINTS_TOP, width, 1.0, [TEXT; 4]);
        }
        self.draw_hints(&hints);
    }

    // ---- What everything is made of -------------------------------------------------------

    /// Something that can be pressed.
    fn slab(&self, area: Area, round: Round, is_pressed: bool) {
        let colors = if is_pressed { [PRESSED; 2] } else { CARD };
        self.art.raised(self.canvas, round, area, colors);
    }

    fn draw_hints(&self, hints: &Hints) {
        for hint in &hints.items {
            let is_pressed = self.is_pressed(hints, &hint.0);
            self.draw_hint(hints, hint, if is_pressed { ACCENT } else { TEXT });
        }
    }

    fn draw_hint(&self, hints: &Hints, (hint, x, _): &(Hint, f32, f32), color: Color) {
        // One that would do nothing now.
        let is_idle = hint.key == "A" && self.restart.as_ref().is_some_and(|r| !r.is_held);
        let color = if is_idle && self.message.is_none() {
            FAINT
        } else {
            color
        };
        let x = x + self.draw_button(color, hint.key, *x, hints.middle) + GAP;
        self.canvas
            .label(hints.font, x, hints.middle, color, Align::Left, hint.label);
    }

    /// Returns its width.
    pub fn draw_button(&self, color: Color, key: &str, x: f32, middle: f32) -> f32 {
        const HEIGHT: f32 = 16.0;
        let (width, x) = (key_width(key), x.round());
        if let Some(symbol) = hints::symbol(key) {
            let y = middle - Font::Keys.middle();
            self.canvas
                .text(Font::Keys, x, y, color, Align::Left, symbol);
            return width;
        }
        let y = (middle - HEIGHT / 2.0).round();
        self.canvas
            .stencil(&self.art.wide_key, x, y, (width, HEIGHT), [color; 2]);
        let ink = if color == WHITE { TEXT } else { WHITE };
        let (x, y) = (x + width / 2.0, y + HEIGHT / 2.0 - Font::Small.middle());
        self.canvas.text(Font::Small, x, y, ink, Align::Center, key);
        width
    }

    // ---- The games ------------------------------------------------------------------------

    fn draw_tile(&self, key: &str, x: f32, y: f32) {
        // Those of the DS have their icon.
        let cover = self
            .cover_of(key)
            .filter(|_| self.console == Some(Console::Gba));
        let cover = cover.and_then(|cover| cover.tile.as_ref());
        self.art
            .tile(self.canvas, key, cover, (x.round(), y.round()));
    }

    /// The page with the selected game, and the beginning of the next one.
    fn draw_games(&self) {
        let (grid, place, games) = (self.games_grid(), &self.games, &self.library.games);
        let width = Screen::Bottom.width();
        let is_there = |x: f32| x < width && x + TILE.0 > 0.0;
        if games.is_empty() {
            // Where they will be.
            for index in 0..grid.columns * grid.visible_rows {
                let (x, y) = grid.position(index, 0.0);
                let area = Area::new(x, y, TILE.0, TILE.1);
                self.art
                    .flat(self.canvas, Round::Small, area, [FAINT.fade(0.35); 2]);
            }
        }
        for index in grid.visible(games.len(), place.scroll, HINTS_TOP) {
            let (x, y) = grid.position(index, place.scroll);
            if is_there(x) {
                self.draw_tile(&games[index].key(), x, y);
            }
        }
        if let Some(ring) = place.ring.filter(|_| !games.is_empty()) {
            let (x, y) = grid.moved(ring, place.scroll);
            if is_there(x) {
                // The tools are about this game, even when one of them has the ring.
                let colors = match self.tool_selected() {
                    Some(_) => RESTING_RING,
                    None => RING,
                };
                let area = Area::new(x.round(), y.round(), TILE.0, TILE.1);
                self.art.halo(self.canvas, Round::Small, area, colors);
            }
        }
        let last = grid.max_scroll(games.len());
        if let Some(pitch) = grid.pages.filter(|_| last > 0.0) {
            // What is on the next page is not as clear as the rest, until it gets closer.
            let page = (place.scroll / pitch).round();
            let away = (page * pitch - place.scroll).round();
            let shade = 0.45 - away.abs() * 0.9 / pitch;
            if page * pitch < last && shade > 0.0 {
                let left = NEXT + away;
                let (top, color) = (TOP + SIDE + 1.0, PAPER.fade(shade));
                let height = MARKS_TOP - 1.0 - top;
                self.canvas
                    .rect(left, top, width - left, height, [color; 4]);
            }
        }
        let at = if last > 0.0 { place.scroll / last } else { 0.0 };
        self.draw_pages(grid.count(games.len()), at);
        self.draw_tools();
    }

    /// Which page this is: the first for 0, and the last for 1.
    fn draw_pages(&self, count: usize, at: f32) {
        if count < 2 {
            return;
        }
        let blue = RING[1];
        if count > pages::MOST {
            // There is no room for one each.
            const LONG: f32 = 18.0;
            let left = pages::track();
            self.canvas
                .rect(left, MARKS_TOP + 2.0, TRACK, 1.0, [FAINT; 4]);
            let x = left + (at * (TRACK - LONG)).round();
            return self.canvas.rect(x, MARKS_TOP + 1.0, LONG, 3.0, [blue; 4]);
        }
        let current = (at * (count - 1) as f32).round() as usize;
        for page in 0..count {
            let color = if page == current { blue } else { FAINT };
            let (x, size) = (pages::mark(count, page), (MARK, MARK));
            self.canvas
                .stencil(&self.art.mark, x, MARKS_TOP, size, [color; 2]);
        }
    }

    /// The round buttons above the games, and the name of the one in use.
    fn draw_tools(&self) {
        let by_title = self.config.sort == SortMode::Title;
        let (held, selected) = (self.tool_held(), self.tool_selected());
        let mut named = None;
        for (tool, x) in self.tools() {
            let (sign, color) = self.art.sign(tool, by_title);
            let is_held = held == Some(tool) && self.can_use(tool);
            // It goes down while it is pressed, and has no shadow then.
            let top = if is_held { TOP + 1.0 } else { TOP };
            let area = Area::new(x, top, SIDE, SIDE);
            // The one of the games that are shown is full of its color.
            let is_here = tool == Tool::Games(self.console_shown());
            let (paper, ink) = match tool {
                _ if is_here || is_held => (color, WHITE),
                _ if self.can_use(tool) => (WHITE, color),
                _ => (WHITE, FAINT),
            };
            if is_held {
                self.art.flat(self.canvas, Round::Medium, area, [paper; 2]);
            } else {
                self.art
                    .raised(self.canvas, Round::Medium, area, [paper; 2]);
            }
            let (size, (x_middle, y_middle)) = (sign.size(), area.middle());
            let left = (x_middle - size.0 / 2.0).floor();
            let top = (y_middle - size.1 / 2.0).floor();
            self.canvas.stencil(sign, left, top, size, [ink; 2]);
            if tool == Tool::Settings && self.config.updates.newer().is_some() {
                self.draw_news(area);
            }
            if selected == Some(tool) {
                self.art.halo(self.canvas, Round::Medium, area, RING);
            }
            if held == Some(tool) || held.is_none() && selected == Some(tool) {
                named = Some((tool, x));
            }
        }
        let Some((tool, x)) = named else {
            return;
        };
        const HEIGHT: f32 = 24.0;
        const INSET: f32 = 9.0;
        let (name, key) = (self.tool_name(tool), App::tool_key(tool));
        let key_width = key.map_or(0.0, |key| key_width(key) + GAP);
        let width = key_width + self.canvas.width(Font::Small, name).ceil() + 2.0 * INSET;
        let most = Screen::Bottom.width() - 4.0 - width;
        let left = (x + SIDE / 2.0 - width / 2.0).round().clamp(4.0, most);
        let area = Area::new(left, TOP + SIDE + 5.0, width, HEIGHT);
        self.art.raised(self.canvas, Round::Small, area, [TEXT; 2]);
        let (x, middle) = (left + INSET, area.y + HEIGHT / 2.0);
        if let Some(key) = key {
            self.draw_button(WHITE, key, x, middle);
        }
        let (x, y) = (x + key_width, middle - Font::Small.middle());
        self.canvas
            .text(Font::Small, x, y, WHITE, Align::Left, name);
    }

    /// At a corner of something that has news: there is a new version.
    fn draw_news(&self, area: Area) {
        const SIDE: f32 = 12.0;
        let (x, y) = (area.x + area.width - 9.0, area.y - 2.0);
        self.canvas
            .stencil(&self.art.dot, x, y, (SIDE, SIDE), [WHITE; 2]);
        self.draw_dot(x + 2.0, y + SIDE / 2.0, WARN);
    }

    /// The games as they are found, page after page.
    pub fn draw_found(&self, found: &[String], total: usize) {
        let grid = App::grid_for(total);
        let page = grid.columns * grid.visible_rows;
        let first = found.len().saturating_sub(1) / page * page;
        for (cell, key) in found[first..].iter().enumerate() {
            let (x, y) = grid.position(cell, 0.0);
            self.draw_tile(key, x, y);
        }
    }

    // ---- Lists ----------------------------------------------------------------------------

    /// Draws the cells of a list that can be seen, and the ring around the selected one.
    /// `draw` gets the place of each.
    fn draw_list(&self, grid: &Grid, len: usize, draw: impl Fn(usize, Area)) {
        let place = &self.list;
        let held = self.stylus_on_view().filter(|(_, y)| *y < HINTS_TOP);
        let cell = |(x, y): (f32, f32)| Area::new(x.round(), y.round(), grid.cell.0, grid.cell.1);
        for index in grid.visible(len, place.scroll, HINTS_TOP) {
            let area = cell(grid.position(index, place.scroll));
            let is_pressed = held.is_some_and(|at| area.contains(at));
            self.slab(area, Round::Medium, is_pressed);
            draw(index, area);
        }
        if let Some((x, y)) = place.ring.filter(|_| len > 0) {
            let area = cell((x, y - place.scroll));
            self.art.halo(self.canvas, Round::Medium, area, RING);
        }
        if grid.max_scroll(len) == 0.0 {
            return;
        }
        // They disappear little by little before what is below them.
        const FADE: f32 = 9.0;
        let (clear, full) = (PAPER.fade(0.0), PAPER);
        let width = Screen::Bottom.width();
        self.canvas.rect(
            0.0,
            HINTS_TOP - FADE,
            width,
            FADE,
            [clear, clear, full, full],
        );
        self.canvas
            .pattern(&self.art.paper, Screen::Bottom, HINTS_TOP);
        self.draw_scroll_bar(grid, len, place.scroll);
    }

    /// Shows how much more there is, if not everything fits.
    fn draw_scroll_bar(&self, grid: &Grid, len: usize, scroll: f32) {
        let hidden = grid.max_scroll(len);
        if hidden > 0.0 {
            // Taller when there is less to scroll.
            let track = HINTS_TOP - 16.0;
            let bar = (track * track / (track + hidden)).max(24.0);
            let y = 8.0 + (track - bar) * scroll / hidden;
            let color = TEXT.fade(0.4);
            self.canvas.rect(313.0, y, 3.0, bar, [color; 4]);
        }
    }

    /// A row with a name and a value. If they do not fit, the name is cut only if it matters
    /// `less`.
    fn draw_choice(&self, (x, y): (f32, f32), margin: f32, name: &str, value: &str, is_less: bool) {
        const APART: f32 = 14.0;
        let middle = y + ROW_MIDDLE;
        let room = ROW.0 - margin - ROW_MARGIN;
        let (font, name) = if is_less && !value.is_empty() {
            let room = room - APART - self.canvas.width(Font::Small, value);
            (Font::Body, self.lines(Font::Body, name, room, 1))
        } else {
            self.fitted(room, name)
        };
        self.canvas
            .label(font, x + margin, middle, TEXT, Align::Left, &name[0]);
        if value.is_empty() {
            return;
        }
        let room = room - APART - self.canvas.width(font, &name[0]);
        let value = self.lines(Font::Small, value, room, 1);
        let right = x + ROW.0 - ROW_MARGIN;
        self.canvas
            .label(Font::Small, right, middle, ACCENT, Align::Right, &value[0]);
    }

    /// What is at the end of a row, which goes up to `right`. Returns how much room is left
    /// before it.
    fn draw_end(&self, end: End, right: f32, middle: f32) -> f32 {
        const APART: f32 = 12.0;
        let sign = match end {
            End::Fact | End::Act => return right,
            End::Switch(on) => {
                let left = right - SWITCH.0;
                self.draw_switch(on, left, middle);
                return left - APART;
            }
            End::Open => &self.art.onward,
            End::Choose => &self.art.below,
        };
        let (width, height) = sign.size();
        let (left, top) = (right - width, (middle - height / 2.0).round());
        self.canvas
            .stencil(sign, left, top, (width, height), [FAINT; 2]);
        left - APART
    }

    fn draw_switch(&self, on: bool, x: f32, middle: f32) {
        const INSET: f32 = (SWITCH.1 - KNOB) / 2.0;
        let top = (middle - SWITCH.1 / 2.0).round();
        let color = if on { SWITCHED } else { FAINT };
        self.canvas
            .stencil(&self.art.switch, x, top, SWITCH, [color; 2]);
        let left = if on { SWITCH.0 - KNOB - INSET } else { INSET };
        let (x, y) = (x + left, top + INSET);
        self.canvas
            .stencil(&self.art.knob, x, y, (KNOB, KNOB), [WHITE; 2]);
    }

    /// A setting on a whole row, with what it is now below its name.
    fn draw_row(&self, item: &Item, area: Area) {
        const BESIDE: f32 = 8.0;
        let (left, (_, middle)) = (area.x + ROW_MARGIN, area.middle());
        let right = area.x + area.width - ROW_MARGIN;
        let room = self.draw_end(item.end, right, middle) - left;
        let (font, name) = self.fitted(room, &item.name);
        let above = if item.value.is_empty() { 0.0 } else { BESIDE };
        self.canvas
            .label(font, left, middle - above, TEXT, Align::Left, &name[0]);
        if !item.value.is_empty() {
            let value = &self.lines(Font::Small, &item.value, room, 1)[0];
            let middle = middle + BESIDE + 2.0;
            self.canvas
                .label(Font::Small, left, middle, ACCENT, Align::Left, value);
        }
    }

    /// The same on a tile, beside what stands for it, whose place it returns.
    fn draw_tile_of(&self, item: &Item, emblem: Emblem, area: Area) -> Area {
        const SQUARE: f32 = 34.0;
        const INSET: f32 = 10.0;
        let (_, middle) = area.middle();
        let top = (middle - SQUARE / 2.0).round();
        let square = Area::new(area.x + INSET, top, SQUARE, SQUARE);
        self.art.emblem(self.canvas, emblem, square);
        let left = square.x + SQUARE + 9.0;
        let room = area.x + area.width - 7.0 - left;
        // On two lines if it has to be, in smaller letters.
        let font = if self.canvas.width(Font::Body, &item.name) <= room {
            Font::Body
        } else {
            Font::Small
        };
        let name = self.lines(font, &item.name, room, 2);
        let mut value = Lines::default();
        if !item.value.is_empty() {
            // Three lines are all that there is room for.
            value = self.lines(Font::Small, &item.value, room, 3 - name.len());
        }
        let below = match item.end {
            End::Switch(_) => SWITCH.1 + 3.0,
            _ => value.len() as f32 * Font::Small.line(),
        };
        let height = name.len() as f32 * font.line() + below;
        let mut y = (middle - height / 2.0).round();
        for line in name.iter() {
            self.canvas.text(font, left, y, TEXT, Align::Left, line);
            y += font.line();
        }
        if let End::Switch(on) = item.end {
            self.draw_switch(on, left, y + 3.0 + SWITCH.1 / 2.0);
            return square;
        }
        for line in value.iter() {
            self.canvas
                .text(Font::Small, left, y, ACCENT, Align::Left, line);
            y += Font::Small.line();
        }
        square
    }

    fn draw_settings(&self, section: Section) {
        let settings = self.settings();
        let (grid, len) = self.cells();
        self.draw_list(grid, len, |index, area| {
            let item = self.item(settings[index]);
            if section != Section::All {
                return self.draw_row(&item, area);
            }
            let emblem = match settings[index] {
                Setting::Open(Section::Gba) => Emblem::Gba,
                Setting::Open(Section::Cloud) => Emblem::Cloud,
                Setting::Cheats => Emblem::Star,
                Setting::Open(Section::Console) => Emblem::Globe,
                Setting::Open(Section::About) => Emblem::Info,
                _ => Emblem::Folder,
            };
            let square = self.draw_tile_of(&item, emblem, area);
            if emblem == Emblem::Info && self.config.updates.newer().is_some() {
                self.draw_news(square);
            }
        });
    }

    fn draw_tweaks(&self, part: Part, rows: &[Row]) {
        let tweaks = self.selected_tweaks();
        let (grid, len) = self.cells();
        self.draw_list(grid, len, |index, area| {
            let item = self.tweak(&tweaks, rows[index]);
            if part != Part::All {
                return self.draw_row(&item, area);
            }
            let emblem = match rows[index] {
                Row::Cheats => Emblem::Star,
                Row::Open(Part::Languages) => Emblem::Globe,
                Row::DsiMode => Emblem::Ds,
                Row::Keys => Emblem::Pad,
                Row::Widescreen => Emblem::Wide,
                _ => Emblem::Bolt,
            };
            self.draw_tile_of(&item, emblem, area);
        });
    }

    /// A button as its symbol or, for those that have none, as its name. Returns its width.
    fn draw_key_name(&self, key: usize, color: Color, x: f32, middle: f32) -> f32 {
        let name = KEYS[key];
        if hints::symbol(name).is_some() {
            return self.draw_button(color, name, x, middle);
        }
        self.canvas
            .label(Font::Small, x, middle, color, Align::Left, name);
        self.canvas.width(Font::Small, name)
    }

    fn key_name_width(&self, key: usize) -> f32 {
        match hints::symbol(KEYS[key]) {
            Some(_) => key_width(KEYS[key]),
            None => self.canvas.width(Font::Small, KEYS[key]),
        }
    }

    /// Each button of the console, and the one it presses in the game.
    fn draw_keys(&self) {
        const APART: f32 = 5.0;
        let keys = self.selected_tweaks().keys;
        let (grid, len) = self.cells();
        self.draw_list(grid, len, |key, area| {
            let function = keys.get(key);
            let color = if function == key { MUTED } else { ACCENT };
            let arrow = &self.art.onward;
            let (size, (across, middle)) = (arrow.size(), area.middle());
            let [name, other] = [key, function].map(|key| self.key_name_width(key));
            let width = name + other + size.0 + 2.0 * APART;
            if width > area.width - 2.0 * APART {
                // Two long names go below each other.
                let left = |width: f32| (across - width / 2.0).round();
                self.draw_key_name(key, TEXT, left(name), middle - 8.0);
                self.draw_key_name(function, color, left(other), middle + 8.0);
                return;
            }
            let mut x = (across - width / 2.0).round();
            x += self.draw_key_name(key, TEXT, x, middle) + APART;
            let top = (middle - size.1 / 2.0).round();
            self.canvas.stencil(arrow, x.round(), top, size, [FAINT; 2]);
            self.draw_key_name(function, color, x + size.0 + APART, middle);
        });
    }

    /// Cheats and their folders, with how many are on in each.
    fn draw_cheats(&self, list: &CheatList) {
        let selected = self.selected_tweaks().cheats;
        let is_on = |cheat: &&cheats::Cheat| selected.contains(&cheat.id);
        self.draw_list(&LIST, list.len(), |index, area| match list.entry(index) {
            Some(CheatRow::Folder(folder)) => {
                let on = folder.cheats.iter().filter(is_on).count();
                let count = format!("{on} / {}", folder.cheats.len());
                let at = (area.x, area.y);
                self.draw_choice(at, ROW_MARGIN, &folder.name, &count, true);
            }
            Some(CheatRow::Cheat(cheat)) => {
                let item = Item {
                    name: cheat.name.clone(),
                    value: String::new(),
                    end: End::Switch(is_on(&cheat)),
                };
                self.draw_row(&item, area);
            }
            None => {}
        });
    }

    /// The save slots with their dates, and one to add another. A dot marks the one in use.
    fn draw_slots(&self, list: &SlotList) {
        const INDENT: f32 = ROW_MARGIN + 18.0;
        let text = self.text();
        let chosen = self.selected_tweaks().save_slot;
        self.draw_list(&LIST, list.len(), |index, Area { x, y, .. }| {
            let middle = y + ROW_MIDDLE;
            let Some(slot) = list.slots.get(index) else {
                // A plus sign.
                let (left, top) = (x + ROW_MARGIN - 1.0, (middle - 5.0).round());
                self.canvas.rect(left, top + 4.0, 10.0, 2.0, [ACCENT; 4]);
                self.canvas.rect(left + 4.0, top, 2.0, 10.0, [ACCENT; 4]);
                let (x, new) = (x + INDENT, text.slot_new);
                return self
                    .canvas
                    .label(Font::Body, x, middle, ACCENT, Align::Left, new);
            };
            if slot.number == chosen {
                self.draw_dot(x + ROW_MARGIN, middle, GOOD);
            }
            let value = match (slot.here, slot.there) {
                (Some(_), _) => self.date(slot.here),
                (None, Some(_)) => text.slot_there_only.to_owned(),
                (None, None) => text.slot_empty.to_owned(),
            };
            let name = self.slot_name(slot.number, slot.name.as_deref());
            self.draw_choice((x, y), INDENT, &name, &value, true);
        });
    }

    fn draw_folders(&self, browser: &Browser) {
        if browser.is_empty() {
            let text = self.text().no_folders;
            return self
                .canvas
                .text(Font::Body, 160.0, 90.0, MUTED, Align::Center, text);
        }
        self.draw_list(&LIST, browser.len(), |index, Area { x, y, .. }| {
            let middle = y + ROW_MIDDLE;
            let (left, top) = (x + ROW_MARGIN, (middle - 7.0).round());
            let name = if let Some(name) = browser.folders.get(index) {
                // A folder with its tab.
                let [light, deep] = [Color::rgb(255, 196, 84), Color::rgb(240, 156, 40)];
                self.canvas.rect(left, top, 8.0, 4.0, [deep; 4]);
                self.canvas
                    .rect(left, top + 3.0, 18.0, 11.0, [light, light, deep, deep]);
                name
            } else {
                // A sheet with some lines.
                self.canvas.rect(left + 3.0, top, 12.0, 14.0, [ACCENT; 4]);
                for line in [3.0, 6.0, 9.0] {
                    self.canvas
                        .rect(left + 5.0, top + line, 8.0, 1.0, [WHITE; 4]);
                }
                &browser.files[index - browser.folders.len()]
            };
            self.draw_choice((x, y), 42.0, name, "", false);
        });
    }

    // ---- The camera and the keyboard ------------------------------------------------------

    /// What to do with the camera.
    fn draw_scan(&self, scan: &Scan) {
        const TEXTS: Area = Area::new(16.0, 24.0, 288.0, 150.0);
        let text = self.text();
        self.slab(TEXTS, Round::Large, false);
        let left = TEXTS.x + MARGIN;
        let mut column = Column::new(left, TEXTS.y + 20.0, TEXTS.width - 2.0 * MARGIN);
        self.write(&mut column, Font::Body, 4, TEXT, text.cloud_scan_how);
        column.y += 8.0;
        let (color, more) = if scan.wrong {
            (WARN, text.cloud_scan_wrong)
        } else {
            (MUTED, text.cloud_scan_focus)
        };
        self.write(&mut column, Font::Small, 3, color, more);
    }

    /// What is being typed.
    pub fn typed(&self, typing: &Typing) -> &'static str {
        let text = self.text();
        match typing.what {
            Typed::Slot(_) => text.slot_name,
            Typed::Account(Setting::Server) => text.cloud_server,
            Typed::Account(Setting::User) => text.cloud_user,
            Typed::Account(_) => text.cloud_token,
        }
    }

    fn draw_typing(&self, typing: &Typing) {
        let (x, y) = LIST.position(0, 0.0);
        self.slab(Area::new(x, y, ROW.0, ROW.1), Round::Medium, false);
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
            write(left + 6.0, FAINT, self.typed(typing));
        }
        if self.time() % 1.0 < 0.6 {
            let height = 18.0;
            let y = (middle - height / 2.0).round();
            self.canvas.rect(caret, y, 2.0, height, [ACCENT; 4]);
        }

        let keyboard = &typing.keyboard;
        for index in 0..KEYBOARD_KEYS {
            let (x, y, columns) = keyboard::position(index);
            self.art.keys[columns - 1].draw(self.canvas, x, y);
            let middle = (x + keyboard::width(columns) / 2.0).round();
            self.draw_key(keyboard, keyboard.key(index), middle, y);
        }
        let (x, y, columns) = keyboard::position(keyboard.selected);
        let area = Area::new(x, y, keyboard::width(columns), KEY.1);
        self.art.halo(self.canvas, Round::Small, area, RING);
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
                    Page::Capital | Page::Capitals => ACCENT,
                    Page::Symbols => FAINT,
                };
                draw(&self.art.shift, color);
                if keyboard.page == Page::Capitals {
                    self.canvas.rect(x - 7.0, y + 22.0, 14.0, 2.0, [ACCENT; 4]);
                }
            }
            Key::Delete => draw(&self.art.erase, TEXT),
            Key::Left => draw(&self.art.left, TEXT),
            Key::Right => draw(&self.art.right, TEXT),
        }
    }

    // ---- Windows --------------------------------------------------------------------------

    /// An empty window over everything else, and where to write in it. With a dot in this color
    /// beside the first line, if any.
    fn draw_window(&self, dot: Option<Color>) -> Column {
        let width = Screen::Bottom.width();
        self.canvas.rect(0.0, 0.0, width, HEIGHT, [BEHIND; 4]);
        self.slab(WINDOW, Round::Large, false);
        let (left, top) = (WINDOW.x + MARGIN, WINDOW.y + 14.0);
        let width = WINDOW.width - 2.0 * MARGIN;
        let Some(color) = dot else {
            return Column::new(left, top, width);
        };
        self.draw_dot(left - 2.0, top + Font::Body.middle(), color);
        Column::new(left + 14.0, top, width - 14.0)
    }

    fn draw_window_bar(&self, done: f32, colors: [Color; 2]) {
        self.draw_bar(WINDOW.x + MARGIN, BAR_TOP, BAR_SIZE, done, colors);
    }

    fn draw_message(&self, message: &str) {
        let color = if self.is_good_news { GOOD } else { WARN };
        let mut column = self.draw_window(Some(color));
        // Long ones get smaller letters rather than being cut.
        let is_long = self.lines(Font::Body, message, column.width, 7).len() > 6;
        let font = if is_long { Font::Small } else { Font::Body };
        self.write(&mut column, font, 8, TEXT, message);
    }

    /// Asks whether to share the save before the game starts.
    fn draw_difference(&self, difference: &Difference) {
        let text = self.text();
        let mut column = self.draw_window(Some(WARN));
        self.write(&mut column, Font::Body, 2, WARN, text.sync_ask);
        column.y += 4.0;
        // The one that stays is green.
        let sides = [
            (text.here, difference.here, difference.is_newer_here),
            (text.there, difference.there, !difference.is_newer_here),
        ];
        for (label, date, stays) in sides {
            let color = if stays { GOOD } else { TEXT };
            let line = fill(label, self.date(date));
            self.write(&mut column, Font::Small, 1, color, &line);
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
        column.y += 4.0;
        self.write(&mut column, Font::Small, 4, MUTED, what);
    }

    /// Asks whether to delete the selected game or slot, or the titles.
    fn draw_deletion(&self, held: u32) {
        let text = self.text();
        let (ask, name, facts) = match &self.view {
            View::Settings(_) => {
                let frees = fill(text.titles_frees, self.ready.1.div_ceil(1 << 20));
                let keeps = text.titles_keep.to_owned();
                let facts = vec![(MUTED, frees), (GOOD, keeps)];
                (text.titles_ask, String::new(), facts)
            }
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
                let Some(game) = self.selected_game() else {
                    return;
                };
                let frees = fill(text.delete_frees, game.size.div_ceil(1 << 20));
                let mut facts = vec![(MUTED, frees)];
                if game.save.is_some() {
                    facts.push((GOOD, text.delete_keeps.to_owned()));
                }
                (text.delete_ask, game.title(self.language()), facts)
            }
        };
        let mut column = self.draw_window(Some(WARN));
        self.write(&mut column, Font::Body, 1, WARN, ask);
        column.y += 2.0;
        if !name.is_empty() {
            self.write(&mut column, Font::Body, 2, TEXT, &name);
            column.y += 4.0;
        }
        for (color, fact) in &facts {
            self.write(&mut column, Font::Small, 3, *color, fact);
        }
        // Fills up while it is held.
        self.draw_window_bar(held as f32 / DELETE_FRAMES as f32, [WARN; 2]);
    }

    /// Everything that something can be. What it is now has a mark.
    fn draw_choosing(&self, choice: &Choice) {
        const INSET: f32 = 12.0;
        let (width, window) = (Screen::Bottom.width(), choice.window);
        self.canvas.rect(0.0, 0.0, width, HEIGHT, [BEHIND; 4]);
        self.slab(window, Round::Large, false);
        let middle = window.y + 18.0;
        let title = self.choice_title(choice.what);
        let room = window.width - 2.0 * MARGIN;
        if let What::Key(key) = choice.what {
            let left = window.x + MARGIN;
            let after = left + self.canvas.width(Font::Body, &title) + 8.0;
            self.canvas
                .label(Font::Body, left, middle, TEXT, Align::Left, &title);
            self.draw_key_name(key, TEXT, after.round(), middle);
        } else {
            let (font, title) = self.fitted(room, &title);
            let left = window.x + MARGIN;
            self.canvas
                .label(font, left, middle, TEXT, Align::Left, &title[0]);
        }
        let grid = &choice.grid;
        for (index, name) in choice.names.iter().enumerate() {
            let (x, y) = grid.position(index, 0.0);
            let area = Area::new(x, y, grid.cell.0, grid.cell.1);
            let is_pressed = self.stylus.is_some_and(|at| area.contains(at));
            let is_now = choice.now == Some(index);
            let (paper, ink) = match (is_pressed, is_now) {
                (true, _) => (PRESSED, TEXT),
                (_, true) => (CHOSEN, ACCENT),
                _ => (OPTION, TEXT),
            };
            self.art.flat(self.canvas, Round::Small, area, [paper; 2]);
            let (x_middle, middle) = area.middle();
            if let What::Key(_) = choice.what {
                let left = x_middle - self.key_name_width(index) / 2.0;
                self.draw_key_name(index, ink, left.round(), middle);
                continue;
            }
            let check = &self.art.check;
            let (size, mut right) = (check.size(), x + grid.cell.0 - INSET);
            if is_now {
                right -= size.0;
                let top = (middle - size.1 / 2.0).round();
                self.canvas.stencil(check, right, top, size, [ink; 2]);
                right -= 4.0;
            }
            let (font, name) = self.fitted(right - x - INSET, name);
            self.canvas
                .label(font, x + INSET, middle, ink, Align::Left, &name[0]);
        }
        let (x, y) = choice.place.ring.unwrap_or_else(|| {
            let selected = choice.place.selected;
            grid.position(selected, 0.0)
        });
        let area = Area::new(x.round(), y.round(), grid.cell.0, grid.cell.1);
        self.art.halo(self.canvas, Round::Small, area, RING);
    }

    /// Asks whether to install what the selected game needs.
    fn draw_install(&self) {
        let text = self.text();
        let (ask, why) = match self.asking_install {
            Some(Missing::Agb(button)) => (text.agb_ask, fill(text.agb_why, button.name())),
            _ => (text.install_ask, text.install_why.to_owned()),
        };
        let mut column = self.draw_window(None);
        self.write(&mut column, Font::Body, 2, TEXT, ask);
        column.y += 6.0;
        self.write(&mut column, Font::Small, 5, MUTED, &why);
    }

    /// Asks whether to get a new version.
    fn draw_offer(&self, offer: &Offer) {
        let text = self.text();
        let mut column = self.draw_window(None);
        let found = fill(text.update_found, offer.version);
        self.write(&mut column, Font::Body, 2, TEXT, &found);
        column.y += 4.0;
        let yours = fill(text.update_yours, update::current());
        self.write(&mut column, Font::Small, 1, MUTED, &yours);
        let size = fill(text.update_size, updates::megabytes(offer.file.size));
        self.write(&mut column, Font::Small, 1, MUTED, &size);
        column.y += 6.0;
        let after = match self.form {
            Form::Title => format!("{} {}", text.update_keeps, text.update_opens),
            Form::File(_) => text.update_keeps.to_owned(),
        };
        self.write(&mut column, Font::Small, 3, TEXT, &after);
    }

    /// Something long that is going on: what it is at, why it takes so long, and how much
    /// longer.
    fn draw_work(&self, work: &Work, hints: &Hints) {
        let text = self.text();
        let mut column = self.draw_window(None);
        self.write(&mut column, Font::Body, 3, TEXT, work.what);
        self.draw_window_bar(work.done, draw::DONE);
        let Some(wait) = &work.wait else {
            return;
        };
        if !wait.line.is_empty() {
            column.y += 4.0;
            self.write(&mut column, Font::Small, 1, TEXT, &wait.line);
        }
        column.y += 6.0;
        self.write(&mut column, Font::Small, 3, MUTED, wait.why);
        let Some(left) = wait.left.map(|left| left.as_secs()) else {
            return;
        };
        let left = match left {
            0..=1 => text.time_soon.to_owned(),
            2..60 => fill(text.time_left, format!("{left} s")),
            _ => fill(text.time_left, format!("{} min", left.div_ceil(60))),
        };
        let right = WINDOW.x + WINDOW.width - MARGIN;
        self.canvas
            .label(Font::Small, right, hints.middle, MUTED, Align::Right, &left);
    }

    /// How to start a GBA game, one step after another.
    fn draw_restart(&self, restart: &Restart) {
        let text = self.text();
        let mut column = self.draw_window(None);
        let key = restart.button.name();
        if restart.is_going {
            let going = fill(text.restarting, key);
            return self.write(&mut column, Font::Body, 4, TEXT, &going);
        }
        self.write(&mut column, Font::Body, 1, TEXT, text.restart_ask);
        // The dot of the step to take now is lit, and what has been done is green.
        let [hold, press] = if restart.is_held {
            [GOOD, ACCENT]
        } else {
            [ACCENT, FAINT]
        };
        const STEP: f32 = 21.0;
        let steps = [
            (hold, text.restart_hold, key),
            (press, text.restart_then, "A"),
            (FAINT, text.restart_until, ""),
        ];
        let mut middle = column.y + 15.0;
        for (color, step, key) in steps {
            self.draw_dot(column.x, middle, color);
            let ink = if color == FAINT { MUTED } else { TEXT };
            self.draw_with_button(step, key, column.x + 16.0, middle, ink);
            middle += STEP;
        }
        column.y = middle - Font::Small.line() / 2.0 - 2.0;
        self.write(&mut column, Font::Small, 1, MUTED, text.restart_dark);
    }

    /// A sentence with the symbol of a button in it.
    fn draw_with_button(&self, text: &str, key: &str, x: f32, middle: f32, color: Color) {
        let write = |x: f32, text: &str| {
            self.canvas
                .label(Font::Body, x, middle, color, Align::Left, text);
            self.canvas.width(Font::Body, text)
        };
        // Spaces at the end have no width.
        const SPACE: f32 = 5.0;
        let Some((before, after)) = text.split_once("{}") else {
            write(x, text);
            return;
        };
        let mut x = x;
        if !before.is_empty() {
            x += write(x, before.trim_end()) + SPACE;
        }
        x += self.draw_button(color, key, x, middle);
        write(x + SPACE, after.trim_start());
    }
}
