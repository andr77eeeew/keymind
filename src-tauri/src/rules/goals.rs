//! Goals (ADR-0013): minutes of practice a day and sessions a week. The user sets them, and
//! Suggest offers a daily number from the recent history.

use serde::Serialize;

/// Suggest looks at this many recent days with practice.
pub const SUGGEST_DAYS: usize = 14;
/// A suggestion is a multiple of this many minutes.
const SUGGEST_STEP: f64 = 5.0;
/// Below this a daily goal is too small to mean anything.
const SUGGEST_MIN: u32 = 10;
/// Fewer days than this say too little about a habit.
const SUGGEST_FROM_DAYS: usize = 3;

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Goals {
    /// Practice today, in minutes.
    pub today_minutes: f64,
    pub goal_minutes: u32,
    /// Sessions this week that earned XP, so of at least ten seconds of practice.
    pub week_sessions: u32,
    pub goal_sessions: u32,
    /// What Suggest would set the daily goal to. `None` with too little history.
    pub suggested_minutes: Option<u32>,
}

/// The median minutes of practice of the recent days that had any, rounded to five minutes and
/// never under ten. `minutes` holds one value per day with practice, newest first.
pub fn suggest_minutes(minutes: &[f64]) -> Option<u32> {
    let mut recent: Vec<f64> = minutes
        .iter()
        .take(SUGGEST_DAYS)
        .copied()
        .filter(|value| value.is_finite() && *value > 0.0)
        .collect();
    if recent.len() < SUGGEST_FROM_DAYS {
        return None;
    }
    recent.sort_by(f64::total_cmp);
    let middle = recent.len() / 2;
    let median = if recent.len().is_multiple_of(2) {
        f64::midpoint(recent[middle - 1], recent[middle])
    } else {
        recent[middle]
    };
    // A day of practice is hours at most, so this fits.
    let rounded = ((median / SUGGEST_STEP).round() * SUGGEST_STEP) as u32;
    Some(rounded.max(SUGGEST_MIN))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn too_little_history_suggests_nothing() {
        assert_eq!(suggest_minutes(&[]), None);
        assert_eq!(suggest_minutes(&[20.0, 30.0]), None);
    }

    #[test]
    fn the_median_is_rounded_to_five_minutes() {
        assert_eq!(suggest_minutes(&[12.0, 18.0, 23.0]), Some(20));
        assert_eq!(suggest_minutes(&[12.0, 18.0, 23.0, 40.0]), Some(20));
        assert_eq!(suggest_minutes(&[30.0, 60.0, 90.0, 2.0, 1.0]), Some(30));
    }

    #[test]
    fn a_suggestion_is_never_under_ten_minutes() {
        assert_eq!(suggest_minutes(&[2.0, 3.0, 4.0]), Some(10));
    }

    #[test]
    fn only_the_last_two_weeks_count() {
        let mut minutes = vec![20.0; SUGGEST_DAYS];
        minutes.extend([90.0; 30]);
        assert_eq!(suggest_minutes(&minutes), Some(20));
    }
}
