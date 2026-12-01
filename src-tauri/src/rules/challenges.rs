//! Challenges (ADR-0014): sessions under a special rule. The code knows four kinds, and
//! `content/rules/challenges.toml` gives each one its name, its text and its numbers.
//!
//! A session copies the whole rule into its `session_started`, so its result is read from that
//! copy and never from the file of today. The rule itself runs on the typing screen, where the
//! check is a constant amount of work per press. Here the result is read back from what the
//! projector counted.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use super::quests::{RuleError, good_id, within};
use crate::journal::event::ChallengeRule;

/// The rule file as written.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChallengeFile {
    pub challenge: Vec<ChallengeDef>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChallengeDef {
    pub id: String,
    pub title: String,
    /// The rule in one sentence, for the Challenges tab and the typing screen.
    pub text: String,
    pub rule: ChallengeRule,
}

/// Reads and checks a challenge file. Every mistake is an error here, not a surprise in a session.
pub fn parse(text: &str) -> Result<ChallengeFile, RuleError> {
    let file: ChallengeFile = toml::from_str(text).map_err(|error| RuleError(error.to_string()))?;
    file.check()?;
    Ok(file)
}

impl ChallengeFile {
    fn check(&self) -> Result<(), RuleError> {
        let mut ids = HashSet::new();
        for challenge in &self.challenge {
            if !good_id(&challenge.id) {
                return Err(RuleError(format!("bad challenge id {:?}", challenge.id)));
            }
            if !ids.insert(challenge.id.as_str()) {
                return Err(RuleError(format!(
                    "challenge id {:?} is used twice",
                    challenge.id
                )));
            }
            if challenge.title.trim().is_empty() || challenge.text.trim().is_empty() {
                return Err(RuleError(format!(
                    "challenge {:?} needs a title and a text",
                    challenge.id
                )));
            }
            check_rule(&challenge.rule)
                .map_err(|message| RuleError(format!("challenge {:?}: {message}", challenge.id)))?;
        }
        Ok(())
    }

    pub fn get(&self, id: &str) -> Option<&ChallengeDef> {
        self.challenge.iter().find(|challenge| challenge.id == id)
    }
}

fn check_rule(rule: &ChallengeRule) -> Result<(), String> {
    match rule {
        ChallengeRule::NoErrors | ChallengeRule::Blind => Ok(()),
        ChallengeRule::SuddenDeath { pool } => within("pool", *pool, 100, 20_000),
        ChallengeRule::SpeedLadder {
            pool,
            start,
            step,
            every,
            window,
        } => {
            within("pool", *pool, 100, 20_000)?;
            within("start", *start, 5, 200)?;
            within("step", *step, 1, 50)?;
            within("every", *every, 10, 600)?;
            // The speed is measured over a window that fits inside one step, so a step can fail.
            within("window", *window, 3, *every)
        }
        ChallengeRule::Unknown => Err("unknown kind".to_owned()),
    }
}

/// The kind of a rule without its numbers, for achievements that ask about a kind of challenge.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChallengeKind {
    NoErrors,
    SuddenDeath,
    Blind,
    SpeedLadder,
}

impl ChallengeKind {
    /// What the result counts. The screens word it.
    pub fn unit(self) -> &'static str {
        match self {
            Self::NoErrors | Self::SuddenDeath => "chars",
            Self::Blind => "percent",
            Self::SpeedLadder => "wpm",
        }
    }
}

/// The kind of a rule, or `None` for a kind from a later version.
pub fn kind(rule: &ChallengeRule) -> Option<ChallengeKind> {
    match rule {
        ChallengeRule::NoErrors => Some(ChallengeKind::NoErrors),
        ChallengeRule::SuddenDeath { .. } => Some(ChallengeKind::SuddenDeath),
        ChallengeRule::Blind => Some(ChallengeKind::Blind),
        ChallengeRule::SpeedLadder { .. } => Some(ChallengeKind::SpeedLadder),
        ChallengeRule::Unknown => None,
    }
}

/// What the result counts. The screens word it.
pub fn unit(rule: &ChallengeRule) -> Option<&'static str> {
    kind(rule).map(ChallengeKind::unit)
}

/// What the projector counted for a challenge session.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RunFacts {
    /// Ended by its own rule or at the end of its text, not left with Esc.
    pub completed: bool,
    /// The characters reached before the first error, or in all when there was none.
    pub clean_chars: i64,
    /// Wrong presses that were judged.
    pub errors: i64,
    pub accuracy: Option<f64>,
    /// Active typing from the first press to the last.
    pub duration_ms: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct RunResult {
    /// In the unit of the rule: characters, percent or WPM.
    pub value: f64,
    /// Only No errors passes or fails.
    pub passed: Option<bool>,
}

impl RunResult {
    /// True when it is better than `other`: a passed run beats a failed one whatever its count,
    /// and otherwise the higher value wins. A tie keeps the earlier run.
    pub fn beats(&self, other: &RunResult) -> bool {
        let rank = |result: &RunResult| (result.passed != Some(false), result.value);
        rank(self) > rank(other)
    }

    /// The value an achievement counts: a failed run counts nothing.
    pub fn counted(&self) -> f64 {
        if self.passed == Some(false) {
            0.0
        } else {
            self.value
        }
    }
}

/// The result of one run. A run left with Esc has none, and neither has a kind from a later version.
pub fn result(rule: &ChallengeRule, facts: &RunFacts) -> Option<RunResult> {
    if !facts.completed {
        return None;
    }
    let chars = facts.clean_chars as f64;
    match rule {
        ChallengeRule::NoErrors => Some(RunResult {
            value: chars,
            passed: Some(facts.errors == 0),
        }),
        ChallengeRule::SuddenDeath { .. } => Some(RunResult {
            value: chars,
            passed: None,
        }),
        ChallengeRule::Blind => facts.accuracy.map(|value| RunResult {
            value,
            passed: None,
        }),
        ChallengeRule::SpeedLadder {
            start, step, every, ..
        } => Some(RunResult {
            value: ladder_held(*start, *step, *every, facts.duration_ms),
            passed: None,
        }),
        ChallengeRule::Unknown => None,
    }
}

/// The target of the last step the run held to its end, or 0 when it fell in the first one. The
/// run ends when the speed falls, so every step before the one it ended in was held.
pub fn ladder_held(start: u32, step: u32, every: u32, duration_ms: f64) -> f64 {
    let every_ms = f64::from(every) * 1000.0;
    let steps = (duration_ms.max(0.0) / every_ms).floor();
    if steps < 1.0 {
        return 0.0;
    }
    f64::from(start) + f64::from(step) * (steps - 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    const LADDER: ChallengeRule = ChallengeRule::SpeedLadder {
        pool: 1000,
        start: 30,
        step: 5,
        every: 30,
        window: 10,
    };

    fn facts(completed: bool, clean_chars: i64, errors: i64) -> RunFacts {
        RunFacts {
            completed,
            clean_chars,
            errors,
            accuracy: Some(96.5),
            duration_ms: 95_000.0,
        }
    }

    #[test]
    fn the_shipped_file_is_valid() {
        let text = include_str!("../../../content/rules/challenges.toml");
        let file = parse(text).unwrap();
        let kinds: Vec<_> = file
            .challenge
            .iter()
            .map(|c| std::mem::discriminant(&c.rule))
            .collect();
        assert_eq!(file.challenge.len(), 4);
        assert_eq!(
            kinds.iter().collect::<HashSet<_>>().len(),
            4,
            "one of each kind"
        );
    }

    #[test]
    fn mistakes_in_the_file_are_errors() {
        let one = |rule: &str| {
            format!("[[challenge]]\nid = \"a\"\ntitle = \"A\"\ntext = \"Do it.\"\nrule = {rule}\n")
        };
        assert!(parse(&one(r#"{ kind = "blind" }"#)).is_ok());
        for bad in [
            r#"{ kind = "one_hand" }"#,
            r#"{ kind = "sudden_death" }"#,
            r#"{ kind = "sudden_death", pool = 10 }"#,
            r#"{ kind = "speed_ladder", pool = 1000, start = 30, step = 5, every = 30, window = 40 }"#,
            r#"{ kind = "speed_ladder", pool = 1000, start = 30, step = 0, every = 30, window = 10 }"#,
        ] {
            assert!(parse(&one(bad)).is_err(), "{bad}");
        }
        let twice = format!(
            "{}{}",
            one(r#"{ kind = "blind" }"#),
            one(r#"{ kind = "blind" }"#)
        );
        assert!(parse(&twice).unwrap_err().0.contains("twice"));
        let untitled =
            "[[challenge]]\nid = \"a\"\ntitle = \" \"\ntext = \"x\"\nrule = { kind = \"blind\" }\n";
        assert!(parse(untitled).is_err());
        let extra = format!("{}colour = \"red\"\n", one(r#"{ kind = "blind" }"#));
        assert!(parse(&extra).is_err());
    }

    #[test]
    fn no_errors_counts_the_clean_characters_and_passes_without_an_error() {
        let failed = result(&ChallengeRule::NoErrors, &facts(true, 87, 1)).unwrap();
        assert_eq!(
            failed,
            RunResult {
                value: 87.0,
                passed: Some(false)
            }
        );
        let passed = result(&ChallengeRule::NoErrors, &facts(true, 312, 0)).unwrap();
        assert_eq!(passed.passed, Some(true));
        assert_eq!(passed.value, 312.0);
    }

    #[test]
    fn sudden_death_counts_characters_and_blind_takes_the_accuracy() {
        let rule = ChallengeRule::SuddenDeath { pool: 1000 };
        assert_eq!(result(&rule, &facts(true, 212, 1)).unwrap().value, 212.0);
        assert_eq!(
            result(&ChallengeRule::Blind, &facts(true, 0, 9)).unwrap(),
            RunResult {
                value: 96.5,
                passed: None
            }
        );
    }

    #[test]
    fn the_ladder_holds_every_step_before_the_one_it_fell_in() {
        assert_eq!(ladder_held(30, 5, 30, 29_999.0), 0.0);
        assert_eq!(ladder_held(30, 5, 30, 30_000.0), 30.0);
        assert_eq!(ladder_held(30, 5, 30, 95_000.0), 40.0);
        assert_eq!(result(&LADDER, &facts(true, 0, 0)).unwrap().value, 40.0);
    }

    #[test]
    fn a_passed_run_beats_a_longer_failed_one() {
        let failed = RunResult {
            value: 400.0,
            passed: Some(false),
        };
        let passed = RunResult {
            value: 300.0,
            passed: Some(true),
        };
        assert!(passed.beats(&failed));
        assert!(!failed.beats(&passed));
        assert!(!passed.beats(&passed), "a tie keeps the earlier run");
        assert_eq!(failed.counted(), 0.0);
        assert_eq!(passed.counted(), 300.0);
    }

    #[test]
    fn a_run_left_with_esc_or_of_an_unknown_kind_has_no_result() {
        assert_eq!(result(&LADDER, &facts(false, 300, 0)), None);
        assert_eq!(result(&ChallengeRule::Unknown, &facts(true, 300, 0)), None);
        assert_eq!(unit(&ChallengeRule::Unknown), None);
        assert_eq!(unit(&LADDER), Some("wpm"));
    }
}
