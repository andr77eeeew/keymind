//! Rule files shipped next to the app in `content/rules/`. Each is read and checked once. A file
//! with an error turns off only its own part: the quests, the achievements, the challenges, the
//! events or the experiments show their error state while XP, levels, the streak and the other files keep working.

use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

use super::achievements::{self, AchievementFile};
use super::challenges::{self, ChallengeFile};
use super::events::{self, EventFile};
use super::experiments::{self, ExperimentFile};
use super::quests::{self, QuestFile, RuleError};

type Loaded<T> = OnceLock<Result<Arc<T>, RuleError>>;

pub struct RuleStore {
    dir: PathBuf,
    quests: Loaded<QuestFile>,
    achievements: Loaded<AchievementFile>,
    challenges: Loaded<ChallengeFile>,
    events: Loaded<EventFile>,
    experiments: Loaded<ExperimentFile>,
}

impl RuleStore {
    /// `content_dir` is the folder of all built-in content. The rules are in its `rules` folder.
    pub fn new(content_dir: impl Into<PathBuf>) -> Self {
        Self {
            dir: content_dir.into().join("rules"),
            quests: OnceLock::new(),
            achievements: OnceLock::new(),
            challenges: OnceLock::new(),
            events: OnceLock::new(),
            experiments: OnceLock::new(),
        }
    }

    pub fn quests(&self) -> Result<Arc<QuestFile>, RuleError> {
        self.load(&self.quests, "quests.toml", quests::parse)
    }

    pub fn achievements(&self) -> Result<Arc<AchievementFile>, RuleError> {
        self.load(&self.achievements, "achievements.toml", achievements::parse)
    }

    pub fn challenges(&self) -> Result<Arc<ChallengeFile>, RuleError> {
        self.load(&self.challenges, "challenges.toml", challenges::parse)
    }

    pub fn events(&self) -> Result<Arc<EventFile>, RuleError> {
        self.load(&self.events, "events.toml", events::parse)
    }

    pub fn experiments(&self) -> Result<Arc<ExperimentFile>, RuleError> {
        self.load(&self.experiments, "experiments.toml", experiments::parse)
    }

    fn load<T>(
        &self,
        cell: &Loaded<T>,
        name: &str,
        parse: fn(&str) -> Result<T, RuleError>,
    ) -> Result<Arc<T>, RuleError> {
        cell.get_or_init(|| {
            let path = self.dir.join(name);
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
        assert!(store.achievements().is_ok());
        assert!(store.challenges().is_ok());
        assert!(store.events().is_ok());
        assert!(store.experiments().is_ok());
    }

    #[test]
    fn a_missing_file_is_an_error_not_a_panic() {
        let store = RuleStore::new("no-such-folder");
        let error = store.quests().unwrap_err();
        assert!(error.0.contains("quests.toml"));
        let error = store.achievements().unwrap_err();
        assert!(error.0.contains("achievements.toml"));
        let error = store.challenges().unwrap_err();
        assert!(error.0.contains("challenges.toml"));
        let error = store.events().unwrap_err();
        assert!(error.0.contains("events.toml"));
        let error = store.experiments().unwrap_err();
        assert!(error.0.contains("experiments.toml"));
    }
}
