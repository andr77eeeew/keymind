//! The experiments on the brain, for the list on its screen. The protocols are in
//! `research/experiments/`, and `content/rules/experiments.toml` sums each one up in a line, because
//! the protocols do not ship with the app.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use super::quests::RuleError;

/// The file as written, oldest first.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExperimentFile {
    pub experiment: Vec<Experiment>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Experiment {
    /// The number of its protocol, such as "0002".
    pub id: String,
    pub change: String,
    pub status: Status,
    pub result: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Planned,
    Running,
    Done,
}

pub fn parse(text: &str) -> Result<ExperimentFile, RuleError> {
    let file: ExperimentFile =
        toml::from_str(text).map_err(|error| RuleError(error.to_string()))?;
    let mut ids = HashSet::new();
    for experiment in &file.experiment {
        let id = experiment.id.as_str();
        if id.len() != 4 || !id.chars().all(|c| c.is_ascii_digit()) {
            return Err(RuleError(format!("bad experiment id {id:?}")));
        }
        if !ids.insert(id) {
            return Err(RuleError(format!("experiment id {id:?} is used twice")));
        }
        if experiment.change.trim().is_empty() || experiment.result.trim().is_empty() {
            return Err(RuleError(format!(
                "experiment {id:?} needs a change and a result"
            )));
        }
    }
    Ok(file)
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use super::*;

    fn one(id: &str, result: &str) -> String {
        format!(
            "[[experiment]]\nid = \"{id}\"\nchange = \"c\"\nstatus = \"done\"\nresult = \"{result}\"\n"
        )
    }

    #[test]
    fn each_protocol_has_its_line_with_the_same_status() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let text = fs::read_to_string(root.join("content/rules/experiments.toml")).unwrap();
        let file = parse(&text).unwrap();
        let mut protocols: Vec<(String, String)> = fs::read_dir(root.join("research/experiments"))
            .unwrap()
            .map(|entry| {
                let path = entry.unwrap().path();
                let name = path.file_name().unwrap().to_str().unwrap().to_owned();
                let text = fs::read_to_string(&path).unwrap();
                let status = text
                    .lines()
                    .find_map(|line| line.strip_prefix("- Status: "));
                (name[..4].to_owned(), status.unwrap().to_owned())
            })
            .collect();
        protocols.sort();
        assert_eq!(file.experiment.len(), protocols.len());
        for (experiment, (id, status)) in file.experiment.iter().zip(&protocols) {
            assert_eq!(&experiment.id, id);
            let word = format!("{:?}", experiment.status).to_lowercase();
            assert!(status.starts_with(&word), "{id}: {word} against {status}");
        }
    }

    #[test]
    fn mistakes_in_the_file_are_errors() {
        assert_eq!(parse(&one("0001", "r")).unwrap().experiment.len(), 1);
        for (text, part) in [
            (one("exp-1", "r"), "bad experiment id"),
            (one("0001", " "), "needs a change"),
            (one("0001", "r") + &one("0001", "r"), "used twice"),
            (one("0001", "r").replace("done", "maybe"), "maybe"),
        ] {
            let error = parse(&text).unwrap_err();
            assert!(error.0.contains(part), "{error}");
        }
    }
}
