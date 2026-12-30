//! A position in a grid, and how it moves.

use conchiglia_3ds::grid::Grid;

#[derive(Default)]
pub struct Place {
    pub selected: usize,
    pub scroll: f32,
    /// Where the scroll is going, unless the stylus is in charge.
    target: f32,
    speed: f32,
    /// Position of the ring, relative to the content. `None` puts it straight on the
    /// selection.
    pub ring: Option<(f32, f32)>,
}

impl Place {
    pub fn select(&mut self, grid: &Grid, index: usize) {
        self.selected = index;
        self.speed = 0.0;
        self.target = grid.reveal(index, self.target);
    }

    /// Goes at once where it was going.
    pub fn settle(&mut self) {
        self.scroll = self.target;
        self.ring = None;
    }

    pub fn drag(&mut self, grid: &Grid, len: usize, by: f32) {
        self.scroll = (self.scroll - by).clamp(0.0, grid.max_scroll(len));
        self.target = self.scroll;
        self.speed = 0.0;
    }

    /// The stylus has left while moving this fast.
    pub fn fling(&mut self, grid: &Grid, len: usize, speed: f32) {
        match grid.stop(len, self.scroll, speed) {
            Some(stop) => self.target = stop,
            None => self.speed = speed,
        }
    }

    /// There are only so many cells now.
    pub fn limit(&mut self, grid: &Grid, len: usize) {
        self.target = self.target.min(grid.max_scroll(len));
    }

    pub fn animate(&mut self, grid: &Grid, len: usize) {
        if self.speed.abs() > 0.3 {
            let speed = self.speed;
            self.drag(grid, len, speed);
            self.speed = speed * 0.94;
        } else {
            self.speed = 0.0;
            self.scroll = approach(self.scroll, self.target, 0.28);
        }
        let to = grid.position(self.selected, 0.0);
        self.ring = Some(match self.ring {
            Some(at) => (approach(at.0, to.0, 0.38), approach(at.1, to.1, 0.38)),
            None => to,
        });
    }
}

fn approach(from: f32, to: f32, by: f32) -> f32 {
    if (to - from).abs() < 0.4 {
        to
    } else {
        from + (to - from) * by
    }
}
