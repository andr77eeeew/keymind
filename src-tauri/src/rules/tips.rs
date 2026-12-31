//! Tips (ADR-0025): what the last two weeks of typing say about the hands, and the numbers behind it.
//! Everything here is pure. The projector gives the facts, and the summary puts the tip into words.

use serde::Serialize;

use crate::projector::layout::{Finger, Hand};

/// Tips look at this many days, today included.
pub const TIP_DAYS: i64 = 14;

/// The timed presses that a finger, or the pairs of one finger, needs. A single gap is off by about
/// half of itself, so the mean of a hundred is good to about 5%.
const MIN_SAMPLES: i64 = 100;
/// A hand has more of them, so a smaller difference is worth telling.
const MIN_HAND_SAMPLES: i64 = 300;
/// Fingers to compare with.
const MIN_OTHER_FINGERS: usize = 4;
/// The first step of the heat on Statistics that counts as slower than usual.
const SLOW_FINGER: f64 = 1.15;
const SLOW_HAND: f64 = 1.1;
/// One finger is always slower on two keys in a row, for everybody. This is more than that.
const SLOW_PAIRS: f64 = 1.3;
/// A pair needs this many timed presses to be named.
const MIN_PAIR_SAMPLES: i64 = 10;
/// Measured uses of a symbol. The table on Statistics shows it from five, but it is no advice yet.
const MIN_WINDOWS: i64 = 20;
/// The same number of sessions that a minute of the fatigue curve needs (ADR-0017).
const MIN_LONG_SESSIONS: usize = 5;
const MIN_TIRED_PRESSES: i64 = 1000;
/// Points of accuracy.
const TIRED_DROP: f64 = 2.0;
/// A break after fewer minutes than this is no advice.
const FIRST_TIRED_MINUTE: i64 = 3;

/// Timed presses and their time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Timing {
    pub samples: i64,
    pub sum_us: i64,
}

impl Timing {
    pub fn add(&mut self, other: Timing) {
        self.samples += other.samples;
        self.sum_us += other.sum_us;
    }

    fn mean_ms(self) -> Option<f64> {
        (self.samples > 0).then(|| self.sum_us as f64 / self.samples as f64 / 1000.0)
    }
}

/// Two different letters in a row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PairTiming {
    pub pair: String,
    pub same_finger: bool,
    pub timing: Timing,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SymbolLoss {
    pub symbol: String,
    /// Uses with a measured window after them (ADR-0017).
    pub windows: i64,
    pub lost_ms: f64,
}

/// Judged presses in one minute of a session, counted from 0.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Minute {
    pub minute: i64,
    pub judged: i64,
    pub correct: i64,
}

/// What the projector counted in the period.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Facts {
    /// Letters only: symbols and digits are slower for everyone, and mostly on one finger.
    pub fingers: Vec<(Finger, Timing)>,
    pub pairs: Vec<PairTiming>,
    pub symbols: Vec<SymbolLoss>,
    /// The minutes of each session.
    pub sessions: Vec<Vec<Minute>>,
}

/// One tip. `presses` is the data that it is based on.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Tip {
    SlowFinger {
        finger: Finger,
        slower_ms: f64,
        presses: i64,
    },
    SlowHand {
        hand: Hand,
        slower_ms: f64,
        presses: i64,
    },
    SameFinger {
        /// The slowest pair with enough presses.
        pair: Option<String>,
        slower_ms: f64,
        presses: i64,
    },
    Recovery {
        symbol: String,
        lost_ms: f64,
        presses: i64,
    },
    Fatigue {
        /// Whole minutes of practice before the accuracy falls.
        minutes: i64,
        before: f64,
        after: f64,
        sessions: usize,
        presses: i64,
    },
}

/// The tip for the summary of a session. `turn` counts the sessions, so tips take turns when there
/// are several, and the same summary always shows the same one.
pub fn choose(facts: &Facts, turn: i64) -> Option<Tip> {
    let mut found = all(facts);
    let count = i64::try_from(found.len()).ok().filter(|count| *count > 0)?;
    let place = usize::try_from(turn.rem_euclid(count)).ok()?;
    Some(found.swap_remove(place))
}

fn all(facts: &Facts) -> Vec<Tip> {
    [
        slow_finger(facts),
        same_finger(facts),
        recovery(facts),
        slow_hand(facts),
        fatigue(facts),
    ]
    .into_iter()
    .flatten()
    .collect()
}

fn slow_finger(facts: &Facts) -> Option<Tip> {
    let mut measured: Vec<(Finger, i64, f64)> = facts
        .fingers
        .iter()
        .filter(|(_, timing)| timing.samples >= MIN_SAMPLES)
        .filter_map(|(finger, timing)| Some((*finger, timing.samples, timing.mean_ms()?)))
        .collect();
    measured.sort_by(|a, b| a.2.total_cmp(&b.2));
    let (finger, presses, ms) = measured.pop()?;
    if measured.len() < MIN_OTHER_FINGERS {
        return None;
    }
    // Sorted already. The median, so that one more slow finger does not hide this one.
    let middle = measured.len() / 2;
    let usual = if measured.len().is_multiple_of(2) {
        f64::midpoint(measured[middle - 1].2, measured[middle].2)
    } else {
        measured[middle].2
    };
    (ms >= usual * SLOW_FINGER).then_some(Tip::SlowFinger {
        finger,
        slower_ms: ms - usual,
        presses,
    })
}

fn slow_hand(facts: &Facts) -> Option<Tip> {
    let of = |hand: Hand| {
        let mut sum = Timing::default();
        for (finger, timing) in &facts.fingers {
            if finger.hand() == hand {
                sum.add(*timing);
            }
        }
        (sum.samples >= MIN_HAND_SAMPLES)
            .then(|| sum.mean_ms())
            .flatten()
            .map(|ms| (hand, sum.samples, ms))
    };
    let (left, right) = (of(Hand::Left)?, of(Hand::Right)?);
    let (slow, fast) = if left.2 > right.2 {
        (left, right)
    } else {
        (right, left)
    };
    (slow.2 >= fast.2 * SLOW_HAND).then_some(Tip::SlowHand {
        hand: slow.0,
        slower_ms: slow.2 - fast.2,
        presses: slow.1,
    })
}

fn same_finger(facts: &Facts) -> Option<Tip> {
    let sum = |same: bool| {
        let mut sum = Timing::default();
        for pair in facts.pairs.iter().filter(|pair| pair.same_finger == same) {
            sum.add(pair.timing);
        }
        (sum.samples >= MIN_SAMPLES)
            .then(|| sum.mean_ms())
            .flatten()
            .map(|ms| (sum.samples, ms))
    };
    let ((presses, ms), (_, others)) = (sum(true)?, sum(false)?);
    let slowest = facts
        .pairs
        .iter()
        .filter(|pair| pair.same_finger && pair.timing.samples >= MIN_PAIR_SAMPLES)
        .filter_map(|pair| Some((pair, pair.timing.mean_ms()?)))
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(pair, _)| pair.pair.clone());
    (ms >= others * SLOW_PAIRS).then_some(Tip::SameFinger {
        pair: slowest,
        slower_ms: ms - others,
        presses,
    })
}

/// A symbol is worth a tip when it costs more than one usual press.
fn recovery(facts: &Facts) -> Option<Tip> {
    let mut letters = Timing::default();
    for (_, timing) in &facts.fingers {
        letters.add(*timing);
    }
    let press_ms = letters.mean_ms()?;
    facts
        .symbols
        .iter()
        .filter(|symbol| symbol.windows >= MIN_WINDOWS && symbol.lost_ms >= press_ms)
        .max_by(|a, b| a.lost_ms.total_cmp(&b.lost_ms))
        .map(|symbol| Tip::Recovery {
            symbol: symbol.symbol.clone(),
            lost_ms: symbol.lost_ms,
            presses: symbol.windows,
        })
}

/// Compares the start and the rest of the same sessions. The curve of all sessions would compare
/// short ones with long ones, which are other texts on other days.
fn fatigue(facts: &Facts) -> Option<Tip> {
    let last = facts.sessions.iter().flatten().map(|m| m.minute).max()?;
    let accuracy = |(judged, correct): (i64, i64)| 100.0 * correct as f64 / judged as f64;
    let mut found: Option<(f64, Tip)> = None;
    for start in FIRST_TIRED_MINUTE..=last {
        let (mut before, mut after, mut sessions) = ((0, 0), (0, 0), 0);
        for minutes in &facts.sessions {
            let sum = |late: bool| {
                minutes
                    .iter()
                    .filter(|m| (m.minute >= start) == late)
                    .fold((0, 0), |sum, m| (sum.0 + m.judged, sum.1 + m.correct))
            };
            let (early, late) = (sum(false), sum(true));
            if early.0 > 0 && late.0 > 0 {
                sessions += 1;
                before = (before.0 + early.0, before.1 + early.1);
                after = (after.0 + late.0, after.1 + late.1);
            }
        }
        if sessions < MIN_LONG_SESSIONS || after.0 < MIN_TIRED_PRESSES {
            // Later starts have fewer sessions still.
            break;
        }
        let drop = accuracy(before) - accuracy(after);
        if drop >= TIRED_DROP && found.as_ref().is_none_or(|(best, _)| drop > *best) {
            found = Some((
                drop,
                Tip::Fatigue {
                    minutes: start,
                    before: accuracy(before),
                    after: accuracy(after),
                    sessions,
                    presses: before.0 + after.0,
                },
            ));
        }
    }
    found.map(|(_, tip)| tip)
}

#[cfg(test)]
mod tests {
    use super::*;

    const LETTER_FINGERS: [Finger; 8] = [
        Finger::LeftPinky,
        Finger::LeftRing,
        Finger::LeftMiddle,
        Finger::LeftIndex,
        Finger::RightIndex,
        Finger::RightMiddle,
        Finger::RightRing,
        Finger::RightPinky,
    ];

    fn timing(samples: i64, ms: i64) -> Timing {
        Timing {
            samples,
            sum_us: samples * ms * 1000,
        }
    }

    /// Eight fingers at 150 ms, with some changed.
    fn hands(changed: &[(Finger, i64, i64)]) -> Facts {
        let fingers = LETTER_FINGERS
            .iter()
            .map(|finger| {
                let own = changed.iter().find(|(other, _, _)| other == finger);
                (*finger, own.map_or(timing(200, 150), |c| timing(c.1, c.2)))
            })
            .collect();
        Facts {
            fingers,
            ..Facts::default()
        }
    }

    #[test]
    fn a_slow_finger_is_told_against_the_usual_one() {
        let facts = hands(&[(Finger::LeftRing, 412, 172), (Finger::RightPinky, 100, 160)]);
        assert_eq!(slow_finger(&facts), None, "within 15%");
        let facts = hands(&[(Finger::LeftRing, 412, 180), (Finger::RightPinky, 100, 175)]);
        assert_eq!(
            slow_finger(&facts),
            Some(Tip::SlowFinger {
                finger: Finger::LeftRing,
                slower_ms: 30.0,
                presses: 412
            })
        );
    }

    #[test]
    fn a_finger_with_few_presses_is_neither_slow_nor_a_measure() {
        assert_eq!(slow_finger(&hands(&[(Finger::LeftRing, 99, 400)])), None);
        let mut few = hands(&[(Finger::LeftRing, 200, 400)]);
        few.fingers.truncate(4);
        assert_eq!(slow_finger(&few), None, "three others are too few");
        assert_eq!(slow_finger(&Facts::default()), None);
    }

    #[test]
    fn a_slow_hand_needs_ten_percent() {
        let left = |ms| {
            hands(&[
                (Finger::LeftPinky, 200, ms),
                (Finger::LeftRing, 200, ms),
                (Finger::LeftMiddle, 200, ms),
                (Finger::LeftIndex, 200, ms),
            ])
        };
        assert_eq!(slow_hand(&left(164)), None);
        assert_eq!(
            slow_hand(&left(170)),
            Some(Tip::SlowHand {
                hand: Hand::Left,
                slower_ms: 20.0,
                presses: 800
            })
        );
        assert!(matches!(
            slow_hand(&left(120)),
            Some(Tip::SlowHand {
                hand: Hand::Right,
                ..
            })
        ));
    }

    fn pair(text: &str, same_finger: bool, samples: i64, ms: i64) -> PairTiming {
        PairTiming {
            pair: text.to_owned(),
            same_finger,
            timing: timing(samples, ms),
        }
    }

    #[test]
    fn pairs_of_one_finger_are_compared_with_the_other_pairs() {
        let facts = |ms| Facts {
            pairs: vec![
                pair("ed", true, 90, ms),
                pair("un", true, 60, 200),
                // Slower still, but typed too seldom to be named.
                pair("ce", true, 9, 400),
                pair("th", false, 500, 150),
            ],
            ..Facts::default()
        };
        assert_eq!(same_finger(&facts(150)), None);
        let Some(Tip::SameFinger {
            pair,
            presses,
            slower_ms,
        }) = same_finger(&facts(260))
        else {
            panic!("no tip");
        };
        assert_eq!((pair.as_deref(), presses), (Some("ed"), 159));
        assert!(slower_ms > 90.0);
    }

    #[test]
    fn a_symbol_must_cost_more_than_a_press() {
        let symbol = |symbol: &str, windows, lost_ms| SymbolLoss {
            symbol: symbol.to_owned(),
            windows,
            lost_ms,
        };
        let mut facts = hands(&[]);
        facts.symbols = vec![symbol(",", 300, 149.0), symbol("}", 19, 900.0)];
        assert_eq!(recovery(&facts), None);
        facts.symbols.push(symbol("{", 64, 410.0));
        facts.symbols.push(symbol("(", 80, 200.0));
        assert_eq!(
            recovery(&facts),
            Some(Tip::Recovery {
                symbol: "{".to_owned(),
                lost_ms: 410.0,
                presses: 64
            })
        );
    }

    /// A session of `length` minutes at 200 presses each, with fewer right ones from `tired` on.
    fn long(length: i64, tired: i64, correct: i64) -> Vec<Minute> {
        (0..length)
            .map(|minute| Minute {
                minute,
                judged: 200,
                correct: if minute >= tired { correct } else { 194 },
            })
            .collect()
    }

    #[test]
    fn fatigue_names_the_minute_where_the_accuracy_falls_most() {
        let facts = Facts {
            sessions: vec![long(12, 8, 184); 5],
            ..Facts::default()
        };
        let Some(Tip::Fatigue {
            minutes,
            before,
            after,
            sessions,
            ..
        }) = fatigue(&facts)
        else {
            panic!("no tip");
        };
        assert_eq!((minutes, sessions), (8, 5));
        assert!((before - 97.0).abs() < 1e-9 && (after - 92.0).abs() < 1e-9);
    }

    #[test]
    fn fatigue_compares_a_session_only_with_itself() {
        // Short sessions are clean and long ones are not, but none of them gets worse.
        let mut sessions = vec![long(3, 99, 0); 20];
        sessions.extend(vec![long(12, 0, 180); 5]);
        let facts = Facts {
            sessions,
            ..Facts::default()
        };
        assert_eq!(fatigue(&facts), None);
    }

    #[test]
    fn fatigue_needs_enough_long_sessions_and_a_real_drop() {
        let few = Facts {
            sessions: vec![long(12, 8, 180); 4],
            ..Facts::default()
        };
        assert_eq!(fatigue(&few), None);
        let small = Facts {
            sessions: vec![long(12, 8, 191); 5],
            ..Facts::default()
        };
        assert_eq!(fatigue(&small), None, "1.5 points");
    }

    #[test]
    fn several_tips_take_turns() {
        let mut facts = hands(&[(Finger::LeftRing, 412, 180)]);
        facts.sessions = vec![long(12, 8, 184); 5];
        let kinds: Vec<_> = (0..3).map(|turn| choose(&facts, turn)).collect();
        assert!(matches!(kinds[0], Some(Tip::SlowFinger { .. })));
        assert!(matches!(kinds[1], Some(Tip::Fatigue { .. })));
        assert_eq!(kinds[2], kinds[0]);
        assert_eq!(choose(&hands(&[]), 7), None);
    }
}
