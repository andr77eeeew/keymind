//! ML against the heuristic: which side's sessions did more for their targets. See ADR-0031.
//!
//! Looking after every session and stopping at the first good moment would find a winner between two
//! equal sides sooner or later. So it looks only when both sides have another 30 sessions, and asks
//! for more than the usual two standard errors, and for a lead that the measure can resolve.

use std::collections::BTreeMap;

use serde::Serialize;

use super::decide::Side;
use super::gram::Gram;
use super::reward::Outcome;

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

fn winner(ml: Gain, heuristic: Gain) -> Option<Side> {
    if ml.error == 0.0 || heuristic.error == 0.0 {
        return None;
    }
    let doubt = SURE * ml.error.hypot(heuristic.error) + LEAST_LEAD;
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
