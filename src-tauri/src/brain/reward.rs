//! What a session did for its target in the days after it: the reward that the decision model learns
//! from, and that the two sides are compared by. See ADR-0031.
//!
//! The seven days after the session are held against the weeks before it, with the slowness of practice
//! text taken out of both. The estimate of ADR-0010 would not do for that: it remembers a learned key
//! for months, so it would find the same old gain again after every session.
//!
//! How the typist changed as a whole is taken out, and so is the pull to the mean: a target is chosen
//! because it looked slow, and part of what looks slow is only measured slow. What is left is shared
//! between all sessions that trained the target in that time, and with those before whose work had not
//! fully arrived in the weeks before. Or a target that is trained every day would earn the same
//! seconds again and again.

use std::collections::{BTreeMap, BTreeSet};

use super::bandit::{Linear, Row, dot};
use super::decide::{Features, Side, features};
use super::gram::{Gram, Language};
use super::model::{Day, PRIOR_PRESSES, PRIOR_SAMPLES, Prior};
use super::student::{Pair, PracticeDay, State, Student};
use crate::journal::event::Shares;

/// Days after a session that say what it did.
pub const WINDOW_DAYS: i32 = 7;
/// A backspace and the right key.
const PRESSES_PER_ERROR: f64 = 2.0;
/// Fewer timed presses of a target in the window say nothing.
const LEAST_SAMPLES: f64 = 10.0;
/// With fewer timed presses of untrained letters all other letters are the background.
const LEAST_BACKGROUND: f64 = 200.0;
/// A reward from this many presses weighs half of one from very many. The rest of the scatter comes
/// from the days and stays however much is typed.
const HALF_WEIGHT_SAMPLES: f64 = 40.0;
/// A day of typing counts half after so many days, in the speed right before a session.
const RECENT_DAYS: f64 = 7.0;
/// And in what is usual.
const USUAL_DAYS: f64 = 30.0;

/// An adaptive session that practised its target.
#[derive(Debug, Clone, PartialEq)]
pub struct Trained {
    pub sid: String,
    pub day: i32,
    pub target: Gram,
    pub shares: Shares,
    pub side: Side,
    /// It was part of the comparison, so chance decided its side.
    pub compared: bool,
}

/// A session with its reward.
#[derive(Debug, Clone, PartialEq)]
pub struct Outcome {
    pub sid: String,
    pub day: i32,
    pub target: Gram,
    pub side: Side,
    pub compared: bool,
    pub features: Features,
    /// The part of this session in how much faster the target got than an untrained one like it:
    /// 0.03 is about 3%.
    pub reward: f64,
    /// More for more presses in the window. Sessions that share a result measure their part more
    /// exactly, but they are one measurement: together they weigh more, not each for all of them.
    pub weight: f64,
}

/// Time with its mistakes: what a press costs until the right letter stands there.
pub fn cost(ms: f64, error: f64) -> f64 {
    ms * (1.0 + PRESSES_PER_ERROR * error)
}

pub fn weight(samples: f64) -> f64 {
    samples / (samples + HALF_WEIGHT_SAMPLES)
}

#[derive(Debug, Clone, Copy, Default)]
struct Sums {
    samples: f64,
    expected: f64,
    measured: f64,
}

impl Sums {
    fn add(&mut self, other: Sums) {
        self.samples += other.samples;
        self.expected += other.expected;
        self.measured += other.measured;
    }

    fn less(self, other: Sums) -> Sums {
        Sums {
            samples: self.samples - other.samples,
            expected: self.expected - other.expected,
            measured: self.measured - other.measured,
        }
    }

    fn change(self) -> Option<f64> {
        (self.samples >= LEAST_SAMPLES && self.expected > 0.0 && self.measured > 0.0)
            .then(|| (self.measured / self.expected).ln())
    }
}

/// What was typed in a window against what was expected before it.
struct Window {
    pairs: BTreeMap<Pair, Sums>,
    into: BTreeMap<char, Sums>,
    all: Sums,
}

impl Window {
    fn new<'a>(days: impl Iterator<Item = &'a PracticeDay>, expect: impl Fn(Pair) -> f64) -> Self {
        let mut typed: BTreeMap<Pair, Habit> = BTreeMap::new();
        for (pair, counts) in days.flat_map(|day| &day.pairs) {
            let all = typed.entry(*pair).or_default();
            all.add(counts, 1.0);
        }
        let mut window = Window {
            pairs: BTreeMap::new(),
            into: BTreeMap::new(),
            all: Sums::default(),
        };
        for (pair, typed) in typed.into_iter().filter(|(_, typed)| typed.samples > 0.0) {
            let sums = Sums {
                samples: typed.samples,
                expected: typed.samples * expect(pair),
                measured: cost(typed.ms, typed.errors / typed.presses.max(1.0)),
            };
            window.pairs.insert(pair, sums);
            window.into.entry(pair.1).or_default().add(sums);
            window.all.add(sums);
        }
        window
    }

    /// How much of `target` a session on `trained` trains, from 0 to 1.
    fn overlap(&self, trained: Gram, target: Gram) -> f64 {
        match (trained, target) {
            _ if trained == target => 1.0,
            (Gram::Letter(key), Gram::Pair(pair)) if pair.1 == key => 1.0,
            (Gram::Pair(pair), Gram::Letter(key)) if pair.1 == key => {
                let of = |sums: Option<&Sums>| sums.map_or(0.0, |sums| sums.expected);
                of(self.pairs.get(&pair)) / of(self.into.get(&key)).max(f64::MIN_POSITIVE)
            }
            _ => 0.0,
        }
    }

    /// The change of a target against the letters that nobody trained, and its presses. A trained
    /// letter in that background would make every other one look as if it got slower.
    fn change(&self, target: Gram, trained: &BTreeSet<char>) -> Option<(f64, f64)> {
        let own = match target {
            Gram::Letter(key) => self.into.get(&key),
            Gram::Pair(pair) => self.pairs.get(&pair),
        }?;
        let mut background = Sums::default();
        for (key, sums) in &self.into {
            if *key != target.key() && !trained.contains(key) {
                background.add(*sums);
            }
        }
        if background.samples < LEAST_BACKGROUND {
            background = self.all.less(*self.into.get(&target.key())?);
        }
        Some((own.change()? - background.change()?, own.samples))
    }
}

/// The typing of one key or transition over the last weeks.
#[derive(Debug, Default, Clone, Copy)]
struct Habit {
    presses: f64,
    errors: f64,
    samples: f64,
    ms: f64,
}

impl Habit {
    fn add(&mut self, counts: &Day, weight: f64) {
        self.presses += weight * counts.presses as f64;
        self.errors += weight * counts.errors as f64;
        self.samples += weight * counts.samples as f64;
        self.ms += weight * counts.sum_us as f64 / 1000.0;
    }

    /// `scale` is the weight of a day today, for the prior.
    fn error(&self, prior: f64, scale: f64) -> f64 {
        let presses = PRIOR_PRESSES * scale;
        (presses * prior + self.errors) / (presses + self.presses)
    }

    fn ms(&self, prior: f64, scale: f64) -> f64 {
        let samples = PRIOR_SAMPLES * scale;
        (samples * prior + self.ms) / (samples + self.samples)
    }
}

/// How everything was typed lately. All keys fade alike, unlike in the student model, so that they can
/// be compared. What was hardly typed starts from its surroundings: a transition from its key, and a
/// key from all of them.
#[derive(Debug)]
struct Habits {
    half_life: f64,
    /// Later days weigh more instead of every sum fading each day. Only ratios are used.
    origin: Option<i32>,
    all: Habit,
    into: BTreeMap<char, Habit>,
    pairs: BTreeMap<Pair, Habit>,
}

impl Habits {
    fn new(half_life: f64) -> Self {
        Self {
            half_life,
            origin: None,
            all: Habit::default(),
            into: BTreeMap::new(),
            pairs: BTreeMap::new(),
        }
    }

    fn weight(&self, day: i32) -> f64 {
        (f64::from(day - self.origin.unwrap_or(day)) / self.half_life).exp2()
    }

    fn push(&mut self, day: &PracticeDay) {
        self.origin.get_or_insert(day.day);
        let weight = self.weight(day.day);
        for (pair, counts) in &day.pairs {
            self.all.add(counts, weight);
            self.into.entry(pair.1).or_default().add(counts, weight);
            self.pairs.entry(*pair).or_default().add(counts, weight);
        }
    }

    fn overall(&self, today: i32) -> Prior {
        let scale = self.weight(today);
        Prior {
            ms: self.all.ms(Prior::EMPTY.ms, scale),
            error: self.all.error(Prior::EMPTY.error, scale),
        }
    }

    fn of(&self, target: Gram, today: i32) -> Prior {
        let (own, prior) = match target {
            Gram::Letter(key) => (self.into.get(&key), self.overall(today)),
            Gram::Pair(pair) => (self.pairs.get(&pair), self.of(Gram::Letter(pair.1), today)),
        };
        let (own, scale) = (own.copied().unwrap_or_default(), self.weight(today));
        Prior {
            ms: own.ms(prior.ms, scale),
            error: own.error(prior.error, scale),
        }
    }
}

/// The two memories a session is measured with.
#[derive(Debug)]
struct Memory {
    /// The speed right before a session.
    recent: Habits,
    /// The usual speed, and mistakes, which are too rare for a few days to say much.
    usual: Habits,
}

impl Memory {
    fn push(&mut self, day: &PracticeDay) {
        self.recent.push(day);
        self.usual.push(day);
    }

    fn expect(&self, pair: Pair, today: i32) -> f64 {
        let pair = Gram::Pair(pair);
        cost(
            self.recent.of(pair, today).ms,
            self.usual.of(pair, today).error,
        )
    }

    /// See [`Looks`].
    fn looks(&self, target: Gram, today: i32) -> Looks {
        let usual = self.usual.of(target, today);
        let around = match target {
            Gram::Letter(_) => self.usual.overall(today),
            Gram::Pair(pair) => self.usual.of(Gram::Letter(pair.1), today),
        };
        [
            1.0,
            (self.recent.of(target, today).ms / usual.ms).ln().max(0.0),
            (cost(1.0, usual.error) / cost(1.0, around.error)).ln(),
        ]
    }
}

/// What the recent speed of one target rests on: its timed presses by day, faded like the speed. It
/// follows with a delay, so it expects a target to be as slow as before its last sessions.
#[derive(Debug, Default)]
struct Evidence(Vec<(i32, f64)>);

impl Evidence {
    fn push(&mut self, day: i32, samples: i64) {
        self.0.push((day, samples as f64));
    }

    /// The part that is not newer than `day`, from 0 to 1.
    fn upto(&self, day: i32) -> f64 {
        let (mut old, mut all) = (0.0, 0.0);
        for &(typed, samples) in &self.0 {
            let weight = samples * (f64::from(typed - day) / RECENT_DAYS).exp2();
            all += weight;
            if typed <= day {
                old += weight;
            }
        }
        if all > 0.0 { old / all } else { 0.0 }
    }
}

/// What makes a target look weaker than it is. First 1, for what changes by itself. Then how much
/// slower it was lately than it usually is, which may be one bad day. Faster than usual does not count:
/// it may well be what earlier sessions did, and they must not be paid for it twice. Then how much more its mistakes
/// cost than those around it: they are rare, so chance alone puts some key ahead, and the heuristic
/// goes for exactly that one.
type Looks = [f64; 3];

/// What happens to a target that nobody trains, by its looks. Learned from the letters and the
/// transitions that no session had, each apart.
#[derive(Debug, Clone, PartialEq)]
pub struct Untrained {
    pub letters: Linear<3>,
    pub pairs: Linear<3>,
}

impl Untrained {
    /// Looks may be all chance or none of it, so the pull starts anywhere around 0.
    fn fit(letters: &[Row<3>], pairs: &[Row<3>]) -> Self {
        let fit = |rows| Linear::fit(&[0.0; 3], &[0.05, 0.5, 0.5], rows);
        Self {
            letters: fit(letters),
            pairs: fit(pairs),
        }
    }

    fn change(&self, target: Gram, looks: &Looks) -> f64 {
        let model = match target {
            Gram::Letter(_) => &self.letters,
            Gram::Pair(_) => &self.pairs,
        };
        dot(&model.mean, looks)
    }
}

/// Everything typed and trained so far.
#[derive(Debug, Clone, Default)]
pub struct History {
    /// See [`plain_days`].
    pub days: Vec<PracticeDay>,
    /// In order of the day.
    pub sessions: Vec<Trained>,
}

/// The days as if everything had been typed in ordinary text. `practice` is the adaptive part of
/// `days`, and `factors` say how much slower that text was expected to be on each day (ADR-0029).
/// Without this a target looks slow because it was trained, and faster as soon as it is not.
pub fn plain_days(
    mut days: Vec<PracticeDay>,
    practice: &[PracticeDay],
    factors: &BTreeMap<i32, f64>,
) -> Vec<PracticeDay> {
    let practice: BTreeMap<i32, &PracticeDay> = practice.iter().map(|p| (p.day, p)).collect();
    for day in &mut days {
        let (Some(part), Some(factor)) = (practice.get(&day.day), factors.get(&day.day)) else {
            continue;
        };
        let mut keys: BTreeMap<char, (f64, f64)> = BTreeMap::new();
        let mut pairs: BTreeMap<Pair, (f64, f64)> = BTreeMap::new();
        for (pair, counts) in &part.pairs {
            let sum = counts.sum_us as f64 * (1.0 - 1.0 / factor);
            let squares = counts.sum_sq_us as f64 * (1.0 - 1.0 / (factor * factor));
            pairs.insert(*pair, (sum, squares));
            let key = keys.entry(pair.1).or_default();
            key.0 += sum;
            key.1 += squares;
        }
        let less = |counts: &mut Day, extra: Option<&(f64, f64)>| {
            if let Some((sum, squares)) = extra {
                counts.sum_us -= sum.round() as i64;
                counts.sum_sq_us -= squares.round() as i64;
            }
        };
        for (key, counts) in &mut day.keys {
            less(counts, keys.get(key));
        }
        for (pair, counts) in &mut day.pairs {
            less(counts, pairs.get(pair));
        }
    }
    days
}

/// The reward of every session whose seven days are over on `today`, oldest first.
pub fn outcomes(
    history: &History,
    language: &Language,
    student: Option<&Student>,
    today: i32,
) -> (Vec<Outcome>, Untrained) {
    let mut state = State::default();
    let mut memory = Memory {
        recent: Habits::new(RECENT_DAYS),
        usual: Habits::new(USUAL_DAYS),
    };
    let mut next = 0;
    // With each outcome: how slow its target looked, and the sessions that share the result.
    let mut found: Vec<(Outcome, Looks, f64)> = Vec::new();
    let (mut letters, mut pairs) = (Vec::new(), Vec::new());
    let mut focused: BTreeMap<Gram, i32> = BTreeMap::new();
    let mut evidence: BTreeMap<Gram, Evidence> = history
        .sessions
        .iter()
        .map(|session| (session.target, Evidence::default()))
        .collect();
    let mut sessions = history.sessions.as_slice();
    while let Some(first) = sessions.first() {
        let day = first.day;
        let count = sessions.partition_point(|session| session.day <= day);
        let earlier = &history.sessions[..history.sessions.len() - sessions.len()];
        let (now, later) = sessions.split_at(count);
        sessions = later;
        if day + WINDOW_DAYS >= today {
            break;
        }
        while let Some(typed) = history.days.get(next).filter(|typed| typed.day < day) {
            state.push(typed);
            for (&target, evidence) in &mut evidence {
                let counts = match target {
                    Gram::Letter(key) => typed.keys.iter().find(|(k, _)| *k == key).map(|k| &k.1),
                    Gram::Pair(pair) => typed.pairs.iter().find(|(p, _)| *p == pair).map(|p| &p.1),
                };
                if let Some(counts) = counts {
                    evidence.push(typed.day, counts.samples);
                }
            }
            memory.push(typed);
            next += 1;
        }
        let speeds = state.speeds(day);
        let within = |typed: &&PracticeDay| (day + 1..=day + WINDOW_DAYS).contains(&typed.day);
        let window = Window::new(history.days[next..].iter().filter(within), |pair| {
            memory.expect(pair, day)
        });

        // Trained in the window or shortly before it.
        let trained: BTreeSet<char> = earlier
            .iter()
            .rev()
            .take_while(|s| s.day >= day - WINDOW_DAYS)
            .chain(now)
            .chain(later.iter().take_while(|s| s.day <= day + WINDOW_DAYS))
            .map(|session| session.target.key())
            .collect();

        for session in now {
            let Some((change, samples)) = window.change(session.target, &trained) else {
                continue;
            };
            // A later session had only the rest of the window to show in.
            let shared: f64 = now
                .iter()
                .chain(later.iter().take_while(|s| s.day <= day + WINDOW_DAYS))
                .map(|other| {
                    let left = 1.0 - f64::from(other.day - day) / f64::from(WINDOW_DAYS);
                    left * window.overlap(other.target, session.target)
                })
                .sum();
            // An earlier one still shows as far as the recent speed rests on the days before its effect.
            let late: f64 = earlier
                .iter()
                .map(|other| {
                    let overlap = window.overlap(other.target, session.target);
                    if overlap > 0.0 {
                        overlap * evidence[&session.target].upto(other.day)
                    } else {
                        0.0
                    }
                })
                .sum();
            let outcome = Outcome {
                sid: session.sid.clone(),
                day,
                target: session.target,
                side: session.side,
                compared: session.compared,
                features: features(
                    session.target,
                    session.shares,
                    &state,
                    &speeds,
                    language,
                    student,
                    &focused,
                    day,
                ),
                reward: -change,
                weight: weight(samples),
            };
            found.push((
                outcome,
                memory.looks(session.target, day),
                (shared + late).max(1.0),
            ));
        }

        // What nobody trained shows what happens by itself.
        for &key in window.into.keys().filter(|key| !trained.contains(key)) {
            let target = Gram::Letter(key);
            if let Some((change, samples)) = window.change(target, &trained) {
                letters.push(Row {
                    features: memory.looks(target, day),
                    reward: change,
                    weight: weight(samples),
                });
            }
        }
        for &pair in window
            .pairs
            .keys()
            .filter(|pair| !trained.contains(&pair.1))
        {
            let target = Gram::Pair(pair);
            if let Some((change, samples)) = window.change(target, &trained) {
                pairs.push(Row {
                    features: memory.looks(target, day),
                    reward: change,
                    weight: weight(samples),
                });
            }
        }
        for session in now {
            focused.insert(session.target, day);
        }
    }

    let untrained = Untrained::fit(&letters, &pairs);
    let outcomes = found
        .into_iter()
        .map(|(mut outcome, looks, shared)| {
            let alone = untrained.change(outcome.target, &looks);
            outcome.reward = (outcome.reward + alone) / shared;
            outcome.weight *= shared;
            outcome
        })
        .collect();
    (outcomes, untrained)
}

/// The last day each target was in focus.
pub fn last_focus(sessions: &[Trained]) -> BTreeMap<Gram, i32> {
    sessions
        .iter()
        .map(|session| (session.target, session.day))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generator::adaptive::USUAL_SHARES;

    const LETTERS: [char; 8] = ['a', 'c', 'e', 'i', 'n', 'r', 's', 't'];
    /// The day of the session. Before it everything is steady.
    const DAY: i32 = 20;

    /// `count` days on which every transition is typed 20 times, by its time and mistakes.
    fn days(count: i32, of: impl Fn(i32, Pair) -> (f64, i64)) -> Vec<PracticeDay> {
        (0..count)
            .map(|day| {
                let mut found = PracticeDay {
                    day,
                    ..PracticeDay::default()
                };
                for b in LETTERS {
                    let mut key: Option<Day> = None;
                    for a in LETTERS {
                        let (ms, errors) = of(day, (a, b));
                        let counts = Day {
                            day,
                            presses: 20,
                            samples: 20,
                            sum_us: (20_000.0 * ms) as i64,
                            sum_sq_us: (20_000_000.0 * ms * ms) as i64,
                            errors,
                        };
                        let sum = key.get_or_insert(Day {
                            presses: 0,
                            samples: 0,
                            sum_us: 0,
                            sum_sq_us: 0,
                            errors: 0,
                            ..counts
                        });
                        sum.presses += counts.presses;
                        sum.samples += counts.samples;
                        sum.sum_us += counts.sum_us;
                        sum.sum_sq_us += counts.sum_sq_us;
                        sum.errors += counts.errors;
                        found.pairs.push(((a, b), counts));
                    }
                    found.keys.extend(key.map(|key| (b, key)));
                }
                found
            })
            .collect()
    }

    fn session(day: i32, target: &str) -> Trained {
        Trained {
            sid: format!("{day}-{target}"),
            day,
            target: Gram::parse(target).unwrap(),
            shares: USUAL_SHARES,
            side: Side::Heuristic,
            compared: false,
        }
    }

    fn rewards(days: Vec<PracticeDay>, sessions: &[Trained], today: i32) -> Vec<f64> {
        let history = History {
            days,
            sessions: sessions.to_vec(),
        };
        let words: Vec<String> = ["reach", "nets", "tries"].map(str::to_owned).to_vec();
        outcomes(&history, &Language::new(&words), None, today)
            .0
            .iter()
            .map(|outcome| outcome.reward)
            .collect()
    }

    /// `e` takes `after` instead of 200 ms from the day after the session on.
    fn change_e(after: f64) -> impl Fn(i32, Pair) -> (f64, i64) {
        move |day, pair| {
            let trained = pair.1 == 'e' && day > DAY;
            (if trained { after } else { 200.0 }, 1)
        }
    }

    #[test]
    fn a_target_that_got_faster_earns_the_part_it_gained() {
        for target in ["e", "te"] {
            let found = rewards(days(40, change_e(180.0)), &[session(DAY, target)], 40);
            assert_eq!(found.len(), 1);
            assert!((found[0] - 0.105).abs() < 0.01, "{target}: {}", found[0]);
        }
        let slower = rewards(days(40, change_e(220.0)), &[session(DAY, "e")], 40);
        assert!((slower[0] + 0.095).abs() < 0.01, "{}", slower[0]);
    }

    #[test]
    fn a_session_is_not_its_own_proof() {
        // Only the day of the session is fast.
        let of = |day, pair: Pair| {
            let fast = day == DAY && pair.1 == 'e';
            (if fast { 100.0 } else { 200.0 }, 1)
        };
        let found = rewards(days(40, of), &[session(DAY, "e")], 40);
        assert!(found[0].abs() < 0.005, "{}", found[0]);
    }

    #[test]
    fn seven_days_have_to_be_over() {
        let known = |today| rewards(days(today, change_e(180.0)), &[session(DAY, "e")], today);
        assert!(known(DAY + WINDOW_DAYS).is_empty());
        assert_eq!(known(DAY + WINDOW_DAYS + 1).len(), 1);
    }

    #[test]
    fn a_week_that_was_fast_for_every_key_earns_nothing() {
        let of = |day, _| (if day > DAY { 170.0 } else { 200.0 }, 1);
        let found = rewards(days(40, of), &[session(DAY, "e")], 40);
        assert!(found[0].abs() < 0.005, "{}", found[0]);
    }

    #[test]
    fn fewer_mistakes_are_a_gain_too() {
        let of = |day, pair: Pair| (200.0, if pair.1 == 'e' && day > DAY { 0 } else { 2 });
        let found = rewards(days(40, of), &[session(DAY, "e")], 40);
        // From 10% of mistakes to none, at two presses each.
        assert!((found[0] - 0.182).abs() < 0.03, "{}", found[0]);
    }

    #[test]
    fn sessions_on_one_target_share_its_gain() {
        let gain = 0.105;
        let same_day = [session(DAY, "e"), session(DAY, "e")];
        let found = rewards(days(40, change_e(180.0)), &same_day, 40);
        assert_eq!(found.len(), 2);
        assert!((found.iter().sum::<f64>() - gain).abs() < 0.01, "{found:?}");

        // The estimate has not caught up with the gain of the day before, so the next session would
        // get all of it once more.
        let next_day = [session(DAY, "e"), session(DAY + 1, "e")];
        let found = rewards(days(40, change_e(180.0)), &next_day, 40);
        assert!(found[0] > 0.04 && found[0] < 0.07, "{found:?}");
        assert!(found[1] < 0.06, "{found:?}");
    }

    #[test]
    fn what_looked_slow_for_a_day_is_not_a_gain() {
        // Every letter has its bad day, and `e` had one right before the session.
        let of = |day: i32, pair: Pair| {
            let index = LETTERS.iter().position(|&c| c == pair.1).unwrap_or(0) as i32;
            let bad = (day - DAY + 1 - index + 2).rem_euclid(8) == 0;
            (if bad { 300.0 } else { 200.0 }, 1)
        };
        // Other sessions, far from `e`, show what happens to letters that nobody trains.
        let sessions: Vec<Trained> = (12..60)
            .map(|day| session(day, if day == DAY { "e" } else { "a" }))
            .collect();
        let history = History {
            days: days(70, of),
            sessions,
        };
        let (found, untrained) = outcomes(&history, &Language::default(), None, 70);
        assert!(untrained.letters.mean[1] < -0.3, "{untrained:?}");
        let e = found.iter().find(|o| o.day == DAY).unwrap();
        assert!(e.reward < 0.12, "{}", e.reward);
    }

    #[test]
    fn practice_text_is_taken_back_to_ordinary_text() {
        let ordinary = days(3, |_, _| (200.0, 1));
        let practice = days(3, |_, _| (240.0, 1));
        // Half of what was typed on each day was practice, 20% slower.
        let mixed: Vec<PracticeDay> = ordinary
            .iter()
            .zip(&practice)
            .map(|(a, b)| {
                let add = |a: &Day, b: &Day| Day {
                    day: a.day,
                    presses: a.presses + b.presses,
                    samples: a.samples + b.samples,
                    sum_us: a.sum_us + b.sum_us,
                    sum_sq_us: a.sum_sq_us + b.sum_sq_us,
                    errors: a.errors + b.errors,
                };
                let keys = a.keys.iter().zip(&b.keys);
                let pairs = a.pairs.iter().zip(&b.pairs);
                PracticeDay {
                    day: a.day,
                    keys: keys.map(|(a, b)| (a.0, add(&a.1, &b.1))).collect(),
                    pairs: pairs.map(|(a, b)| (a.0, add(&a.1, &b.1))).collect(),
                }
            })
            .collect();
        let factors = BTreeMap::from([(0, 1.2), (1, 1.2)]);
        let plain = plain_days(mixed.clone(), &practice, &factors);
        for day in &plain[..2] {
            for counts in day
                .keys
                .iter()
                .map(|k| &k.1)
                .chain(day.pairs.iter().map(|p| &p.1))
            {
                let mean = counts.sum_us as f64 / counts.samples as f64 / 1000.0;
                let square = counts.sum_sq_us as f64 / counts.samples as f64 / 1_000_000.0;
                assert!((mean - 200.0).abs() < 0.01, "{mean}");
                assert!((square - 40_000.0).abs() < 1.0, "{square}");
            }
        }
        // A day without a factor stays as it is.
        assert_eq!(plain[2].pairs, mixed[2].pairs);
    }

    #[test]
    fn evidence_fades_by_half_in_a_week() {
        let mut evidence = Evidence::default();
        evidence.push(1, 20);
        evidence.push(8, 10);
        assert_eq!(evidence.upto(0), 0.0);
        // Of the first day half is left, as much as the second day has.
        assert!((evidence.upto(1) - 0.5).abs() < 1e-12);
        assert!((evidence.upto(8) - 1.0).abs() < 1e-12);
    }
}
