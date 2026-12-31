//! ML against the heuristic: which side's sessions did more for their targets. See ADR-0031.
//!
//! Looking after every session and stopping at the first good moment would find a winner between two
//! equal sides sooner or later. So it looks only when both sides have another 30 sessions, and asks
//! for more than the usual two standard errors, and for a lead that the measure can resolve.

use std::collections::BTreeMap;

use serde::Serialize;
use time::Date;

use super::decide::Side;
use super::gram::Gram;
use super::reward::Outcome;
use crate::rules::calendar::{day_id, week_start};

/// Sessions with a result that each side needs for every look.
pub const LOOK_EVERY: usize = 30;
/// The threshold is right for this many looks, so there are no more.
pub const LOOKS: usize = 10;
/// Standard errors between the sides for a verdict: the bound of Pocock for ten looks and 5% of
/// false verdicts, rounded up.
pub const SURE: f64 = 2.6;
/// A lead has to be this much larger than chance explains. The reward is not exact: on made-up
/// typists it is up to 0.4% off, and not by the same for both sides (experiment 0002).
pub const LEAST_LEAD: f64 = 0.005;

/// Sessions on one target within so many days are one piece of evidence: their windows overlap, so
/// they are lucky or unlucky together.
const EPISODE_DAYS: i32 = 14;

/// The rewards of one side.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize)]
pub struct Gain {
    /// Sessions with a result.
    pub sessions: usize,
    /// How much faster targets got than untrained ones like them, from 0 to 1.
    pub mean: f64,
    /// Its standard error. 0 while it cannot be told.
    pub error: f64,
}

impl Gain {
    fn of<'a>(outcomes: impl Iterator<Item = &'a Outcome> + Clone) -> Self {
        let sessions = outcomes.clone().count();
        let weight: f64 = outcomes.clone().map(|o| o.weight).sum();
        if weight <= 0.0 {
            return Self::default();
        }
        let mean = outcomes.clone().map(|o| o.weight * o.reward).sum::<f64>() / weight;
        let mut episodes: BTreeMap<(Gram, i32), f64> = BTreeMap::new();
        for outcome in outcomes {
            let key = (outcome.target, outcome.day.div_euclid(EPISODE_DAYS));
            *episodes.entry(key).or_default() += outcome.weight * (outcome.reward - mean);
        }
        let squares: f64 = episodes.values().map(|sum| sum * sum).sum();
        let count = episodes.len() as f64;
        let error = if episodes.len() > 1 {
            (squares * count / (count - 1.0)).sqrt() / weight
        } else {
            0.0
        };
        Self {
            sessions,
            mean,
            error,
        }
    }
}

/// Both sides so far, for the Brain screen.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize)]
pub struct Comparison {
    pub ml: Gain,
    pub heuristic: Gain,
    /// Looks taken.
    pub looks: usize,
    /// The side that was ahead at the last look. `None` before the first, or when it was too close.
    pub winner: Option<Side>,
    /// The lead that a verdict would take with the sessions so far. `None` while chance cannot be told.
    pub needed: Option<f64>,
}

/// The mean reward of each side over the sessions of one week, from 0 to 1. `None` without any.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Week {
    /// Its Monday, `YYYY-MM-DD`.
    pub start: String,
    pub ml: Option<f64>,
    pub heuristic: Option<f64>,
}

/// Every week from the first compared session with a result to the last, empty ones too, so that the
/// distance between two points of a chart is the time between them.
pub fn weeks(outcomes: &[Outcome]) -> Vec<Week> {
    let mut found: BTreeMap<i32, Vec<&Outcome>> = BTreeMap::new();
    for outcome in outcomes.iter().filter(|o| o.compared) {
        if let Ok(date) = Date::from_julian_day(outcome.day) {
            let monday = week_start(date).to_julian_day();
            found.entry(monday).or_default().push(outcome);
        }
    }
    let (Some(&first), Some(&last)) = (found.keys().next(), found.keys().next_back()) else {
        return Vec::new();
    };
    (first..=last)
        .step_by(7)
        .filter_map(|monday| {
            let sessions = found.remove(&monday).unwrap_or_default();
            let of = |side: Side| {
                let gain = Gain::of(sessions.iter().copied().filter(move |o| o.side == side));
                (gain.sessions > 0).then_some(gain.mean)
            };
            Some(Week {
                start: day_id(Date::from_julian_day(monday).ok()?),
                ml: of(Side::Ml),
                heuristic: of(Side::Heuristic),
            })
        })
        .collect()
}

/// Compares the sessions whose side was decided by chance. `outcomes` come oldest first.
pub fn compare(outcomes: &[Outcome]) -> Comparison {
    let compared: Vec<&Outcome> = outcomes.iter().filter(|o| o.compared).collect();
    let sides = |upto: &[&Outcome]| {
        let of = |side: Side| Gain::of(upto.iter().copied().filter(move |o| o.side == side));
        (of(Side::Ml), of(Side::Heuristic))
    };
    let (ml, heuristic) = sides(&compared);
    let mut found = Comparison {
        ml,
        heuristic,
        needed: doubt(ml, heuristic),
        ..Comparison::default()
    };
    let (mut ml, mut heuristic) = (0, 0);
    for (index, outcome) in compared.iter().enumerate() {
        match outcome.side {
            Side::Ml => ml += 1,
            Side::Heuristic => heuristic += 1,
        }
        if found.looks < LOOKS && ml.min(heuristic) >= LOOK_EVERY * (found.looks + 1) {
            found.looks += 1;
            let (ml, heuristic) = sides(&compared[..=index]);
            found.winner = winner(ml, heuristic);
        }
    }
    found
}

/// The lead that chance and the measure could give a side that is no better.
fn doubt(ml: Gain, heuristic: Gain) -> Option<f64> {
    (ml.error > 0.0 && heuristic.error > 0.0)
        .then(|| SURE * ml.error.hypot(heuristic.error) + LEAST_LEAD)
}

fn winner(ml: Gain, heuristic: Gain) -> Option<Side> {
    let doubt = doubt(ml, heuristic)?;
    let ahead = ml.mean - heuristic.mean;
    if ahead > doubt {
        Some(Side::Ml)
    } else if -ahead > doubt {
        Some(Side::Heuristic)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use rand_chacha::ChaCha8Rng;
    use rand_chacha::rand_core::SeedableRng;

    use super::super::bandit::standard_normal;
    use super::*;

    /// `count` sessions in turns, with the ML side ahead by `ahead`.
    fn run(count: usize, ahead: f64, seed: u64) -> Vec<Outcome> {
        let mut rng = ChaCha8Rng::seed_from_u64(seed);
        (0..count)
            .map(|index| {
                let side = [Side::Ml, Side::Heuristic][index % 2];
                let extra = if side == Side::Ml { ahead } else { 0.0 };
                Outcome {
                    sid: index.to_string(),
                    day: index as i32,
                    target: Gram::Letter((b'a' + (index / 2 % 26) as u8) as char),
                    side,
                    compared: true,
                    features: [0.0; 10],
                    reward: 0.02 + extra + 0.07 * standard_normal(&mut rng),
                    weight: 0.6 + 0.4 * ((index % 5) as f64 / 4.0),
                }
            })
            .collect()
    }

    #[test]
    fn equal_sides_rarely_get_a_winner_over_all_looks() {
        // Any look counts, also one that a later look takes back.
        let wrong = (0..400)
            .filter(|&seed| {
                let all = run(600, 0.0, seed);
                (1..=10).any(|look| compare(&all[..look * 60]).winner.is_some())
            })
            .count();
        assert!(wrong <= 20, "{wrong} of 400");
    }

    #[test]
    fn a_clear_lead_is_found_on_either_side() {
        assert_eq!(compare(&run(200, 0.06, 1)).winner, Some(Side::Ml));
        assert_eq!(compare(&run(200, -0.06, 1)).winner, Some(Side::Heuristic));
    }

    #[test]
    fn there_is_no_verdict_between_looks() {
        // A lead that nobody could miss, one session short of the first look.
        let mut all = run(60, 1.0, 2);
        let found = compare(&all[..59]);
        assert_eq!((found.looks, found.winner), (0, None));
        assert_eq!((found.ml.sessions, found.heuristic.sessions), (30, 29));
        assert_eq!(compare(&all).winner, Some(Side::Ml));
        // Sessions that chance did not decide are left out.
        all[0].compared = false;
        assert_eq!(compare(&all).looks, 0);
    }

    #[test]
    fn a_lead_that_goes_away_is_taken_back() {
        let mut all = run(120, 0.0, 4);
        for outcome in &mut all {
            let first = outcome.day < 60;
            let ml = outcome.side == Side::Ml;
            outcome.reward += if ml == first { 0.1 } else { 0.0 };
        }
        assert_eq!(compare(&all[..60]).winner, Some(Side::Ml));
        assert_eq!(compare(&all).winner, None);
    }

    #[test]
    fn the_lead_a_verdict_takes_shrinks_with_sessions() {
        let needed = |count| compare(&run(count, 0.0, 3)).needed.unwrap();
        assert!(needed(400) < needed(60) && needed(400) > LEAST_LEAD);
        assert_eq!(compare(&run(2, 0.0, 3)).needed, None);
        assert_eq!(compare(&[]), Comparison::default());
    }

    #[test]
    fn weeks_start_on_monday_and_keep_the_empty_ones() {
        let day = |text| crate::brain::model::day_number(text).unwrap();
        let mut all = run(5, 0.0, 1);
        // Sunday, Monday, and the week after the next.
        for (outcome, (date, reward)) in all.iter_mut().zip([
            ("2027-01-03", 0.01),
            ("2027-01-04", 0.02),
            ("2027-01-10", 0.04),
            ("2027-01-18", 0.03),
            ("2027-01-25", 0.50),
        ]) {
            (outcome.day, outcome.reward, outcome.weight) = (day(date), reward, 1.0);
        }
        all[1].side = Side::Ml;
        all[4].compared = false;
        let found = weeks(&all);
        let starts: Vec<&str> = found.iter().map(|week| week.start.as_str()).collect();
        assert_eq!(
            starts,
            ["2026-12-28", "2027-01-04", "2027-01-11", "2027-01-18"]
        );
        assert_eq!((found[0].ml, found[0].heuristic), (Some(0.01), None));
        assert!((found[1].ml.unwrap() - 0.03).abs() < 1e-12);
        assert_eq!((found[2].ml, found[2].heuristic), (None, None));
        assert_eq!((found[3].ml, found[3].heuristic), (None, Some(0.03)));
        assert!(weeks(&[]).is_empty());
    }

    #[test]
    fn a_gain_weighs_its_sessions() {
        let mut two = run(2, 0.0, 1);
        (two[0].side, two[1].side) = (Side::Ml, Side::Ml);
        (two[0].reward, two[1].reward) = (0.0, 0.3);
        (two[0].weight, two[1].weight) = (0.5, 1.0);
        let gain = compare(&two).ml;
        assert!((gain.mean - 0.2).abs() < 1e-12);
        // One target on two days in a row is one piece of evidence.
        assert_eq!(gain.error, 0.0);
        two[1].target = Gram::Letter('b');
        assert!(compare(&two).ml.error > 0.0);
        assert_eq!(Gain::of([].iter()), Gain::default());
    }
}
