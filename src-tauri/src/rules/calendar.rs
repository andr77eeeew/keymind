//! Days and weeks for the streak, goals and quests (ADR-0013). A session belongs to the local date
//! written in its `session_started`, so today must be the local date as well. Weeks run Monday to
//! Sunday.

use time::format_description::well_known::Iso8601;
use time::{Date, Duration, OffsetDateTime, UtcOffset, Weekday};

/// Now on this computer's clock. If Windows cannot tell the offset, UTC is a fair guess.
pub fn now() -> OffsetDateTime {
    let now = OffsetDateTime::now_utc();
    UtcOffset::current_local_offset().map_or(now, |offset| now.to_offset(offset))
}

pub fn today() -> Date {
    now().date()
}

/// "2026-11-30", as the projector writes `sessions.date`.
pub fn day_id(date: Date) -> String {
    format!(
        "{:04}-{:02}-{:02}",
        date.year(),
        u8::from(date.month()),
        date.day()
    )
}

/// Reads a `sessions.date` back.
pub fn parse_day(text: &str) -> Option<Date> {
    Date::parse(text, &Iso8601::DATE).ok()
}

/// The Monday that starts the week of `date`.
pub fn week_start(date: Date) -> Date {
    let back = i64::from(date.weekday().number_days_from_monday());
    date - Duration::days(back)
}

/// The Sunday that ends the week of `date`.
pub fn week_end(date: Date) -> Date {
    week_start(date) + Duration::days(6)
}

/// "2026-W49": the ISO week, which starts on Monday as these weeks do. Its year is the year of the
/// week's Thursday, so a week across New Year has one name.
pub fn week_id(date: Date) -> String {
    let (year, week, _) = date.to_iso_week_date();
    format!("{year:04}-W{week:02}")
}

/// The Monday of a week written as "2026-W49". `None` for a week its year does not have.
pub fn parse_week(text: &str) -> Option<Date> {
    let (year, week) = text.split_once("-W")?;
    if year.len() != 4 || week.len() != 2 {
        return None;
    }
    let monday =
        Date::from_iso_week_date(year.parse().ok()?, week.parse().ok()?, Weekday::Monday).ok()?;
    (week_id(monday) == text).then_some(monday)
}

/// A day or a week of quests: its name in ids, and the dates it covers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Period {
    pub id: String,
    pub first: Date,
    pub last: Date,
}

impl Period {
    pub fn day(date: Date) -> Self {
        Self {
            id: day_id(date),
            first: date,
            last: date,
        }
    }

    pub fn week(date: Date) -> Self {
        Self {
            id: week_id(date),
            first: week_start(date),
            last: week_end(date),
        }
    }

    pub fn contains(&self, date: Date) -> bool {
        self.first <= date && date <= self.last
    }

    /// The period just before this one.
    pub fn previous(&self) -> Self {
        let length = self.last - self.first;
        let last = self.first.previous_day().unwrap_or(self.first);
        let first = last - length;
        Self {
            id: if length.is_zero() {
                day_id(last)
            } else {
                week_id(last)
            },
            first,
            last,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::macros::date;

    #[test]
    fn a_day_reads_back() {
        let day = date!(2026 - 03 - 07);
        assert_eq!(day_id(day), "2026-03-07");
        assert_eq!(parse_day("2026-03-07"), Some(day));
        assert_eq!(parse_day("07.03.2026"), None);
    }

    #[test]
    fn weeks_run_monday_to_sunday() {
        // Sunday 30 November 2026 ends the week that began on Monday the 24th.
        let sunday = date!(2026 - 11 - 29);
        assert_eq!(week_start(sunday), date!(2026 - 11 - 23));
        assert_eq!(week_end(sunday), sunday);
        assert_eq!(week_start(date!(2026 - 11 - 30)), date!(2026 - 11 - 30));
    }

    #[test]
    fn a_week_across_new_year_has_one_name() {
        assert_eq!(week_id(date!(2026 - 12 - 31)), "2026-W53");
        assert_eq!(week_id(date!(2027 - 01 - 03)), "2026-W53");
        assert_eq!(week_id(date!(2027 - 01 - 04)), "2027-W01");
    }

    #[test]
    fn a_week_reads_back() {
        assert_eq!(parse_week("2027-W01"), Some(date!(2027 - 01 - 04)));
        assert_eq!(parse_week("2026-W53"), Some(date!(2026 - 12 - 28)));
        assert_eq!(parse_week("2027-W53"), None, "2027 has 52 weeks");
        assert_eq!(parse_week("2027-W1"), None);
        assert_eq!(parse_week("2027-01-04"), None);
    }

    #[test]
    fn the_previous_period_is_the_one_before() {
        let day = Period::day(date!(2026 - 03 - 01));
        assert_eq!(day.previous(), Period::day(date!(2026 - 02 - 28)));
        let week = Period::week(date!(2026 - 11 - 30));
        assert_eq!(week.previous(), Period::week(date!(2026 - 11 - 29)));
        assert!(week.contains(date!(2026 - 12 - 06)));
        assert!(!week.contains(date!(2026 - 12 - 07)));
    }
}
