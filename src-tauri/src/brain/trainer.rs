//! Fits the trees in the background after each session (ADR-0030).
//!
//! The model lives in memory only. It follows from the tables alone and takes less than a second, so a
//! file would save little and could disagree with the journal. Until it is ready the brain works as
//! without it.

use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use super::LAYOUT;
use super::check::{Learned, learn};
use super::student::PracticeDay;
use crate::projector::ProjectorService;
use crate::projector::history::practice_days;

/// A session that sends no keys for this long is paused or gone, and no longer holds training back.
const QUIET: Duration = Duration::from_secs(120);
const LOOK_AGAIN: Duration = Duration::from_secs(5);

#[derive(Debug, Default)]
struct Work {
    asked: bool,
    /// The last keys of a running session.
    typing: Option<Instant>,
}

struct Shared {
    projector: ProjectorService,
    work: Mutex<Work>,
    changed: Condvar,
    learned: Mutex<Option<Arc<Learned>>>,
}

/// Nothing that these locks guard can be left half done, so a panic elsewhere does not matter.
fn open<T>(lock: &Mutex<T>) -> MutexGuard<'_, T> {
    lock.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A cheap handle to the thread.
#[derive(Clone)]
pub struct Trainer {
    shared: Arc<Shared>,
}

impl Trainer {
    /// Starts the thread and the first training.
    pub fn start(projector: ProjectorService) -> std::io::Result<Self> {
        let shared = Arc::new(Shared {
            projector,
            work: Mutex::new(Work {
                asked: true,
                typing: None,
            }),
            changed: Condvar::new(),
            learned: Mutex::default(),
        });
        let thread_shared = shared.clone();
        thread::Builder::new()
            .name("trainer".to_owned())
            .spawn(move || {
                give_way();
                let mut last = None;
                loop {
                    thread_shared.wait_for_work();
                    thread_shared.train(&mut last);
                }
            })?;
        Ok(Self { shared })
    }

    /// The latest training. `None` until the first one is over.
    pub fn learned(&self) -> Option<Arc<Learned>> {
        open(&self.shared.learned).clone()
    }

    /// Keys of a session arrived. Training waits until it ends.
    pub fn typing(&self) {
        open(&self.shared.work).typing = Some(Instant::now());
    }

    pub fn session_ended(&self) {
        let mut work = open(&self.shared.work);
        work.typing = None;
        work.asked = true;
        drop(work);
        self.shared.changed.notify_all();
    }
}

/// Lets every other thread go first, for the case that a session starts during a training.
fn give_way() {
    use windows_sys::Win32::System::Threading::{
        GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_LOWEST,
    };
    // SAFETY: the handle of the current thread is always valid and needs no closing. A failure leaves
    // the usual priority, which only costs a little smoothness.
    unsafe {
        SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_LOWEST);
    }
}

impl Shared {
    /// Blocks until there is something to do and nobody types.
    fn wait_for_work(&self) {
        let mut work = open(&self.work);
        loop {
            let typing = work.typing.is_some_and(|last| last.elapsed() < QUIET);
            if work.asked && !typing {
                work.asked = false;
                return;
            }
            work = if work.asked {
                self.changed
                    .wait_timeout(work, LOOK_AGAIN)
                    .unwrap_or_else(PoisonError::into_inner)
                    .0
            } else {
                self.changed
                    .wait(work)
                    .unwrap_or_else(PoisonError::into_inner)
            };
        }
    }

    /// `last` tells what the model in use was fitted to, so nothing is learned twice.
    fn train(&self, last: &mut Option<Extent>) {
        // The tables may be behind the session that just ended.
        if !self.projector.catch_up_now() {
            return;
        }
        // When the read fails, the model of the last session is still good.
        let Ok(days) = self
            .projector
            .read(|connection| practice_days(connection, LAYOUT))
        else {
            return;
        };
        let extent = Extent::of(&days);
        if last.replace(extent) != Some(extent) {
            *open(&self.learned) = Some(Arc::new(learn(&days)));
        }
    }
}

/// How much was typed. The journal only grows, so the same amount is the same history.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Extent {
    days: usize,
    presses: i64,
    time_us: i64,
}

impl Extent {
    fn of(days: &[PracticeDay]) -> Self {
        let counts = || days.iter().flat_map(|day| &day.pairs).map(|(_, c)| c);
        Self {
            days: days.len(),
            presses: counts().map(|c| c.presses).sum(),
            time_us: counts().map(|c| c.sum_us).sum(),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use super::*;

    const LONG: Duration = Duration::from_secs(20);

    fn service(root: &Path) -> ProjectorService {
        ProjectorService::start(&root.join("d.sqlite"), &root.join("journal"), |_| {}).unwrap()
    }

    fn write(root: &Path, day: &str) {
        let golden = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden/adaptive/dev-a");
        let folder = root.join("journal/dev-a");
        fs::create_dir_all(&folder).unwrap();
        let file = format!("{day}.jsonl");
        fs::copy(golden.join(&file), folder.join(&file)).unwrap();
    }

    fn until(trainer: &Trainer, days: usize) -> bool {
        let end = Instant::now() + LONG;
        while Instant::now() < end {
            if trainer.learned().is_some_and(|l| l.check.days == days) {
                return true;
            }
            thread::sleep(Duration::from_millis(10));
        }
        false
    }

    #[test]
    fn it_learns_at_the_start_and_after_a_session_but_never_during_one() {
        let dir = tempfile::tempdir().unwrap();
        write(dir.path(), "2026-11-05");
        let trainer = Trainer::start(service(dir.path())).unwrap();
        assert!(until(&trainer, 1));

        write(dir.path(), "2026-11-07");
        open(&trainer.shared.work).asked = true;
        trainer.typing();
        trainer.shared.changed.notify_all();
        thread::sleep(Duration::from_millis(200));
        assert_eq!(trainer.learned().unwrap().check.days, 1);

        trainer.session_ended();
        assert!(until(&trainer, 2));
        // Too few days to use the trees.
        assert!(!trainer.learned().unwrap().check.passed);
    }

    #[test]
    fn a_session_that_added_nothing_to_learn_from_changes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        write(dir.path(), "2026-11-05");
        let trainer = Trainer::start(service(dir.path())).unwrap();
        assert!(until(&trainer, 1));
        let first = trainer.learned().unwrap();
        trainer.session_ended();
        thread::sleep(Duration::from_millis(300));
        assert!(Arc::ptr_eq(&first, &trainer.learned().unwrap()));
    }
}
