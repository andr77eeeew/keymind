//! Where local data lives, and the device id.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, PoisonError, RwLock};

use uuid::Uuid;

/// Layout of the per-user data folder. Nothing here goes into a sync target except the journal, so
/// the database sits beside the journal folder and never inside it.
#[derive(Debug, Clone)]
pub struct AppPaths {
    /// The data folder, which holds all of the below.
    pub root: PathBuf,
    pub settings_cache: PathBuf,
    pub imports: PathBuf,
    /// Paths of the user's own code folders (ADR-0016). They mean nothing on another computer.
    pub code_folders: PathBuf,
    /// What the app remembers about this computer alone (ADR-0023), never journaled.
    pub this_computer: PathBuf,
    /// The folder holding the journals of every device.
    pub journal_root: PathBuf,
    /// Derived tables, rebuilt from the journals at any time.
    pub database: PathBuf,
    /// The name of this device's folder under `journal_root`.
    pub device: Device,
}

/// The device id. It changes only when sync finds another computer with the same one (ADR-0026).
#[derive(Debug, Clone)]
pub struct Device {
    file: PathBuf,
    id: Arc<RwLock<String>>,
}

impl Device {
    pub fn id(&self) -> String {
        self.id
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    pub fn replace(&self, id: String) -> io::Result<()> {
        fs::write(&self.file, &id)?;
        *self.id.write().unwrap_or_else(PoisonError::into_inner) = id;
        Ok(())
    }
}

impl AppPaths {
    /// Creates the data folder and resolves the journal folder of this device.
    pub fn prepare(root: &Path) -> io::Result<Self> {
        fs::create_dir_all(root)?;
        let file = root.join("device-id");
        let device = Device {
            id: Arc::new(RwLock::new(device_id(&file)?)),
            file,
        };
        let journal_root = root.join("journal");
        Ok(Self {
            root: root.to_path_buf(),
            settings_cache: root.join("settings.json"),
            imports: root.join("imports"),
            code_folders: root.join("code-folders.json"),
            this_computer: root.join("this-computer.json"),
            journal_root,
            database: root.join("derived.sqlite"),
            device,
        })
    }

    /// The journal folder of this device.
    pub fn journal(&self) -> PathBuf {
        self.journal_root.join(self.device.id())
    }
}

/// Reads the device id, or creates one on first use. It is random, so a journal folder in a sync
/// target reveals nothing about the computer.
fn device_id(path: &Path) -> io::Result<String> {
    if let Ok(existing) = fs::read_to_string(path) {
        let existing = existing.trim();
        // A damaged id only starts a new journal folder. No data is lost.
        if Uuid::parse_str(existing).is_ok() {
            return Ok(existing.to_owned());
        }
    }
    let id = Uuid::new_v4().to_string();
    fs::write(path, &id)?;
    Ok(id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_device_id_is_created_once_and_then_kept() {
        let dir = tempfile::tempdir().unwrap();
        let first = AppPaths::prepare(dir.path()).unwrap();
        let second = AppPaths::prepare(dir.path()).unwrap();
        assert_eq!(first.journal(), second.journal());
        let folder = first.journal();
        let name = folder.file_name().unwrap().to_string_lossy();
        assert!(Uuid::parse_str(&name).is_ok());
    }

    #[test]
    fn the_database_stays_out_of_the_journal_folder() {
        let dir = tempfile::tempdir().unwrap();
        let paths = AppPaths::prepare(dir.path()).unwrap();
        assert!(!paths.database.starts_with(&paths.journal_root));
        assert!(paths.journal().starts_with(&paths.journal_root));
    }

    #[test]
    fn a_damaged_device_id_is_replaced() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("device-id"), "../../elsewhere").unwrap();
        let paths = AppPaths::prepare(dir.path()).unwrap();
        let folder = paths.journal();
        let name = folder.file_name().unwrap().to_string_lossy();
        assert!(Uuid::parse_str(&name).is_ok());
    }
}
