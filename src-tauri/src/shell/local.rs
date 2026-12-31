//! What the app remembers about this computer alone. It is no setting and no history, so it is not
//! journaled: on another computer it would mean nothing. Losing the file costs nothing either.

use std::fs;
use std::io;
use std::path::Path;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ThisComputer {
    /// The program that was registered to start with Windows. `None` when none was.
    pub autostart_exe: Option<String>,
}

/// A missing or damaged file reads as nothing remembered.
pub fn load(path: &Path) -> ThisComputer {
    fs::read(path)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

/// Writes through a temporary file, so a crash cannot leave half of it.
pub fn save(path: &Path, state: &ThisComputer) -> io::Result<()> {
    let temporary = path.with_extension("json.tmp");
    fs::write(&temporary, serde_json::to_vec_pretty(state)?)?;
    fs::rename(&temporary, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_saved_is_read_back() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("this-computer.json");
        assert_eq!(load(&path), ThisComputer::default());
        let state = ThisComputer {
            autostart_exe: Some("C:\\Keymind\\keymind.exe".to_owned()),
        };
        save(&path, &state).unwrap();
        assert_eq!(load(&path), state);
    }

    #[test]
    fn a_damaged_file_reads_as_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("this-computer.json");
        fs::write(&path, "{\"autostart_exe\":").unwrap();
        assert_eq!(load(&path), ThisComputer::default());
    }
}
