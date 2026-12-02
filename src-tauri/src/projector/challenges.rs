//! What the Challenges tab, the summaries and the achievements read about challenges and ghosts
//! (ADR-0014). Like the rest of the progress screens, everything is counted on demand from
//! `sessions`, so it is never stale after a rebuild.

use std::collections::HashMap;

use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;

use super::ProjectorError;
use crate::journal::event::{ChallengeRule, ChallengeRun};
use crate::rules::challenges::{self, ChallengeFile, ChallengeKind, RunFacts, RunResult};

/// One finished challenge session.
#[derive(Debug, Clone, PartialEq)]
struct Run {
    sid: String,
    ts: String,
    challenge: ChallengeRun,
    result: Option<RunResult>,
}

const RUN_COLUMNS: &str = "sid, ts, challenge, reason, clean_chars, judged - judged_correct,
     accuracy, duration_ms";

fn run_of(row: &rusqlite::Row<'_>) -> rusqlite::Result<Option<Run>> {
    let text: String = row.get(2)?;
    // A challenge this version cannot read is skipped, not an error: it came from a later one.
    let Ok(challenge) = serde_json::from_str::<ChallengeRun>(&text) else {
        return Ok(None);
    };
    let facts = RunFacts {
        completed: row.get::<_, Option<String>>(3)?.as_deref() == Some("completed"),
        clean_chars: row.get(4)?,
        errors: row.get(5)?,
        accuracy: row.get(6)?,
        duration_ms: row.get(7)?,
    };
    Ok(Some(Run {
        sid: row.get(0)?,
        ts: row.get(1)?,
        result: challenges::result(&challenge.rule, &facts),
        challenge,
    }))
}

/// Every challenge session, oldest first.
fn runs(connection: &Connection) -> Result<Vec<Run>, ProjectorError> {
    let mut statement = connection.prepare_cached(&format!(
        "SELECT {RUN_COLUMNS} FROM sessions WHERE challenge IS NOT NULL ORDER BY started_ms, sid"
    ))?;
    let rows = statement.query_map([], run_of)?;
    let mut runs = Vec::new();
    for row in rows {
        runs.extend(row?);
    }
    Ok(runs)
}

/// The best of some results, keeping the earliest of equals.
fn best<'a>(results: impl Iterator<Item = &'a RunResult>) -> Option<RunResult> {
    results.fold(None, |best: Option<RunResult>, result| match best {
        Some(best) if !result.beats(&best) => Some(best),
        _ => Some(*result),
    })
}

/// One challenge as the Challenges tab shows it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ChallengeView {
    pub id: String,
    pub title: String,
    pub text: String,
    pub kind: Option<ChallengeKind>,
    pub unit: Option<&'static str>,
    /// The rule a new run copies into its `session_started`.
    pub rule: ChallengeRule,
    pub best: Option<RunResult>,
    /// Runs with a result.
    pub runs: u32,
}

/// Every challenge of the file in its order, with the best run under its id.
pub fn challenge_board(
    connection: &Connection,
    file: &ChallengeFile,
) -> Result<Vec<ChallengeView>, ProjectorError> {
    let runs = runs(connection)?;
    Ok(file
        .challenge
        .iter()
        .map(|def| {
            let results: Vec<&RunResult> = runs
                .iter()
                .filter(|run| run.challenge.id == def.id)
                .filter_map(|run| run.result.as_ref())
                .collect();
            ChallengeView {
                id: def.id.clone(),
                title: def.title.clone(),
                text: def.text.clone(),
                kind: challenges::kind(&def.rule),
                unit: challenges::unit(&def.rule),
                rule: def.rule,
                best: best(results.iter().copied()),
                runs: u32::try_from(results.len()).unwrap_or(u32::MAX),
            }
        })
        .collect())
}

/// A challenge session as its summary shows it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SessionChallenge {
    pub id: String,
    pub kind: Option<ChallengeKind>,
    pub unit: Option<&'static str>,
    /// `None` when the run was left with Esc.
    pub result: Option<RunResult>,
    /// The best run under the same id before this one.
    pub best_before: Option<RunResult>,
}

/// The challenge of one session, or `None` when it was not one or is not projected yet.
pub fn session_challenge(
    connection: &Connection,
    sid: &str,
) -> Result<Option<SessionChallenge>, ProjectorError> {
    let runs = runs(connection)?;
    let Some(at) = runs.iter().position(|run| run.sid == sid) else {
        return Ok(None);
    };
    let run = &runs[at];
    let before = runs[..at]
        .iter()
        .filter(|earlier| earlier.challenge.id == run.challenge.id)
        .filter_map(|earlier| earlier.result.as_ref());
    Ok(Some(SessionChallenge {
        id: run.challenge.id.clone(),
        kind: challenges::kind(&run.challenge.rule),
        unit: challenges::unit(&run.challenge.rule),
        result: run.result,
        best_before: best(before),
    }))
}

/// The best counted value of each kind of challenge, for the achievements. A failed No errors run
/// counts nothing.
pub fn challenge_bests(
    connection: &Connection,
) -> Result<HashMap<ChallengeKind, f64>, ProjectorError> {
    let mut bests: HashMap<ChallengeKind, f64> = HashMap::new();
    for run in runs(connection)? {
        let (Some(kind), Some(result)) = (challenges::kind(&run.challenge.rule), run.result) else {
            continue;
        };
        let value = bests.entry(kind).or_insert(0.0);
        *value = value.max(result.counted());
    }
    Ok(bests)
}

/// A session that can be raced: the best completed run on one text.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Ghost {
    pub sid: String,
    pub device: String,
    pub ts: String,
    pub date: String,
    pub mode: String,
    /// The text source as journaled.
    pub source: serde_json::Value,
    pub duration_ms: f64,
    pub wpm: f64,
    pub accuracy: Option<f64>,
}

const GHOST_COLUMNS: &str = "sid, device, ts, date, mode, source, duration_ms, wpm, accuracy";

fn ghost_of_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<Ghost> {
    Ok(Ghost {
        sid: row.get(0)?,
        device: row.get(1)?,
        ts: row.get(2)?,
        date: row.get(3)?,
        mode: row.get(4)?,
        // The projector wrote it from a parsed event, so it always reads back.
        source: serde_json::from_str(&row.get::<_, String>(5)?).unwrap_or_default(),
        duration_ms: row.get(6)?,
        wpm: row.get(7)?,
        accuracy: row.get(8)?,
    })
}

/// The fastest completed run on a text, the earliest of equals. Only a session that typed
/// something can be one.
fn best_on(connection: &Connection, text_key: &str) -> Result<Option<Ghost>, ProjectorError> {
    let mut statement = connection.prepare_cached(&format!(
        "SELECT {GHOST_COLUMNS} FROM sessions
         WHERE text_key = ?1 AND reason = 'completed' AND chars > 0 AND duration_ms > 0
         ORDER BY duration_ms, started_ms, sid LIMIT 1"
    ))?;
    Ok(statement
        .query_row(params![text_key], ghost_of_row)
        .optional()?)
}

/// The ghost a session's text can be raced against: the best run on it, which may be the session
/// itself. `None` when the text cannot be typed again or has no completed run.
pub fn ghost_for(connection: &Connection, sid: &str) -> Result<Option<Ghost>, ProjectorError> {
    let key: Option<String> = connection
        .prepare_cached("SELECT text_key FROM sessions WHERE sid = ?1")?
        .query_row(params![sid], |row| row.get(0))
        .optional()?
        .flatten();
    match key {
        Some(key) => best_on(connection, &key),
        None => Ok(None),
    }
}

/// One session by its sid, as a ghost.
pub fn ghost(connection: &Connection, sid: &str) -> Result<Option<Ghost>, ProjectorError> {
    let mut statement = connection.prepare_cached(&format!(
        "SELECT {GHOST_COLUMNS} FROM sessions WHERE sid = ?1"
    ))?;
    Ok(statement.query_row(params![sid], ghost_of_row).optional()?)
}

/// How a race went, for its summary.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Race {
    pub ghost: String,
    pub ghost_ms: f64,
    pub duration_ms: f64,
    /// `None` when the race was left with Esc.
    pub won: Option<bool>,
    /// How much faster the winner was, in milliseconds.
    pub margin_ms: f64,
}

/// The race of one session, or `None` when it raced no ghost or its ghost is gone.
pub fn race(connection: &Connection, sid: &str) -> Result<Option<Race>, ProjectorError> {
    let row = connection
        .prepare_cached(
            "SELECT race.ghost, race.duration_ms, race.reason, ghost.duration_ms
             FROM sessions race JOIN sessions ghost ON ghost.sid = race.ghost
             WHERE race.sid = ?1",
        )?
        .query_row(params![sid], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, f64>(1)?,
                row.get::<_, Option<String>>(2)?,
                row.get::<_, f64>(3)?,
            ))
        })
        .optional()?;
    Ok(row.map(|(ghost, duration_ms, reason, ghost_ms)| {
        let completed = reason.as_deref() == Some("completed");
        Race {
            ghost,
            ghost_ms,
            duration_ms,
            won: completed.then_some(duration_ms < ghost_ms),
            margin_ms: if completed {
                (ghost_ms - duration_ms).abs()
            } else {
                0.0
            },
        }
    }))
}

/// Completed races that beat their ghost.
pub fn ghost_wins(connection: &Connection) -> Result<u32, ProjectorError> {
    let wins: i64 = connection
        .prepare_cached(
            "SELECT COUNT(*) FROM sessions race JOIN sessions ghost ON ghost.sid = race.ghost
             WHERE race.reason = 'completed' AND race.duration_ms < ghost.duration_ms",
        )?
        .query_row([], |row| row.get(0))?;
    Ok(u32::try_from(wins).unwrap_or(0))
}

/// A text with a ghost, for the Challenges tab.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RecentGhost {
    #[serde(flatten)]
    pub ghost: Ghost,
    /// Completed runs on the text.
    pub runs: u32,
    /// When the text was last typed.
    pub last_ts: String,
}

/// The texts typed most recently that have a ghost, newest first, each with its best run.
pub fn recent_ghosts(
    connection: &Connection,
    limit: u32,
) -> Result<Vec<RecentGhost>, ProjectorError> {
    let mut statement = connection.prepare_cached(
        "SELECT text_key, COUNT(*), MAX(started_ms),
             (SELECT ts FROM sessions last WHERE last.text_key = runs.text_key
              ORDER BY started_ms DESC LIMIT 1)
         FROM sessions runs
         WHERE text_key IS NOT NULL AND reason = 'completed' AND chars > 0 AND duration_ms > 0
         GROUP BY text_key ORDER BY MAX(started_ms) DESC LIMIT ?1",
    )?;
    let keys = statement.query_map(params![limit], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, i64>(1)?,
            row.get::<_, String>(3)?,
        ))
    })?;
    let mut ghosts = Vec::new();
    for key in keys {
        let (key, runs, last_ts) = key?;
        if let Some(ghost) = best_on(connection, &key)? {
            ghosts.push(RecentGhost {
                ghost,
                runs: u32::try_from(runs).unwrap_or(u32::MAX),
                last_ts,
            });
        }
    }
    Ok(ghosts)
}
