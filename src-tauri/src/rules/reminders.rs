//! When a reminder comes and what it says (ADR-0024). Everything here is pure: the shell looks at the
//! clock once a minute, asks these rules and shows the result.

use serde::Serialize;
use time::{Duration, OffsetDateTime};

use super::streak::Streak;
use crate::settings::{ClockTime, ReminderWhen, Settings};

/// Practice days with a session that the usual start is taken from.
pub const HABIT_DAYS: usize = 14;
/// With fewer of them there is no habit to speak of, and the fixed time is used.
pub const HABIT_ENOUGH: usize = 5;
/// A computer that has just started or woken up is left alone for this long.
const SETTLE: Duration = Duration::minutes(10);
/// The clock looks every minute, so a longer pause than this means the computer slept.
const SLEPT: Duration = Duration::minutes(3);
const MS_PER_MINUTE: f64 = 60_000.0;

/// Hours without reminders. They may run past midnight, and equal ends mean no hours at all.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Quiet {
    pub from: ClockTime,
    pub to: ClockTime,
}

impl Quiet {
    fn covers(self, minute: ClockTime) -> bool {
        if self.from <= self.to {
            self.from <= minute && minute < self.to
        } else {
            minute >= self.from || minute < self.to
        }
    }
}

/// What the settings come to on one day.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Plan {
    pub at: ClockTime,
    pub quiet: Option<Quiet>,
}

impl Plan {
    /// `usual` is the start that [`usual_start`] found.
    pub fn new(settings: &Settings, usual: Option<ClockTime>) -> Self {
        let at = match settings.reminder_when {
            ReminderWhen::Fixed => settings.reminder_time,
            ReminderWhen::Smart => usual.unwrap_or(settings.reminder_time),
        };
        let quiet = settings.quiet_hours.then_some(Quiet {
            from: settings.quiet_from,
            to: settings.quiet_to,
        });
        Self { at, quiet }
    }

    /// The first minute of the day that the reminder may take, or none when quiet hours cover the
    /// rest of the day.
    pub fn earliest(self) -> Option<ClockTime> {
        match self.quiet {
            Some(quiet) if quiet.covers(self.at) => (quiet.to > self.at).then_some(quiet.to),
            _ => Some(self.at),
        }
    }
}

/// The start of a usual day: the median of the first starts of the last practice days, so one odd
/// day does not move it.
pub fn usual_start(mut starts: Vec<ClockTime>) -> Option<ClockTime> {
    if starts.len() < HABIT_ENOUGH {
        return None;
    }
    starts.sort_unstable();
    let middle = starts.len() / 2;
    Some(if starts.len().is_multiple_of(2) {
        ClockTime::between(starts[middle - 1], starts[middle])
    } else {
        starts[middle]
    })
}

/// The moment the shell looks at.
#[derive(Debug, Clone, Copy)]
pub struct Moment {
    pub now: ClockTime,
    /// Since the app started or the computer woke up.
    pub awake: Duration,
    /// Someone is looking at Keymind already.
    pub window_active: bool,
}

/// Whether a reminder may come now. A missed one still comes later the same day, because nothing
/// here asks how late it is. The caller knows whether one has come today.
pub fn may_show(plan: Plan, moment: Moment) -> bool {
    moment.now >= plan.at
        && !plan.quiet.is_some_and(|quiet| quiet.covers(moment.now))
        && moment.awake >= SETTLE
        && !moment.window_active
}

/// Tells how long the computer has been awake from looks that should be a minute apart. It uses the
/// clock of the computer, because the timer of a thread does not say that it slept.
#[derive(Debug, Clone, Copy)]
pub struct Awake {
    since: OffsetDateTime,
    seen: OffsetDateTime,
}

impl Awake {
    pub fn new(now: OffsetDateTime) -> Self {
        Self {
            since: now,
            seen: now,
        }
    }

    pub fn look(&mut self, now: OffsetDateTime) -> Duration {
        // A clock that was set back starts the count again too.
        if now - self.seen > SLEPT || now < self.seen {
            self.since = now;
        }
        self.seen = now;
        now - self.since
    }
}

/// What the text of a reminder depends on.
#[derive(Debug, Clone, PartialEq)]
pub struct Standing {
    pub today_ms: f64,
    pub streak: Streak,
    /// What the next adaptive session trains, once the brain has measured it.
    pub weak: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Words {
    pub title: String,
    pub body: String,
}

/// The text, or nothing when the goal of the day is met.
pub fn words(settings: &Settings, standing: &Standing) -> Option<Words> {
    if standing.today_ms >= f64::from(settings.goal_minutes) * MS_PER_MINUTE {
        return None;
    }
    let streak = standing.streak;
    let at_risk = settings.gamification && settings.streaks && streak.days > 0 && !streak.today;
    let (title, body) = match &standing.weak {
        _ if at_risk => (
            format!("Day {} is waiting", streak.days + 1),
            "Five minutes keeps your streak. Click to start.",
        ),
        Some(weak) if settings.gamification => (
            format!("Five minutes on {weak}?"),
            "Your weakest spot now. Click to start a short session.",
        ),
        _ => (
            "Time for practice".to_owned(),
            "Click to start a short session.",
        ),
    };
    Some(Words {
        title,
        body: body.to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use time::macros::datetime;

    use super::*;

    fn at(text: &str) -> ClockTime {
        text.parse().unwrap()
    }

    fn plan(time: &str, quiet: Option<(&str, &str)>) -> Plan {
        Plan {
            at: at(time),
            quiet: quiet.map(|(from, to)| Quiet {
                from: at(from),
                to: at(to),
            }),
        }
    }

    fn moment(now: &str) -> Moment {
        Moment {
            now: at(now),
            awake: Duration::hours(1),
            window_active: false,
        }
    }

    const NIGHT: Option<(&str, &str)> = Some(("22:00", "08:00"));

    #[test]
    fn it_comes_at_its_time_and_not_before() {
        let noon = plan("12:00", NIGHT);
        assert!(!may_show(noon, moment("11:59")));
        assert!(may_show(noon, moment("12:00")));
    }

    #[test]
    fn a_missed_one_comes_later_until_the_quiet_hours() {
        let noon = plan("12:00", NIGHT);
        assert!(may_show(noon, moment("21:59")));
        assert!(!may_show(noon, moment("22:00")));
        assert!(!may_show(noon, moment("23:59")));
        assert!(may_show(plan("12:00", None), moment("23:59")));
    }

    #[test]
    fn quiet_hours_past_midnight_hold_the_morning_too() {
        let early = plan("06:30", NIGHT);
        assert!(!may_show(early, moment("06:30")));
        assert!(!may_show(early, moment("07:59")));
        assert!(may_show(early, moment("08:00")));
    }

    #[test]
    fn the_screen_can_say_when_it_will_come() {
        assert_eq!(plan("12:00", NIGHT).earliest(), Some(at("12:00")));
        assert_eq!(plan("06:30", NIGHT).earliest(), Some(at("08:00")));
        assert_eq!(plan("22:30", NIGHT).earliest(), None);
        assert_eq!(plan("08:00", NIGHT).earliest(), Some(at("08:00")));
        let lunch = Some(("12:00", "13:00"));
        assert_eq!(plan("12:30", lunch).earliest(), Some(at("13:00")));
        let nothing = Some(("12:00", "12:00"));
        assert_eq!(plan("12:00", nothing).earliest(), Some(at("12:00")));
    }

    #[test]
    fn it_waits_for_a_fresh_start_and_for_an_open_window() {
        let noon = plan("12:00", None);
        let fresh = Moment {
            awake: Duration::minutes(9),
            ..moment("15:00")
        };
        assert!(!may_show(noon, fresh));
        let active = Moment {
            window_active: true,
            ..moment("15:00")
        };
        assert!(!may_show(noon, active));
    }

    #[test]
    fn a_long_pause_between_looks_is_sleep() {
        let start = datetime!(2026-12-31 09:00 UTC);
        let mut awake = Awake::new(start);
        assert_eq!(
            awake.look(start + Duration::minutes(1)),
            Duration::minutes(1)
        );
        assert_eq!(
            awake.look(start + Duration::minutes(2)),
            Duration::minutes(2)
        );
        let woke = start + Duration::hours(3);
        assert_eq!(awake.look(woke), Duration::ZERO);
        assert_eq!(
            awake.look(woke + Duration::minutes(1)),
            Duration::minutes(1)
        );
        // Daylight saving moves the local time only, so the same instant is no pause.
        let moved = (woke + Duration::minutes(2)).to_offset(time::macros::offset!(+3));
        assert_eq!(awake.look(moved), Duration::minutes(2));
        assert_eq!(awake.look(start), Duration::ZERO, "the clock was set back");
    }

    #[test]
    fn the_usual_start_is_the_median_of_enough_days() {
        let starts = |texts: &[&str]| texts.iter().map(|text| at(text)).collect::<Vec<_>>();
        assert_eq!(
            usual_start(starts(&["19:00", "19:10", "19:20", "19:30"])),
            None
        );
        // One night does not move it.
        assert_eq!(
            usual_start(starts(&["19:00", "00:20", "19:30", "19:10", "19:20"])),
            Some(at("19:10"))
        );
        assert_eq!(
            usual_start(starts(&[
                "19:00", "19:10", "19:20", "19:30", "19:40", "19:50"
            ])),
            Some(at("19:25"))
        );
    }

    #[test]
    fn smart_takes_the_usual_start_and_falls_back_to_the_fixed_time() {
        let settings = Settings {
            reminder_when: ReminderWhen::Smart,
            ..Settings::default()
        };
        assert_eq!(Plan::new(&settings, Some(at("19:10"))).at, at("19:10"));
        assert_eq!(Plan::new(&settings, None).at, at("12:00"));
        let fixed = Settings::default();
        assert_eq!(Plan::new(&fixed, Some(at("19:10"))).at, at("12:00"));
        let loud = Settings {
            quiet_hours: false,
            ..fixed
        };
        assert_eq!(Plan::new(&loud, None).quiet, None);
    }

    fn standing(days: u32, today: bool, weak: Option<&str>) -> Standing {
        Standing {
            today_ms: 0.0,
            streak: Streak {
                days,
                longest: days,
                freezes: 0,
                today,
            },
            weak: weak.map(str::to_owned),
        }
    }

    fn title(settings: &Settings, standing: &Standing) -> String {
        words(settings, standing).unwrap().title
    }

    #[test]
    fn a_streak_at_risk_comes_before_the_weak_spot() {
        let settings = Settings::default();
        assert_eq!(
            title(&settings, &standing(22, false, Some("ea"))),
            "Day 23 is waiting"
        );
        assert_eq!(
            title(&settings, &standing(23, true, Some("ea"))),
            "Five minutes on ea?"
        );
        assert_eq!(
            title(&settings, &standing(0, false, None)),
            "Time for practice"
        );
    }

    #[test]
    fn the_policies_change_the_words() {
        let no_streaks = Settings {
            streaks: false,
            ..Settings::default()
        };
        assert_eq!(
            title(&no_streaks, &standing(22, false, Some("ea"))),
            "Five minutes on ea?"
        );
        let clean = Settings {
            gamification: false,
            ..Settings::default()
        };
        assert_eq!(
            title(&clean, &standing(22, false, Some("ea"))),
            "Time for practice"
        );
    }

    #[test]
    fn a_met_goal_needs_no_reminder() {
        let settings = Settings::default();
        let mut today = standing(23, true, Some("ea"));
        today.today_ms = 14.9 * MS_PER_MINUTE;
        assert!(words(&settings, &today).is_some());
        today.today_ms = 15.0 * MS_PER_MINUTE;
        assert_eq!(words(&settings, &today), None);
    }
}
