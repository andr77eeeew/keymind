//! Weekly events (ADR-0020): a theme from Monday to Sunday, with extra XP in one mode, a main task
//! that earns the achievement of the event, and a second task that pays XP like a weekly quest. They
//! live in `content/rules/events.toml` with the weeks they run in.
//!
//! A session that starts in the week of an event and in its mode is marked as it is journaled. Its
//! extra XP comes from that mark alone, so turning events off or changing the file later never
//! changes XP already earned. An event that returns brings the same achievement, so one that was
//! missed can still be earned.

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};
use time::format_description::well_known::Rfc3339;
use time::{Date, OffsetDateTime};

use super::calendar::{Period, day_id, parse_week};
use super::quests::{
    Condition, EVENT_PREFIX, RuleError, SessionFacts, good_id, known_mode, within,
};
use super::xp::MAX_XP_FACTOR;
use crate::journal::event::{EventMark, RewardGranted, RewardKind, SymbolSet};
use crate::journal::{Event, EventBody};

/// How many weeks to come and how many past ones the screen lists.
const LISTED: usize = 3;

/// The rule file as written.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EventFile {
    /// What the second task of each event pays.
    pub second_xp: u32,
    pub event: Vec<EventRule>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EventRule {
    pub id: String,
    pub title: String,
    /// What its achievement says it was given for.
    pub text: String,
    /// The tier of the achievement, from 1 (bronze) to 4 (platinum).
    pub tier: u8,
    /// The mode with extra XP.
    pub mode: String,
    /// How many times its XP counts.
    pub xp: u32,
    /// ISO weeks such as "2027-W01".
    pub weeks: Vec<String>,
    pub main: Task,
    pub second: Task,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Task {
    pub title: String,
    pub when: Condition,
}

/// Reads and checks an event file. Every mistake is an error here, not a surprise in January.
pub fn parse(text: &str) -> Result<EventFile, RuleError> {
    let file: EventFile = toml::from_str(text).map_err(|error| RuleError(error.to_string()))?;
    file.check()?;
    Ok(file)
}

impl EventFile {
    fn check(&self) -> Result<(), RuleError> {
        within("second_xp", self.second_xp, 1, 1_000).map_err(RuleError)?;
        let mut ids = HashSet::new();
        let mut weeks = HashSet::new();
        for rule in &self.event {
            let wrong = |message: String| RuleError(format!("event {:?}: {message}", rule.id));
            if !good_id(&rule.id) {
                return Err(RuleError(format!("bad event id {:?}", rule.id)));
            }
            if !ids.insert(rule.id.as_str()) {
                return Err(wrong("the id is used twice".into()));
            }
            for text in [
                &rule.title,
                &rule.text,
                &rule.main.title,
                &rule.second.title,
            ] {
                if text.trim().is_empty() {
                    return Err(wrong("a title or a text is empty".into()));
                }
            }
            within("tier", rule.tier, 1, 4).map_err(wrong)?;
            within("xp", rule.xp, 2, MAX_XP_FACTOR).map_err(wrong)?;
            known_mode(Some(&rule.mode)).map_err(wrong)?;
            rule.main.when.check().map_err(wrong)?;
            rule.second.when.check().map_err(wrong)?;
            for week in &rule.weeks {
                let monday =
                    parse_week(week).ok_or_else(|| wrong(format!("there is no week {week:?}")))?;
                if !weeks.insert(monday) {
                    return Err(wrong(format!("week {week} already has an event")));
                }
            }
        }
        Ok(())
    }

    /// The event of a week, by the name of the week.
    pub fn in_week(&self, week: &Period) -> Option<&EventRule> {
        self.event.iter().find(|rule| rule.weeks.contains(&week.id))
    }

    /// Every week with an event, oldest first.
    fn calendar(&self) -> Vec<(Period, &EventRule)> {
        let mut all: Vec<(Period, &EventRule)> = self
            .event
            .iter()
            .flat_map(|rule| {
                rule.weeks
                    .iter()
                    .filter_map(|week| parse_week(week))
                    .map(move |monday| (Period::week(monday), rule))
            })
            .collect();
        all.sort_by_key(|(week, _)| week.first);
        all
    }

    /// The mark of a session of `mode` that starts on `date`, when an event gives it extra XP.
    pub fn mark(&self, date: Date, mode: &str) -> Option<EventMark> {
        let rule = self.in_week(&Period::week(date))?;
        (rule.mode == mode).then(|| EventMark {
            id: rule.id.clone(),
            xp: rule.xp,
        })
    }
}

impl EventRule {
    /// The reward id of its achievement: one for the event, whichever week it is earned in.
    pub fn achievement_id(&self) -> String {
        format!("achievement-{EVENT_PREFIX}{}", self.id)
    }

    /// The reward id of its second task, one for each week.
    fn second_id(&self, week: &Period) -> String {
        format!("quest-{}-{EVENT_PREFIX}{}", week.id, self.id)
    }
}

/// Marks the sessions that start in `events`. Without a file, or with events off, no session is
/// marked, whatever the window sent. The date is the local one the session starts on, so a session
/// begun just before midnight on Sunday counts whole.
pub fn mark_starts(events: &mut [Event], file: Option<&EventFile>) {
    for event in events {
        if let EventBody::SessionStarted(start) = &mut event.body {
            start.event = file.and_then(|file| {
                let started = OffsetDateTime::parse(&start.ts, &Rfc3339).ok()?;
                file.mark(started.date(), &start.mode).map(Box::new)
            });
        }
    }
}

/// A task with its progress in one week.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TaskView {
    pub title: String,
    pub value: f64,
    pub goal: f64,
    pub unit: &'static str,
    pub done: bool,
}

fn task(task: &Task, sessions: &[SessionFacts]) -> TaskView {
    let (value, goal) = task.when.progress(sessions);
    TaskView {
        title: task.title.clone(),
        value,
        goal,
        unit: task.when.unit(),
        done: value >= goal,
    }
}

/// The event of this week.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct EventView {
    pub id: String,
    pub title: String,
    pub first: String,
    pub last: String,
    pub mode: String,
    /// The set of symbols the main task counts, when only one does. Any other set would hardly move it.
    pub set: Option<SymbolSet>,
    /// How many times the XP of that mode counts.
    pub xp: u32,
    /// The extra XP its sessions brought this week.
    pub xp_so_far: i64,
    pub main: TaskView,
    pub second: TaskView,
    pub second_xp: u32,
    pub text: String,
    pub tier: u8,
    /// When its achievement was granted, this week or in an earlier one.
    pub earned: Option<String>,
}

/// An event of another week. A past one says how far its main task got.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct EventWeek {
    pub id: String,
    pub title: String,
    pub first: String,
    pub last: String,
    pub main: Option<TaskView>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct EventBoard {
    pub current: Option<EventView>,
    /// The nearest first.
    pub upcoming: Vec<EventWeek>,
    /// The latest first.
    pub past: Vec<EventWeek>,
}

/// What the board needs from the journals.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct EventFacts {
    /// The day of the first session. A week before it was not missed, so it is not listed.
    pub first_day: Option<Date>,
    /// The sessions of every listed week, and possibly more.
    pub sessions: Vec<SessionFacts>,
    /// Ids of the rewards and when they were written.
    pub granted: HashMap<String, String>,
    /// The extra XP of this week.
    pub xp_so_far: i64,
}

fn inside(week: &Period, sessions: &[SessionFacts]) -> Vec<SessionFacts> {
    sessions
        .iter()
        .filter(|session| week.contains(session.date))
        .cloned()
        .collect()
}

/// The first day the board of `today` needs sessions from.
pub fn board_starts(file: &EventFile, today: Date) -> Date {
    let week = Period::week(today);
    file.calendar()
        .iter()
        .rev()
        .filter(|(other, _)| other.first < week.first)
        .take(LISTED)
        .last()
        .map_or(week.first, |(oldest, _)| oldest.first)
}

pub fn board(file: &EventFile, today: Date, facts: &EventFacts) -> EventBoard {
    let week = Period::week(today);
    let calendar = file.calendar();
    let brief = |week: &Period, rule: &EventRule, main: Option<TaskView>| EventWeek {
        id: rule.id.clone(),
        title: rule.title.clone(),
        first: day_id(week.first),
        last: day_id(week.last),
        main,
    };
    let current = file.in_week(&week).map(|rule| {
        let sessions = inside(&week, &facts.sessions);
        EventView {
            id: rule.id.clone(),
            title: rule.title.clone(),
            first: day_id(week.first),
            last: day_id(week.last),
            mode: rule.mode.clone(),
            set: match rule.main.when {
                Condition::Symbols { set, .. } if set != SymbolSet::All => Some(set),
                _ => None,
            },
            xp: rule.xp,
            xp_so_far: facts.xp_so_far,
            main: task(&rule.main, &sessions),
            second: task(&rule.second, &sessions),
            second_xp: file.second_xp,
            text: rule.text.clone(),
            tier: rule.tier,
            earned: facts.granted.get(&rule.achievement_id()).cloned(),
        }
    });
    let upcoming = calendar
        .iter()
        .filter(|(other, _)| other.first > week.first)
        .take(LISTED)
        .map(|(other, rule)| brief(other, rule, None))
        .collect();
    let past = calendar
        .iter()
        .rev()
        .filter(|(other, _)| other.first < week.first)
        .filter(|(other, _)| facts.first_day.is_some_and(|day| day <= other.last))
        .take(LISTED)
        .map(|(other, rule)| {
            let main = task(&rule.main, &inside(other, &facts.sessions));
            brief(other, rule, Some(main))
        })
        .collect();
    EventBoard {
        current,
        upcoming,
        past,
    }
}

/// The finished tasks of the event of `week` not granted yet, as the rewards to write at `ts`, each
/// with its title for the reward band.
pub fn due(
    file: &EventFile,
    week: &Period,
    sessions: &[SessionFacts],
    granted: &HashSet<String>,
    ts: &str,
) -> Vec<(RewardGranted, String)> {
    let Some(rule) = file.in_week(week) else {
        return Vec::new();
    };
    let sessions = inside(week, sessions);
    let reward = |id, kind, xp| RewardGranted {
        ts: ts.to_owned(),
        id,
        kind,
        xp,
    };
    let mut due = Vec::new();
    if task(&rule.main, &sessions).done {
        let id = rule.achievement_id();
        due.push((
            reward(id, RewardKind::Achievement, None),
            rule.title.clone(),
        ));
    }
    if task(&rule.second, &sessions).done {
        let id = rule.second_id(week);
        due.push((
            reward(id, RewardKind::Quest, Some(file.second_xp)),
            rule.second.title.clone(),
        ));
    }
    due.retain(|(reward, _)| !granted.contains(&reward.id));
    due
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use time::macros::date;

    const FILE: &str = r#"
second_xp = 60

[[event]]
id = "symbol-week"
title = "Symbol week"
text = "Type 100 symbols during Symbol week."
tier = 2
mode = "symbols"
xp = 2
weeks = ["2026-W53", "2027-W15"]
main = { title = "Type 100 symbols", when = { kind = "symbols", count = 100, set = "all" } }
second = { title = "Two Symbols sessions", when = { kind = "sessions", count = 2, mode = "symbols" } }

[[event]]
id = "code-week"
title = "Code week"
text = "Type code for 40 minutes during Code week."
tier = 2
mode = "code"
xp = 2
weeks = ["2027-W03"]
main = { title = "Type code for 40 minutes", when = { kind = "practice_minutes", minutes = 40, mode = "code" } }
second = { title = "Five Code sessions", when = { kind = "sessions", count = 5, mode = "code" } }
"#;

    fn file() -> EventFile {
        parse(FILE).unwrap()
    }

    fn session(date: Date, mode: &str, symbols: u32) -> SessionFacts {
        SessionFacts {
            date,
            mode: mode.into(),
            completed: true,
            practice_ms: 60_000.0,
            accuracy: Some(95.0),
            chars: 200,
            correct: 190,
            errors: 10,
            backspaces: 0,
            wpm: 40.0,
            rhythm: Some(70.0),
            bonus: 0,
            symbols: BTreeMap::from([('(', symbols)]),
        }
    }

    fn start(ts: &str, mode: &str) -> Event {
        serde_json::from_value(serde_json::json!({
            "v": 1, "type": "session_started", "sid": "s", "seq": 1, "ts": ts, "mode": mode,
            "layout": "en-qwerty", "source": {"kind": "zen"}, "settings": {}, "app": "0.1.0",
        }))
        .unwrap()
    }

    fn marked(ts: &str, mode: &str, file: Option<&EventFile>) -> Option<EventMark> {
        let mut events = [start(ts, mode)];
        mark_starts(&mut events, file);
        match &events[0].body {
            EventBody::SessionStarted(start) => start.event.as_deref().cloned(),
            _ => None,
        }
    }

    #[test]
    fn mistakes_are_errors_when_the_file_loads() {
        let fails = |from: &str, to: &str, says: &str| {
            let error = parse(&FILE.replacen(from, to, 1)).unwrap_err();
            assert!(error.0.contains(says), "{error}");
        };
        fails("2027-W03", "2027-W53", "no week");
        fails("2027-W03", "2027-W15", "already has an event");
        fails("\"code-week\"", "\"symbol-week\"", "used twice");
        fails("mode = \"code\"", "mode = \"chess\"", "unknown mode");
        fails("xp = 2", "xp = 1", "xp must be");
        fails("tier = 2", "tier = 5", "tier must be");
        fails("set = \"all\"", "set = \"runes\"", "unknown set");
        fails("title = \"Code week\"", "title = \" \"", "empty");
        assert!(parse(&FILE.replace("second_xp", "second")).is_err());
    }

    #[test]
    fn only_a_session_of_the_week_and_of_the_mode_is_marked() {
        let file = file();
        let mark = Some(EventMark {
            id: "symbol-week".into(),
            xp: 2,
        });
        // The week runs from Monday 28 December to Sunday 3 January, across the year.
        assert_eq!(
            marked("2026-12-28T00:00:00+02:00", "symbols", Some(&file)),
            mark
        );
        assert_eq!(
            marked("2027-01-03T23:59:59+02:00", "symbols", Some(&file)),
            mark,
            "the local date counts, not the one in UTC or the one it ends on"
        );
        assert_eq!(
            marked("2027-01-04T00:00:00+02:00", "symbols", Some(&file)),
            None
        );
        assert_eq!(
            marked("2026-12-28T10:00:00+02:00", "words", Some(&file)),
            None
        );
        assert_eq!(marked("2026-12-28T10:00:00+02:00", "symbols", None), None);
        assert_eq!(marked("yesterday", "symbols", Some(&file)), None);
    }

    #[test]
    fn a_mark_from_the_window_is_not_trusted() {
        let mut events = [start("2027-01-20T10:00:00Z", "words")];
        if let EventBody::SessionStarted(start) = &mut events[0].body {
            start.event = Some(Box::new(EventMark {
                id: "gift".into(),
                xp: 5,
            }));
        }
        mark_starts(&mut events, Some(&file()));
        assert!(matches!(&events[0].body, EventBody::SessionStarted(s) if s.event.is_none()));
    }

    #[test]
    fn the_board_shows_this_week_what_comes_and_what_was() {
        let file = file();
        let facts = EventFacts {
            first_day: Some(date!(2026 - 12 - 30)),
            sessions: vec![
                session(date!(2026 - 12 - 30), "symbols", 70),
                session(date!(2027 - 01 - 02), "code", 20),
                session(date!(2027 - 01 - 05), "code", 500),
            ],
            granted: HashMap::new(),
            xp_so_far: 12,
        };
        let now = board(&file, date!(2027 - 01 - 03), &facts);
        let current = now.current.unwrap();
        assert_eq!(current.title, "Symbol week");
        assert_eq!(
            (current.first.as_str(), current.last.as_str()),
            ("2026-12-28", "2027-01-03")
        );
        assert_eq!((current.main.value, current.main.goal), (90.0, 100.0));
        assert_eq!((current.second.value, current.second.done), (1.0, false));
        assert_eq!(current.xp_so_far, 12);
        let coming: Vec<_> = now
            .upcoming
            .iter()
            .map(|week| week.first.as_str())
            .collect();
        assert_eq!(coming, ["2027-01-18", "2027-04-12"]);
        assert!(now.past.is_empty());

        let later = board(&file, date!(2027 - 01 - 04), &facts);
        assert!(later.current.is_none());
        assert_eq!(later.past.len(), 1);
        assert_eq!(later.past[0].main.as_ref().unwrap().value, 90.0);
    }

    #[test]
    fn a_week_before_the_first_session_was_not_missed() {
        let file = file();
        let mut facts = EventFacts {
            first_day: Some(date!(2027 - 01 - 04)),
            ..EventFacts::default()
        };
        assert!(board(&file, date!(2027 - 01 - 06), &facts).past.is_empty());
        facts.first_day = None;
        assert!(board(&file, date!(2027 - 01 - 06), &facts).past.is_empty());
        facts.first_day = Some(date!(2027 - 01 - 03));
        assert_eq!(board(&file, date!(2027 - 01 - 06), &facts).past.len(), 1);
    }

    #[test]
    fn the_board_reads_back_to_its_oldest_listed_week() {
        let file = file();
        assert_eq!(
            board_starts(&file, date!(2027 - 01 - 20)),
            date!(2026 - 12 - 28)
        );
        assert_eq!(
            board_starts(&file, date!(2026 - 12 - 30)),
            date!(2026 - 12 - 28)
        );
    }

    #[test]
    fn a_calendar_that_ran_out_is_no_error() {
        let board = board(&file(), date!(2030 - 01 - 01), &EventFacts::default());
        assert!(board.current.is_none() && board.upcoming.is_empty());
    }

    #[test]
    fn finished_tasks_are_due_once() {
        let file = file();
        let day = date!(2026 - 12 - 29);
        let week = Period::week(day);
        let sessions = [session(day, "symbols", 60), session(day, "symbols", 60)];
        let none = HashSet::new();
        let found = due(&file, &week, &sessions, &none, "2026-12-29T12:00:00Z");
        let ids: Vec<_> = found.iter().map(|(reward, _)| reward.id.as_str()).collect();
        assert_eq!(
            ids,
            [
                "achievement-event-symbol-week",
                "quest-2026-W53-event-symbol-week"
            ]
        );
        assert_eq!(found[0].0.xp, None);
        assert_eq!(found[1].0.xp, Some(60));
        assert_eq!(found[0].1, "Symbol week");

        let granted: HashSet<String> = ids.iter().map(ToString::to_string).collect();
        assert!(due(&file, &week, &sessions, &granted, "").is_empty());
        assert!(due(&file, &week.previous(), &sessions, &none, "").is_empty());
    }

    #[test]
    fn an_event_that_returns_pays_its_second_task_again() {
        let file = file();
        let first = HashSet::from([
            "achievement-event-symbol-week".to_owned(),
            "quest-2026-W53-event-symbol-week".to_owned(),
        ]);
        let day = date!(2027 - 04 - 14);
        let sessions = [session(day, "symbols", 60), session(day, "symbols", 60)];
        let found = due(&file, &Period::week(day), &sessions, &first, "");
        let ids: Vec<_> = found.iter().map(|(reward, _)| reward.id.as_str()).collect();
        assert_eq!(ids, ["quest-2027-W15-event-symbol-week"]);
    }

    #[test]
    fn a_task_for_one_set_names_it_for_the_start_button() {
        let day = date!(2027 - 01 - 01);
        let facts = EventFacts::default();
        let shown = |text: &str| {
            let file = parse(text).unwrap();
            board(&file, day, &facts).current.unwrap().set
        };
        assert_eq!(shown(FILE), None);
        assert_eq!(
            shown(&FILE.replace("set = \"all\"", "set = \"digits\"")),
            Some(SymbolSet::Digits)
        );
    }

    #[test]
    fn the_shipped_events_come_every_third_week() {
        let file = parse(include_str!("../../../content/rules/events.toml")).unwrap();
        let calendar = file.calendar();
        assert_eq!(calendar[0].0.id, "2027-W01");
        assert_eq!(calendar[0].1.id, "symbol-week");
        for pair in calendar.windows(2) {
            assert_eq!((pair[1].0.first - pair[0].0.first).whole_days(), 21);
            assert_ne!(pair[0].1.id, pair[1].1.id);
        }
        for rule in &file.event {
            assert!(rule.weeks.len() >= 6, "{} never returns", rule.id);
        }
    }

    #[test]
    fn the_shipped_tasks_fit_the_sessions_the_app_offers() {
        let file = parse(include_str!("../../../content/rules/events.toml")).unwrap();
        let rule = |id: &str| file.event.iter().find(|rule| rule.id == id).unwrap();
        let day = date!(2027 - 01 - 26);
        // One built-in passage at 60 WPM.
        let mut passage = session(day, "texts", 0);
        passage.practice_ms = 61_000.0;
        passage.accuracy = Some(97.0);
        let second = task(&rule("long-text-week").second, &[passage]);
        assert_eq!((second.value, second.goal), (1.0, 10.0));
        // Words by time, 120 seconds, with the last key a moment before the end.
        let mut timed = session(day, "words", 0);
        timed.practice_ms = 119_400.0;
        timed.rhythm = Some(76.0);
        let main = task(&rule("rhythm-week").main, &[timed]);
        assert_eq!((main.value, main.goal), (1.0, 5.0));
    }
}
