//! How much slower practice text is than everything typed, for an honest gain. See ADR-0029.
//!
//! The estimate of a key covers every mode, while an adaptive session is all rare words and
//! pseudowords. The same transitions take longer there, so a session compared with the bare estimate
//! looks like a loss even when the key got faster. The factor here is what the estimate is multiplied
//! by first.

use std::collections::{BTreeMap, BTreeSet};

/// Weight of "practice text is no slower", in timed transitions: about two sessions. A single
/// session says as much about the day as about the text.
const PRIOR_PAIRS: f64 = 1000.0;
/// After this many days a day of typing counts half, so the factor follows the typist.
const HALF_LIFE_DAYS: f64 = 30.0;

/// Timed presses of one transition on one day. The same transition may come in several rows.
#[derive(Debug, Clone, PartialEq)]
pub struct PairDay {
    pub day: i32,
    pub pair: (String, String),
    pub samples: i64,
    pub sum_us: i64,
}

#[derive(Debug, Default, Clone, Copy)]
struct Sums {
    samples: f64,
    us: f64,
}

impl Sums {
    fn add(&mut self, day: &PairDay, weight: f64) {
        self.samples += day.samples as f64 * weight;
        self.us += day.sum_us as f64 * weight;
    }
}

/// The factor for each of `wanted`, from the days before it alone. A session never moves the scale
/// it is measured with, and what is typed later changes no old gain.
///
/// `practice` holds the transitions typed in adaptive sessions, `all` the same ones in every mode,
/// both in date order. Only like is compared with like: every transition of practice text is weighed
/// by how often it came up there. `all` includes practice, because the estimate does too. Somebody
/// who types nothing else gets a factor of one.
pub fn factors(
    practice: &[PairDay],
    all: &[PairDay],
    wanted: &BTreeSet<i32>,
) -> BTreeMap<i32, f64> {
    let origin = all.first().map_or(0, |day| day.day);
    // Instead of decaying every sum each day, later days weigh more. Only ratios are used.
    let weight = |day: i32| (f64::from(day - origin) / HALF_LIFE_DAYS).exp2();

    let mut sums: BTreeMap<&(String, String), (Sums, Sums)> = BTreeMap::new();
    let mut practice = practice.iter().peekable();
    let mut all = all.iter().peekable();
    let mut found = BTreeMap::new();
    for &day in wanted {
        while let Some(row) = all.next_if(|row| row.day < day) {
            sums.entry(&row.pair)
                .or_default()
                .1
                .add(row, weight(row.day));
        }
        while let Some(row) = practice.next_if(|row| row.day < day) {
            sums.entry(&row.pair)
                .or_default()
                .0
                .add(row, weight(row.day));
        }
        let (mut samples, mut measured, mut expected) = (0.0, 0.0, 0.0);
        for (own, every) in sums.values() {
            if own.samples > 0.0 && every.samples > 0.0 {
                samples += own.samples;
                measured += own.us;
                expected += own.samples * every.us / every.samples;
            }
        }
        let ratio = if expected > 0.0 {
            measured / expected
        } else {
            1.0
        };
        let samples = samples / weight(day);
        found.insert(
            day,
            (samples * ratio + PRIOR_PAIRS) / (samples + PRIOR_PAIRS),
        );
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pair(day: i32, pair: &str, samples: i64, ms: i64) -> PairDay {
        let mut letters = pair.chars();
        PairDay {
            day,
            pair: (
                letters.next().unwrap().to_string(),
                letters.next().unwrap().to_string(),
            ),
            samples,
            sum_us: samples * ms * 1000,
        }
    }

    fn factor(practice: &[PairDay], all: &[PairDay], day: i32) -> f64 {
        factors(practice, all, &BTreeSet::from([day]))[&day]
    }

    #[test]
    fn without_data_nothing_changes() {
        assert_eq!(factor(&[], &[], 10), 1.0);
        assert_eq!(factor(&[], &[pair(1, "th", 500, 150)], 10), 1.0);
    }

    #[test]
    fn the_same_transitions_are_compared_whatever_the_mix() {
        // Practice is all `zx`, which is slow everywhere. That is the letters, not the text.
        let practice = [pair(1, "zx", 100_000, 400)];
        let all = [pair(1, "th", 900_000, 100), pair(1, "zx", 200_000, 400)];
        assert!((factor(&practice, &all, 2) - 1.0).abs() < 1e-9);

        // Now the same transition takes 480 ms there and 400 in the mean of everything.
        let practice = [pair(1, "zx", 100_000, 480)];
        assert!((factor(&practice, &all, 2) - 1.2).abs() < 0.01);
    }

    #[test]
    fn someone_who_types_only_practice_text_needs_no_correction() {
        let days = [pair(1, "th", 9_000, 230), pair(3, "he", 9_000, 180)];
        assert!((factor(&days, &days, 4) - 1.0).abs() < 1e-9);
    }

    #[test]
    fn little_data_moves_it_part_of_the_way() {
        // As many transitions as the prior weighs, on the day before.
        let practice = [pair(9, "th", 1000, 240)];
        let all = [pair(9, "th", 100_000, 200)];
        let value = factor(&practice, &all, 10);
        assert!((1.09..1.101).contains(&value), "{value}");
    }

    #[test]
    fn a_day_counts_only_for_later_ones() {
        let practice = [pair(5, "th", 5_000, 240), pair(8, "th", 50_000, 900)];
        let all = [pair(5, "th", 50_000, 200), pair(8, "th", 60_000, 800)];
        let wanted = BTreeSet::from([5, 6, 8, 9]);
        let found = factors(&practice, &all, &wanted);
        assert_eq!(found[&5], 1.0);
        assert!(found[&6] > 1.1);
        // The eighth day itself is still outside, and time alone only lets the prior back in.
        assert!(found[&8] < found[&6] && found[&8] > 1.1);
        assert!(found[&9] != found[&8]);
    }

    #[test]
    fn old_habits_fade() {
        let mut practice = vec![pair(0, "th", 5_000, 300)];
        let mut all = vec![pair(0, "th", 50_000, 200)];
        practice.push(pair(300, "th", 5_000, 200));
        all.push(pair(300, "th", 50_000, 200));
        let value = factor(&practice, &all, 301);
        assert!((value - 1.0).abs() < 0.01, "{value}");
    }
}
