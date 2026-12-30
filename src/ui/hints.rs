//! What the buttons do now, and where that is written. Touching it does the same.

use super::draw::{Font, HEIGHT, Screen};
use super::input::Action;
use super::settings::End;
use super::{App, DIALOG, DIALOG_AT, FolderList, HINTS_TOP, View, can_delete};

/// The middle of what is written below the views, and in the windows.
const FOOTER_MIDDLE: f32 = 223.5;
const WINDOW_BOTTOM: f32 = DIALOG_AT.1 + DIALOG.1;
/// Between a button and what it does.
pub const GAP: f32 = 6.0;

pub struct Hint {
    pub key: &'static str,
    pub label: &'static str,
    pub action: Action,
}

fn hint(key: &'static str, label: &'static str, action: Action) -> Hint {
    Hint { key, label, action }
}

/// Some hints beside each other.
pub struct Hints {
    pub font: Font,
    pub middle: f32,
    top: f32,
    /// Each with its left side, and how wide it is.
    pub items: Vec<(Hint, f32, f32)>,
}

impl Hints {
    /// What touching this place does. The space around a hint belongs to it too.
    pub fn at(&self, x: f32, y: f32) -> Option<Action> {
        const AROUND: f32 = 7.0;
        // Nothing is behind the windows that could be meant, and little room is below them.
        if !(self.top..HEIGHT).contains(&y) {
            return None;
        }
        let is_there = |(_, left, width): &&(Hint, f32, f32)| {
            (left - AROUND..left + width + AROUND).contains(&x)
        };
        self.items.iter().find(is_there).map(|(h, ..)| h.action)
    }
}

/// The symbol of a button. The others have their name written on them.
pub fn symbol(key: &str) -> Option<&'static str> {
    Some(match key {
        "A" => "\u{E0A0}",
        "B" => "\u{E0A1}",
        "X" => "\u{E0A2}",
        "Y" => "\u{E0A3}",
        "UP" => "\u{E0B9}",
        "DOWN" => "\u{E0BA}",
        "LEFT" => "\u{E0BB}",
        "RIGHT" => "\u{E0BC}",
        "L" => "\u{E0C0}",
        "R" => "\u{E0C1}",
        _ => return None,
    })
}

pub fn key_width(key: &str) -> f32 {
    if symbol(key).is_some() { 17.0 } else { 48.0 }
}

impl App<'_> {
    fn hint_width(&self, font: Font, hint: &Hint) -> f32 {
        key_width(hint.key) + GAP + self.canvas.width(font, hint.label)
    }

    /// Puts hints at the same distance from each other and from both sides, in smaller letters
    /// if there is no room otherwise.
    fn spread(
        &self,
        hints: Vec<Hint>,
        (left, right): (f32, f32),
        (top, middle): (f32, f32),
    ) -> Hints {
        /// The least that keeps them apart.
        const APART: f32 = 9.0;
        let count = (hints.len() + 1) as f32;
        let gap = |font| {
            let widths = hints.iter().map(|hint| self.hint_width(font, hint));
            (right - left - widths.sum::<f32>()) / count
        };
        let font = if gap(Font::Body) >= APART {
            Font::Body
        } else {
            Font::Small
        };
        let (gap, mut x) = (gap(font), left);
        let place = |hint| {
            let (at, width) = (x + gap, self.hint_width(font, &hint));
            x = at + width;
            (hint, at.round(), width)
        };
        Hints {
            font,
            middle,
            top,
            items: hints.into_iter().map(place).collect(),
        }
    }

    fn in_window(&self, hints: Vec<Hint>) -> Hints {
        self.in_window_to(WINDOW_BOTTOM, hints)
    }

    /// In a window that ends there.
    fn in_window_to(&self, bottom: f32, hints: Vec<Hint>) -> Hints {
        let sides = (DIALOG_AT.0, DIALOG_AT.0 + DIALOG.0);
        self.spread(hints, sides, (bottom - 32.0, bottom - 16.5))
    }

    pub fn hints(&self) -> Hints {
        let text = self.text();
        let cancel = || hint("B", text.cancel, Action::Back);
        if self.message.is_some() {
            return self.in_window(vec![hint("A", text.close, Action::Confirm)]);
        }
        if self.deleting.is_some() {
            let hold = hint("X", text.delete_hold, Action::X);
            return self.in_window(vec![cancel(), hold]);
        }
        if self.asking_sync.is_some() {
            return self.in_window(vec![
                hint("A", text.synchronize, Action::Confirm),
                hint("X", text.carry_on, Action::X),
                hint("B", text.back, Action::Back),
            ]);
        }
        if let Some(work) = &self.working {
            let can_stop = work.wait.as_ref().is_some_and(|wait| wait.can_stop);
            let mut hints = self.in_window(Vec::from_iter(can_stop.then(cancel)));
            if let Some((_, left, _)) = hints.items.first_mut() {
                // The time is on the right.
                *left = DIALOG_AT.0 + 16.0;
            }
            return hints;
        }
        if self.asking_install.is_some() {
            let install = hint("X", text.install, Action::X);
            return self.in_window(vec![cancel(), install]);
        }
        if self.asking_update.is_some() {
            let get = hint("A", text.download, Action::Confirm);
            return self.in_window(vec![get, hint("B", text.later, Action::Back)]);
        }
        if let Some(restart) = &self.restart {
            let go = hint("A", text.restart, Action::Confirm);
            let hints = [cancel(), go].into_iter();
            return self.in_window(hints.filter(|_| !restart.is_going).collect());
        }
        if let Some(choice) = &self.choice {
            let bottom = choice.window.y + choice.window.height;
            let choose = hint("A", text.choose, Action::Confirm);
            return self.in_window_to(bottom, vec![choose, cancel()]);
        }
        let confirm = |label| hint("A", label, Action::Confirm);
        let change = || confirm(text.change);
        // What it does depends on what is selected.
        let use_item = |end| {
            confirm(match end {
                End::Open => text.open,
                End::Act | End::Fact => text.close,
                End::Choose | End::Switch(_) => text.change,
            })
        };
        let back = || hint("B", text.back, Action::Back);
        let hints = match &self.view {
            View::Games => {
                let confirm = match self.tool_selected() {
                    Some(_) => text.use_it,
                    None if self.library.games.is_empty() => text.pick_folder,
                    None => text.play,
                };
                let other = match self.tool_selected() {
                    Some(_) => back(),
                    None => hint("START", text.quit, Action::Quit),
                };
                vec![hint("A", confirm, Action::Confirm), other]
            }
            View::Cheats(list) if list.can_update() => {
                vec![change(), hint("Y", text.update, Action::Y), back()]
            }
            View::Settings(_) => match self.setting().map(|setting| self.item(setting).end) {
                Some(End::Fact) => vec![back()],
                end => vec![use_item(end.unwrap_or(End::Open)), back()],
            },
            View::Tweaks(..) | View::Keys => {
                let mut hints = vec![match &self.view {
                    View::Tweaks(_, rows) => {
                        let row = rows[self.list.selected];
                        use_item(self.tweak(&self.selected_tweaks(), row).end)
                    }
                    _ => change(),
                }];
                if self.can_reset() {
                    hints.push(hint("Y", text.reset, Action::Y));
                }
                hints.push(back());
                hints
            }
            View::Cheats(_) => vec![change(), back()],
            View::Scan(_) => vec![back()],
            View::Typing(_) => vec![
                cancel(),
                hint("Y", text.delete, Action::Y),
                hint("X", text.done, Action::X),
            ],
            View::Slots(list) => match list.slots.get(self.list.selected) {
                None => vec![hint("A", text.create, Action::Confirm), back()],
                Some(slot) => {
                    let mut hints = vec![
                        hint("A", text.play, Action::Confirm),
                        hint("X", text.rename, Action::X),
                    ];
                    if can_delete(slot) {
                        hints.push(hint("Y", text.delete, Action::Y));
                    }
                    hints.push(back());
                    hints
                }
            },
            View::Folders(FolderList { browser, .. }) => {
                let is_file = browser.file(self.list.selected).is_some();
                let open = if is_file { text.use_it } else { text.open };
                let mut hints = Vec::new();
                if !browser.is_empty() {
                    hints.push(hint("A", open, Action::Confirm));
                }
                hints.push(back());
                let this = if browser.console().is_some() {
                    text.use_folder
                } else {
                    text.auto
                };
                hints.push(hint("X", this, Action::X));
                hints
            }
        };
        let sides = (0.0, Screen::Bottom.width());
        self.spread(hints, sides, (HINTS_TOP, FOOTER_MIDDLE))
    }

    /// Whether a hint is being used, with the stylus or with its button.
    pub fn is_pressed(&self, hints: &Hints, hint: &Hint) -> bool {
        let touched = self.stylus.and_then(|(x, y)| hints.at(x, y));
        touched == Some(hint.action) || self.key_held == Some(hint.key)
    }
}
