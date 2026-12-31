//! Runs the experiments of `research/experiments/` on a journal, with the code of the app. It prints
//! totals only, and the journal is read and never written.
//!
//!   cargo run --release --example brain-bench -- <journal folder or exported ZIP> [learn]
//!
//! With `learn` it only runs the training of the app once on the whole journal, to time it.

use std::path::PathBuf;
use std::thread;
use std::time::Instant;

use keymind_lib::archive;
use keymind_lib::brain::LAYOUT;
use keymind_lib::brain::check::{
    CHECK_DAYS, Forecast, LEARN_DAYS, Loss, lead, learn, loss, typical_ms,
};
use keymind_lib::brain::student::{GROUPS, Group, PracticeDay, State, Student};
use keymind_lib::projector::Projector;
use keymind_lib::projector::history::practice_days;

type Failure = Box<dyn std::error::Error>;

fn main() -> Result<(), Failure> {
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
