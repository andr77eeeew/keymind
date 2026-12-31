//! Do the trees know better? The brain asks this after every training, and uses them only while the
//! answer is yes. See ADR-0030.
//!
//! The last days of practice are held back. Trees fitted to the days before them and the model of
//! ADR-0010 forecast the same transitions on the same days, and the errors are compared day by day.

use serde::Serialize;

use super::model::{Day, estimate};
use super::student::{GROUPS, PracticeDay, State, Student, mean_ms, pace};

/// Days of practice that are held back.
pub const CHECK_DAYS: usize = 14;
/// Days before them, to learn from.
pub const LEARN_DAYS: usize = 7;
/// The trees have to win by this many standard errors, so that luck alone rarely opens them.
const SURE: f64 = 2.0;

/// Where the forecast of a transition comes from.
#[derive(Debug, Clone, Copy)]
pub enum Forecast<'a> {
    /// The key alone, without the transition's own history.
    Key,
    /// The model of ADR-0010.
    Student,
    /// The trees alone.
    Trees(&'a Student),
    /// The model of ADR-0010 with the trees as its prior.
    StudentOnTrees(&'a Student),
}

/// Squared errors of one day, in ms², each transition weighted by its timed presses.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Loss {
    pub samples: f64,
    pub squares: f64,
    /// The part that comes from the scatter of single presses. No forecast can remove it.
    pub scatter: f64,
}

/// How far a forecast was off on `day`, with `state` as known before it. How fast the day was as a
/// whole is taken out: what to train depends on how transitions compare.
pub fn loss(state: &State, day: &PracticeDay, forecast: Forecast<'_>) -> Loss {
    let speeds = state.speeds(day.day);
    let found: Vec<(f64, &Day)> = day
        .pairs
        .iter()
        .filter(|(_, counts)| counts.samples > 0)
        .map(|(pair, counts)| {
            let trace = state.pair(*pair);
            let prior = match forecast {
                Forecast::Key | Forecast::Student => speeds.of(pair.1),
                Forecast::Trees(student) | Forecast::StudentOnTrees(student) => {
                    student.prior(*pair, &speeds, trace, day.day)
                }
            };
            let ms = match forecast {
                Forecast::Key | Forecast::Trees(_) => prior.ms,
                Forecast::Student | Forecast::StudentOnTrees(_) => {
                    estimate(trace, prior, day.day).ms
                }
            };
            (ms, counts)
        })
        .collect();
    let pace = pace(found.iter().copied());
    let mut loss = Loss::default();
    let (mut spread, mut known) = (0.0, 0.0);
    for (ms, counts) in &found {
        let n = counts.samples as f64;
        let mean = mean_ms(counts);
        loss.samples += n;
        loss.squares += n * (mean - pace * ms).powi(2);
        if n > 1.0 {
            let squares = counts.sum_sq_us as f64 / 1_000_000.0;
            spread += (squares - n * mean * mean).max(0.0) / (n - 1.0);
            known += 1.0;
        }
    }
    if known > 0.0 {
        loss.scatter = spread / known * found.len() as f64;
    }
    loss
}

/// How much one forecast is better than another, over the same days.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Lead {
    /// Mean squared error removed, in ms² for each press.
    pub mean: f64,
    /// Its standard error, from how the days differ.
    pub error: f64,
}

/// `None` for less than two days or no presses.
pub fn lead(own: &[Loss], other: &[Loss]) -> Option<Lead> {
    let gaps: Vec<f64> = own
        .iter()
        .zip(other)
        .map(|(own, other)| other.squares - own.squares)
        .collect();
    let presses: f64 = own.iter().map(|loss| loss.samples).sum();
    if gaps.len() < 2 || presses <= 0.0 {
        return None;
    }
    let days = gaps.len() as f64;
    let mean = gaps.iter().sum::<f64>() / days;
    let variance = gaps.iter().map(|gap| (gap - mean).powi(2)).sum::<f64>() / (days - 1.0);
    let per_press = days / presses;
    Some(Lead {
        mean: mean * per_press,
        error: (variance / days).sqrt() * per_press,
    })
}

/// The square root of the mean squared error, in ms.
pub fn typical_ms(losses: &[Loss]) -> f64 {
    let presses: f64 = losses.iter().map(|loss| loss.samples).sum();
    let squares: f64 = losses.iter().map(|loss| loss.squares).sum();
    if presses > 0.0 {
        (squares / presses).sqrt()
    } else {
        0.0
    }
}

/// What the check found, for the Brain screen.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Check {
    /// The trees forecast better, so the brain may use them.
    pub passed: bool,
    /// Days of practice so far, and how many the check needs.
    pub days: usize,
    pub needed_days: usize,
    /// The typical error of each on the days held back. `None` before there are enough.
    pub student_ms: Option<f64>,
    pub trees_ms: Option<f64>,
}

/// The outcome of a training.
#[derive(Debug, Clone, PartialEq)]
pub struct Learned {
    /// Fitted to every day. `None` unless the check passed.
    pub student: Option<Student>,
    pub check: Check,
}

/// Checks the trees on the last days, and fits them to everything when they passed.
pub fn learn(days: &[PracticeDay]) -> Learned {
    let mut check = Check {
        passed: false,
        days: days.len(),
        needed_days: CHECK_DAYS + LEARN_DAYS,
        student_ms: None,
        trees_ms: None,
    };
    let Some((before, held)) = days
        .len()
        .checked_sub(CHECK_DAYS)
        .filter(|learn| *learn >= LEARN_DAYS)
        .map(|learn| days.split_at(learn))
    else {
        return Learned {
            student: None,
            check,
        };
    };
    if let Some(trial) = Student::train(before, &GROUPS) {
        let mut state = State::default();
        before.iter().for_each(|day| state.push(day));
        let (mut plain, mut trees) = (Vec::new(), Vec::new());
        for day in held {
            plain.push(loss(&state, day, Forecast::Student));
            trees.push(loss(&state, day, Forecast::StudentOnTrees(&trial)));
            state.push(day);
        }
        check.student_ms = Some(typical_ms(&plain));
        check.trees_ms = Some(typical_ms(&trees));
        check.passed = lead(&trees, &plain).is_some_and(|lead| lead.mean > SURE * lead.error);
    }
    Learned {
        student: check
            .passed
            .then(|| Student::train(days, &GROUPS))
            .flatten(),
        check,
    }
}

#[cfg(test)]
mod tests {
    use super::super::student::typist;
    use super::*;

    #[test]
    fn trees_that_see_a_real_pattern_pass() {
        let days = typist::days(25, 1200, 11, typist::slow_finger);
        let learned = learn(&days);
        assert!(learned.check.passed, "{:?}", learned.check);
        assert!(learned.check.trees_ms < learned.check.student_ms);
        assert!(learned.student.is_some());
        assert_eq!(learned, learn(&days));
    }

    #[test]
    fn with_nothing_to_find_they_rarely_pass() {
        let opened = (0..20)
            .filter(|seed| learn(&typist::days(21, 400, *seed, |_| 200.0)).check.passed)
            .count();
        assert!(opened <= 2, "{opened} of 20");
    }

    #[test]
    fn too_few_days_are_not_checked() {
        let days = typist::days(20, 300, 1, typist::slow_finger);
        let learned = learn(&days);
        assert_eq!(learned.student, None);
        assert_eq!(
            learned.check,
            Check {
                passed: false,
                days: 20,
                needed_days: 21,
                student_ms: None,
                trees_ms: None,
            }
        );
    }

    #[test]
    fn a_lead_is_counted_for_each_press_with_its_error() {
        let of = |squares: f64| Loss {
            samples: 10.0,
            squares,
            scatter: 0.0,
        };
        let found = lead(&[of(10.0), of(30.0)], &[of(30.0), of(70.0)]).unwrap();
        // The gaps are 20 and 40 on ten presses each.
        assert!((found.mean - 3.0).abs() < 1e-12);
        assert!((found.error - 1.0).abs() < 1e-12);
        assert!(lead(&[of(1.0)], &[of(2.0)]).is_none());
    }
}
