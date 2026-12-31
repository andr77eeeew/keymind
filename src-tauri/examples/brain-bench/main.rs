//! Runs the experiments of `research/experiments/` with the code of the app. It prints totals only,
//! and a journal is read and never written.
//!
//!   cargo run --release --example brain-bench -- <journal folder or exported ZIP> [learn]
//!   cargo run --release --example brain-bench -- typists [first seed] [long]
//!
//! With `learn` it only runs the training of the app once on the whole journal, to time it. With
//! `typists` it needs no journal: experiment 0002 on made-up ones, others for another first seed, and
//! with `long` only whether ten looks find a winner where there is none.

mod typist;

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;
use std::time::Instant;

use keymind_lib::archive;
use keymind_lib::brain::LAYOUT;
use keymind_lib::brain::check::{
    CHECK_DAYS, Forecast, LEARN_DAYS, Loss, lead, learn, loss, typical_ms,
};
use keymind_lib::brain::compare::{LEAST_LEAD, SURE, compare};
use keymind_lib::brain::decide::Side;
use keymind_lib::brain::gram::Language;
use keymind_lib::brain::reward::{History, outcomes, plain_days};
use keymind_lib::brain::student::{GROUPS, Group, PracticeDay, State, Student};
use keymind_lib::generator::ContentStore;
use keymind_lib::generator::adaptive::POOL;
use keymind_lib::generator::markov::Chain;
use keymind_lib::projector::Projector;
use keymind_lib::projector::history::{self, practice_days};

use typist::{Learning, Player, Run, World};

type Failure = Box<dyn std::error::Error>;

fn main() -> Result<(), Failure> {
    if std::env::args().nth(1).as_deref() == Some("typists") {
        return typists();
    }
    let source: PathBuf = std::env::args()
        .nth(1)
        .ok_or("Usage: brain-bench <journal folder or exported ZIP>")?
        .into();
    let folder = tempfile::tempdir()?;
    let journal = if source.is_dir() {
        source
    } else {
        archive::open_journals(&source, &folder.path().join("unpacked"))?
    };
    let database = folder.path().join("bench.sqlite");
    let (mut projector, _) = Projector::open(&database, &journal, true)?;
    projector.catch_up(&mut |_| {})?;
    let days = practice_days(projector.connection(), LAYOUT)?;
    println!("{} days of practice", days.len());
    rewards(&projector)?;
    if std::env::args().nth(2).as_deref() == Some("learn") {
        evening(&days);
    } else if days.len() > LEARN_DAYS + 1 {
        priors(&days);
        for count in (LEARN_DAYS + CHECK_DAYS)..=days.len() {
            evening(&days[..count]);
        }
    }
    Ok(())
}

#[derive(Clone)]
enum Model {
    Key,
    Student,
    Trees(Vec<Group>),
    StudentOnTrees(Vec<Group>),
}

/// Experiment 0001: every day after the first ones is forecast from the days before it.
fn priors(days: &[PracticeDay]) {
    let mut models = vec![
        ("student of ADR-0010".to_owned(), Model::Student),
        ("key alone".to_owned(), Model::Key),
        ("trees alone".to_owned(), Model::Trees(GROUPS.to_vec())),
        (
            "student on trees".to_owned(),
            Model::StudentOnTrees(GROUPS.to_vec()),
        ),
    ];
    for left_out in GROUPS {
        let rest = GROUPS.into_iter().filter(|group| *group != left_out);
        models.push((
            format!("  without {left_out:?}"),
            Model::StudentOnTrees(rest.collect()),
        ));
    }
    let losses: Vec<Vec<Loss>> = thread::scope(|scope| {
        let running: Vec<_> = models
            .iter()
            .map(|(_, model)| scope.spawn(|| rolling(days, model)))
            .collect();
        running
            .into_iter()
            .map(|run| run.join().unwrap_or_default())
            .collect()
    });
    let scatter: f64 = losses[0].iter().map(|loss| loss.scatter).sum();
    let presses: f64 = losses[0].iter().map(|loss| loss.samples).sum();
    println!(
        "scatter of single presses {:.1} ms",
        (scatter / presses).sqrt()
    );
    for ((name, _), own) in models.iter().zip(&losses) {
        let lead = lead(own, &losses[0]);
        println!(
            "{name:<22} {:6.2} ms, better by {:+7.1} ± {:5.1} ms²",
            typical_ms(own),
            lead.map_or(0.0, |lead| lead.mean),
            lead.map_or(0.0, |lead| lead.error),
        );
    }
}

fn rolling(days: &[PracticeDay], model: &Model) -> Vec<Loss> {
    let mut state = State::default();
    let mut losses = Vec::new();
    for (index, day) in days.iter().enumerate() {
        if index >= LEARN_DAYS {
            let trained = match model {
                Model::Trees(groups) | Model::StudentOnTrees(groups) => {
                    Student::train(&days[..index], groups)
                }
                _ => None,
            };
            let forecast = match (model, &trained) {
                (Model::Key, _) => Forecast::Key,
                (Model::Trees(_), Some(student)) => Forecast::Trees(student),
                (Model::StudentOnTrees(_), Some(student)) => Forecast::StudentOnTrees(student),
                _ => Forecast::Student,
            };
            losses.push(loss(&state, day, forecast));
        }
        state.push(day);
    }
    losses
}

/// What the check of the app says after `days`, and how long the whole training takes.
fn evening(days: &[PracticeDay]) {
    let started = Instant::now();
    let check = learn(days).check;
    println!(
        "after {} days: {} with {:.2} ms against {:.2} ms, {} ms to learn",
        days.len(),
        if check.passed { "trees" } else { "no trees" },
        check.trees_ms.unwrap_or_default(),
        check.student_ms.unwrap_or_default(),
        started.elapsed().as_millis(),
    );
}

/// Experiment 0002, the part with a real journal: how much a reward scatters.
fn rewards(projector: &Projector) -> Result<(), Failure> {
    let typed = history::typed(projector.connection(), LAYOUT)?;
    let standing = history::standing(projector.connection(), LAYOUT)?;
    let content = ContentStore::new(Path::new(env!("CARGO_MANIFEST_DIR")).join("../content"));
    let words = content.words()?;
    let language = Language::new(&words[..words.len().min(POOL)]);
    let today = typed.days.last().map_or(0, |day| day.day + 1);
    let practised = standing.trained.len();
    let history = History {
        days: plain_days(typed.days, &typed.practice, &typed.factors),
        sessions: standing.trained,
    };
    let started = Instant::now();
    let (mut found, _) = outcomes(&history, &language, None, today);
    let ms = started.elapsed().as_millis();
    // All of them, though chance decided none of the old ones.
    found.iter_mut().for_each(|outcome| outcome.compared = true);
    let all = compare(&found);
    let gain = all.heuristic;
    // Standard errors shrink with the root of the number of sessions.
    let scatter = gain.error * (gain.sessions as f64).sqrt();
    let needed = |lead: f64| 2.0 * (SURE * scatter / (lead - LEAST_LEAD)).powi(2);
    println!(
        "{} adaptive sessions, {practised} practised their target, {} have a reward ({ms} ms)",
        standing.sessions, gain.sessions,
    );
    println!(
        "mean reward {}, scatter {:.1}% a session, so a lead of 3% needs {:.0} a side and 5% {:.0}",
        percent((gain.mean, gain.error)),
        100.0 * scatter,
        needed(0.03),
        needed(0.05),
    );
    Ok(())
}

/// Experiment 0002, the part with made-up typists.
fn typists() -> Result<(), Failure> {
    let content = ContentStore::new(Path::new(env!("CARGO_MANIFEST_DIR")).join("../content"));
    let words: Vec<String> = content.words()?.iter().take(POOL).cloned().collect();
    let world = World {
        language: Language::new(&words),
        chain: Chain::train(&words),
        order: content.letter_order()?.to_vec(),
        words,
    };
    let cores = thread::available_parallelism().map_or(4, |n| n.get().saturating_sub(2).max(1));
    let first: u64 = match std::env::args().nth(2) {
        Some(seed) => seed.parse()?,
        None => 0,
    };
    let runs = |count: u64, days: i32, learning: Learning, player: Player| -> Vec<Run> {
        let next = AtomicU64::new(0);
        let found = Mutex::new(Vec::new());
        thread::scope(|scope| {
            for _ in 0..cores {
                scope.spawn(|| {
                    loop {
                        let seed = next.fetch_add(1, Ordering::Relaxed);
                        if seed >= count {
                            break;
                        }
                        let run = typist::run(&world, days, learning, player, first + seed);
                        if let Ok(mut found) = found.lock() {
                            found.push(run);
                        }
                    }
                });
            }
        });
        found.into_inner().unwrap_or_default()
    };

    if std::env::args().nth(3).as_deref() == Some("long") {
        for (name, learning) in [
            ("no gain", Learning::Nothing),
            ("the same gain", Learning::Same),
        ] {
            let found = runs(100, 308, learning, Player::Both);
            let ahead = spread(
                found
                    .iter()
                    .map(|run| run.comparison.ml.mean - run.comparison.heuristic.mean),
            );
            let of = |side: fn(&Run) -> f64| percent(spread(found.iter().map(side)));
            println!(
                "{name}, all ten looks: ML {}, heuristic {}, ahead by {}",
                of(|run| run.comparison.ml.mean),
                of(|run| run.comparison.heuristic.mean),
                percent(ahead)
            );
            let won = |side| {
                found
                    .iter()
                    .filter(|run| run.winners.contains(&side))
                    .count()
            };
            println!(
                "   a winner at some look: ML in {}, the heuristic in {}, of {}",
                won(Side::Ml),
                won(Side::Heuristic),
                found.len()
            );
        }
        return Ok(());
    }
    let still = runs(60, 120, Learning::Nothing, Player::HeuristicTwice);
    let with = spread(
        still
            .iter()
            .map(|run| mean(run.outcomes.iter().map(|o| o.reward))),
    );
    let pull = mean(still.iter().map(|run| run.untrained.letters.mean[1]));
    println!(
        "1. nothing is learned: mean reward {} (pull {pull:.2})",
        percent(with)
    );

    let equal = runs(200, 308, Learning::Same, Player::HeuristicTwice);
    let wrong = equal.iter().filter(|run| !run.winners.is_empty()).count();
    println!(
        "2. equal sides: a false winner in {wrong} of {}",
        equal.len()
    );
    let own = spread(
        equal
            .iter()
            .map(|run| mean(run.outcomes.iter().map(|o| o.reward))),
    );
    println!("   2% is learned, measured {}", percent(own));

    for (name, learning) in [
        ("3. uneven gains", Learning::Uneven),
        ("4. the same gain", Learning::Same),
        ("5. no gain", Learning::Nothing),
    ] {
        let both = runs(100, 120, learning, Player::Both);
        for side in [Side::Ml, Side::Heuristic] {
            let truth = spread(
                both.iter()
                    .map(|r| r.truth.get(&side).copied().unwrap_or(0.0)),
            );
            let seen = spread(both.iter().map(|r| match side {
                Side::Ml => r.comparison.ml.mean,
                Side::Heuristic => r.comparison.heuristic.mean,
            }));
            println!(
                "{name}: {} true {} measured {}",
                side.name(),
                percent(truth),
                percent(seen)
            );
        }
        let won = |side| both.iter().filter(|r| r.winners.contains(&side)).count();
        println!(
            "   a verdict within 120 days for ML in {}, for the heuristic in {}, of {}",
            won(Side::Ml),
            won(Side::Heuristic),
            both.len()
        );
    }
    Ok(())
}

fn mean(values: impl Iterator<Item = f64>) -> f64 {
    let (sum, count) = values.fold((0.0, 0.0), |(sum, count), value| (sum + value, count + 1.0));
    if count > 0.0 { sum / count } else { 0.0 }
}

/// The mean over runs and its standard error.
fn spread(values: impl Iterator<Item = f64>) -> (f64, f64) {
    let values: Vec<f64> = values.collect();
    let center = mean(values.iter().copied());
    let variance = mean(values.iter().map(|value| (value - center).powi(2)));
    (center, (variance / values.len().max(2) as f64).sqrt())
}

fn percent((mean, error): (f64, f64)) -> String {
    format!("{:+.2}% ± {:.2}", 100.0 * mean, 100.0 * error)
}
