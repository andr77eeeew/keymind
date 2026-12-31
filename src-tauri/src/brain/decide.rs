//! The decision model: what the next session trains, learned from what earlier ones did. See
//! ADR-0031.
//!
//! Every open letter and every known transition is a candidate, each with a few ways to share out the
//! words. A handful of numbers describes a candidate, the linear model of `bandit.rs` says what they
//! are worth, and the best one under one draw of that model is chosen. Which letters are open and
//! what is due for review stays with the rules of ADR-0010.

use std::collections::BTreeMap;

use rand_chacha::ChaCha8Rng;
use rand_chacha::rand_core::{Rng, SeedableRng};
use serde::Serialize;

use super::BAR_ERRORS;
use super::bandit::{Linear, Row, dot};
use super::gram::{Gram, Language};
use super::model::{Prior, Trace, estimate};
use super::reward::{Outcome, cost};
use super::student::{Pair, Speeds, State, Student};
use crate::generator::adaptive::USUAL_SHARES;
use crate::journal::event::Shares;

/// Which of the two chose a session.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Side {
    Heuristic,
    Ml,
}

impl Side {
    /// As a recipe names it.
    pub fn name(self) -> &'static str {
        match self {
            Side::Heuristic => "heuristic",
            Side::Ml => "ml",
        }
    }

    /// Recipes from before the decision model are all from the heuristic.
    pub fn parse(name: &str) -> Side {
        if name == Side::Ml.name() {
            Side::Ml
        } else {
            Side::Heuristic
        }
    }

    pub fn other(self) -> Side {
        match self {
            Side::Heuristic => Side::Ml,
            Side::Ml => Side::Heuristic,
        }
    }
}

/// The ways to share out a session that the model chooses from.
const SHARES: [Shares; 4] = [
    Shares {
        focus: 0.4,
        review: 0.25,
    },
    USUAL_SHARES,
    Shares {
        focus: 0.6,
        review: 0.1,
    },
    Shares {
        focus: 0.8,
        review: 0.1,
    },
];

pub const FEATURES: usize = 10;
pub type Features = [f64; FEATURES];

/// What each number says, for the recipe and the Brain screen.
pub const NAMES: [&str; FEATURES] = [
    "base", "slow", "surprise", "errors", "common", "rested", "unsure", "pair", "focus", "review",
];

/// What the model believes before any reward: like the heuristic, that slow, mistyped and unknown
/// targets are worth it.
const START: Features = [0.0, 0.01, 0.0, 0.01, 0.0, 0.0, 0.01, 0.0, 0.0, 0.0];
/// How far the truth may be from that. A weight of 0.02 is 2% of the time of the target.
const LOOSE: Features = [0.02; FEATURES];

/// A target counts as never trained after this many days.
const RESTED_DAYS: i32 = 30;
/// A transition needs this many words, so its session is not the same three words over and over.
const LEAST_WORDS: usize = 20;
/// And this many timed presses so far. One that hardly ever comes up could never show a result.
const LEAST_PRESSES: i64 = 50;

/// The histories of keys and transitions, from the tables or built up day by day.
pub trait Traces {
    fn key(&self, key: char) -> Option<&Trace>;
    fn pair(&self, pair: Pair) -> Option<&Trace>;
}

impl Traces for State {
    fn key(&self, key: char) -> Option<&Trace> {
        State::key(self, key)
    }

    fn pair(&self, pair: Pair) -> Option<&Trace> {
        State::pair(self, pair)
    }
}

impl Traces for super::heuristic::Knowledge {
    fn key(&self, key: char) -> Option<&Trace> {
        self.keys.get(&key)
    }

    fn pair(&self, pair: Pair) -> Option<&Trace> {
        self.pairs.get(&pair)
    }
}

/// Describes a candidate on `today`, with what was known before it.
#[allow(clippy::too_many_arguments)] // Each one is a separate input of a pure function.
pub fn features(
    target: Gram,
    shares: Shares,
    traces: &impl Traces,
    speeds: &Speeds,
    language: &Language,
    student: Option<&Student>,
    focused: &BTreeMap<Gram, i32>,
    today: i32,
) -> Features {
    let general = speeds.general();
    let pair = matches!(target, Gram::Pair(_));
    // A letter is as surprising as the transitions into it, by how often each one comes up.
    let surprise = |pair: Pair| {
        let trace = traces.pair(pair);
        let expected = student.map_or(speeds.of(pair.1), |student| {
            student.prior(pair, speeds, trace, today)
        });
        (estimate(trace, expected, today).ms / expected.ms).ln()
    };
    let (found, surprise) = match target {
        Gram::Letter(key) => {
            let (mut sum, mut weight) = (0.0, 0.0);
            for first in 'a'..='z' {
                let share = language.share(Gram::Pair((first, key)));
                if share > 0.0 {
                    sum += share * surprise((first, key));
                    weight += share;
                }
            }
            let mean = if weight > 0.0 { sum / weight } else { 0.0 };
            (estimate(traces.key(key), general, today), mean)
        }
        Gram::Pair(pair) => {
            let trace = traces.pair(pair);
            (estimate(trace, speeds.of(pair.1), today), surprise(pair))
        }
    };
    let of = |prior: Prior| cost(prior.ms, prior.error);
    // As common as an average letter, or an average transition of the few hundred in use, is 0.
    let usual = if pair { 1.0 / 300.0 } else { 1.0 / 26.0 };
    let common = (language.share(target).max(1e-5) / usual).ln();
    let rested = focused
        .get(&target)
        .map_or(RESTED_DAYS, |day| (today - day).clamp(0, RESTED_DAYS));
    let rested = f64::from(1 + rested).ln() / f64::from(1 + RESTED_DAYS).ln();
    let values = [
        1.0,
        (cost(found.ms, found.error) / of(general)).ln() / 0.2,
        surprise / 0.1,
        found.error / BAR_ERRORS - 1.0,
        common / 2.0,
        2.0 * rested - 1.0,
        1.0 - found.confidence,
        if pair { 1.0 } else { 0.0 },
        (shares.focus - USUAL_SHARES.focus) / 0.2,
        (shares.review - USUAL_SHARES.review) / 0.15,
    ];
    // One wild number must not decide alone.
    values.map(|value| value.clamp(-3.0, 3.0))
}

/// What the rewards say each feature is worth.
pub type Bandit = Linear<FEATURES>;

pub fn fit(outcomes: &[Outcome]) -> Bandit {
    let rows: Vec<Row<FEATURES>> = outcomes
        .iter()
        .map(|outcome| Row {
            features: outcome.features,
            reward: outcome.reward,
            weight: outcome.weight,
        })
        .collect();
    Linear::fit(&START, &LOOSE, &rows)
}

/// What the model chose.
#[derive(Debug, Clone, PartialEq)]
pub struct Pick {
    pub target: Gram,
    pub shares: Shares,
    /// How much each feature spoke for it against the average candidate, as a share of the time.
    pub why: BTreeMap<String, f64>,
}

/// The candidates for `letters`: each of them, and the transitions between them that are known and
/// common enough.
pub fn candidates(letters: &[char], traces: &impl Traces, language: &Language) -> Vec<Gram> {
    let words = language.words_with(letters);
    let mut found: Vec<Gram> = letters.iter().copied().map(Gram::Letter).collect();
    found.extend(words.iter().filter_map(|(gram, count)| {
        match gram {
            Gram::Pair(pair) if *count >= LEAST_WORDS => traces
                .pair(*pair)
                .is_some_and(|trace| trace.total_samples >= LEAST_PRESSES)
                .then_some(*gram),
            _ => None,
        }
    }));
    found
}

/// Chooses a target and its shares. `due` says whether anything is there to review. The same seed and
/// history give the same choice. `None` with no letters.
#[allow(clippy::too_many_arguments)] // Each one is a separate input of a pure function.
pub fn pick(
    letters: &[char],
    traces: &impl Traces,
    speeds: &Speeds,
    language: &Language,
    student: Option<&Student>,
    focused: &BTreeMap<Gram, i32>,
    bandit: &Bandit,
    due: bool,
    today: i32,
    seed: u64,
) -> Option<Pick> {
    let mut options: Vec<(Gram, Shares, Features)> = Vec::new();
    for target in candidates(letters, traces, language) {
        let of = |shares| {
            features(
                target, shares, traces, speeds, language, student, focused, today,
            )
        };
        let base = of(USUAL_SHARES);
        for shares in SHARES {
            let shares = shares.with_review(due);
            let mut own = base;
            own[8] = (shares.focus - USUAL_SHARES.focus) / 0.2;
            own[9] = (shares.review - USUAL_SHARES.review) / 0.15;
            options.push((target, shares, own));
        }
    }
    let weights = bandit.draw(seed);
    // On a tie the first wins, which is the more frequent letter.
    let mut best = 0;
    let mut worth = f64::NEG_INFINITY;
    for (index, (_, _, own)) in options.iter().enumerate() {
        let value = dot(&weights, own);
        if value > worth {
            (best, worth) = (index, value);
        }
    }
    let (target, shares, own) = *options.get(best)?;
    let count = options.len() as f64;
    let why = (1..FEATURES)
        .map(|index| {
            let mean = options.iter().map(|(_, _, f)| f[index]).sum::<f64>() / count;
            let part = weights[index] * (own[index] - mean);
            (
                NAMES[index].to_owned(),
                (part * 10_000.0).round() / 10_000.0,
            )
        })
        .filter(|(_, part)| *part != 0.0)
        .collect();
    Some(Pick {
        target,
        shares,
        why,
    })
}

/// Sessions of the comparison that started so far.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Started {
    pub ml: u32,
    pub heuristic: u32,
}

/// A leading side is taken in this many sessions out of [`LEAD_BLOCK`], and one checks the other.
const LEAD_BLOCK: u32 = 5;

/// Whose turn it is. Chance decides, but in blocks, so both sides stay level: one each in every two
/// sessions, or one in five for the side that lost. It depends on the number of sessions alone, so a
/// screen and the session after it agree.
pub fn turn(started: Started, leader: Option<Side>) -> Side {
    let count = started.ml + started.heuristic;
    let block = if leader.is_some() { LEAD_BLOCK } else { 2 };
    let chance = scramble(&[u64::from(count / block), u64::from(block)]) % u64::from(block);
    let odd = u64::from(count % block) == chance;
    match leader {
        Some(leader) if odd => leader.other(),
        Some(leader) => leader,
        None if odd => Side::Ml,
        None => Side::Heuristic,
    }
}

/// One number from several, with nothing left of their pattern.
pub fn scramble(parts: &[u64]) -> u64 {
    parts.iter().fold(0x4b65_796d_696e_6401, |seed, part| {
        ChaCha8Rng::seed_from_u64(seed ^ part).next_u64()
    })
}

/// The seed of a choice: another one after every adaptive session, and the same until then.
pub fn seed_after(sessions: u32, last_sid: &str) -> u64 {
    let bytes = last_sid
        .bytes()
        .fold(0_u64, |hash, byte| hash.rotate_left(5) ^ u64::from(byte));
    scramble(&[u64::from(sessions), bytes])
}

#[cfg(test)]
mod tests {
    use super::super::student::typist;
    use super::*;
    use crate::generator::adaptive::REVIEW_SHARE;

    fn state() -> State {
        let mut state = State::default();
        for day in &typist::days(20, 3000, 1, typist::slow_finger) {
            state.push(day);
        }
        state
    }

    fn language() -> Language {
        let words: Vec<String> = ('a'..='z')
            .flat_map(|a| ('a'..='z').map(move |b| format!("t{a}h{b}e")))
            .collect();
        Language::new(&words)
    }

    fn outcome(target: &str, reward: f64) -> Outcome {
        let target = Gram::parse(target).unwrap();
        let state = state();
        Outcome {
            sid: String::new(),
            day: 0,
            target,
            side: Side::Ml,
            compared: true,
            features: features(
                target,
                USUAL_SHARES,
                &state,
                &state.speeds(20),
                &language(),
                None,
                &BTreeMap::new(),
                20,
            ),
            reward,
            weight: 1.0,
        }
    }

    #[test]
    fn both_sides_get_the_same_number_of_sessions_and_a_leader_four_of_five() {
        let play = |leader, count| {
            let mut started = Started::default();
            let mut sides = Vec::new();
            for _ in 0..count {
                let side = turn(started, leader);
                match side {
                    Side::Ml => started.ml += 1,
                    Side::Heuristic => started.heuristic += 1,
                }
                sides.push(side);
            }
            (started, sides)
        };
        let (even, sides) = play(None, 100);
        assert_eq!((even.ml, even.heuristic), (50, 50));
        // Chance, not simply one after the other.
        let first = sides.iter().step_by(2).filter(|s| **s == Side::Ml).count();
        assert!((15..=35).contains(&first), "{first}");
        for leader in [Side::Ml, Side::Heuristic] {
            let (led, _) = play(Some(leader), 100);
            let of = |side| {
                if side == Side::Ml {
                    led.ml
                } else {
                    led.heuristic
                }
            };
            assert_eq!((of(leader), of(leader.other())), (80, 20));
        }
    }

    #[test]
    fn candidates_are_the_open_letters_and_known_common_transitions() {
        let found = candidates(&['t', 'h', 'e'], &State::default(), &language());
        assert_eq!(found, ['t', 'h', 'e'].map(Gram::Letter));
        let letters: Vec<char> = ('a'..='z').collect();
        let found = candidates(&letters, &state(), &language());
        assert!(found.contains(&Gram::Pair(('t', 'h'))) || found.len() > 26);
        // No word has it.
        assert!(!found.contains(&Gram::Pair(('q', 'z'))));
    }

    #[test]
    fn it_starts_like_the_heuristic_and_follows_the_rewards() {
        let state = state();
        let of = |bandit: &Bandit, target: &str| {
            let outcome = outcome(target, 0.0);
            dot(&bandit.mean, &outcome.features)
        };
        let start = fit(&[]);
        let speeds = state.speeds(20);
        let by_time = |slowest: bool| {
            let keys = ('a'..='z').filter(|&key| state.key(key).is_some());
            let time = |key: &char| cost(speeds.of(*key).ms, speeds.of(*key).error);
            let found = if slowest {
                keys.max_by(|a, b| time(a).total_cmp(&time(b)))
            } else {
                keys.min_by(|a, b| time(a).total_cmp(&time(b)))
            };
            found.unwrap().to_string()
        };
        assert!(of(&start, &by_time(true)) > of(&start, &by_time(false)));

        // Transitions paid and letters did not.
        let results: Vec<Outcome> = (0..40)
            .map(|index| match index % 2 {
                0 => outcome("e", 0.0),
                _ => outcome("th", 0.06),
            })
            .collect();
        let learned = fit(&results);
        let ahead = |bandit| of(bandit, "he") - of(bandit, "t");
        assert!(
            ahead(&learned) > ahead(&start) + 0.02,
            "{}",
            ahead(&learned)
        );
    }

    #[test]
    fn a_choice_repeats_for_its_seed_and_says_why() {
        let (state, language, bandit) = (state(), language(), fit(&[]));
        let letters: Vec<char> = ('a'..='z').collect();
        let speeds = state.speeds(20);
        let choose = |due, seed| {
            let focused = BTreeMap::new();
            pick(
                &letters, &state, &speeds, &language, None, &focused, &bandit, due, 20, seed,
            )
        };
        let first = choose(true, 1).unwrap();
        assert_eq!(Some(&first), choose(true, 1).as_ref());
        assert!(first.why.keys().all(|name| NAMES.contains(&name.as_str())));
        assert!(!first.why.contains_key("base"));
        assert!(first.shares.review <= REVIEW_SHARE && first.shares.review > 0.0);
        // With nothing due, no words are kept for it.
        assert_eq!(choose(false, 1).unwrap().shares.review, 0.0);
        let others = (2..30).filter(|&seed| choose(true, seed).unwrap().target != first.target);
        assert!(others.count() > 5);
    }

    #[test]
    fn the_seed_changes_with_every_session() {
        assert_eq!(seed_after(3, "a"), seed_after(3, "a"));
        assert_ne!(seed_after(3, "a"), seed_after(4, "a"));
        assert_ne!(seed_after(3, "a"), seed_after(3, "b"));
    }
}
