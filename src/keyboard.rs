//! A keyboard on the lower screen, for the stylus and for the buttons.
//!
//! The one of the console crashed when the launcher opened it.

use crate::grid::Direction;

/// How many keys there are.
pub const KEYS: usize = 47;
/// The size of a key that takes one column.
pub const KEY: (f32, f32) = (28.0, 27.0);

const GAP: f32 = 3.0;
const ORIGIN: (f32, f32) = (6.0, 52.0);
const COLUMNS: usize = 10;
const ROWS: usize = 5;
/// The greatest number of characters, unless there is a reason for fewer.
pub const MAX: usize = 250;

/// The first four rows. The last of them is between two other keys.
const LETTERS: [&str; 4] = ["1234567890", "qwertyuiop", "asdfghjkl-", "zxcvbnm_"];
const SYMBOLS: [&str; 4] = ["1234567890", "!\"#$%&'()=", "+*,;<>?@^`", "[\\]{|}~-"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Char(char),
    Shift,
    /// Goes to the symbols and back.
    Symbols,
    Delete,
    Left,
    Right,
}

/// What the keys type.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Small,
    /// Only for the next character.
    Capital,
    Capitals,
    Symbols,
}

/// The row and the first column of a key, and how many columns it takes.
fn cell(key: usize) -> (usize, usize, usize) {
    match key {
        40 => (4, 0, 2),
        41 | 42 => (4, key - 39, 1),
        43 => (4, 4, 3),
        44.. => (4, key - 37, 1),
        _ => (key / COLUMNS, key % COLUMNS, 1),
    }
}

/// How wide a key is that takes this many columns.
pub fn width(columns: usize) -> f32 {
    columns as f32 * (KEY.0 + GAP) - GAP
}

/// The upper left corner of a key, and how many columns it takes.
pub fn position(key: usize) -> (f32, f32, usize) {
    let (row, column, columns) = cell(key);
    let x = ORIGIN.0 + column as f32 * (KEY.0 + GAP);
    (x, ORIGIN.1 + row as f32 * (KEY.1 + GAP), columns)
}

/// The key at a place. Those between two keys belong to one of them.
fn at(x: f32, y: f32) -> Option<usize> {
    (0..KEYS).find(|key| {
        let (left, top, columns) = position(*key);
        let half = GAP / 2.0;
        (left - half..left + width(columns) + half).contains(&x)
            && (top - half..top + KEY.1 + half).contains(&y)
    })
}

pub struct Keyboard {
    pub page: Page,
    pub selected: usize,
    /// How many characters there may be.
    max: usize,
    /// What is on each side of the caret.
    before: String,
    after: String,
    /// For how many frames the stylus has been down.
    touched: u32,
    /// Whether it rests on a key that acts more than once.
    repeats: bool,
}

impl Keyboard {
    /// `text` is what is there to begin with, and `max` how many characters there may be.
    pub fn new(text: &str, max: usize) -> Self {
        Self {
            max,
            page: Page::Small,
            // In the middle.
            selected: 24,
            before: text.to_owned(),
            after: String::new(),
            // It may already be down, but not to type.
            touched: 1,
            repeats: false,
        }
    }

    pub fn text(&self) -> String {
        format!("{}{}", self.before, self.after)
    }

    pub fn key(&self, index: usize) -> Key {
        let (rows, column) = match index {
            30 => return Key::Shift,
            39 => return Key::Delete,
            40 => return Key::Symbols,
            41 => return Key::Char(':'),
            42 => return Key::Char('/'),
            43 => return Key::Char(' '),
            44 => return Key::Char('.'),
            45 => return Key::Left,
            46.. => return Key::Right,
            31..39 => (3, index - 31),
            _ => (index / COLUMNS, index % COLUMNS),
        };
        let key = |page: [&str; 4]| char::from(page[rows].as_bytes()[column]);
        Key::Char(match self.page {
            Page::Small => key(LETTERS),
            Page::Capital | Page::Capitals => key(LETTERS).to_ascii_uppercase(),
            Page::Symbols => key(SYMBOLS),
        })
    }

    /// Selects a key near the selected one. After the last comes the first.
    pub fn step(&mut self, direction: Direction) -> bool {
        let (row, column, columns) = cell(self.selected);
        let middle = column + columns / 2;
        let (row, column) = match direction {
            Direction::Up => ((row + ROWS - 1) % ROWS, middle),
            Direction::Down => ((row + 1) % ROWS, middle),
            Direction::Left => (row, (column + COLUMNS - 1) % COLUMNS),
            Direction::Right => (row, (column + columns) % COLUMNS),
            _ => return false,
        };
        let is_there = |key: &usize| {
            let (r, first, columns) = cell(*key);
            r == row && (first..first + columns).contains(&column)
        };
        self.selected = (0..KEYS).find(is_there).unwrap_or(self.selected);
        true
    }

    /// Returns false when nothing changes.
    pub fn press(&mut self, key: Key) -> bool {
        match key {
            Key::Char(typed) => {
                if self.before.chars().count() + self.after.chars().count() >= self.max {
                    return false;
                }
                self.before.push(typed);
                if self.page == Page::Capital {
                    self.page = Page::Small;
                }
            }
            Key::Shift => {
                self.page = match self.page {
                    Page::Small | Page::Symbols => Page::Capital,
                    Page::Capital => Page::Capitals,
                    Page::Capitals => Page::Small,
                }
            }
            Key::Symbols => {
                self.page = match self.page {
                    Page::Symbols => Page::Small,
                    _ => Page::Symbols,
                }
            }
            Key::Delete => return self.before.pop().is_some(),
            Key::Left => match self.before.pop() {
                Some(passed) => self.after.insert(0, passed),
                None => return false,
            },
            Key::Right if self.after.is_empty() => return false,
            Key::Right => self.before.push(self.after.remove(0)),
        }
        true
    }

    /// Call it for every frame, with where the stylus rests. A key acts as soon as it is
    /// touched, and some do it again while they are held. Returns whether one did.
    pub fn touch(&mut self, stylus: Option<(f32, f32)>) -> bool {
        const DELAY: u32 = 24;
        const INTERVAL: u32 = 4;
        let Some((x, y)) = stylus else {
            self.touched = 0;
            return false;
        };
        self.touched = self.touched.saturating_add(1);
        if self.touched > 1 {
            let again = self.touched >= DELAY && self.touched.is_multiple_of(INTERVAL);
            return again && self.repeats && self.press(self.key(self.selected));
        }
        self.repeats = false;
        let Some(index) = at(x, y) else {
            return false;
        };
        self.selected = index;
        let key = self.key(index);
        self.repeats = matches!(key, Key::Delete | Key::Left | Key::Right);
        self.press(key)
    }

    /// As much as fits of what is before and after the caret, according to `width`.
    pub fn around_caret(&self, room: f32, width: impl Fn(&str) -> f32) -> [&str; 2] {
        let start = |text: &str, room: f32| {
            let ends = text.char_indices().map(|(i, c)| i + c.len_utf8());
            ends.take_while(|end| width(&text[..*end]) <= room)
                .last()
                .unwrap_or(0)
        };
        let (before, after) = (self.before.as_str(), self.after.as_str());
        // Some of what comes next is always there.
        let next = width(&after[..start(after, room / 4.0)]);
        let starts = before.char_indices().rev().map(|(i, _)| i);
        let first = starts
            .take_while(|i| width(&before[*i..]) <= room - next)
            .last()
            .unwrap_or(before.len());
        let before = &before[first..];
        [before, &after[..start(after, room - width(before))]]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn typed(keyboard: &mut Keyboard, text: &str) {
        for c in text.chars() {
            let key = (0..KEYS).find(|k| keyboard.key(*k) == Key::Char(c));
            let (x, y, _) = position(key.unwrap_or_else(|| panic!("no key for {c}")));
            assert!(!keyboard.touch(None));
            assert!(keyboard.touch(Some((x + 5.0, y + 5.0))));
        }
    }

    #[test]
    fn has_every_character_of_a_keyboard() {
        let mut keyboard = Keyboard::new("", MAX);
        let mut found = std::collections::BTreeSet::new();
        for page in [Page::Small, Page::Capitals, Page::Symbols] {
            keyboard.page = page;
            found.extend((0..KEYS).filter_map(|k| match keyboard.key(k) {
                Key::Char(c) => Some(c),
                _ => None,
            }));
        }
        assert!((' '..='~').eq(found));
    }

    #[test]
    fn keys_fill_the_screen_without_overlapping() {
        let mut taken = [[false; COLUMNS]; ROWS];
        for key in 0..KEYS {
            let (row, column, columns) = cell(key);
            for place in &mut taken[row][column..column + columns] {
                assert!(!std::mem::replace(place, true), "{key}");
            }
            let (x, y, columns) = position(key);
            assert!(x >= 0.0 && x + width(columns) <= 320.0 && y + KEY.1 <= 200.0);
            assert_eq!(at(x + width(columns) / 2.0, y + KEY.1 / 2.0), Some(key));
        }
        assert!(taken.as_flattened().iter().all(|t| *t));
        assert_eq!(at(160.0, 20.0), None);
        assert_eq!(at(160.0, 215.0), None);
    }

    #[test]
    fn moves_between_keys() {
        use Direction::*;
        let mut keyboard = Keyboard::new("", MAX);
        for (from, direction, to) in [
            (24, Up, 14),
            (24, Left, 23),
            (0, Left, 9),
            (9, Right, 0),
            (4, Up, 43),
            (43, Down, 5),
            (43, Up, 35),
            (43, Right, 44),
            (43, Left, 42),
            (40, Left, 46),
            (31, Down, 40),
        ] {
            keyboard.selected = from;
            assert!(keyboard.step(direction));
            assert_eq!(keyboard.selected, to, "{from} {direction:?}");
        }
    }

    #[test]
    fn types_and_corrects() {
        let mut keyboard = Keyboard::new("è", MAX);
        typed(&mut keyboard, "192.168.1.10:8766");
        assert_eq!(keyboard.text(), "è192.168.1.10:8766");
        for _ in 0..4 {
            assert!(keyboard.press(Key::Left));
        }
        assert!(keyboard.press(Key::Delete));
        assert!(keyboard.press(Key::Right));
        assert!(keyboard.press(Key::Char('/')));
        assert_eq!(keyboard.text(), "è192.168.1.108/766");
        while keyboard.press(Key::Delete) {}
        assert_eq!(keyboard.text(), "766");
        assert!(!keyboard.press(Key::Left));

        let mut full = Keyboard::new(&"a".repeat(MAX), MAX);
        assert!(!full.press(Key::Char('b')) && full.press(Key::Delete));
    }

    #[test]
    fn capitals_last_for_one_letter_or_until_shift() {
        let mut keyboard = Keyboard::new("", MAX);
        keyboard.press(Key::Shift);
        typed(&mut keyboard, "Ab");
        keyboard.press(Key::Shift);
        keyboard.press(Key::Shift);
        typed(&mut keyboard, "CD");
        keyboard.press(Key::Shift);
        typed(&mut keyboard, "e");
        keyboard.press(Key::Symbols);
        typed(&mut keyboard, "@!");
        keyboard.press(Key::Symbols);
        typed(&mut keyboard, "f");
        assert_eq!(keyboard.text(), "AbCDe@!f");
    }

    #[test]
    fn only_some_keys_repeat() {
        let hold = |key: usize, frames| {
            let mut keyboard = Keyboard::new("abcdefgh", MAX);
            let (x, y, _) = position(key);
            // What was already touched does not type.
            assert!(!keyboard.touch(Some((x, y))));
            keyboard.touch(None);
            for _ in 0..frames {
                keyboard.touch(Some((x, y)));
            }
            keyboard.text()
        };
        assert_eq!(hold(39, 20), "abcdefg");
        assert_eq!(hold(39, 32), "abcd");
        assert_eq!(hold(24, 100), "abcdefghg");
    }

    #[test]
    fn shows_what_is_around_the_caret() {
        let length = |text: &str| text.chars().count() as f32;
        let mut keyboard = Keyboard::new("0123456789abcdef", MAX);
        assert_eq!(
            keyboard.around_caret(20.0, length),
            ["0123456789abcdef", ""]
        );
        assert_eq!(keyboard.around_caret(8.0, length), ["89abcdef", ""]);
        for _ in 0..4 {
            keyboard.press(Key::Left);
        }
        assert_eq!(keyboard.around_caret(8.0, length), ["6789ab", "cd"]);
        while keyboard.press(Key::Left) {}
        assert_eq!(keyboard.around_caret(8.0, length), ["", "01234567"]);
    }
}
