//! Moving through a grid or a list, with buttons and with the stylus.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Up,
    Down,
    Left,
    Right,
    PageUp,
    PageDown,
    First,
    Last,
    /// To another initial, which only the games have: see
    /// [`Library::letter`](crate::library::Library::letter).
    LetterBefore,
    LetterAfter,
}

/// Cells of the same size in rows, of which only some fit on the screen.
#[derive(Clone, Copy, Debug)]
pub struct Grid {
    pub columns: usize,
    pub visible_rows: usize,
    /// Position of the first cell.
    pub origin: (f32, f32),
    pub cell: (f32, f32),
    pub gap: f32,
}

impl Grid {
    /// The cell reached from `selected`, or `selected` itself at the end.
    pub fn step(&self, selected: usize, len: usize, direction: Direction) -> usize {
        let Some(last) = len.checked_sub(1) else {
            return 0;
        };
        let page = self.columns * self.visible_rows;
        match direction {
            Direction::Left if self.columns > 1 => selected.saturating_sub(1),
            Direction::Right if self.columns > 1 => (selected + 1).min(last),
            Direction::Left | Direction::Right => selected,
            Direction::Up => selected.checked_sub(self.columns).unwrap_or(selected),
            // The last row may be shorter than the others.
            Direction::Down if selected / self.columns < last / self.columns => {
                (selected + self.columns).min(last)
            }
            Direction::Down => selected,
            Direction::PageUp => selected.saturating_sub(page),
            Direction::PageDown => (selected + page).min(last),
            Direction::First => 0,
            Direction::Last => last,
            Direction::LetterBefore | Direction::LetterAfter => selected,
        }
    }

    fn pitch(&self) -> f32 {
        self.cell.1 + self.gap
    }

    /// How far the content can move up, in pixels.
    pub fn max_scroll(&self, len: usize) -> f32 {
        len.div_ceil(self.columns).saturating_sub(self.visible_rows) as f32 * self.pitch()
    }

    /// The closest scroll to `scroll` that shows the whole `selected` cell.
    pub fn reveal(&self, selected: usize, scroll: f32) -> f32 {
        let row = selected / self.columns;
        let top = row as f32 * self.pitch();
        let first = (row + 1).saturating_sub(self.visible_rows) as f32 * self.pitch();
        scroll.clamp(first.min(top), top)
    }

    /// Upper left corner of a cell.
    pub fn position(&self, index: usize, scroll: f32) -> (f32, f32) {
        let column = (index % self.columns) as f32;
        let row = (index / self.columns) as f32;
        (
            self.origin.0 + column * (self.cell.0 + self.gap),
            self.origin.1 + row * self.pitch() - scroll,
        )
    }

    /// The cells at least partly on a screen of this height.
    pub fn visible(&self, len: usize, scroll: f32, height: f32) -> std::ops::Range<usize> {
        let row = |y: f32| ((y + scroll - self.origin.1) / self.pitch()).max(0.0);
        let first = row(self.gap) as usize * self.columns;
        let end = (row(height) as usize + 1) * self.columns;
        first.min(len)..end.min(len)
    }

    pub fn at(&self, x: f32, y: f32, scroll: f32, len: usize) -> Option<usize> {
        (0..self.columns * self.rows(len)).find(|i| {
            let (left, top) = self.position(*i, scroll);
            *i < len
                && (left..left + self.cell.0).contains(&x)
                && (top..top + self.cell.1).contains(&y)
        })
    }

    fn rows(&self, len: usize) -> usize {
        len.div_ceil(self.columns)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GRID: Grid = Grid {
        columns: 3,
        visible_rows: 2,
        origin: (10.0, 5.0),
        cell: (20.0, 20.0),
        gap: 4.0,
    };

    #[test]
    fn steps_stay_inside() {
        use Direction::*;
        for (from, direction, to) in [
            (0, Left, 0),
            (2, Right, 3),
            (0, Up, 0),
            (4, Up, 1),
            (4, Down, 7),
            (5, Down, 7),
            (7, Down, 7),
            (7, Right, 7),
            (0, PageDown, 6),
            (7, PageUp, 1),
            (5, First, 0),
            (1, Last, 7),
            (4, LetterAfter, 4),
        ] {
            assert_eq!(GRID.step(from, 8, direction), to, "{from} {direction:?}");
        }
        assert_eq!(GRID.step(0, 0, Down), 0);
        assert_eq!(GRID.step(0, 0, Last), 0);
        let list = Grid { columns: 1, ..GRID };
        assert_eq!(list.step(1, 3, Right), 1);
    }

    #[test]
    fn scrolls_only_as_needed() {
        assert_eq!(GRID.max_scroll(6), 0.0);
        assert_eq!(GRID.max_scroll(8), 24.0);
        assert_eq!(GRID.reveal(7, 0.0), 24.0);
        assert_eq!(GRID.reveal(4, 24.0), 24.0);
        assert_eq!(GRID.reveal(0, 24.0), 0.0);
        assert_eq!(GRID.reveal(4, 0.0), 0.0);
    }

    #[test]
    fn finds_cells() {
        assert_eq!(GRID.at(11.0, 6.0, 0.0, 8), Some(0));
        assert_eq!(GRID.at(35.0, 30.0, 0.0, 8), Some(4));
        assert_eq!(GRID.at(35.0, 30.0, 24.0, 8), Some(7));
        assert_eq!(GRID.at(32.0, 6.0, 0.0, 8), None, "between two cells");
        assert_eq!(GRID.at(59.0, 30.0, 24.0, 8), None, "after the last");
        assert_eq!(GRID.visible(30, 0.0, 50.0), 0..6);
        assert_eq!(
            GRID.visible(30, 24.0, 50.0),
            0..9,
            "a pixel of the first row"
        );
        assert_eq!(GRID.visible(30, 30.0, 50.0), 3..12);
        assert_eq!(GRID.visible(2, 0.0, 50.0), 0..2);
    }
}
