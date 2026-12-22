//! The streak (ADR-0013): days in a row with at least five minutes of practice. It is derived from
//! the sessions every time, never written, so a rebuild or a change of the policy gives the right
//! number for the whole history.

use std::collections::BTreeMap;

use serde::Serialize;
use time::Date;

/// Five minutes of practice keep a day in the streak, as the tray in the mockups says.
pub const DAY_MS: f64 = 300_000.0;
/// One freeze for each full week of the streak.
pub const DAYS_PER_FREEZE: u32 = 7;
/// No more than this many wait to be spent.
pub const MAX_FREEZES: u32 = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
pub struct Streak {
    /// Days in the current streak. A frozen day keeps it but does not add to it.
    pub days: u32,
    /// The longest streak ever, for the records.
    pub longest: u32,
    /// Freezes left to save a missed day.
    pub freezes: u32,
    /// Today already counts. Until it does, today does not break the streak.
    pub today: bool,
}

/// The streak on `today`, from the practice time of each local date. Days after `today` (another
/// device ahead in time) are ignored. With `freeze` off, a missed day always breaks the streak.
pub fn streak(practice: &BTreeMap<Date, f64>, today: Date, freeze: bool) -> Streak {
    let counts = |date: Date| practice.get(&date).is_some_and(|ms| *ms >= DAY_MS);
    let Some(first) = practice
        .iter()
        .find(|(date, ms)| **ms >= DAY_MS && **date <= today)
        .map(|(date, _)| *date)
    else {
        return Streak::default();
    };
    let mut result = Streak::default();
    let mut date = first;
    while date <= today {
        if counts(date) {
            result.days += 1;
            if freeze && result.days.is_multiple_of(DAYS_PER_FREEZE) {
                result.freezes = (result.freezes + 1).min(MAX_FREEZES);
            }
        } else if date < today {
            if result.freezes > 0 {
                result.freezes -= 1;
            } else {
                result.days = 0;
            }
        }
        result.longest = result.longest.max(result.days);
        let Some(next) = date.next_day() else {
            break;
        };
        date = next;
    }
    result.today = counts(today);
    result
}

/// Notices the moment a day starts to count, for the message on the typing screen. The streak is
/// derived and never written, so this only remembers what the last look saw.
#[derive(Debug, Default)]
pub struct DayWatch {
    last: Option<(Date, bool)>,
}

impl DayWatch {
    /// True once for a day, when it counts now and did not at the last look. The first look only
    /// learns how things stand, so opening the app on a day that already counts says nothing.
    pub fn starts_to_count(&mut self, today: Date, counts: bool) -> bool {
        let before = self.last.replace((today, counts));
        counts && before.is_some_and(|(date, counted)| date != today || !counted)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::Duration;
    use time::macros::date;

    const TODAY: Date = date!(2026 - 11 - 30);

    /// Practice of `ms` on each of the days before today given by `ago`.
    fn days(ago: &[i64], ms: f64) -> BTreeMap<Date, f64> {
        ago.iter()
            .map(|back| (TODAY - Duration::days(*back), ms))
            .collect()
    }

    fn run(from: i64, to: i64) -> Vec<i64> {
        (to..=from).collect()
    }

    #[test]
    fn a_day_starts_to_count_once() {
        let mut watch = DayWatch::default();
        assert!(!watch.starts_to_count(TODAY, false));
        assert!(watch.starts_to_count(TODAY, true));
        assert!(!watch.starts_to_count(TODAY, true));

        // A session after midnight: the new day has nothing yet, then its own five minutes.
        let next = TODAY + Duration::days(1);
        assert!(!watch.starts_to_count(next, false));
        assert!(watch.starts_to_count(next, true));
        // The first look at a day can already find it counted, when no pass ran before that.
        assert!(watch.starts_to_count(next + Duration::days(1), true));
    }

    #[test]
    fn opening_the_app_on_a_day_that_counts_says_nothing() {
        let mut watch = DayWatch::default();
        assert!(!watch.starts_to_count(TODAY, true));
        assert!(!watch.starts_to_count(TODAY, true));
    }

    #[test]
    fn no_practice_is_no_streak() {
        assert_eq!(streak(&BTreeMap::new(), TODAY, true), Streak::default());
    }

    #[test]
    fn days_in_a_row_count_and_today_does_not_break_it_yet() {
        let practice = days(&run(3, 1), DAY_MS);
        let result = streak(&practice, TODAY, true);
        assert_eq!(result.days, 3);
        assert!(!result.today);

        let mut practice = practice;
        practice.insert(TODAY, DAY_MS);
        let result = streak(&practice, TODAY, true);
        assert_eq!(result.days, 4);
        assert!(result.today);
    }

    #[test]
    fn less_than_five_minutes_is_a_missed_day() {
        let mut practice = days(&[3, 1], DAY_MS);
        practice.insert(TODAY - Duration::days(2), DAY_MS - 1.0);
        assert_eq!(streak(&practice, TODAY, true).days, 1);
    }

    #[test]
    fn a_week_earns_a_freeze_that_saves_a_missed_day() {
        // Eight days, a gap, then two more.
        let mut ago = run(11, 4);
        ago.extend([2, 1]);
        let result = streak(&days(&ago, DAY_MS), TODAY, true);
        assert_eq!(result.days, 10);
        assert_eq!(result.freezes, 0);
        assert_eq!(result.longest, 10);
    }

    #[test]
    fn without_freezes_the_gap_breaks_it() {
        let mut ago = run(11, 4);
        ago.extend([2, 1]);
        let result = streak(&days(&ago, DAY_MS), TODAY, false);
        assert_eq!(result.days, 2);
        assert_eq!(result.longest, 8);
    }

    #[test]
    fn at_most_two_freezes_wait() {
        let result = streak(&days(&run(30, 1), DAY_MS), TODAY, true);
        assert_eq!(result.days, 30);
        assert_eq!(result.freezes, MAX_FREEZES);
    }

    #[test]
    fn two_missed_days_need_two_freezes() {
        // Fourteen days give two freezes, which cover a gap of two days but not of three.
        let mut ago = run(20, 7);
        ago.extend([4, 3]);
        let saved = streak(&days(&ago, DAY_MS), TODAY - Duration::days(3), true);
        assert_eq!(saved.days, 16);

        let mut ago = run(20, 7);
        ago.extend([3]);
        let broken = streak(&days(&ago, DAY_MS), TODAY - Duration::days(3), true);
        assert_eq!(broken.days, 1);
        assert_eq!(broken.longest, 14);
    }

    #[test]
    fn days_after_today_are_ignored() {
        let mut practice = days(&[1], DAY_MS);
        practice.insert(TODAY + Duration::days(1), DAY_MS);
        assert_eq!(streak(&practice, TODAY, true).days, 1);
    }
}
