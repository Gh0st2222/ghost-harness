//! Notices when the agent does the same thing again and again with the same result, and nothing else in between.

use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};

/// With this many new results in between, the work went on, and doing something as before is only routine: starting the test machine again, or the usual check.
const WENT_ON: u32 = 6;

#[derive(Default)]
pub struct Stuck {
    /// For each step and its result: how often it came, and how much was new by the last time.
    seen: HashMap<u64, (u32, u32)>,
    new: u32,
}

impl Stuck {
    /// How often this came now without the work going on. A changed file is reason enough to try the same again.
    pub fn count(&mut self, step: impl Hash, changed: bool) -> u32 {
        let mut h = DefaultHasher::new();
        step.hash(&mut h);
        let new = self.new;
        let (n, at) = self.seen.entry(h.finish()).or_insert((0, new));
        if *n == 0 {
            self.new += if changed { WENT_ON } else { 1 };
        } else if new - *at >= WENT_ON {
            *n = 0;
        }
        (*n, *at) = (*n + 1, self.new);
        *n
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_again_and_again() {
        let mut s = Stuck::default();
        assert_eq!((0..5).map(|_| s.count("look", false)).collect::<Vec<_>>(), [1, 2, 3, 4, 5]);
        // Two in turn, and a little that is new, don't hide it.
        let mut s = Stuck::default();
        let n: Vec<u32> = (0..5).map(|i| { s.count("there", false); s.count(("other", i), false); s.count("back", false) }).collect();
        assert_eq!(n, [1, 2, 3, 4, 5]);
        // Changing a file there and back is no news either.
        let mut s = Stuck::default();
        let n: Vec<u32> = (0..10).map(|i| { s.count(("edit", i % 2), true); s.count("test", false) }).collect();
        assert!(n[9] >= 5, "{n:?}");
    }

    #[test]
    fn routine_between_real_work() {
        let mut s = Stuck::default();
        for round in 0..20 {
            assert_eq!(s.count("start the machine", false), 1);
            for i in 0..8 {
                s.count((round, i), false);
            }
        }
        // The same test after each change, too.
        let mut s = Stuck::default();
        for i in 0..20 {
            s.count(("edit", i), true);
            assert_eq!(s.count("test", false), 1);
        }
    }
}
