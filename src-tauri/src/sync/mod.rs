//! Sync of journals (ADR-0026). The journal is written where it always was. This copies it to a shared
//! folder and takes the journals of other computers from there, in the background and never while the
//! user types, so a slow drive cannot be felt.

pub mod mirror;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use serde::Serialize;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;
use uuid::Uuid;

use crate::journal::JournalService;
use crate::projector::ProjectorService;
use crate::shell::local;
use crate::storage::{AppPaths, Device};
use mirror::{Exchange, Exchanged, MirrorError};

/// How often to look for news from other computers when nothing happens here.
const EVERY: Duration = Duration::from_secs(15 * 60);
/// A session that sends no keys for this long no longer holds the sync back. It may be paused, or its
/// window may be gone.
const QUIET: Duration = Duration::from_secs(120);
const LOOK_AGAIN: Duration = Duration::from_secs(5);

/// What Settings shows.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct SyncState {
    pub on: bool,
    /// The folder that journals go to. Kept while sync is off, so it can be turned on again.
    pub folder: Option<String>,
    pub running: bool,
    /// The last exchange without an error, in RFC 3339.
    pub synced_at: Option<String>,
    /// This computer and the others in the folder. `None` before the first exchange since the start.
    pub computers: Option<usize>,
    /// Files of other computers that do not match the copies here.
    pub diverged: usize,
    pub error: Option<String>,
}

#[derive(Debug, thiserror::Error)]
pub enum SyncError {
    #[error(transparent)]
    Mirror(#[from] MirrorError),
    #[error("Could not remember the folder: {0}")]
    Remember(std::io::Error),
}

#[derive(Debug, Default)]
struct Work {
    /// Exchanges asked for and finished, as counters, so that one asked for during another is not lost.
    asked: u64,
    done: u64,
    started: Option<Instant>,
    /// The last keys of a running session.
    typing: Option<Instant>,
    /// The app ends, so nothing waits for the user any more.
    closing: bool,
}

type Notify = dyn Fn(&SyncState) + Send + Sync;

struct Shared {
    /// The folder of the app's own data, which journals must not be synced into.
    data: PathBuf,
    journal_root: PathBuf,
    this_computer: PathBuf,
    device: Device,
    journal: JournalService,
    projector: ProjectorService,
    work: Mutex<Work>,
    changed: Condvar,
    state: Mutex<SyncState>,
    notify: Box<Notify>,
}

/// Nothing that these locks guard can be left half done, so a panic elsewhere does not matter.
fn open<T>(lock: &Mutex<T>) -> MutexGuard<'_, T> {
    lock.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A cheap handle to the thread.
#[derive(Clone)]
pub struct SyncService {
    shared: Arc<Shared>,
}

impl SyncService {
    /// Starts the thread and the first exchange. `notify` runs on that thread and must not block.
    pub fn start(
        data: &Path,
        paths: &AppPaths,
        journal: JournalService,
        projector: ProjectorService,
        notify: impl Fn(&SyncState) + Send + Sync + 'static,
    ) -> std::io::Result<Self> {
        let computer = local::load(&paths.this_computer);
        let shared = Arc::new(Shared {
            data: data.to_path_buf(),
            journal_root: paths.journal_root.clone(),
            this_computer: paths.this_computer.clone(),
            device: paths.device.clone(),
            journal,
            projector,
            work: Mutex::default(),
            changed: Condvar::new(),
            state: Mutex::new(SyncState {
                on: computer.sync,
                folder: computer.sync_folder,
                synced_at: computer.synced_at,
                ..SyncState::default()
            }),
            notify: Box::new(notify),
        });
        let service = Self {
            shared: shared.clone(),
        };
        service.request();
        thread::Builder::new()
            .name("sync".to_owned())
            .spawn(move || {
                loop {
                    let asked = shared.wait_for_work();
                    shared.run();
                    open(&shared.work).done = asked;
                    shared.changed.notify_all();
                }
            })?;
        Ok(service)
    }

    pub fn state(&self) -> SyncState {
        open(&self.shared.state).clone()
    }

    /// Asks for an exchange. Returns at once, and does nothing while sync is off.
    pub fn request(&self) {
        if open(&self.shared.state).on {
            open(&self.shared.work).asked += 1;
            self.shared.changed.notify_all();
        }
    }

    /// Asks for one when the last was some time ago.
    pub fn tick(&self) {
        let due = open(&self.shared.work)
            .started
            .is_none_or(|started| started.elapsed() >= EVERY);
        if due {
            self.request();
        }
    }

    /// Keys of a session arrived. Exchanges wait until it ends.
    pub fn typing(&self) {
        open(&self.shared.work).typing = Some(Instant::now());
    }

    pub fn session_ended(&self) {
        open(&self.shared.work).typing = None;
        self.request();
    }

    /// Syncs with a folder the user chose.
    pub fn choose(&self, chosen: &Path) -> Result<SyncState, SyncError> {
        let folder = mirror::prepare(chosen, &self.shared.data)?;
        let folder = folder.display().to_string();
        self.remember(true, Some(folder))
    }

    /// Turns sync off, or on again with the folder it had.
    pub fn set_on(&self, on: bool) -> Result<SyncState, SyncError> {
        let folder = open(&self.shared.state).folder.clone();
        self.remember(on && folder.is_some(), folder)
    }

    fn remember(&self, on: bool, folder: Option<String>) -> Result<SyncState, SyncError> {
        let mut state = open(&self.shared.state).clone();
        if state.folder != folder {
            state = SyncState::default();
        }
        local::update(&self.shared.this_computer, |computer| {
            computer.sync = on;
            computer.sync_folder.clone_from(&folder);
            computer.synced_at.clone_from(&state.synced_at);
        })
        .map_err(SyncError::Remember)?;
        state.on = on;
        state.folder = folder;
        state.error = None;
        self.shared.set_state(state);
        self.request();
        Ok(self.state())
    }

    /// Waits for the exchanges that were asked for, so the last session leaves this computer before
    /// the app does.
    pub fn finish(&self, limit: Duration) {
        let mut work = open(&self.shared.work);
        work.closing = true;
        self.shared.changed.notify_all();
        let until = Instant::now() + limit;
        while work.done < work.asked {
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return;
            }
            work = self
                .shared
                .changed
                .wait_timeout(work, left)
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
    }
}

impl Shared {
    /// Blocks until there is something to do and nobody types. Returns what the next exchange answers.
    fn wait_for_work(&self) -> u64 {
        let mut work = open(&self.work);
        loop {
            let typing = work.typing.is_some_and(|last| last.elapsed() < QUIET);
            let waiting = work.asked > work.done;
            if waiting && (!typing || work.closing) {
                work.started = Some(Instant::now());
                return work.asked;
            }
            work = if waiting {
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

    fn set_state(&self, next: SyncState) {
        let mut state = open(&self.state);
        if *state != next {
            state.clone_from(&next);
            drop(state);
            (self.notify)(&next);
        }
    }

    fn run(&self) {
        let before = open(&self.state).clone();
        let Some(folder) = before.folder.clone().filter(|_| before.on) else {
            return;
        };
        self.set_state(SyncState {
            running: true,
            ..before
        });
        let result = self.exchange(Path::new(&folder));
        let mut state = open(&self.state).clone();
        state.running = false;
        // The user may have chosen another folder meanwhile, and this says nothing about that one.
        if state.folder.as_ref() == Some(&folder) {
            match result {
                Ok(done) => {
                    state.computers = Some(done.computers);
                    state.diverged = done.diverged;
                    state.error = done.failed.map(|cause| cause.to_string());
                    if state.error.is_none() {
                        state.synced_at = OffsetDateTime::now_utc().format(&Rfc3339).ok();
                        // It only tells the time after the next start.
                        let _ = local::update(&self.this_computer, |computer| {
                            computer.synced_at.clone_from(&state.synced_at);
                        });
                    }
                }
                Err(cause) => state.error = Some(cause.to_string()),
            }
        }
        self.set_state(state);
    }

    fn exchange(&self, folder: &Path) -> Result<Exchange, MirrorError> {
        let mut found = mirror::exchange(&self.journal_root, folder, &self.device.id())?;
        if matches!(found, Exchanged::SharedId) {
            self.take_new_id()?;
            found = mirror::exchange(&self.journal_root, folder, &self.device.id())?;
        }
        match found {
            Exchanged::Done(done) => {
                if done.pulled {
                    self.projector.request_catch_up();
                }
                Ok(done)
            }
            // A new random id cannot be taken as well.
            Exchanged::SharedId => Ok(Exchange::default()),
        }
    }

    /// The journal here moves to a folder of its own, whole, so both computers keep every line. What
    /// they have in common is then there twice, and the projector drops repeated lines by session and
    /// number.
    fn take_new_id(&self) -> Result<(), MirrorError> {
        let id = Uuid::new_v4().to_string();
        let to = self.journal_root.join(&id);
        let failed = |source| MirrorError::Io {
            path: to.clone(),
            source,
        };
        self.journal
            .move_to(to.clone())
            .map_err(|cause| failed(std::io::Error::other(cause)))?;
        self.device.replace(id).map_err(failed)?;
        // The old folder is gone, so the projector starts over.
        self.projector.request_catch_up();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use crate::journal::Event;
    use crate::journal::event::{EventBody, SettingsChanged};

    struct Computer {
        service: SyncService,
        journal: JournalService,
        paths: AppPaths,
    }

    fn computer(data: &Path) -> Computer {
        let paths = AppPaths::prepare(data).unwrap();
        let journal = JournalService::start(paths.journal()).unwrap();
        let projector =
            ProjectorService::start(&paths.database, &paths.journal_root, |_| {}).unwrap();
        let service = SyncService::start(data, &paths, journal.clone(), projector, |_| {}).unwrap();
        Computer {
            service,
            journal,
            paths,
        }
    }

    fn change(key: &str) -> Event {
        Event::new(EventBody::SettingsChanged(SettingsChanged {
            ts: "2026-12-31T10:00:00Z".to_owned(),
            key: key.to_owned(),
            old: serde_json::Value::Null,
            new: true.into(),
        }))
    }

    /// The changed keys in a journal folder, in order.
    fn keys(folder: &Path) -> Vec<String> {
        let mut found = Vec::new();
        crate::journal::read_dir(folder, &mut |event| {
            if let EventBody::SettingsChanged(change) = event.body {
                found.push(change.key);
            }
        })
        .unwrap();
        found
    }

    const LONG: Duration = Duration::from_secs(20);

    #[test]
    fn a_line_goes_from_one_computer_to_the_other() {
        let dir = tempfile::tempdir().unwrap();
        let shared = dir.path().join("shared");
        fs::create_dir(&shared).unwrap();
        let (a, b) = (
            computer(&dir.path().join("a")),
            computer(&dir.path().join("b")),
        );
        assert!(!a.service.state().on);
        a.journal.append(vec![change("tips")]).unwrap();
        a.service.choose(&shared).unwrap();
        a.service.finish(LONG);
        let state = a.service.state();
        assert_eq!((state.error, state.computers), (None, Some(1)));
        assert!(state.synced_at.is_some());

        b.service.choose(&shared).unwrap();
        b.service.finish(LONG);
        assert_eq!(
            keys(&b.paths.journal_root.join(a.paths.device.id())),
            ["tips"]
        );

        // Remembered for the next start, with the folder kept while it is off.
        b.service.set_on(false).unwrap();
        let computer = local::load(&b.paths.this_computer);
        assert!(!computer.sync && computer.sync_folder.is_some());
        assert!(b.service.set_on(true).unwrap().on);
    }

    #[test]
    fn a_copied_data_folder_gets_an_id_of_its_own_and_loses_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let shared = dir.path().join("shared");
        fs::create_dir(&shared).unwrap();
        let a = computer(&dir.path().join("a"));
        a.journal.append(vec![change("common")]).unwrap();
        // The copy, as if the user had moved the folder to another computer.
        let id = a.paths.device.id();
        let copy = dir.path().join("b/journal").join(&id);
        fs::create_dir_all(&copy).unwrap();
        fs::write(dir.path().join("b/device-id"), &id).unwrap();
        for entry in fs::read_dir(a.paths.journal()).unwrap() {
            let entry = entry.unwrap();
            fs::copy(entry.path(), copy.join(entry.file_name())).unwrap();
        }
        let b = computer(&dir.path().join("b"));
        assert_eq!(b.paths.device.id(), id);

        a.journal.append(vec![change("from a")]).unwrap();
        b.journal.append(vec![change("from the copy")]).unwrap();
        a.service.choose(&shared).unwrap();
        a.service.finish(LONG);
        b.service.choose(&shared).unwrap();
        b.service.finish(LONG);
        assert_eq!(b.service.state().error, None);
        let new = b.paths.device.id();
        assert_ne!(new, id);
        assert_eq!(keys(&b.paths.journal()), ["common", "from the copy"]);
        assert_eq!(keys(&b.paths.journal_root.join(&id)), ["common", "from a"]);
        // The writer follows, and the id is there at the next start.
        b.journal.append(vec![change("later")]).unwrap();
        assert_eq!(keys(&b.paths.journal()).last().unwrap(), "later");
        let again = AppPaths::prepare(&dir.path().join("b")).unwrap();
        assert_eq!(again.device.id(), new);
    }

    #[test]
    fn an_exchange_waits_for_the_end_of_a_session() {
        let dir = tempfile::tempdir().unwrap();
        let shared = dir.path().join("shared");
        fs::create_dir(&shared).unwrap();
        let a = computer(&dir.path().join("a"));
        a.service.typing();
        a.service.choose(&shared).unwrap();
        thread::sleep(Duration::from_millis(200));
        assert_eq!(a.service.state().synced_at, None);
        a.service.session_ended();
        let until = Instant::now() + LONG;
        while a.service.state().synced_at.is_none() && Instant::now() < until {
            thread::sleep(Duration::from_millis(20));
        }
        assert!(a.service.state().synced_at.is_some());
    }
}
