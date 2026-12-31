//! Quests (ADR-0013): daily and weekly ones picked from `content/rules/quests.toml`, and a personal
//! one from the brain each week. A quest is done when the sessions of its day or week meet its
//! condition, and then it is granted once as `reward_granted` with its XP. An unfinished quest
//! simply expires with its period.
//!
//! Conditions are a fixed set of kinds with parameters. Each kind is checked when the file loads
//! and knows its own progress, so a meter such as "7 of 10 min" never has to guess.

use std::collections::{BTreeMap, HashSet};

use serde::{Deserialize, Serialize};
use time::Date;

use super::calendar::Period;
use super::xp::{MAX_BONUS, MIN_PRACTICE_MS};
use crate::journal::event::{RewardGranted, RewardKind, SymbolSet};

const MS_PER_MINUTE: f64 = 60_000.0;
/// A personal quest asks for a tenth of the estimate, but never less than this.
const PERSONAL_MIN_GAIN_MS: f64 = 15.0;
const PERSONAL_SHARE: f64 = 0.1;
/// Below this a mean time in one session says little, as on the summary.
pub const ENOUGH_SAMPLES: i64 = 5;
pub(super) const MODES: [&str; 7] = [
    "adaptive", "words", "texts", "code", "symbols", "zen", "test",
];
/// Rewards of the weekly events start with this after their kind, so no rule may.
pub(super) const EVENT_PREFIX: &str = "event-";

/// The rule file as written.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QuestFile {
    pub daily_xp: u32,
    pub weekly_xp: u32,
    pub personal_xp: u32,
    /// How many quests a day and a week get from each pool.
    pub pick: usize,
    pub daily: Vec<QuestRule>,
    pub weekly: Vec<QuestRule>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QuestRule {
    pub id: String,
    pub title: String,
    pub when: Condition,
}

/// What a quest asks for, counted over the sessions of its day or week.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Condition {
    /// Minutes of practice, only from sessions at `accuracy` percent or better and of one mode when
    /// they are given.
    PracticeMinutes {
        minutes: u32,
        #[serde(default)]
        accuracy: Option<f64>,
        #[serde(default)]
        mode: Option<String>,
    },
    /// Sessions that earned XP, of one mode when it is given.
    Sessions {
        count: u32,
        #[serde(default)]
        mode: Option<String>,
    },
    /// A completed session of at least `min_chars` characters without Backspace.
    CleanSession { min_chars: u32 },
    /// Sessions of at least `minutes` of practice at `accuracy` percent or better, of one mode when
    /// it is given.
    SessionAccuracy {
        accuracy: f64,
        minutes: f64,
        #[serde(default = "one")]
        count: u32,
        #[serde(default)]
        mode: Option<String>,
    },
    /// Completed sessions of at least `minutes` of practice with `rhythm` percent or better.
    SessionRhythm {
        rhythm: f64,
        minutes: f64,
        #[serde(default = "one")]
        count: u32,
    },
    /// Symbols of `set` typed right, in any mode.
    Symbols { count: u32, set: SymbolSet },
    /// Days with at least `minutes` of practice.
    Days { count: u32, minutes: u32 },
    /// An adaptive session that brought its focus key `ms` milliseconds down.
    FocusGain { ms: u32 },
}

fn one() -> u32 {
    1
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct RuleError(pub String);

/// Reads and checks a quest file. Every mistake is an error here, not a surprise in a session.
pub fn parse(text: &str) -> Result<QuestFile, RuleError> {
    let file: QuestFile = toml::from_str(text).map_err(|error| RuleError(error.to_string()))?;
    file.check()?;
    Ok(file)
}

impl QuestFile {
    fn check(&self) -> Result<(), RuleError> {
        if self.pick == 0 {
            return Err(RuleError("pick must be at least 1".into()));
        }
        for (name, pool) in [("daily", &self.daily), ("weekly", &self.weekly)] {
            if pool.len() < self.pick {
                return Err(RuleError(format!(
                    "the {name} pool has fewer than {} quests",
                    self.pick
                )));
            }
        }
        let mut ids = HashSet::new();
        for rule in self.daily.iter().chain(&self.weekly) {
            if !good_id(&rule.id) || rule.id.starts_with(EVENT_PREFIX) {
                return Err(RuleError(format!("bad quest id {:?}", rule.id)));
            }
            if !ids.insert(rule.id.as_str()) {
                return Err(RuleError(format!("quest id {:?} is used twice", rule.id)));
            }
            if rule.title.trim().is_empty() {
                return Err(RuleError(format!("quest {:?} has no title", rule.id)));
            }
            rule.when
                .check()
                .map_err(|message| RuleError(format!("quest {:?}: {message}", rule.id)))?;
        }
        Ok(())
    }
}

/// Ids become part of reward ids, so they stay short and plain: lowercase letters, digits, hyphens.
pub(super) fn good_id(id: &str) -> bool {
    !id.is_empty()
        && id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

pub(super) fn within<T: PartialOrd + std::fmt::Display>(
    name: &str,
    value: T,
    low: T,
    high: T,
) -> Result<(), String> {
    if value < low || value > high {
        return Err(format!("{name} must be from {low} to {high}"));
    }
    Ok(())
}

pub(super) fn known_mode(mode: Option<&str>) -> Result<(), String> {
    match mode {
        Some(mode) if !MODES.contains(&mode) => Err(format!("unknown mode {mode:?}")),
        _ => Ok(()),
    }
}

impl Condition {
    pub(super) fn check(&self) -> Result<(), String> {
        match self {
            Self::PracticeMinutes {
                minutes,
                accuracy,
                mode,
            } => {
                known_mode(mode.as_deref())?;
                within("minutes", *minutes, 1, 600)?;
                accuracy.map_or(Ok(()), |value| within("accuracy", value, 50.0, 100.0))
            }
            Self::Sessions { count, mode } => {
                known_mode(mode.as_deref())?;
                within("count", *count, 1, 100)
            }
            Self::CleanSession { min_chars } => within("min_chars", *min_chars, 1, 10_000),
            Self::SessionAccuracy {
                accuracy,
                minutes,
                count,
                mode,
            } => {
                known_mode(mode.as_deref())?;
                within("accuracy", *accuracy, 50.0, 100.0)?;
                within("minutes", *minutes, 0.5, 120.0)?;
                within("count", *count, 1, 100)
            }
            Self::SessionRhythm {
                rhythm,
                minutes,
                count,
            } => {
                within("rhythm", *rhythm, 1.0, 100.0)?;
                within("minutes", *minutes, 0.5, 120.0)?;
                within("count", *count, 1, 100)
            }
            Self::Symbols { count, set } => {
                if *set == SymbolSet::Unknown {
                    return Err("unknown set of symbols".into());
                }
                within("count", *count, 1, 100_000)
            }
            Self::Days { count, minutes } => {
                within("count", *count, 1, 7)?;
                within("minutes", *minutes, 1, 600)
            }
            // The gain is read from the XP bonus, which stops at its maximum.
            Self::FocusGain { ms } => within("ms", *ms, 1, MAX_BONUS),
        }
    }

    /// What the meter counts in.
    pub fn unit(&self) -> &'static str {
        match self {
            Self::PracticeMinutes { .. } => "min",
            Self::Days { .. } => "days",
            Self::FocusGain { .. } => "ms",
            Self::Sessions { .. }
            | Self::CleanSession { .. }
            | Self::SessionAccuracy { .. }
            | Self::SessionRhythm { .. }
            | Self::Symbols { .. } => "",
        }
    }

    /// How far the sessions of a period are, out of the goal.
    pub fn progress(&self, sessions: &[SessionFacts]) -> (f64, f64) {
        let checked = |session: &&SessionFacts| session.mode != "zen";
        let count = |found: usize| f64::from(u32::try_from(found).unwrap_or(u32::MAX));
        let of_mode = |session: &&SessionFacts, mode: &Option<String>| {
            mode.as_ref().is_none_or(|mode| *mode == session.mode)
        };
        match self {
            Self::PracticeMinutes {
                minutes,
                accuracy,
                mode,
            } => {
                let ms: f64 = sessions
                    .iter()
                    .filter(|session| of_mode(session, mode))
                    .filter(|session| {
                        accuracy.is_none_or(|bar| {
                            session.mode != "zen" && session.accuracy.is_some_and(|a| a >= bar)
                        })
                    })
                    .map(|session| session.practice_ms)
                    .sum();
                (ms / MS_PER_MINUTE, f64::from(*minutes))
            }
            Self::Sessions { count: goal, mode } => {
                let found = sessions
                    .iter()
                    .filter(|session| session.practice_ms >= MIN_PRACTICE_MS)
                    .filter(|session| of_mode(session, mode))
                    .count();
                (count(found), f64::from(*goal))
            }
            Self::CleanSession { min_chars } => {
                let found = sessions.iter().filter(checked).any(|session| {
                    session.completed
                        && session.backspaces == 0
                        && session.chars >= i64::from(*min_chars)
                });
                (if found { 1.0 } else { 0.0 }, 1.0)
            }
            Self::SessionAccuracy {
                accuracy,
                minutes,
                count: goal,
                mode,
            } => {
                let found = sessions
                    .iter()
                    .filter(checked)
                    .filter(|session| of_mode(session, mode))
                    .filter(|session| session.practice_ms >= minutes * MS_PER_MINUTE)
                    .filter(|session| session.accuracy.is_some_and(|a| a >= *accuracy))
                    .count();
                (count(found), f64::from(*goal))
            }
            Self::SessionRhythm {
                rhythm,
                minutes,
                count: goal,
            } => {
                let found = sessions
                    .iter()
                    .filter(checked)
                    .filter(|session| session.completed)
                    .filter(|session| session.practice_ms >= minutes * MS_PER_MINUTE)
                    .filter(|session| session.rhythm.is_some_and(|r| r >= *rhythm))
                    .count();
                (count(found), f64::from(*goal))
            }
            Self::Symbols { count: goal, set } => {
                let typed: u32 = sessions
                    .iter()
                    .flat_map(|session| &session.symbols)
                    .filter(|(symbol, _)| set.contains(**symbol))
                    .map(|(_, typed)| typed)
                    .sum();
                (f64::from(typed), f64::from(*goal))
            }
            Self::Days {
                count: goal,
                minutes,
            } => {
                let mut days: Vec<(Date, f64)> = Vec::new();
                for session in sessions {
                    match days.iter_mut().find(|(date, _)| *date == session.date) {
                        Some((_, ms)) => *ms += session.practice_ms,
                        None => days.push((session.date, session.practice_ms)),
                    }
                }
                let bar = f64::from(*minutes) * MS_PER_MINUTE;
                let found = days.iter().filter(|(_, ms)| *ms >= bar).count();
                (count(found), f64::from(*goal))
            }
            Self::FocusGain { ms } => {
                let best = sessions
                    .iter()
                    .filter(|session| session.mode == "adaptive")
                    .map(|session| session.bonus)
                    .max()
                    .unwrap_or(0);
                (f64::from(best), f64::from(*ms))
            }
        }
    }
}

/// What a quest needs to know about one session.
#[derive(Debug, Clone, PartialEq)]
pub struct SessionFacts {
    /// The local date the session started on.
    pub date: Date,
    pub mode: String,
    /// Ended as completed, not abandoned or still running.
    pub completed: bool,
    pub practice_ms: f64,
    pub accuracy: Option<f64>,
    pub chars: i64,
    /// Characters typed right.
    pub correct: i64,
    /// Judged characters typed wrong at first, corrected or not.
    pub errors: i64,
    pub backspaces: i64,
    pub wpm: f64,
    /// Rhythm evenness in percent, when the session had enough intervals.
    pub rhythm: Option<f64>,
    /// The XP bonus, which is the focus gain in milliseconds up to its maximum.
    pub bonus: u32,
    /// How often each symbol was typed right. Only filled for a day or a week, where a rule can ask
    /// for it, never for the whole history.
    pub symbols: BTreeMap<char, u32>,
}

/// The personal quest of a week: the focus of its first adaptive session that the brain had an
/// estimate for, what practice text was expected to measure on it (ADR-0029), and the mean time of
/// that key in each adaptive session of the week, oldest first.
#[derive(Debug, Clone, PartialEq)]
pub struct PersonalFacts {
    pub gram: String,
    pub expected_ms: f64,
    pub measured_ms: Vec<f64>,
}

/// The time a personal quest asks for: a tenth faster than expected, at least 15 ms, in whole milliseconds.
pub fn personal_target(expected_ms: f64) -> f64 {
    (expected_ms - (expected_ms * PERSONAL_SHARE).max(PERSONAL_MIN_GAIN_MS)).round()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum QuestPeriod {
    Daily,
    Weekly,
    Personal,
}

/// One quest as the screens show it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct QuestView {
    /// The id it is granted under: one per rule and period.
    pub id: String,
    pub period: QuestPeriod,
    pub title: String,
    pub value: f64,
    pub goal: f64,
    pub unit: &'static str,
    pub done: bool,
    pub xp: u32,
    /// For a personal quest: the key, its target and its latest time this week.
    pub gram: Option<String>,
    pub target_ms: Option<f64>,
    pub now_ms: Option<f64>,
}

/// The quests of today and this week.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct QuestBoard {
    pub daily: Vec<QuestView>,
    pub weekly: Vec<QuestView>,
    pub personal: Option<QuestView>,
}

/// FNV-1a: fixed by its definition, so every device and every version picks the same quests.
fn hash(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    })
}

/// `count` different rules of `pool` for the period named by `seed`.
pub fn pick<'a>(pool: &'a [QuestRule], count: usize, seed: &str) -> Vec<&'a QuestRule> {
    let mut left: Vec<&QuestRule> = pool.iter().collect();
    let mut picked = Vec::new();
    for index in 0..count.min(pool.len()) {
        let at = hash(&format!("{seed}:{index}")) % left.len() as u64;
        picked.push(left.remove(usize::try_from(at).unwrap_or(0)));
    }
    picked
}

fn view(
    rule: &QuestRule,
    period: &Period,
    kind: QuestPeriod,
    xp: u32,
    sessions: &[SessionFacts],
) -> QuestView {
    let inside: Vec<SessionFacts> = sessions
        .iter()
        .filter(|session| period.contains(session.date))
        .cloned()
        .collect();
    let (value, goal) = rule.when.progress(&inside);
    QuestView {
        id: format!("quest-{}-{}", period.id, rule.id),
        period: kind,
        title: rule.title.clone(),
        value,
        goal,
        unit: rule.when.unit(),
        done: value >= goal,
        xp,
        gram: None,
        target_ms: None,
        now_ms: None,
    }
}

/// The personal quest of the week `period`, if a session set one.
pub fn personal(
    file: &QuestFile,
    period: &Period,
    facts: Option<&PersonalFacts>,
) -> Option<QuestView> {
    let facts = facts?;
    let target = personal_target(facts.expected_ms);
    let goal = (facts.expected_ms.round() - target).max(1.0);
    let now = facts.measured_ms.last().copied();
    let best = facts.measured_ms.iter().copied().min_by(f64::total_cmp);
    let done = best.is_some_and(|ms| ms.round() < target);
    let value = if done {
        goal
    } else {
        now.map_or(0.0, |ms| {
            (facts.expected_ms.round() - ms.round()).clamp(0.0, goal)
        })
    };
    Some(QuestView {
        id: format!("quest-{}-personal", period.id),
        period: QuestPeriod::Personal,
        title: format!("Bring {} under {target} ms", facts.gram),
        value,
        goal,
        unit: "ms",
        done,
        xp: file.personal_xp,
        gram: Some(facts.gram.clone()),
        target_ms: Some(target),
        now_ms: now,
    })
}

/// The quests of a day and of a week, with their progress from `sessions`.
pub fn board(
    file: &QuestFile,
    day: &Period,
    week: &Period,
    sessions: &[SessionFacts],
    personal_facts: Option<&PersonalFacts>,
) -> QuestBoard {
    let daily = pick(&file.daily, file.pick, &format!("daily:{}", day.id))
        .into_iter()
        .map(|rule| view(rule, day, QuestPeriod::Daily, file.daily_xp, sessions))
        .collect();
    let weekly = pick(&file.weekly, file.pick, &format!("weekly:{}", week.id))
        .into_iter()
        .map(|rule| view(rule, week, QuestPeriod::Weekly, file.weekly_xp, sessions))
        .collect();
    QuestBoard {
        daily,
        weekly,
        personal: personal(file, week, personal_facts),
    }
}

impl QuestBoard {
    pub fn all(&self) -> impl Iterator<Item = &QuestView> {
        self.personal.iter().chain(&self.daily).chain(&self.weekly)
    }

    /// The finished quests not yet granted, as the rewards to write at `ts`, each with its title
    /// for the reward band.
    pub fn due(&self, granted: &HashSet<String>, ts: &str) -> Vec<(RewardGranted, String)> {
        self.all()
            .filter(|quest| quest.done && !granted.contains(&quest.id))
            .map(|quest| {
                let reward = RewardGranted {
                    ts: ts.to_owned(),
                    id: quest.id.clone(),
                    kind: RewardKind::Quest,
                    xp: Some(quest.xp),
                };
                (reward, quest.title.clone())
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::macros::date;

    const FILE: &str = r#"
daily_xp = 20
weekly_xp = 60
personal_xp = 30
pick = 2

[[daily]]
id = "ten-minutes"
title = "Type 10 minutes at 96% or better"
when = { kind = "practice_minutes", minutes = 10, accuracy = 96 }

[[daily]]
id = "no-backspace"
title = "Finish a session with no Backspace"
when = { kind = "clean_session", min_chars = 200 }

[[daily]]
id = "three-sessions"
title = "Three sessions"
when = { kind = "sessions", count = 3 }

[[weekly]]
id = "four-days"
title = "Practice on four days"
when = { kind = "days", count = 4, minutes = 5 }

[[weekly]]
id = "gain"
title = "Bring a focus key 10 ms down"
when = { kind = "focus_gain", ms = 10 }
"#;

    fn session(date: Date, minutes: f64, accuracy: f64) -> SessionFacts {
        SessionFacts {
            date,
            mode: "words".into(),
            completed: true,
            practice_ms: minutes * MS_PER_MINUTE,
            accuracy: Some(accuracy),
            chars: 300,
            correct: 290,
            errors: 10,
            backspaces: 4,
            wpm: 50.0,
            rhythm: Some(70.0),
            bonus: 0,
            symbols: BTreeMap::new(),
        }
    }

    #[test]
    fn the_shipped_file_is_valid() {
        let text = include_str!("../../../content/rules/quests.toml");
        assert!(parse(text).is_ok(), "{:?}", parse(text).err());
    }

    #[test]
    fn a_good_file_parses() {
        let file = parse(FILE).unwrap();
        assert_eq!(file.daily.len(), 3);
        assert_eq!(file.weekly[1].when, Condition::FocusGain { ms: 10 });
    }

    #[test]
    fn mistakes_are_errors_when_the_file_loads() {
        let typo = FILE.replace("min_chars", "min_char");
        assert!(parse(&typo).is_err());
        let kind = FILE.replace("\"clean_session\"", "\"clean\"");
        assert!(parse(&kind).is_err());
        let twice = FILE.replace("\"three-sessions\"", "\"ten-minutes\"");
        assert!(parse(&twice).unwrap_err().0.contains("twice"));
        let range = FILE.replace("ms = 10", "ms = 40");
        assert!(parse(&range).unwrap_err().0.contains("ms must be"));
        let mode = FILE.replace("count = 3 }", "count = 3, mode = \"chess\" }");
        assert!(parse(&mode).unwrap_err().0.contains("unknown mode"));
        let few = FILE.replace("pick = 2", "pick = 3");
        assert!(parse(&few).unwrap_err().0.contains("weekly pool"));
    }

    #[test]
    fn the_same_period_always_picks_the_same_quests() {
        let file = parse(FILE).unwrap();
        let a = pick(&file.daily, 2, "daily:2026-11-30");
        let b = pick(&file.daily, 2, "daily:2026-11-30");
        assert_eq!(a, b);
        assert_ne!(a[0].id, a[1].id);
        // Over a month every rule of the pool comes up.
        let seen: HashSet<&str> = (1..=30)
            .flat_map(|day| pick(&file.daily, 2, &format!("daily:2026-11-{day:02}")))
            .map(|rule| rule.id.as_str())
            .collect();
        assert_eq!(seen.len(), 3);
    }

    #[test]
    fn minutes_at_an_accuracy_leave_out_worse_sessions() {
        let day = date!(2026 - 11 - 30);
        let when = Condition::PracticeMinutes {
            minutes: 10,
            accuracy: Some(96.0),
            mode: None,
        };
        let sessions = [session(day, 4.0, 97.0), session(day, 5.0, 90.0)];
        assert_eq!(when.progress(&sessions), (4.0, 10.0));
    }

    #[test]
    fn a_clean_session_needs_its_length_and_no_backspace() {
        let day = date!(2026 - 11 - 30);
        let when = Condition::CleanSession { min_chars: 200 };
        let mut clean = session(day, 2.0, 99.0);
        clean.backspaces = 0;
        assert_eq!(when.progress(&[session(day, 2.0, 99.0)]).0, 0.0);
        assert_eq!(when.progress(std::slice::from_ref(&clean)).0, 1.0);
        clean.chars = 100;
        assert_eq!(when.progress(&[clean]).0, 0.0);
    }

    #[test]
    fn sessions_count_only_when_they_earned_xp() {
        let day = date!(2026 - 11 - 30);
        let when = Condition::Sessions {
            count: 3,
            mode: Some("words".into()),
        };
        let short = session(day, 0.1, 100.0);
        let mut zen = session(day, 3.0, 100.0);
        zen.mode = "zen".into();
        assert_eq!(
            when.progress(&[session(day, 1.0, 90.0), short, zen]),
            (1.0, 3.0)
        );
    }

    #[test]
    fn minutes_and_accuracy_can_ask_for_one_mode() {
        let day = date!(2026 - 11 - 30);
        let mut texts = session(day, 6.0, 97.0);
        texts.mode = "texts".into();
        let sessions = [session(day, 9.0, 99.0), texts];
        let minutes = Condition::PracticeMinutes {
            minutes: 40,
            accuracy: None,
            mode: Some("texts".into()),
        };
        assert_eq!(minutes.progress(&sessions), (6.0, 40.0));
        let careful = Condition::SessionAccuracy {
            accuracy: 96.0,
            minutes: 5.0,
            count: 3,
            mode: Some("texts".into()),
        };
        assert_eq!(careful.progress(&sessions), (1.0, 3.0));
    }

    #[test]
    fn symbols_add_up_over_sessions_and_only_from_their_set() {
        let day = date!(2026 - 11 - 30);
        let mut code = session(day, 3.0, 95.0);
        code.symbols = BTreeMap::from([('(', 20), ('7', 5)]);
        let mut words = session(day, 3.0, 95.0);
        words.symbols = BTreeMap::from([('1', 3)]);
        let sessions = [code, words];
        let typed = |set| Condition::Symbols { count: 100, set }.progress(&sessions).0;
        assert_eq!(typed(SymbolSet::All), 28.0);
        assert_eq!(typed(SymbolSet::Digits), 8.0);
        assert_eq!(typed(SymbolSet::Brackets), 20.0);
    }

    #[test]
    fn an_even_session_must_be_completed_and_long_enough() {
        let day = date!(2026 - 11 - 30);
        let when = Condition::SessionRhythm {
            rhythm: 70.0,
            minutes: 2.0,
            count: 5,
        };
        let mut left = session(day, 3.0, 95.0);
        left.completed = false;
        let mut uneven = session(day, 3.0, 95.0);
        uneven.rhythm = Some(60.0);
        let sessions = [
            session(day, 3.0, 95.0),
            session(day, 1.0, 95.0),
            left,
            uneven,
        ];
        assert_eq!(when.progress(&sessions), (1.0, 5.0));
    }

    #[test]
    fn days_add_up_the_sessions_of_each_date() {
        let when = Condition::Days {
            count: 4,
            minutes: 5,
        };
        let sessions = [
            session(date!(2026 - 11 - 30), 3.0, 95.0),
            session(date!(2026 - 11 - 30), 3.0, 95.0),
            session(date!(2026 - 12 - 01), 4.0, 95.0),
            session(date!(2026 - 12 - 02), 9.0, 95.0),
        ];
        assert_eq!(when.progress(&sessions), (2.0, 4.0));
    }

    #[test]
    fn a_focus_gain_is_the_best_adaptive_bonus() {
        let day = date!(2026 - 11 - 30);
        let mut adaptive = session(day, 3.0, 95.0);
        adaptive.mode = "adaptive".into();
        adaptive.bonus = 12;
        let mut words = session(day, 3.0, 95.0);
        words.bonus = 20;
        let when = Condition::FocusGain { ms: 10 };
        assert_eq!(when.progress(&[adaptive, words]), (12.0, 10.0));
    }

    #[test]
    fn a_personal_quest_asks_for_a_tenth_and_at_least_fifteen_ms() {
        assert_eq!(personal_target(400.0), 360.0);
        assert_eq!(personal_target(205.0), 185.0);
        assert_eq!(personal_target(120.0), 105.0);
    }

    #[test]
    fn a_personal_quest_follows_the_latest_time_and_ends_below_target() {
        let file = parse(FILE).unwrap();
        let week = Period::week(date!(2026 - 11 - 30));
        let mut facts = PersonalFacts {
            gram: "ss".into(),
            expected_ms: 205.0,
            measured_ms: vec![200.0, 196.0],
        };
        let quest = personal(&file, &week, Some(&facts)).unwrap();
        assert_eq!(quest.title, "Bring ss under 185 ms");
        assert_eq!((quest.value, quest.goal), (9.0, 20.0));
        assert_eq!(quest.now_ms, Some(196.0));
        assert!(!quest.done);
        assert_eq!(quest.id, "quest-2026-W49-personal");

        facts.measured_ms.push(184.0);
        facts.measured_ms.push(198.0);
        let quest = personal(&file, &week, Some(&facts)).unwrap();
        assert!(quest.done);
        assert_eq!(quest.value, quest.goal);
        assert!(personal(&file, &week, None).is_none());
    }

    #[test]
    fn done_quests_are_due_once() {
        let file = parse(FILE).unwrap();
        let day = Period::day(date!(2026 - 11 - 30));
        let week = Period::week(date!(2026 - 11 - 30));
        let mut sessions: Vec<SessionFacts> = (0..4)
            .map(|_| session(date!(2026 - 11 - 30), 6.0, 99.0))
            .collect();
        sessions[0].backspaces = 0;
        let board = board(&file, &day, &week, &sessions, None);
        assert_eq!(board.daily.len(), 2);
        assert!(board.daily.iter().all(|quest| quest.done));
        let due = board.due(&HashSet::new(), "2026-11-30T12:00:00Z");
        assert_eq!(due.len(), 2);
        assert!(due.iter().all(|(reward, _)| reward.xp == Some(20)));
        let granted: HashSet<String> = due.iter().map(|(reward, _)| reward.id.clone()).collect();
        assert!(board.due(&granted, "2026-11-30T12:00:00Z").is_empty());
    }

    #[test]
    fn a_quest_counts_only_the_sessions_of_its_period() {
        let file = parse(FILE).unwrap();
        let day = Period::day(date!(2026 - 11 - 30));
        let week = Period::week(date!(2026 - 11 - 30));
        let sessions: Vec<SessionFacts> = (0..4)
            .map(|_| session(date!(2026 - 11 - 29), 6.0, 99.0))
            .collect();
        let board = board(&file, &day, &week, &sessions, None);
        assert!(board.daily.iter().all(|quest| quest.value == 0.0));
    }
}
