//! Turns buttons and stylus into actions.

use conchiglia_3ds::grid::Direction;
use ctru::services::hid::{Hid, KeyPad};

/// What the user did since the last frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    Go(Direction),
    Confirm,
    Back,
    X,
    Y,
    Select,
    Quit,
    /// The stylus touched and left the same place.
    Tap(f32, f32),
    /// The stylus moved vertically by this much.
    Drag(f32),
    /// The stylus left the screen while moving this fast, in pixels per frame.
    Fling(f32),
}

#[derive(Default)]
pub struct Input {
    /// Frames since a direction was pressed.
    held: u32,
    x_held: bool,
    stylus: Option<Stylus>,
    /// Until it leaves the screen.
    stylus_ignored: bool,
}

struct Stylus {
    start: (f32, f32),
    last: (f32, f32),
    speed: f32,
    dragging: bool,
}

impl Input {
    pub fn read(&mut self, hid: &mut Hid) -> Option<Action> {
        hid.scan_input();
        let down = hid.keys_down();
        let held = hid.keys_held();
        self.x_held = held.contains(KeyPad::X);
        if let Some(action) = self.touch(hid, held.contains(KeyPad::TOUCH)) {
            return Some(action);
        }
        for (key, action) in [
            (KeyPad::START, Action::Quit),
            (KeyPad::A, Action::Confirm),
            (KeyPad::B, Action::Back),
            (KeyPad::X, Action::X),
            (KeyPad::SELECT, Action::Select),
            (KeyPad::Y, Action::Y),
        ] {
            if down.contains(key) {
                return Some(action);
            }
        }
        direction(down)
            .inspect(|_| self.held = 0)
            .or_else(|| self.repeat(held))
            .map(Action::Go)
    }

    /// Whether X is being held.
    pub fn x_held(&self) -> bool {
        self.x_held
    }

    /// Where the stylus has been resting since it touched the screen.
    pub fn stylus_held(&self) -> Option<(f32, f32)> {
        let stylus = self.stylus.as_ref().filter(|s| !s.dragging)?;
        Some(stylus.start)
    }

    /// Ignores the stylus until it touches the screen again.
    pub fn forget_stylus(&mut self) {
        self.stylus_ignored = self.stylus.take().is_some();
    }

    /// Repeats a direction while it is held.
    fn repeat(&mut self, held: KeyPad) -> Option<Direction> {
        const DELAY: u32 = 18;
        const INTERVAL: u32 = 5;
        let direction = direction(held)?;
        self.held += 1;
        (self.held >= DELAY && self.held.is_multiple_of(INTERVAL)).then_some(direction)
    }

    fn touch(&mut self, hid: &Hid, touching: bool) -> Option<Action> {
        /// Less than this is a shaky hand.
        const SLACK: f32 = 7.0;
        self.stylus_ignored &= touching;
        if self.stylus_ignored {
            return None;
        }
        if !touching {
            let stylus = self.stylus.take()?;
            return Some(if stylus.dragging {
                Action::Fling(stylus.speed)
            } else {
                Action::Tap(stylus.start.0, stylus.start.1)
            });
        }
        let (x, y) = hid.touch_position();
        let now = (f32::from(x), f32::from(y));
        let Some(stylus) = &mut self.stylus else {
            self.stylus = Some(Stylus {
                start: now,
                last: now,
                speed: 0.0,
                dragging: false,
            });
            return None;
        };
        let moved = now.1 - stylus.last.1;
        if !stylus.dragging {
            if (now.1 - stylus.start.1).abs() < SLACK {
                return None;
            }
            stylus.dragging = true;
        }
        stylus.last = now;
        stylus.speed = stylus.speed * 0.6 + moved * 0.4;
        Some(Action::Drag(moved))
    }
}

fn direction(keys: KeyPad) -> Option<Direction> {
    [
        (KeyPad::UP, Direction::Up),
        (KeyPad::DOWN, Direction::Down),
        (KeyPad::LEFT, Direction::Left),
        (KeyPad::RIGHT, Direction::Right),
        (KeyPad::L, Direction::PageUp),
        (KeyPad::R, Direction::PageDown),
    ]
    .into_iter()
    .find_map(|(key, direction)| keys.intersects(key).then_some(direction))
}
