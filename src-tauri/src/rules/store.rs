//! Rule files shipped next to the app in `content/rules/`. Each is read and checked once. A file
//! with an error turns off only its own part: the quests show their error state while XP, levels
//! and the streak keep working.

use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

use super::quests::{QuestFile, RuleError, parse};

pub struct RuleStore {
    dir: PathBuf,
    quests: OnceLock<Result<Arc<QuestFile>, RuleError>>,
}

impl RuleStore {
    /// `content_dir` is the folder of all built-in content. The rules are in its `rules` folder.
    pub fn new(content_dir: impl Into<PathBuf>) -> Self {
        Self {
            dir: content_dir.into().join("rules"),
            quests: OnceLock::new(),
        }
    }

    pub fn quests(&self) -> Result<Arc<QuestFile>, RuleError> {
        self.quests
            .get_or_init(|| {
                let path = self.dir.join("quests.toml");
                let text = fs::read_to_string(&path).map_err(|error| {
                    RuleError(format!("could not read {}: {error}", path.display()))
                })?;
                parse(&text)
                    .map(Arc::new)
                    .map_err(|error| RuleError(format!("{}: {error}", path.display())))
            })
            .clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shipped_rules_load() {
        let store = RuleStore::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../content"));
        assert!(store.quests().is_ok());
    }

    #[test]
    fn a_missing_file_is_an_error_not_a_panic() {
        let store = RuleStore::new("no-such-folder");
        let error = store.quests().unwrap_err();
        assert!(error.0.contains("quests.toml"));
    }
}
