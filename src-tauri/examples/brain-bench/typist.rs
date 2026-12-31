//! A made-up typist who practises every day, for experiment 0002. What practice does is known here,
//! so it can be told whether the reward and the decision model find it.

use std::collections::{BTreeMap, BTreeSet};

use keymind_lib::brain::bandit::{open_unit, standard_normal};
use keymind_lib::brain::compare::{Comparison, LOOK_EVERY, LOOKS, compare};
use keymind_lib::brain::decide::{Bandit, Side, Started, Traces, fit, pick, scramble, turn};
use keymind_lib::brain::gram::{Gram, Language};
use keymind_lib::brain::heuristic::{Knowledge, choose};
use keymind_lib::brain::model::Day;
use keymind_lib::brain::reward::{
    History, Outcome, Trained, Untrained, last_focus, outcomes, plain_days,
};
use keymind_lib::brain::student::{Pair, PracticeDay, State};
use keymind_lib::generator::adaptive;
use keymind_lib::generator::markov::Chain;
use rand_chacha::ChaCha8Rng;
use rand_chacha::rand_core::SeedableRng;

/// Sessions a day, and the transitions typed in other modes.
const SESSIONS: usize = 2;
const OTHER: f64 = 1000.0;
const WORDS: u32 = 90;
/// Practice text is this much slower (ADR-0029).
const SLOWER: f64 = 1.15;
/// The model is fitted again after this many days here, and after each session in the app.
const FIT_EVERY: i32 = 3;

/// What one session does to the time of its target.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Learning {
    Nothing,
    /// 2%, whatever it is.
    Same,
    /// 5% for transitions slower than their second key, and nothing for any other target.
    Uneven,
}

pub struct World {
    pub words: Vec<String>,
    pub chain: Chain,
    pub language: Language,
    pub order: Vec<char>,
}

/// Who chooses the sessions.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Player {
    /// Both sides of the comparison are the heuristic.
    HeuristicTwice,
    /// In turns, as in the app.
    Both,
}

pub struct Run {
    pub outcomes: Vec<Outcome>,
    pub untrained: Untrained,
    pub comparison: Comparison,
    /// Whoever some look named, even if a later one took it back.
    pub winners: BTreeSet<Side>,
    /// What the sessions of each side really did to their targets, on average.
    pub truth: BTreeMap<Side, f64>,
}

struct Skill {
    ms: f64,
    error: f64,
    /// Slower than the key alone explains.
    own: f64,
}

pub fn run(world: &World, days: i32, learning: Learning, player: Player, seed: u64) -> Run {
    let mut rng = ChaCha8Rng::seed_from_u64(seed);
    let mut keys: BTreeMap<char, (f64, f64)> = BTreeMap::new();
    for key in 'a'..='z' {
        let ms = 190.0 * (0.18 * standard_normal(&mut rng)).exp();
        keys.insert(key, (ms, 0.02 + 0.06 * open_unit(&mut rng)));
    }
    let mut skills: BTreeMap<Pair, Skill> = BTreeMap::new();
    for a in 'a'..='z' {
        for b in 'a'..='z' {
            let own = 0.15 * standard_normal(&mut rng);
            let (ms, error) = keys[&b];
            skills.insert(
                (a, b),
                Skill {
                    ms: ms * own.exp(),
                    error,
                    own,
                },
            );
        }
    }

    let mut history = History::default();
    // What the heuristic sees, and what the decision model sees.
    let (mut state, mut plain) = (State::default(), State::default());
    let mut bandit: Bandit = fit(&[]);
    let mut truth: BTreeMap<Side, (f64, f64)> = BTreeMap::new();
    let mut started = Started::default();
    for day in 0..days {
        let mood = (0.05 * standard_normal(&mut rng)).exp();
        let mut typed = Typed::default();
        for (pair, skill) in &skills {
            let expected = OTHER * world.language.share(Gram::Pair(*pair));
            typed.add(
                *pair,
                count(expected, &mut rng),
                skill,
                mood,
                false,
                &mut rng,
            );
        }
        if player != Player::HeuristicTwice && day % FIT_EVERY == 0 {
            bandit = fit(&outcomes(&history, &world.language, None, day).0);
        }
        let knowledge = knowledge(&state);
        let speeds = plain.speeds(day);
        for _ in 0..SESSIONS {
            let side = turn(started, None);
            match side {
                Side::Ml => started.ml += 1,
                Side::Heuristic => started.heuristic += 1,
            }
            let mut choice = choose(&world.order, &knowledge, day, false);
            if side == Side::Ml && player != Player::HeuristicTwice {
                let focused = last_focus(&history.sessions);
                let seed = scramble(&[seed, history.sessions.len() as u64]);
                if let Some(pick) = pick(
                    &choice.letters.open,
                    &plain,
                    &speeds,
                    &world.language,
                    None,
                    &focused,
                    &bandit,
                    !choice.review.is_empty(),
                    day,
                    seed,
                ) {
                    choice = choice.retarget(pick, &knowledge, day);
                }
            }
            let Some(target) = Gram::parse(&choice.focus) else {
                continue;
            };
            let review: Vec<String> = choice.review.iter().map(|t| t.gram.clone()).collect();
            let text = adaptive::text(
                &world.words,
                &world.chain,
                &choice.letters.open,
                &choice.focus,
                &review,
                choice.shares,
                WORDS,
                history.sessions.len() as u32,
            );
            let mut pairs: BTreeMap<Pair, f64> = BTreeMap::new();
            for pair in text.chars().zip(text.chars().skip(1)) {
                if pair.0 != ' ' && pair.1 != ' ' {
                    *pairs.entry(pair).or_default() += 1.0;
                }
            }
            for (pair, presses) in pairs {
                typed.add(pair, presses, &skills[&pair], mood * SLOWER, true, &mut rng);
            }
            history.sessions.push(Trained {
                sid: history.sessions.len().to_string(),
                day,
                target,
                shares: choice.shares,
                side,
                compared: true,
            });
            // The gain comes with the night, as the reward does not count the day itself.
            let mut effect = 0.0;
            let mut weight = 0.0;
            for (pair, skill) in skills.iter_mut().filter(|(pair, _)| target.covers(**pair)) {
                let learns = match learning {
                    Learning::Nothing => 0.0,
                    Learning::Same => 0.02,
                    Learning::Uneven if skill.own > 0.1 && matches!(target, Gram::Pair(_)) => 0.05,
                    Learning::Uneven => 0.0,
                };
                skill.ms *= 1.0 - learns;
                skill.own += (1.0_f64 - learns).ln();
                let share = world.language.share(Gram::Pair(*pair));
                effect += share * learns;
                weight += share;
            }
            let sums = truth.entry(side).or_default();
            sums.0 += if weight > 0.0 { effect / weight } else { 0.0 };
            sums.1 += 1.0;
        }
        let (all, practice) = typed.days(day);
        state.push(&all);
        let factors = BTreeMap::from([(day, SLOWER)]);
        history
            .days
            .extend(plain_days(vec![all], &[practice], &factors));
        if let Some(day) = history.days.last() {
            plain.push(day);
        }
    }
    let (outcomes, untrained) = outcomes(&history, &world.language, None, days);
    Run {
        comparison: compare(&outcomes),
        winners: (1..=LOOKS)
            .filter_map(|look| {
                let upto = outcomes.partition_point(|o| o.day <= (look * LOOK_EVERY) as i32);
                compare(&outcomes[..upto]).winner
            })
            .collect(),
        outcomes,
        untrained,
        truth: truth
            .into_iter()
            .map(|(side, (sum, count))| (side, sum / count))
            .collect(),
    }
}

/// A whole number around `expected`, sometimes one more.
fn count(expected: f64, rng: &mut ChaCha8Rng) -> f64 {
    (expected + open_unit(rng)).floor()
}

#[derive(Default)]
struct Typed {
    all: BTreeMap<Pair, Day>,
    practice: BTreeMap<Pair, Day>,
}

impl Typed {
    /// The sum of many presses scatters by the scatter of one over the root of their number, so the
    /// presses need not be drawn one by one.
    fn add(
        &mut self,
        pair: Pair,
        presses: f64,
        skill: &Skill,
        slower: f64,
        practice: bool,
        rng: &mut ChaCha8Rng,
    ) {
        if presses < 1.0 {
            return;
        }
        let mut errors = 0.0;
        for _ in 0..presses as usize {
            if open_unit(rng) < skill.error {
                errors += 1.0;
            }
        }
        let ms = skill.ms * slower;
        let mean = ms * (1.0 + 0.35 * standard_normal(rng) / f64::sqrt(presses)).max(0.2);
        let counts = Day {
            day: 0,
            presses: presses as i64,
            samples: presses as i64,
            sum_us: (mean * presses * 1000.0) as i64,
            sum_sq_us: ((mean * mean + (0.35 * ms).powi(2)) * presses * 1_000_000.0) as i64,
            errors: errors as i64,
        };
        merge(self.all.entry(pair).or_insert(EMPTY), &counts);
        if practice {
            merge(self.practice.entry(pair).or_insert(EMPTY), &counts);
        }
    }

    fn days(self, day: i32) -> (PracticeDay, PracticeDay) {
        let of = |pairs: BTreeMap<Pair, Day>| {
            let mut keys: BTreeMap<char, Day> = BTreeMap::new();
            for (pair, counts) in &pairs {
                merge(keys.entry(pair.1).or_insert(EMPTY), counts);
            }
            PracticeDay {
                day,
                keys: keys
                    .into_iter()
                    .map(|(k, c)| (k, Day { day, ..c }))
                    .collect(),
                pairs: pairs
                    .into_iter()
                    .map(|(p, c)| (p, Day { day, ..c }))
                    .collect(),
            }
        };
        (of(self.all), of(self.practice))
    }
}

const EMPTY: Day = Day {
    day: 0,
    presses: 0,
    samples: 0,
    sum_us: 0,
    sum_sq_us: 0,
    errors: 0,
};

fn merge(into: &mut Day, from: &Day) {
    into.presses += from.presses;
    into.samples += from.samples;
    into.sum_us += from.sum_us;
    into.sum_sq_us += from.sum_sq_us;
    into.errors += from.errors;
}

fn knowledge(state: &State) -> Knowledge {
    let mut found = Knowledge::default();
    for a in 'a'..='z' {
        if let Some(trace) = Traces::key(state, a) {
            found.keys.insert(a, *trace);
        }
        for b in 'a'..='z' {
            if let Some(trace) = Traces::pair(state, (a, b)) {
                found.pairs.insert((a, b), *trace);
            }
        }
    }
    found.opened = BTreeSet::from_iter('a'..='z');
    found
}
