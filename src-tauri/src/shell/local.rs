//! What the app remembers about this computer alone. It is no setting and no history, so it is not
//! journaled: on another computer it would mean nothing. Losing the file costs little: sync
//! is off until it is chosen again.

use std::fs;
use std::io;
use std::path::Path;
use std::sync::{Mutex, PoisonError};

use serde::{Deserialize, Serialize};
use time::Date;

use crate::rules::calendar::day_id;
use crate::sync::SyncWith;

/// The clock, the tray and Settings all write the file, each its own field.
static WRITING: Mutex<()> = Mutex::new(());

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ThisComputer {
    /// The program that was registered to start with Windows. `None` when none was.
    pub autostart_exe: Option<String>,
    /// The local date of the last reminder (ADR-0024). There is one a day.
    pub reminded: Option<String>,
    /// The local date that "Quiet until tomorrow" was chosen on.
    pub quiet_day: Option<String>,
    /// Windows has said once that closing the window leaves the app in the tray.
    pub tray_explained: bool,
    /// Sync is on (ADR-0026). It is no setting: the place is another one on every computer.
    pub sync: bool,
    pub sync_with: SyncWith,
    pub sync_folder: Option<String>,
    pub sync_repository: Option<String>,
    /// The last exchange without an error, in RFC 3339.
    pub synced_at: Option<String>,
}

impl ThisComputer {
    pub fn is_reminded(&self, today: Date) -> bool {
        self.reminded.as_deref() == Some(day_id(today).as_str())
    }

    pub fn is_hushed(&self, today: Date) -> bool {
        self.quiet_day.as_deref() == Some(day_id(today).as_str())
    }
}

/// A missing or damaged file reads as nothing remembered.
pub fn load(path: &Path) -> ThisComputer {
    fs::read(path)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

/// Changes the file, one writer at a time. An unchanged one is not written.
pub fn update(path: &Path, change: impl FnOnce(&mut ThisComputer)) -> io::Result<()> {
    let _writing = WRITING.lock().unwrap_or_else(PoisonError::into_inner);
    let before = load(path);
    let mut after = before.clone();
    change(&mut after);
    if after == before {
        return Ok(());
    }
    save(path, &after)
}

/// Writes through a temporary file, so a crash cannot leave half of it.
fn save(path: &Path, state: &ThisComputer) -> io::Result<()> {
    let temporary = path.with_extension("json.tmp");
    fs::write(&temporary, serde_json::to_vec_pretty(state)?)?;
    fs::rename(&temporary, path)
}

#[cfg(test)]
mod tests {
    use time::macros::date;

    use super::*;

    #[test]
    fn what_is_saved_is_read_back() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("this-computer.json");
        assert_eq!(load(&path), ThisComputer::default());
        let state = ThisComputer {
            autostart_exe: Some("C:\\Keymind\\keymind.exe".to_owned()),
            ..ThisComputer::default()
        };
        save(&path, &state).unwrap();
        assert_eq!(load(&path), state);
    }

    #[test]
    fn a_change_keeps_the_other_fields() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("this-computer.json");
        update(&path, |state| {
            state.reminded = Some("2026-12-31".to_owned())
        })
        .unwrap();
        update(&path, |state| state.tray_explained = true).unwrap();
        let state = load(&path);
        assert!(state.is_reminded(date!(2026 - 12 - 31)));
        assert!(!state.is_reminded(date!(2027 - 01 - 01)));
        assert!(!state.is_hushed(date!(2026 - 12 - 31)));
        assert!(state.tray_explained);
    }

    #[test]
    fn a_damaged_file_reads_as_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("this-computer.json");
        fs::write(&path, "{\"autostart_exe\":").unwrap();
        assert_eq!(load(&path), ThisComputer::default());
    }
}
