//! Moving through a grid or a list, with buttons and with the stylus.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Up,
    Down,
    Left,
    Right,
    PageUp,
    PageDown,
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
    /// How far each page is from the one before, if they are side by side. Otherwise the rows
    /// go on below each other. It is the content that moves by the scroll, up or to the left.
    pub pages: Option<f32>,
}

impl Grid {
    fn page(&self) -> usize {
        self.columns * self.visible_rows
    }

    /// The cell reached from `selected`, or `selected` itself at the end.
    pub fn step(&self, selected: usize, len: usize, direction: Direction) -> usize {
        let Some(last) = len.checked_sub(1) else {
            return 0;
        };
        if self.pages.is_some()
            && let Some(to) = self.step_in_pages(selected, last, direction)
        {
            return to;
        }
        let page = self.page();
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
        }
    }

    /// The same between pages that are side by side, for the directions that go elsewhere.
    fn step_in_pages(&self, selected: usize, last: usize, direction: Direction) -> Option<usize> {
        let len = self.page();
        let (page, last_page) = (selected / len, last / len);
        let (row, column) = (selected % len / self.columns, selected % self.columns);
        // The last page may have fewer rows.
        let last_row = |page| {
            let is_last = page == last_page;
            if is_last {
                last % len / self.columns
            } else {
                self.visible_rows - 1
            }
        };
        let to = match direction {
            // To the end of the same row of the page before.
            Direction::Left if column > 0 => selected - 1,
            Direction::Left if page > 0 => selected + self.columns - 1 - len,
            Direction::Right if column + 1 == self.columns && page < last_page => {
                (page + 1) * len + row.min(last_row(page + 1)) * self.columns
            }
            Direction::Right if column + 1 < self.columns && selected < last => selected + 1,
            Direction::Up if row > 0 => selected - self.columns,
            Direction::Down if row < last_row(page) => (selected + self.columns).min(last),
            Direction::Left | Direction::Right | Direction::Up | Direction::Down => selected,
            _ => return None,
        };
        Some(to)
    }

    pub fn is_first_row(&self, index: usize) -> bool {
        match self.pages {
            Some(_) => index % self.page() < self.columns,
            None => index < self.columns,
        }
    }

    /// The first cell of a page.
    pub fn first_of(&self, page: usize) -> usize {
        page * self.page()
    }

    fn pitch(&self) -> f32 {
        self.cell.1 + self.gap
    }

    /// How far the content can move, in pixels.
    pub fn max_scroll(&self, len: usize) -> f32 {
        if let Some(pitch) = self.pages {
            return self.count(len).saturating_sub(1) as f32 * pitch;
        }
        len.div_ceil(self.columns).saturating_sub(self.visible_rows) as f32 * self.pitch()
    }

    /// The closest scroll to `scroll` that shows the whole `selected` cell.
    pub fn reveal(&self, selected: usize, scroll: f32) -> f32 {
        if let Some(pitch) = self.pages {
            return (selected / self.page()) as f32 * pitch;
        }
        let row = selected / self.columns;
        let top = row as f32 * self.pitch();
        let first = (row + 1).saturating_sub(self.visible_rows) as f32 * self.pitch();
        scroll.clamp(first.min(top), top)
    }

    /// How many pages there are.
    pub fn count(&self, len: usize) -> usize {
        len.div_ceil(self.page())
    }

    /// Where to stop when the content was left while moving this fast, if only at a page.
    pub fn stop(&self, len: usize, scroll: f32, speed: f32) -> Option<f32> {
        /// Slower than this it goes to the closest one.
        const PUSH: f32 = 1.5;
        let pitch = self.pages?;
        let page = scroll / pitch;
        let page = if speed <= -PUSH {
            page.ceil()
        } else if speed >= PUSH {
            page.floor()
        } else {
            page.round()
        };
        Some((page * pitch).clamp(0.0, self.max_scroll(len)))
    }

    /// What was at a point without any scroll is there now.
    pub fn moved(&self, (x, y): (f32, f32), scroll: f32) -> (f32, f32) {
        match self.pages {
            Some(_) => (x - scroll, y),
            None => (x, y - scroll),
        }
    }

    /// Upper left corner of a cell.
    pub fn position(&self, index: usize, scroll: f32) -> (f32, f32) {
        if let Some(pitch) = self.pages {
            let (page, at) = (index / self.page(), index % self.page());
            let column = (at % self.columns) as f32 * (self.cell.0 + self.gap);
            let row = (at / self.columns) as f32 * self.pitch();
            let left = self.origin.0 + page as f32 * pitch;
            return (left + column - scroll, self.origin.1 + row);
        }
        let column = (index % self.columns) as f32;
        let row = (index / self.columns) as f32;
        (
            self.origin.0 + column * (self.cell.0 + self.gap),
            self.origin.1 + row * self.pitch() - scroll,
        )
    }

    /// The cells at least partly on a screen of this height, or in the pages that are.
    pub fn visible(&self, len: usize, scroll: f32, height: f32) -> std::ops::Range<usize> {
        if let Some(pitch) = self.pages {
            let first = (scroll / pitch).max(0.0) as usize;
            // There is always a part of the next one.
            return (first * self.page()).min(len)..((first + 2) * self.page()).min(len);
        }
        let row = |y: f32| ((y + scroll - self.origin.1) / self.pitch()).max(0.0);
        let first = row(self.gap) as usize * self.columns;
        let end = (row(height) as usize + 1) * self.columns;
        first.min(len)..end.min(len)
    }

    pub fn at(&self, x: f32, y: f32, scroll: f32, len: usize) -> Option<usize> {
        (0..len).find(|i| {
            let (left, top) = self.position(*i, scroll);
            (left..left + self.cell.0).contains(&x) && (top..top + self.cell.1).contains(&y)
        })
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
        pages: None,
    };
    const PAGES: Grid = Grid {
        pages: Some(80.0),
        ..GRID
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
        ] {
            assert_eq!(GRID.step(from, 8, direction), to, "{from} {direction:?}");
        }
        assert_eq!(GRID.step(0, 0, Down), 0);
        assert!(GRID.is_first_row(2) && !GRID.is_first_row(6));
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

    #[test]
    fn pages_are_side_by_side() {
        use Direction::*;
        // Two whole pages, and one with four cells.
        for (from, direction, to) in [
            (0, Left, 0),
            (1, Right, 2),
            (2, Right, 6),
            (6, Left, 2),
            (5, Right, 9),
            (9, Left, 5),
            (0, Up, 0),
            (4, Up, 1),
            (1, Down, 4),
            (4, Down, 4),
            (11, Right, 15),
            (8, Right, 12),
            (14, Down, 15),
            (15, Right, 15),
            (15, Down, 15),
            (1, PageDown, 7),
            (11, PageDown, 15),
            (7, PageUp, 1),
        ] {
            assert_eq!(PAGES.step(from, 16, direction), to, "{from} {direction:?}");
        }
        assert!(PAGES.is_first_row(8) && !PAGES.is_first_row(9));
        assert_eq!(PAGES.first_of(2), 12);
        // One row is all there is.
        assert_eq!(PAGES.step(5, 7, Right), 6);
        assert_eq!(PAGES.step(1, 3, Down), 1);
        assert_eq!(PAGES.max_scroll(16), 160.0);
        assert_eq!(PAGES.max_scroll(6), 0.0);
        assert_eq!((PAGES.reveal(7, 0.0), PAGES.reveal(5, 160.0)), (80.0, 0.0));
        assert_eq!(PAGES.position(10, 0.0), (10.0 + 80.0 + 24.0, 5.0 + 24.0));
        assert_eq!(PAGES.at(35.0, 30.0, 80.0, 16), Some(10));
        assert_eq!(PAGES.at(35.0, 30.0, 160.0, 16), None);
        assert_eq!(PAGES.visible(16, 80.0, 50.0), 6..16);
        assert_eq!(PAGES.visible(40, 30.0, 50.0), 0..12);
        for (scroll, speed, stop) in [
            (20.0, 0.0, 0.0),
            (20.0, -4.0, 80.0),
            (70.0, 4.0, 0.0),
            (150.0, -9.0, 160.0),
        ] {
            assert_eq!(
                PAGES.stop(16, scroll, speed),
                Some(stop),
                "{scroll} {speed}"
            );
        }
        assert_eq!(GRID.stop(16, 20.0, 5.0), None);
    }
}
