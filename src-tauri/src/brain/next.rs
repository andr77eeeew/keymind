//! Who chooses the next adaptive session, and what it trains. The Brain screen and the session ask
//! the same function, so they always agree. See ADR-0031.

use std::collections::BTreeMap;

use super::check::{Check, Learned, learn};
use super::compare::{Comparison, Week, compare, weeks};
use super::decide::{Bandit, Side, Started, fit, pick, seed_after, turn};
use super::gram::{Gram, Language};
use super::heuristic::{Choice, Knowledge, choose};
use super::reward::{History, Trained, WINDOW_DAYS, last_focus, outcomes, plain_days};
use super::student::{PracticeDay, State, Student};

/// What the settings allow.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BrainPolicies {
    pub ml: bool,
    pub compare: bool,
    pub gradual: bool,
}

/// The adaptive sessions so far. Read again for every choice: a session that has just ended must not
/// be chosen twice, even if the training after it is not over.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Standing {
    /// Those that practised their target, in order of the day.
    pub trained: Vec<Trained>,
    /// Compared sessions of each side, however short.
    pub started: Started,
    /// All adaptive sessions, and the last of them.
    pub sessions: u32,
    pub last_sid: String,
}

/// Everything typed, as the model learns from it.
#[derive(Debug, Clone, Default)]
pub struct Typed {
    pub days: Vec<PracticeDay>,
    /// The adaptive part of the days, and how much slower that text was expected to be (ADR-0029).
    pub practice: Vec<PracticeDay>,
    pub factors: BTreeMap<i32, f64>,
}

/// What a training gives: the trees, what is worth training, and how the two sides compare.
#[derive(Debug)]
pub struct Model {
    /// Fitted to every day. `None` unless the check passed.
    student: Option<Student>,
    pub check: Check,
    pub comparison: Comparison,
    /// The comparison week by week, for the chart.
    pub weeks: Vec<Week>,
    /// Compared sessions whose seven days are not over.
    pub waiting: usize,
    bandit: Bandit,
    /// The histories of keys and transitions without the slowness of practice text.
    plain: State,
}

impl Model {
    pub fn train(typed: Typed, trained: Vec<Trained>, language: &Language, today: i32) -> Self {
        let Learned { student, check } = learn(&typed.days);
        let history = History {
            days: plain_days(typed.days, &typed.practice, &typed.factors),
            sessions: trained,
        };
        let (outcomes, _) = outcomes(&history, language, student.as_ref(), today);
        let waiting = history
            .sessions
            .iter()
            .filter(|s| s.compared && s.day + WINDOW_DAYS >= today)
            .count();
        let mut plain = State::default();
        history.days.iter().for_each(|day| plain.push(day));
        Self {
            student,
            check,
            comparison: compare(&outcomes),
            weeks: weeks(&outcomes),
            waiting,
            bandit: fit(&outcomes),
            plain,
        }
    }
}

/// The next session. Without a model that passed its check, or with ML switched off, the heuristic
/// chooses and the session is not compared with anything.
pub fn next_choice(
    order: &[char],
    knowledge: &Knowledge,
    model: Option<&Model>,
    language: &Language,
    standing: &Standing,
    policies: BrainPolicies,
    today: i32,
) -> Choice {
    let choice = choose(order, knowledge, today, policies.gradual);
    let Some(model) = model.filter(|model| policies.ml && model.check.passed) else {
        return choice;
    };
    let winner = model.comparison.winner;
    let side = if policies.compare {
        turn(standing.started, winner)
    } else {
        winner.unwrap_or(Side::Ml)
    };
    let compared = |choice| Choice {
        compare: policies.compare,
        ..choice
    };
    if side == Side::Heuristic {
        return compared(choice);
    }
    let focused: BTreeMap<Gram, i32> = last_focus(&standing.trained);
    let picked = pick(
        &choice.letters.open,
        &model.plain,
        &model.plain.speeds(today),
        language,
        model.student.as_ref(),
        &focused,
        &model.bandit,
        !choice.review.is_empty(),
        today,
        seed_after(standing.sessions, &standing.last_sid),
    );
    match picked {
        Some(pick) => compared(choice.retarget(pick, knowledge, today)),
        None => choice,
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::super::student::typist;
    use super::*;
    use crate::generator::ContentStore;
    use crate::generator::adaptive::{POOL, USUAL_SHARES};

    const ON: BrainPolicies = BrainPolicies {
        ml: true,
        compare: true,
        gradual: false,
    };

    fn words() -> Vec<String> {
        let content = Path::new(env!("CARGO_MANIFEST_DIR")).join("../content");
        let words = ContentStore::new(content).words().unwrap();
        words.iter().take(POOL).cloned().collect()
    }

    fn order() -> Vec<char> {
        "etaoinshrdlucmfwypvbgkjqxz".chars().collect()
    }

    fn knowledge(days: &[PracticeDay]) -> Knowledge {
        let mut state = State::default();
        days.iter().for_each(|day| state.push(day));
        let mut found = Knowledge::default();
        for a in 'a'..='z' {
            found.keys.extend(state.key(a).map(|trace| (a, *trace)));
            for b in 'a'..='z' {
                let trace = state.pair((a, b));
                found.pairs.extend(trace.map(|trace| ((a, b), *trace)));
            }
        }
        found
    }

    fn model(days: &[PracticeDay], language: &Language) -> Model {
        let typed = Typed {
            days: days.to_vec(),
            ..Typed::default()
        };
        Model::train(typed, Vec::new(), language, days.len() as i32)
    }

    #[test]
    fn ml_waits_for_its_check_and_its_switch() {
        let language = Language::new(&words());
        let days = typist::days(40, 4000, 3, typist::slow_finger);
        let (known, trained) = (knowledge(&days), model(&days, &language));
        assert!(trained.check.passed);
        let standing = Standing::default();
        let choose = |model, policies| {
            next_choice(&order(), &known, model, &language, &standing, policies, 40)
        };
        let alone = BrainPolicies {
            compare: false,
            ..ON
        };
        let ml = choose(Some(&trained), alone);
        assert_eq!((ml.brain, ml.compare), (Side::Ml, false));
        assert!(!ml.why.is_empty());

        let plain = super::choose(&order(), &known, 40, false);
        assert_eq!(choose(None, ON), plain);
        assert_eq!(
            choose(Some(&trained), BrainPolicies { ml: false, ..ON }),
            plain
        );
        let early = model(&days[..10], &language);
        assert!(!early.check.passed);
        assert_eq!(choose(Some(&early), ON), plain);
    }

    #[test]
    fn a_session_waits_until_its_seven_days_are_over() {
        let session = |day, compared| Trained {
            sid: format!("{day}"),
            day,
            target: Gram::Letter('e'),
            shares: USUAL_SHARES,
            side: Side::Ml,
            compared,
        };
        let sessions = vec![
            session(32, true),
            session(33, true),
            session(40, true),
            session(40, false),
        ];
        let language = Language::new(&words());
        let model = Model::train(Typed::default(), sessions, &language, 40);
        assert_eq!(model.waiting, 2);
    }

    #[test]
    fn the_sides_take_turns_and_the_same_history_gives_the_same_session() {
        let language = Language::new(&words());
        let days = typist::days(40, 4000, 3, typist::slow_finger);
        let (known, mut trained) = (knowledge(&days), model(&days, &language));
        let mut standing = Standing::default();
        let choose = |model: &Model, standing: &Standing, policies| {
            let of = || {
                next_choice(
                    &order(),
                    &known,
                    Some(model),
                    &language,
                    standing,
                    policies,
                    40,
                )
            };
            assert_eq!(of(), of());
            of()
        };
        let mut focuses = std::collections::BTreeSet::new();
        for session in 0..40 {
            let choice = choose(&trained, &standing, ON);
            assert!(choice.compare);
            match choice.brain {
                Side::Ml => {
                    standing.started.ml += 1;
                    focuses.insert(choice.focus);
                }
                Side::Heuristic => standing.started.heuristic += 1,
            }
            standing.sessions += 1;
            standing.last_sid = format!("s{session}");
        }
        assert_eq!((standing.started.ml, standing.started.heuristic), (20, 20));
        // Without rewards it is not sure of anything, so it tries.
        assert!(focuses.len() > 5, "{focuses:?}");

        // With the comparison off the last verdict stands.
        trained.comparison.winner = Some(Side::Heuristic);
        let alone = BrainPolicies {
            compare: false,
            ..ON
        };
        assert_eq!(choose(&trained, &standing, alone).brain, Side::Heuristic);
    }
}
