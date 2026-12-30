//! The round buttons above the games. They can be touched, or reached with the directions: up
//! from the first row of games.

use conchiglia_3ds::consoles::{self, CONSOLES};
use conchiglia_3ds::grid::Direction;
use conchiglia_3ds::pages;
use conchiglia_core::library::SortMode;
use conchiglia_core::nds::Console;

use super::audio::Sound;
use super::input::Action;
use super::{App, Flow, View};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    /// The games of a console.
    Games(Console),
    /// The order of the games.
    Sort,
    /// The save of the selected game with those of other devices.
    Sync,
    Slots,
    Cheats,
    Tweaks,
    Delete,
    Settings,
}

/// Where they are, and how wide each is with the space around it.
pub const TOP: f32 = 2.0;
pub const SIDE: f32 = 26.0;
const PITCH: f32 = 31.0;
const LEFT: f32 = 10.0;
/// Between those of the consoles and those of the selected game.
const APART: f32 = 10.0;
/// The settings are at the end.
const LAST: f32 = 284.0;

/// Where the marks of the pages are.
pub const MARKS_TOP: f32 = 200.0;

impl App<'_> {
    /// Those on the screen, with their left sides.
    pub fn tools(&self) -> Vec<(Tool, f32)> {
        if !matches!(self.view, View::Games) {
            return Vec::new();
        }
        let mut x = LEFT;
        let mut next = |tool, apart| {
            let at = x + apart;
            x = at + PITCH;
            (tool, at)
        };
        let mut tools = Vec::with_capacity(9);
        tools.extend(CONSOLES.map(|console| next(Tool::Games(console), 0.0)));
        tools.push(next(Tool::Sort, APART));
        tools.push(next(Tool::Sync, 0.0));
        tools.push(next(Tool::Slots, 0.0));
        // For the GBA there is nothing else to choose.
        if self.console_shown() == Console::Ds {
            tools.push(next(Tool::Cheats, 0.0));
            tools.push(next(Tool::Tweaks, 0.0));
        }
        tools.push(next(Tool::Delete, 0.0));
        tools.push((Tool::Settings, LAST));
        tools
    }

    pub fn tool_at(&self, x: f32, y: f32) -> Option<Tool> {
        const AROUND: f32 = (PITCH - SIDE) / 2.0;
        let is_there = |left: f32| (left - AROUND..left + SIDE + AROUND).contains(&x);
        let mut tools = self.tools().into_iter();
        let found = tools.find(|(_, left)| is_there(*left) && y < TOP + SIDE + AROUND);
        found.map(|(tool, _)| tool)
    }

    /// The one below the stylus.
    pub fn tool_held(&self) -> Option<Tool> {
        let (x, y) = self.stylus_on_view()?;
        self.tool_at(x, y)
    }

    /// The one that the buttons act on, if not on the games.
    pub fn tool_selected(&self) -> Option<Tool> {
        self.tool.filter(|_| matches!(self.view, View::Games))
    }

    /// Whether it can be used now: most are about the selected game.
    pub fn can_use(&self, tool: Tool) -> bool {
        matches!(tool, Tool::Games(_) | Tool::Settings) || !self.library.games.is_empty()
    }

    pub fn tool_name(&self, tool: Tool) -> &'static str {
        let text = self.text();
        match tool {
            Tool::Games(console) => consoles::name(console),
            Tool::Sort => match self.config.sort {
                SortMode::Title => text.by_recent,
                _ => text.by_title,
            },
            Tool::Sync => text.synchronize,
            Tool::Slots => text.slots,
            Tool::Cheats => text.cheats,
            Tool::Tweaks => text.tweaks,
            Tool::Delete => text.delete,
            Tool::Settings => text.settings,
        }
    }

    /// The button that does the same without going there.
    pub fn tool_key(tool: Tool) -> Option<&'static str> {
        match tool {
            Tool::Sort => Some("Y"),
            Tool::Tweaks => Some("B"),
            Tool::Delete => Some("SELECT"),
            Tool::Settings => Some("X"),
            _ => None,
        }
    }

    /// Goes from the games to the closest tool that can be used, and from there to the others or
    /// back. Returns whether that was meant.
    pub fn go_through_tools(&mut self, direction: Direction) -> bool {
        if !matches!(self.view, View::Games) {
            return false;
        }
        let mut tools = self.tools();
        tools.retain(|(tool, _)| self.can_use(*tool));
        let Some(selected) = self.tool else {
            let grid = self.games_grid();
            let is_top = grid.is_first_row(self.games.selected);
            if direction != Direction::Up || !is_top {
                return false;
            }
            let (left, _) = grid.position(self.games.selected % grid.columns, 0.0);
            let middle = left + grid.cell.0 / 2.0;
            let away = |(_, x): &(Tool, f32)| (x + SIDE / 2.0 - middle).abs();
            let closest = tools.into_iter().min_by(|a, b| away(a).total_cmp(&away(b)));
            self.tool = closest.map(|(tool, _)| tool);
            self.play(Sound::Move);
            return true;
        };
        let at = tools.iter().position(|(tool, _)| *tool == selected);
        let at = at.unwrap_or_default();
        let to = match direction {
            Direction::Left => at.saturating_sub(1),
            Direction::Right => (at + 1).min(tools.len() - 1),
            Direction::Up => at,
            Direction::Down => {
                self.leave_tools();
                return true;
            }
            Direction::PageUp | Direction::PageDown => {
                self.tool = None;
                return false;
            }
        };
        if to != at {
            self.tool = Some(tools[to].0);
            self.play(Sound::Move);
        }
        true
    }

    pub fn leave_tools(&mut self) {
        if self.tool.take().is_some() {
            self.play(Sound::Move);
        }
    }

    pub fn use_tool(&mut self, tool: Tool) -> Flow {
        if !self.can_use(tool) {
            return Flow::Stay;
        }
        match tool {
            Tool::Games(console) => {
                self.tool = None;
                if self.console_shown() != console {
                    self.play(Sound::Open);
                    self.open_games(console);
                }
            }
            Tool::Sort => return self.press(Action::Y),
            Tool::Sync => self.sync_game(),
            Tool::Slots => return self.launch(true),
            Tool::Cheats => self.open_cheats(),
            Tool::Tweaks => return self.press(Action::Back),
            Tool::Delete => return self.press(Action::Select),
            Tool::Settings => return self.press(Action::X),
        }
        Flow::Stay
    }

    /// Goes to the page whose mark was touched. Returns whether there is one.
    pub fn turn_page(&mut self, x: f32, y: f32) -> bool {
        const AROUND: f32 = 1.0;
        if !matches!(self.view, View::Games) || y < MARKS_TOP - AROUND {
            return false;
        }
        let (grid, len) = self.cells();
        let Some(page) = pages::at(grid.count(len), x) else {
            return false;
        };
        self.tool = None;
        self.select(grid.first_of(page));
        true
    }
}
