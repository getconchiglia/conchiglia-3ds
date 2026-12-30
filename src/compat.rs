//! What some games need to run well.
//!
//! The lists come from TWiLight Menu++ and are under the GPL, so they are not
//! part of this program: see `assets/gpl`. The launcher carries them as a file
//! and reads it when needed.

use std::collections::HashMap;

/// What one game needs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Compat {
    /// The size of its save in bytes, 0 if it has none. `None` if unknown.
    pub save_len: Option<u64>,
    /// It fails with the faster processor of the DSi, and so in DSi mode.
    pub slow_clock: bool,
    /// It fails when the card is read through DMA.
    pub no_card_dma: bool,
}

impl Compat {
    /// Lets the settings of the user win over the lists of games that fail.
    pub fn without_exclusions(self) -> Self {
        Self {
            save_len: self.save_len,
            ..Self::default()
        }
    }
}

/// The lists for every game.
pub struct Table {
    save_lens: HashMap<[u8; 4], u64>,
    /// The last character of a code is the region, and does not matter here.
    slow_clock: Vec<[u8; 3]>,
    no_card_dma: Vec<[u8; 3]>,
}

impl Table {
    /// Reads `compat.txt`. `None` if anything in it is not as expected.
    pub fn parse(file: &[u8]) -> Option<Self> {
        let mut table = Self {
            save_lens: HashMap::new(),
            slow_clock: Vec::new(),
            no_card_dma: Vec::new(),
        };
        for line in std::str::from_utf8(file).ok()?.lines() {
            let mut words = line.split_whitespace();
            match words.next() {
                None | Some("#") => {}
                Some("save") => {
                    let len = words.next()?.parse().ok()?;
                    for code in words {
                        table
                            .save_lens
                            .insert(code.as_bytes().try_into().ok()?, len);
                    }
                }
                Some("slow-clock") => table.slow_clock.extend(prefixes(words)?),
                Some("no-card-dma") => table.no_card_dma.extend(prefixes(words)?),
                Some(_) => return None,
            }
        }
        // An empty file would silently leave every game without its fixes.
        let whole = !table.save_lens.is_empty()
            && !table.slow_clock.is_empty()
            && !table.no_card_dma.is_empty();
        whole.then_some(table)
    }

    pub fn game(&self, code: &str) -> Compat {
        let Ok(code) = <[u8; 4]>::try_from(code.as_bytes()) else {
            return Compat::default();
        };
        let is_in = |list: &[[u8; 3]]| list.iter().any(|prefix| code.starts_with(prefix));
        Compat {
            save_len: self.save_lens.get(&code).copied(),
            slow_clock: is_in(&self.slow_clock),
            no_card_dma: is_in(&self.no_card_dma),
        }
    }
}

fn prefixes<'a>(words: impl Iterator<Item = &'a str>) -> Option<Vec<[u8; 3]>> {
    words.map(|w| w.as_bytes().try_into().ok()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_lists_we_carry() {
        let file = std::fs::read("assets/gpl/compat.txt").unwrap();
        let table = Table::parse(&file).unwrap();
        assert_eq!(table.save_lens.len(), 6775);
        assert_eq!((table.slow_clock.len(), table.no_card_dma.len()), (16, 17));
        // Jam with the Band, a demo, and one listed without a size.
        assert_eq!(table.game("UAMA").save_len, Some(8 * 1024 * 1024));
        assert_eq!(table.game("Y6ZE").save_len, Some(0));
        assert_eq!(table.game("UZPI").save_len, None);
        // Grand Theft Auto and Golden Sun, in regions that are not listed.
        assert!(table.game("YGX?").slow_clock && !table.game("YGX?").no_card_dma);
        assert!(table.game("BO5?").no_card_dma && !table.game("BO5?").slow_clock);
        for unknown in ["", "YGX", "????", "é??"] {
            assert_eq!(table.game(unknown), Compat::default());
        }
    }

    #[test]
    fn refuses_other_files() {
        let good = "# note\n\nsave 512 AAAE\nslow-clock BBB\nno-card-dma CCC DDD\n";
        let table = Table::parse(good.as_bytes()).unwrap();
        let needs = Compat {
            save_len: Some(512),
            ..Compat::default()
        };
        assert_eq!(table.game("AAAE"), needs);
        assert!(table.game("DDDP").no_card_dma);
        let free = table.game("BBBE").without_exclusions();
        assert_eq!(free, Compat::default());
        for (from, to) in [
            ("512", "many"),
            ("AAAE", "AAA"),
            ("BBB", "BBBE"),
            ("slow-clock", "fast"),
            ("no-card-dma CCC DDD\n", ""),
        ] {
            assert!(Table::parse(good.replace(from, to).as_bytes()).is_none());
        }
        assert!(Table::parse(&[]).is_none());
        assert!(Table::parse(&[0xFF]).is_none());
    }
}
