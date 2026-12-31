//! The student model, v2: boosted trees as the prior of a transition. See ADR-0030.
//!
//! The estimate of ADR-0010 starts a transition from the time of its second key and moves to its own
//! samples as they come. The trees give a better start: they look at the fingers, the rows and the
//! speed of both keys, so what was learned on one pair of keys carries over to another that is typed
//! alike. They say by how much a transition differs from its second key, not how long it takes, so
//! they stay right when the typist gets faster.
//!
//! Errors keep their old prior. The trees forecast them worse (experiment 0001).

use std::collections::BTreeMap;

use super::model::{Day, Folding, Prior, Trace, estimate, pooled};
use super::trees::{Settings, Table, Trees, fit};
use crate::projector::layout::{Finger, finger_of_letter};

/// Two letters, the first one typed before the second.
pub type Pair = (char, char);

/// After this many days a day of typing counts half when the trees are fitted.
const HALF_LIFE_DAYS: f64 = 60.0;
/// Older days would weigh almost nothing, and leaving them out keeps the training short.
const OLDEST_DAYS: i32 = 360;
/// A transition that was not typed for longer counts as this old, and so does a new one.
const LONGEST_GAP: i32 = 64;
/// The trees may not move a prior further than this. Only a strange journal gets there.
const LEAST_RATIO: f64 = 0.3;
const MOST_RATIO: f64 = 3.0;

/// Weights are timed presses. They were set before experiment 0001 ran and not tuned on it.
const SETTINGS: Settings = Settings {
    rounds: 100,
    depth: 4,
    rate: 0.1,
    min_weight: 50.0,
    ridge: 50.0,
};

/// The letters and the transitions between letters typed on one day, in every mode.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PracticeDay {
    pub day: i32,
    pub keys: Vec<(char, Day)>,
    pub pairs: Vec<(Pair, Day)>,
}

/// Features that belong together, so an experiment can leave a group out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Group {
    /// Which fingers, and whether they are the same or on one hand.
    Fingers,
    /// The keyboard rows and the way between them.
    Rows,
    /// How fast each of the two keys is against the rest.
    Speeds,
    /// Days since the transition was typed.
    Gap,
}

/// Everything the app uses. See experiment 0001 for what was tried and left out.
pub const GROUPS: [Group; 4] = [Group::Fingers, Group::Rows, Group::Speeds, Group::Gap];

/// The estimates of every key on one day, which the trees start from.
#[derive(Debug, Clone)]
pub struct Speeds {
    general: Prior,
    keys: BTreeMap<char, Prior>,
}

impl Speeds {
    pub fn new<'a>(traces: impl Iterator<Item = (char, &'a Trace)> + Clone, today: i32) -> Self {
        let general = pooled(traces.clone().map(|(_, trace)| trace), today);
        let keys = traces
            .map(|(key, trace)| {
                let found = estimate(Some(trace), general, today);
                (
                    key,
                    Prior {
                        ms: found.ms,
                        error: found.error,
                    },
                )
            })
            .collect();
        Self { general, keys }
    }

    /// What a transition into `key` starts from in the model of ADR-0010.
    pub fn of(&self, key: char) -> Prior {
        self.keys.get(&key).copied().unwrap_or(self.general)
    }

    /// All keys together.
    pub fn general(&self) -> Prior {
        self.general
    }

    /// The speed of a key against the general one.
    fn relative(&self, key: char) -> f64 {
        self.of(key).ms / self.general.ms
    }
}

/// What is known before a day, built up day by day.
#[derive(Debug, Default, Clone)]
pub struct State {
    keys: BTreeMap<char, Folding>,
    pairs: BTreeMap<Pair, Folding>,
}

impl State {
    pub fn push(&mut self, day: &PracticeDay) {
        for (key, counts) in &day.keys {
            self.keys.entry(*key).or_default().push(counts);
        }
        for (pair, counts) in &day.pairs {
            self.pairs.entry(*pair).or_default().push(counts);
        }
    }

    pub fn speeds(&self, today: i32) -> Speeds {
        let traces = self
            .keys
            .iter()
            .filter_map(|(key, folding)| Some((*key, folding.trace.as_ref()?)));
        Speeds::new(traces, today)
    }

    pub fn key(&self, key: char) -> Option<&Trace> {
        self.keys.get(&key)?.trace.as_ref()
    }

    pub fn pair(&self, pair: Pair) -> Option<&Trace> {
        self.pairs.get(&pair)?.trace.as_ref()
    }
}

/// Top row, home row and bottom row.
fn row_of(letter: char) -> f64 {
    if "qwertyuiop".contains(letter) {
        0.0
    } else if "asdfghjkl".contains(letter) {
        1.0
    } else {
        2.0
    }
}

/// From the left little finger to the right one.
fn finger_number(finger: Option<Finger>) -> f64 {
    finger.map_or(-1.0, |finger| f64::from(finger as u8))
}

/// The numbers the trees see for one transition. Always as many for the same groups.
fn features(
    groups: &[Group],
    (a, b): Pair,
    speeds: &Speeds,
    trace: Option<&Trace>,
    today: i32,
) -> Vec<f64> {
    let yes = |answer: bool| if answer { 1.0 } else { 0.0 };
    let (from, into) = (finger_of_letter(a), finger_of_letter(b));
    let mut values = Vec::with_capacity(12);
    for group in groups {
        match group {
            Group::Fingers => values.extend([
                finger_number(from),
                finger_number(into),
                yes(from.map(Finger::hand) == into.map(Finger::hand)),
                yes(from == into),
                yes(a == b),
                (finger_number(from) - finger_number(into)).abs(),
            ]),
            Group::Rows => values.extend([row_of(a), row_of(b), row_of(b) - row_of(a)]),
            Group::Speeds => values.extend([speeds.relative(a), speeds.relative(b)]),
            Group::Gap => {
                let gap = trace.map_or(LONGEST_GAP, |t| (today - t.last_day).clamp(0, LONGEST_GAP));
                values.push(f64::from(gap));
            }
        }
    }
    values
}

/// Trees that were fitted to a history.
#[derive(Debug, Clone, PartialEq)]
pub struct Student {
    groups: Vec<Group>,
    trees: Trees,
}

impl Student {
    /// Fits the trees to `days`, oldest first. Each row is described only by what was known before
    /// its day, as it will be when the trees are used. `None` for less than two days.
    pub fn train(days: &[PracticeDay], groups: &[Group]) -> Option<Student> {
        let last = days.last()?.day;
        let mut state = State::default();
        let mut table = Table::default();
        for (index, day) in days.iter().enumerate() {
            if index > 0 && last - day.day < OLDEST_DAYS {
                let speeds = state.speeds(day.day);
                // A good or a bad day is no property of a transition.
                let pace = pace(
                    day.pairs
                        .iter()
                        .map(|(pair, counts)| (speeds.of(pair.1).ms, counts)),
                );
                let fade = (-f64::from(last - day.day) / HALF_LIFE_DAYS).exp2();
                for (pair, counts) in day.pairs.iter().filter(|(_, c)| c.samples > 0) {
                    let row = features(groups, *pair, &speeds, state.pair(*pair), day.day);
                    if table.columns.is_empty() {
                        table = Table::new(row.len());
                    }
                    let ratio = mean_ms(counts) / (speeds.of(pair.1).ms * pace);
                    table.push(&row, ratio, counts.samples as f64 * fade);
                }
            }
            state.push(day);
        }
        Some(Student {
            groups: groups.to_vec(),
            trees: fit(&table, SETTINGS)?,
        })
    }

    /// What the estimate of `pair` starts from. `trace` is its own history, which only tells how
    /// long ago it was typed.
    pub fn prior(&self, pair: Pair, speeds: &Speeds, trace: Option<&Trace>, today: i32) -> Prior {
        let key = speeds.of(pair.1);
        let ratio = self
            .trees
            .predict(&features(&self.groups, pair, speeds, trace, today));
        Prior {
            ms: key.ms * ratio.clamp(LEAST_RATIO, MOST_RATIO),
            error: key.error,
        }
    }
}

pub(super) fn mean_ms(counts: &Day) -> f64 {
    counts.sum_us as f64 / counts.samples as f64 / 1000.0
}

/// How fast a day was as a whole against a forecast for each of its transitions.
pub(super) fn pace<'a>(forecast: impl Iterator<Item = (f64, &'a Day)>) -> f64 {
    let (mut measured, mut expected) = (0.0, 0.0);
    for (ms, counts) in forecast {
        measured += counts.sum_us as f64 / 1000.0;
        expected += counts.samples as f64 * ms;
    }
    if measured > 0.0 && expected > 0.0 {
        measured / expected
    } else {
        1.0
    }
}

/// Journals of a made-up typist, for the tests here and of the check.
#[cfg(test)]
pub(super) mod typist {
    use rand_chacha::ChaCha8Rng;
    use rand_chacha::rand_core::{Rng, SeedableRng};

    use super::*;

    /// `days` days of `per_day` transitions. `time` gives the mean of a transition, and single
    /// presses scatter around it by 40%.
    pub fn days(days: i32, per_day: usize, seed: u64, time: fn(Pair) -> f64) -> Vec<PracticeDay> {
        let mut rng = ChaCha8Rng::seed_from_u64(seed);
        let mut share = move || f64::from(rng.next_u32()) / (f64::from(u32::MAX) + 1.0);
        (0..days)
            .map(|day| {
                let mut pairs: BTreeMap<Pair, Day> = BTreeMap::new();
                let mut keys: BTreeMap<char, Day> = BTreeMap::new();
                // Some days are slower as a whole.
                let mood = 0.9 + 0.2 * share();
                for _ in 0..per_day {
                    // Squared, so some letters are frequent and some pairs hardly ever come.
                    let mut letter = || (b'a' + (share().powi(2) * 26.0) as u8) as char;
                    let pair = (letter(), letter());
                    let us = (time(pair) * mood * (0.3 + 1.4 * share()) * 1000.0) as i64;
                    let empty = Day {
                        day,
                        presses: 0,
                        samples: 0,
                        sum_us: 0,
                        sum_sq_us: 0,
                        errors: 0,
                    };
                    for counts in [
                        pairs.entry(pair).or_insert(empty),
                        keys.entry(pair.1).or_insert(empty),
                    ] {
                        counts.presses += 1;
                        counts.samples += 1;
                        counts.sum_us += us;
                        counts.sum_sq_us += us * us;
                    }
                }
                PracticeDay {
                    day,
                    keys: keys.into_iter().collect(),
                    pairs: pairs.into_iter().collect(),
                }
            })
            .collect()
    }

    /// Two keys in a row with one finger take half as long again.
    pub fn slow_finger((a, b): Pair) -> f64 {
        if finger_of_letter(a) == finger_of_letter(b) {
            300.0
        } else {
            200.0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_transition_never_typed_gets_the_time_of_its_kind() {
        let mut days = typist::days(12, 2500, 3, typist::slow_finger);
        for day in &mut days {
            day.pairs
                .retain(|(pair, _)| *pair != ('e', 'd') && *pair != ('e', 'k'));
        }
        let student = Student::train(&days, &GROUPS).unwrap();
        let mut state = State::default();
        days.iter().for_each(|day| state.push(day));
        let speeds = state.speeds(12);
        let of = |pair| student.prior(pair, &speeds, state.pair(pair), 12).ms;
        let (same, other) = (of(('e', 'd')), of(('e', 'k')));
        assert!(same / other > 1.35, "{same} against {other}");
        // The model of ADR-0010 cannot tell.
        assert!(speeds.of('d').ms / speeds.of('k').ms < 1.2);
    }

    #[test]
    fn the_same_days_give_the_same_trees_and_one_day_gives_none() {
        let days = typist::days(6, 800, 5, typist::slow_finger);
        let student = Student::train(&days, &GROUPS);
        assert!(student.is_some());
        assert_eq!(student, Student::train(&days, &GROUPS));
        assert!(Student::train(&days[..1], &GROUPS).is_none());
        assert!(Student::train(&[], &GROUPS).is_none());
    }

    #[test]
    fn errors_keep_the_prior_of_the_key() {
        let days = typist::days(6, 800, 5, typist::slow_finger);
        let student = Student::train(&days, &GROUPS).unwrap();
        let mut state = State::default();
        days.iter().for_each(|day| state.push(day));
        let speeds = state.speeds(6);
        let prior = student.prior(('a', 'b'), &speeds, None, 6);
        assert_eq!(prior.error, speeds.of('b').error);
    }
}
