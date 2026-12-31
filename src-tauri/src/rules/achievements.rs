//! Achievements (ADR-0013): goals over the whole history, in four tiers from bronze to platinum,
//! some of them hidden until earned. They live in `content/rules/achievements.toml` and give no
//! XP, so the same practice is never rewarded twice.
//!
//! An achievement is granted once as `reward_granted` and then stays, even when its condition stops
//! holding: a key estimate can drift back up after a break, but the day it was under the bar
//! happened. Conditions are a fixed set of kinds with parameters, like the quests, and each one
//! knows its own progress for the "6 of 10" meter.

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

use super::challenges::ChallengeKind;
use super::events::EventFile;
use super::quests::{EVENT_PREFIX, RuleError, SessionFacts, good_id, known_mode, within};
use super::xp::{MAX_BONUS, MIN_PRACTICE_MS};
use crate::journal::event::{RewardGranted, RewardKind};

const MS_PER_MINUTE: f64 = 60_000.0;
const MS_PER_HOUR: f64 = 3_600_000.0;
/// The letters of the layout. Key conditions cannot ask for more.
const LETTERS: u32 = 26;
/// A speed counts from a completed session of this many correct characters, as the records do.
pub const WPM_MIN_CORRECT: i64 = 100;

/// The rule file as written.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AchievementFile {
    pub achievement: Vec<AchievementRule>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AchievementRule {
    pub id: String,
    pub title: String,
    pub text: String,
    /// 1 bronze, 2 silver, 3 gold, 4 platinum.
    pub tier: u8,
    /// Shown only once earned.
    #[serde(default)]
    pub hidden: bool,
    pub when: Condition,
}

/// What an achievement asks for, counted over the whole history.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Condition {
    /// Sessions that earned XP, of one mode when it is given.
    Sessions {
        count: u32,
        #[serde(default)]
        mode: Option<String>,
    },
    /// Hours of practice in all.
    PracticeHours {
        hours: u32,
    },
    /// Days with at least `minutes` of practice.
    Days {
        count: u32,
        minutes: u32,
    },
    /// The longest streak. Not counted while streaks are off.
    Streak {
        days: u32,
    },
    Level {
        level: u32,
    },
    /// Quests finished.
    Quests {
        count: u32,
    },
    /// Letters open in Adaptive.
    Letters {
        count: u32,
    },
    /// One completed session of at least `minutes` of practice at `accuracy` percent or better.
    SessionAccuracy {
        accuracy: f64,
        minutes: f64,
    },
    /// One completed session of at least 100 correct characters at `wpm` or faster.
    SessionWpm {
        wpm: f64,
    },
    /// One completed session of at least `minutes` of practice with rhythm evenness of `rhythm`
    /// percent or more.
    SessionRhythm {
        rhythm: f64,
        minutes: f64,
    },
    /// One session of at least `minutes` of practice.
    SessionMinutes {
        minutes: f64,
    },
    /// One completed session of at least `chars` correct characters without one error.
    Flawless {
        chars: u32,
    },
    /// An adaptive session that brought its focus key `ms` milliseconds down.
    FocusGain {
        ms: u32,
    },
    /// Letters the brain puts under `ms`, with errors under `100 - accuracy` percent when given.
    KeysUnder {
        ms: f64,
        count: u32,
        #[serde(default)]
        accuracy: Option<f64>,
    },
    /// Transitions, two letters in a row, that the brain puts under `ms`.
    PairsUnder {
        ms: f64,
        count: u32,
    },
    /// The best run of a kind of challenge, in the unit of that kind: characters, percent or WPM.
    /// A failed No errors run counts nothing.
    ChallengeBest {
        challenge: ChallengeKind,
        value: f64,
    },
    /// Races that beat their ghost.
    GhostWins {
        count: u32,
    },
}

/// Reads and checks an achievement file. Every mistake is an error here, not a surprise later.
pub fn parse(text: &str) -> Result<AchievementFile, RuleError> {
    let file: AchievementFile =
        toml::from_str(text).map_err(|error| RuleError(error.to_string()))?;
    file.check()?;
    Ok(file)
}

impl AchievementFile {
    fn check(&self) -> Result<(), RuleError> {
        let mut ids = HashSet::new();
        for rule in &self.achievement {
            if !good_id(&rule.id) || rule.id.starts_with(EVENT_PREFIX) {
                return Err(RuleError(format!("bad achievement id {:?}", rule.id)));
            }
            if !ids.insert(rule.id.as_str()) {
                return Err(RuleError(format!(
                    "achievement id {:?} is used twice",
                    rule.id
                )));
            }
            if rule.title.trim().is_empty() || rule.text.trim().is_empty() {
                return Err(RuleError(format!(
                    "achievement {:?} needs a title and a text",
                    rule.id
                )));
            }
            let problem = within("tier", rule.tier, 1, 4).and_then(|()| rule.when.check());
            problem
                .map_err(|message| RuleError(format!("achievement {:?}: {message}", rule.id)))?;
        }
        Ok(())
    }
}

impl Condition {
    fn check(&self) -> Result<(), String> {
        match self {
            Self::Sessions { count, mode } => {
                known_mode(mode.as_deref())?;
                within("count", *count, 1, 100_000)
            }
            Self::PracticeHours { hours } => within("hours", *hours, 1, 10_000),
            Self::Days { count, minutes } => {
                within("count", *count, 1, 10_000)?;
                within("minutes", *minutes, 1, 600)
            }
            Self::Streak { days } => within("days", *days, 1, 10_000),
            Self::Level { level } => within("level", *level, 2, 1_000),
            Self::Quests { count } | Self::Letters { count } => {
                let high = if matches!(self, Self::Letters { .. }) {
                    LETTERS
                } else {
                    100_000
                };
                within("count", *count, 1, high)
            }
            Self::SessionAccuracy { accuracy, minutes } => {
                within("accuracy", *accuracy, 50.0, 100.0)?;
                within("minutes", *minutes, 0.5, 120.0)
            }
            Self::SessionWpm { wpm } => within("wpm", *wpm, 10.0, 300.0),
            Self::SessionRhythm { rhythm, minutes } => {
                within("rhythm", *rhythm, 1.0, 100.0)?;
                within("minutes", *minutes, 0.5, 120.0)
            }
            Self::SessionMinutes { minutes } => within("minutes", *minutes, 1.0, 600.0),
            Self::Flawless { chars } => within("chars", *chars, 10, 100_000),
            // The gain is read from the XP bonus, which stops at its maximum.
            Self::FocusGain { ms } => within("ms", *ms, 1, MAX_BONUS),
            Self::KeysUnder {
                ms,
                count,
                accuracy,
            } => {
                within("ms", *ms, 50.0, 1_000.0)?;
                within("count", *count, 1, LETTERS)?;
                accuracy.map_or(Ok(()), |value| within("accuracy", value, 50.0, 100.0))
            }
            Self::PairsUnder { ms, count } => {
                within("ms", *ms, 50.0, 1_000.0)?;
                within("count", *count, 1, LETTERS * LETTERS)
            }
            Self::ChallengeBest { challenge, value } => match challenge {
                ChallengeKind::NoErrors | ChallengeKind::SuddenDeath => {
                    within("value", *value, 10.0, 100_000.0)
                }
                ChallengeKind::Blind => within("value", *value, 50.0, 100.0),
                ChallengeKind::SpeedLadder => within("value", *value, 5.0, 300.0),
            },
            Self::GhostWins { count } => within("count", *count, 1, 100_000),
        }
    }

    /// What the meter counts. The screens word it. A session and a challenge differ even when both
    /// are measured in percent or WPM, so that a challenge can say "Best run".
    pub fn unit(&self) -> &'static str {
        match self {
            Self::Sessions { .. } => "sessions",
            Self::PracticeHours { .. } => "hours",
            Self::Days { .. } | Self::Streak { .. } => "days",
            Self::Level { .. } => "level",
            Self::Quests { .. } => "quests",
            Self::Letters { .. } => "letters",
            Self::SessionAccuracy { .. } => "accuracy",
            Self::SessionRhythm { .. } => "rhythm",
            Self::SessionWpm { .. } => "speed",
            Self::SessionMinutes { .. } => "minutes",
            Self::Flawless { .. } => "chars",
            Self::FocusGain { .. } => "ms",
            Self::KeysUnder { .. } => "keys",
            Self::PairsUnder { .. } => "pairs",
            Self::ChallengeBest { challenge, .. } => challenge.unit(),
            Self::GhostWins { .. } => "wins",
        }
    }

    /// How far the history is, out of the goal. `None` when it cannot be counted now: a streak
    /// condition while streaks are off.
    pub fn progress(&self, life: &Lifetime) -> Option<(f64, f64)> {
        let count = |found: usize| f64::from(u32::try_from(found).unwrap_or(u32::MAX));
        let typed = |session: &&SessionFacts| session.mode != "zen" && session.completed;
        let best = |values: &mut dyn Iterator<Item = f64>| values.fold(0.0, f64::max);
        let found = match self {
            Self::Sessions { count: goal, mode } => {
                let found = life
                    .sessions
                    .iter()
                    .filter(|session| session.practice_ms >= MIN_PRACTICE_MS)
                    .filter(|session| mode.as_ref().is_none_or(|mode| *mode == session.mode))
                    .count();
                (count(found), f64::from(*goal))
            }
            Self::PracticeHours { hours } => {
                let ms: f64 = life.sessions.iter().map(|s| s.practice_ms).sum();
                (ms / MS_PER_HOUR, f64::from(*hours))
            }
            Self::Days {
                count: goal,
                minutes,
            } => {
                let bar = f64::from(*minutes) * MS_PER_MINUTE;
                let found = life.days.iter().filter(|ms| **ms >= bar).count();
                (count(found), f64::from(*goal))
            }
            Self::Streak { days } => (f64::from(life.longest_streak?), f64::from(*days)),
            Self::Level { level } => (f64::from(life.level), f64::from(*level)),
            Self::Quests { count: goal } => (f64::from(life.quests), f64::from(*goal)),
            Self::Letters { count: goal } => (f64::from(life.letters), f64::from(*goal)),
            Self::SessionAccuracy { accuracy, minutes } => {
                let mut values = life
                    .sessions
                    .iter()
                    .filter(typed)
                    .filter(|session| session.practice_ms >= minutes * MS_PER_MINUTE)
                    .filter_map(|session| session.accuracy);
                (best(&mut values), *accuracy)
            }
            Self::SessionWpm { wpm } => {
                let mut values = life
                    .sessions
                    .iter()
                    .filter(typed)
                    .filter(|session| session.correct >= WPM_MIN_CORRECT)
                    .map(|session| session.wpm);
                (best(&mut values), *wpm)
            }
            Self::SessionRhythm { rhythm, minutes } => {
                let mut values = life
                    .sessions
                    .iter()
                    .filter(typed)
                    .filter(|session| session.practice_ms >= minutes * MS_PER_MINUTE)
                    .filter_map(|session| session.rhythm);
                (best(&mut values), *rhythm)
            }
            Self::SessionMinutes { minutes } => {
                let mut values = life.sessions.iter().map(|s| s.practice_ms / MS_PER_MINUTE);
                (best(&mut values), *minutes)
            }
            Self::Flawless { chars } => {
                let mut values = life
                    .sessions
                    .iter()
                    .filter(typed)
                    .filter(|session| session.errors == 0)
                    .map(|session| session.correct as f64);
                (best(&mut values), f64::from(*chars))
            }
            Self::FocusGain { ms } => {
                let mut values = life
                    .sessions
                    .iter()
                    .filter(|session| session.mode == "adaptive")
                    .map(|session| f64::from(session.bonus));
                (best(&mut values), f64::from(*ms))
            }
            Self::KeysUnder {
                ms,
                count: goal,
                accuracy,
            } => {
                let error_bar = accuracy.map(|value| (100.0 - value) / 100.0);
                let found = life
                    .keys
                    .iter()
                    .filter(|key| key.ms <= *ms)
                    .filter(|key| error_bar.is_none_or(|bar| key.error <= bar))
                    .count();
                (count(found), f64::from(*goal))
            }
            Self::PairsUnder { ms, count: goal } => {
                let found = life.pairs.iter().filter(|pair| pair.ms <= *ms).count();
                (count(found), f64::from(*goal))
            }
            Self::ChallengeBest { challenge, value } => (
                life.challenge_bests.get(challenge).copied().unwrap_or(0.0),
                *value,
            ),
            Self::GhostWins { count: goal } => (f64::from(life.ghost_wins), f64::from(*goal)),
        };
        Some(found)
    }
}

/// The brain's estimate of one letter or transition, kept only with enough recent samples.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Measured {
    pub ms: f64,
    /// Share of presses, 0 to 1.
    pub error: f64,
}

/// What the achievements look at: the whole history.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Lifetime {
    /// Every session, oldest first.
    pub sessions: Vec<SessionFacts>,
    /// Practice time of each day with any, in milliseconds.
    pub days: Vec<f64>,
    /// `None` while streaks are off.
    pub longest_streak: Option<u32>,
    pub level: u32,
    pub quests: u32,
    pub letters: u32,
    pub keys: Vec<Measured>,
    pub pairs: Vec<Measured>,
    /// The best counted result of each kind of challenge.
    pub challenge_bests: HashMap<ChallengeKind, f64>,
    pub ghost_wins: u32,
}

/// One achievement as the Achievements tab shows it. A hidden one not yet earned tells nothing
/// but its tier.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AchievementView {
    /// The id it is granted under.
    pub id: String,
    pub tier: u8,
    pub hidden: bool,
    pub title: Option<String>,
    pub text: Option<String>,
    /// When it was granted, as written in the journal.
    pub earned: Option<String>,
    pub value: Option<f64>,
    pub goal: Option<f64>,
    pub unit: Option<&'static str>,
    /// It belongs to a weekly event, so it is listed only once earned (ADR-0020).
    pub event: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AchievementBoard {
    /// In the order of the file, then the earned ones of the weekly events.
    pub items: Vec<AchievementView>,
}

/// The reward id of an achievement.
pub fn reward_id(rule: &AchievementRule) -> String {
    format!("achievement-{}", rule.id)
}

/// Every achievement with its progress. `granted` maps reward ids to when they were written. An
/// event has an achievement only in its week, so one that was missed is not in the list.
pub fn board(
    file: &AchievementFile,
    events: Option<&EventFile>,
    life: &Lifetime,
    granted: &HashMap<String, String>,
) -> AchievementBoard {
    let of_events = events
        .into_iter()
        .flat_map(|events| &events.event)
        .filter_map(|rule| {
            let id = rule.achievement_id();
            let earned = granted.get(&id)?.clone();
            Some(AchievementView {
                id,
                tier: rule.tier,
                hidden: false,
                title: Some(rule.title.clone()),
                text: Some(rule.text.clone()),
                earned: Some(earned),
                value: None,
                goal: None,
                unit: None,
                event: true,
            })
        });
    let items = file
        .achievement
        .iter()
        .map(|rule| {
            let id = reward_id(rule);
            let earned = granted.get(&id).cloned();
            let progress = rule.when.progress(life);
            let shown = !rule.hidden || earned.is_some();
            let (value, goal) = match progress {
                Some((value, goal)) if shown && earned.is_none() => {
                    (Some(value.min(goal)), Some(goal))
                }
                _ => (None, None),
            };
            AchievementView {
                id,
                tier: rule.tier,
                hidden: rule.hidden,
                title: shown.then(|| rule.title.clone()),
                text: shown.then(|| rule.text.clone()),
                earned,
                value,
                goal,
                unit: (shown && progress.is_some()).then(|| rule.when.unit()),
                event: false,
            }
        })
        .chain(of_events)
        .collect();
    AchievementBoard { items }
}

/// The achievements whose condition holds and that were never granted, as the rewards to write at
/// `ts`, each with its title for the reward band.
pub fn due(
    file: &AchievementFile,
    life: &Lifetime,
    granted: &HashSet<String>,
    ts: &str,
) -> Vec<(RewardGranted, String)> {
    file.achievement
        .iter()
        .filter(|rule| !granted.contains(&reward_id(rule)))
        .filter(|rule| {
            rule.when
                .progress(life)
                .is_some_and(|(value, goal)| value >= goal)
        })
        .map(|rule| {
            let reward = RewardGranted {
                ts: ts.to_owned(),
                id: reward_id(rule),
                kind: RewardKind::Achievement,
                xp: None,
            };
            (reward, rule.title.clone())
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::macros::date;

    const FILE: &str = r#"
[[achievement]]
id = "first"
title = "First steps"
text = "Finish your first session."
tier = 1
when = { kind = "sessions", count = 1 }

[[achievement]]
id = "week"
title = "A week running"
text = "Keep a 7-day streak."
tier = 2
when = { kind = "streak", days = 7 }

[[achievement]]
id = "secret"
title = "Clean run"
text = "Finish a session of 200 characters without one error."
tier = 3
hidden = true
when = { kind = "flawless", chars = 200 }
"#;

    fn session(minutes: f64, accuracy: f64) -> SessionFacts {
        SessionFacts {
            date: date!(2026 - 11 - 30),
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
            symbols: Default::default(),
        }
    }

    fn progress(condition: &str, life: &Lifetime) -> Option<(f64, f64)> {
        let text = format!(
            "[[achievement]]\nid = \"a\"\ntitle = \"A\"\ntext = \"A.\"\ntier = 1\nwhen = {condition}\n"
        );
        let file = parse(&text).unwrap();
        file.achievement[0].when.progress(life)
    }

    #[test]
    fn the_shipped_file_is_valid() {
        let text = include_str!("../../../content/rules/achievements.toml");
        let file = parse(text);
        assert!(file.is_ok(), "{:?}", file.err());
    }

    #[test]
    fn mistakes_are_errors_when_the_file_loads() {
        assert!(parse(FILE).is_ok());
        assert!(parse(&FILE.replace("tier = 2", "tier = 5")).is_err());
        assert!(parse(&FILE.replace("days = 7", "day = 7")).is_err());
        assert!(parse(&FILE.replace("\"secret\"", "\"first\"")).is_err());
        assert!(parse(&FILE.replace("\"secret\"", "\"Secret\"")).is_err());
        assert!(parse(&FILE.replace("\"flawless\"", "\"perfect\"")).is_err());
        assert!(parse(&FILE.replace("Keep a 7-day streak.", " ")).is_err());
        let keys = "{ kind = \"keys_under\", ms = 150, count = 27 }";
        assert!(parse(&FILE.replace("{ kind = \"sessions\", count = 1 }", keys)).is_err());
    }

    #[test]
    fn counts_come_from_the_whole_history() {
        let life = Lifetime {
            sessions: vec![session(3.0, 97.0), session(0.1, 99.0), session(12.0, 95.0)],
            days: vec![10.0 * MS_PER_MINUTE, 2.0 * MS_PER_MINUTE],
            level: 4,
            quests: 7,
            letters: 12,
            ..Lifetime::default()
        };
        // The six-second session earned no XP, so it is not a session here.
        assert_eq!(
            progress("{ kind = \"sessions\", count = 5 }", &life),
            Some((2.0, 5.0))
        );
        assert_eq!(
            progress(
                "{ kind = \"sessions\", count = 5, mode = \"adaptive\" }",
                &life
            ),
            Some((0.0, 5.0))
        );
        let (hours, goal) = progress("{ kind = \"practice_hours\", hours = 1 }", &life).unwrap();
        assert!((hours - 15.1 / 60.0).abs() < 1e-9 && goal == 1.0);
        assert_eq!(
            progress("{ kind = \"days\", count = 3, minutes = 5 }", &life),
            Some((1.0, 3.0))
        );
        assert_eq!(
            progress("{ kind = \"level\", level = 5 }", &life),
            Some((4.0, 5.0))
        );
        assert_eq!(
            progress("{ kind = \"quests\", count = 5 }", &life),
            Some((7.0, 5.0))
        );
        assert_eq!(
            progress("{ kind = \"letters\", count = 26 }", &life),
            Some((12.0, 26.0))
        );
        assert_eq!(
            progress("{ kind = \"session_minutes\", minutes = 30 }", &life),
            Some((12.0, 30.0))
        );
    }

    #[test]
    fn one_session_conditions_take_the_best_completed_session() {
        let mut fast = session(5.0, 98.5);
        fast.wpm = 72.0;
        fast.rhythm = Some(81.0);
        let mut unfinished = session(20.0, 100.0);
        unfinished.completed = false;
        unfinished.wpm = 120.0;
        let mut zen = session(20.0, 100.0);
        zen.mode = "zen".into();
        zen.errors = 0;
        let life = Lifetime {
            sessions: vec![session(3.0, 97.0), fast, unfinished, zen],
            ..Lifetime::default()
        };
        assert_eq!(
            progress(
                "{ kind = \"session_accuracy\", accuracy = 98, minutes = 4 }",
                &life
            ),
            Some((98.5, 98.0))
        );
        assert_eq!(
            progress(
                "{ kind = \"session_accuracy\", accuracy = 98, minutes = 10 }",
                &life
            ),
            Some((0.0, 98.0))
        );
        assert_eq!(
            progress("{ kind = \"session_wpm\", wpm = 80 }", &life),
            Some((72.0, 80.0))
        );
        assert_eq!(
            progress(
                "{ kind = \"session_rhythm\", rhythm = 80, minutes = 5 }",
                &life
            ),
            Some((81.0, 80.0))
        );
        // Neither the unfinished session nor Zen counts as a clean run.
        assert_eq!(
            progress("{ kind = \"flawless\", chars = 200 }", &life),
            Some((0.0, 200.0))
        );
    }

    #[test]
    fn a_clean_run_needs_no_error_and_enough_characters() {
        let mut clean = session(4.0, 100.0);
        clean.errors = 0;
        clean.correct = 240;
        let life = Lifetime {
            sessions: vec![clean],
            ..Lifetime::default()
        };
        assert_eq!(
            progress("{ kind = \"flawless\", chars = 200 }", &life),
            Some((240.0, 200.0))
        );
    }

    #[test]
    fn keys_and_pairs_count_against_their_bar() {
        let life = Lifetime {
            keys: vec![
                Measured {
                    ms: 140.0,
                    error: 0.01,
                },
                Measured {
                    ms: 149.0,
                    error: 0.05,
                },
                Measured {
                    ms: 180.0,
                    error: 0.0,
                },
            ],
            pairs: vec![Measured {
                ms: 120.0,
                error: 0.0,
            }],
            ..Lifetime::default()
        };
        assert_eq!(
            progress("{ kind = \"keys_under\", ms = 150, count = 3 }", &life),
            Some((2.0, 3.0))
        );
        assert_eq!(
            progress(
                "{ kind = \"keys_under\", ms = 150, count = 3, accuracy = 98 }",
                &life
            ),
            Some((1.0, 3.0))
        );
        assert_eq!(
            progress("{ kind = \"pairs_under\", ms = 150, count = 10 }", &life),
            Some((1.0, 10.0))
        );
    }

    #[test]
    fn a_streak_is_not_counted_while_streaks_are_off() {
        let file = parse(FILE).unwrap();
        let off = Lifetime {
            sessions: vec![session(5.0, 97.0)],
            longest_streak: None,
            ..Lifetime::default()
        };
        assert_eq!(file.achievement[1].when.progress(&off), None);
        let shown = board(&file, None, &off, &HashMap::new());
        assert_eq!(shown.items[1].unit, None);
        assert_eq!(shown.items[1].value, None);
        let ids = |life: &Lifetime| -> Vec<String> {
            due(&file, life, &HashSet::new(), "now")
                .into_iter()
                .map(|(reward, _)| reward.id)
                .collect()
        };
        assert_eq!(ids(&off), ["achievement-first"]);

        let on = Lifetime {
            longest_streak: Some(9),
            ..off
        };
        assert_eq!(ids(&on), ["achievement-first", "achievement-week"]);
    }

    #[test]
    fn challenges_count_their_best_run_and_races_their_wins() {
        let life = Lifetime {
            challenge_bests: [(ChallengeKind::SpeedLadder, 45.0)].into_iter().collect(),
            ghost_wins: 3,
            ..Lifetime::default()
        };
        let ladder = "{ kind = \"challenge_best\", challenge = \"speed_ladder\", value = 50 }";
        assert_eq!(progress(ladder, &life), Some((45.0, 50.0)));
        let blind = "{ kind = \"challenge_best\", challenge = \"blind\", value = 95 }";
        assert_eq!(progress(blind, &life), Some((0.0, 95.0)));
        assert_eq!(
            progress("{ kind = \"ghost_wins\", count = 10 }", &life),
            Some((3.0, 10.0))
        );
        let file = parse(&format!(
            "[[achievement]]
id = \"a\"
title = \"A\"
text = \"A.\"
tier = 1
when = {blind}
"
        ))
        .unwrap();
        assert_eq!(file.achievement[0].when.unit(), "percent");
        // A session measured in percent is not a challenge, and its meter says so.
        let session = Condition::SessionAccuracy {
            accuracy: 97.0,
            minutes: 2.0,
        };
        assert_eq!(session.unit(), "accuracy");
        for bad in [
            "{ kind = \"challenge_best\", challenge = \"one_hand\", value = 50 }",
            "{ kind = \"challenge_best\", challenge = \"blind\", value = 120 }",
            "{ kind = \"ghost_wins\", count = 0 }",
        ] {
            let text = format!(
                "[[achievement]]
id = \"a\"
title = \"A\"
text = \"A.\"
tier = 1
when = {bad}
"
            );
            assert!(parse(&text).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_granted_achievement_is_due_once_and_then_stays() {
        let file = parse(FILE).unwrap();
        let life = Lifetime {
            sessions: vec![session(5.0, 97.0)],
            longest_streak: Some(2),
            ..Lifetime::default()
        };
        let found = due(&file, &life, &HashSet::new(), "2026-11-30T10:00:00Z");
        assert_eq!(found.len(), 1);
        let (reward, title) = &found[0];
        assert_eq!(reward.kind, RewardKind::Achievement);
        assert_eq!(reward.xp, None);
        assert_eq!(title, "First steps");

        let granted = HashSet::from(["achievement-first".to_owned()]);
        assert!(due(&file, &life, &granted, "later").is_empty());

        // The condition no longer holds, but the achievement stays earned.
        let times = HashMap::from([("achievement-first".to_owned(), "2026-11-30".to_owned())]);
        let shown = board(&file, None, &Lifetime::default(), &times);
        assert_eq!(shown.items[0].earned.as_deref(), Some("2026-11-30"));
        assert_eq!(shown.items[0].value, None);
    }

    #[test]
    fn a_hidden_achievement_says_nothing_until_earned() {
        let file = parse(FILE).unwrap();
        let life = Lifetime {
            longest_streak: Some(2),
            ..Lifetime::default()
        };
        let hidden = &board(&file, None, &life, &HashMap::new()).items[2];
        assert_eq!(
            (
                hidden.title.as_deref(),
                hidden.text.as_deref(),
                hidden.value
            ),
            (None, None, None)
        );
        assert_eq!((hidden.tier, hidden.hidden), (3, true));

        let times = HashMap::from([("achievement-secret".to_owned(), "2026-11-30".to_owned())]);
        let earned = &board(&file, None, &life, &times).items[2];
        assert_eq!(earned.title.as_deref(), Some("Clean run"));
    }

    #[test]
    fn a_meter_never_runs_past_its_goal() {
        let file = parse(FILE).unwrap();
        let life = Lifetime {
            sessions: vec![session(5.0, 97.0)],
            longest_streak: Some(30),
            ..Lifetime::default()
        };
        let week = &board(&file, None, &life, &HashMap::new()).items[1];
        assert_eq!((week.value, week.goal), (Some(7.0), Some(7.0)));
    }
}
