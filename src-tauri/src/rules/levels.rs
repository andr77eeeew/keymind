//! Levels from XP (ADR-0013). The step to the next level grows by 200 XP each time, so early
//! levels come within an hour and later ones mark tens of hours of practice.

use serde::Serialize;

const FIRST_STEP: u64 = 500;
const STEP_GROWTH: u64 = 200;

/// XP from `level` to the next one: 300 + 200 × level.
pub fn step(level: u32) -> u64 {
    FIRST_STEP - STEP_GROWTH + STEP_GROWTH * u64::from(level)
}

/// Total XP at which `level` starts. Level 1 starts at 0.
pub fn threshold(level: u32) -> u64 {
    let done = u64::from(level.saturating_sub(1));
    // The sum of step(1) to step(level - 1).
    (FIRST_STEP - STEP_GROWTH) * done + STEP_GROWTH * done * (done + 1) / 2
}

/// Where a total of XP stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Level {
    pub level: u32,
    /// XP earned in all.
    pub total: u64,
    /// XP past the start of this level.
    pub into: u64,
    /// XP from the start of this level to the next.
    pub need: u64,
}

/// The level of `total` XP, never below `granted`: a level once reached stays, even when a change
/// of the rules would put the XP lower.
pub fn level_of(total: u64, granted: u32) -> Level {
    let mut level = 1;
    while threshold(level + 1) <= total {
        level += 1;
    }
    let level = level.max(granted).max(1);
    Level {
        level,
        total,
        into: total.saturating_sub(threshold(level)),
        need: step(level),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_steps_match_the_mockups() {
        // "0 of 500" on a fresh Home.
        assert_eq!(step(1), 500);
        assert_eq!(threshold(2), 500);
        assert_eq!(step(14), 3_100);
        // About 20 hours of practice at full accuracy, 600 XP an hour.
        assert_eq!(threshold(10), 11_700);
    }

    #[test]
    fn each_threshold_is_the_previous_plus_its_step() {
        for level in 1..200 {
            assert_eq!(threshold(level + 1), threshold(level) + step(level));
        }
        assert_eq!(threshold(1), 0);
        assert_eq!(threshold(0), 0);
    }

    #[test]
    fn a_total_lands_inside_its_level() {
        assert_eq!(
            level_of(0, 0),
            Level {
                level: 1,
                total: 0,
                into: 0,
                need: 500
            }
        );
        assert_eq!(level_of(499, 0).level, 1);
        let two = level_of(500, 0);
        assert_eq!((two.level, two.into, two.need), (2, 0, 700));
        let mid = level_of(threshold(15) + 2_340, 0);
        assert_eq!((mid.level, mid.into), (15, 2_340));
    }

    #[test]
    fn a_granted_level_never_falls() {
        let kept = level_of(600, 5);
        assert_eq!((kept.level, kept.into, kept.need), (5, 0, step(5)));
        assert_eq!(level_of(threshold(7), 5).level, 7);
    }
}
