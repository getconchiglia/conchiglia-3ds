//! The marks below the games, one for each of their pages.

/// The side of a mark, and how far each is from the one before.
pub const MARK: f32 = 6.0;
const PITCH: f32 = 11.0;
/// With more pages than these there is a line instead, this long.
pub const MOST: usize = 24;
pub const TRACK: f32 = 250.0;
/// Of the lower screen.
const MIDDLE: f32 = 160.0;

/// The left side of a mark.
pub fn mark(pages: usize, page: usize) -> f32 {
    let all = pages as f32 * PITCH - (PITCH - MARK);
    (MIDDLE - all / 2.0).round() + page as f32 * PITCH
}

pub fn track() -> f32 {
    MIDDLE - TRACK / 2.0
}

/// The page whose mark is here.
pub fn at(pages: usize, x: f32) -> Option<usize> {
    let (left, width) = if pages > MOST {
        (track(), TRACK)
    } else {
        let between = (PITCH - MARK) / 2.0;
        (mark(pages, 0) - between, pages as f32 * PITCH)
    };
    let along = (x - left) * pages as f32 / width;
    (pages > 1 && (left..left + width).contains(&x)).then_some(along as usize)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_page_has_a_mark() {
        for pages in [2, 7, MOST] {
            for page in 0..pages {
                let middle = mark(pages, page) + MARK / 2.0;
                assert_eq!(at(pages, middle), Some(page), "{page} of {pages}");
            }
        }
        assert_eq!(at(1, MIDDLE), None);
        assert_eq!(at(3, 40.0), None);
        // Along the line.
        assert_eq!(at(60, track()), Some(0));
        assert_eq!(at(60, track() + TRACK - 1.0), Some(59));
        assert_eq!(at(60, track() + TRACK), None);
    }
}
