//! Reads for the statistics screen and Home. Nothing here writes.

use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::Serialize;
use serde_json::Value;

use super::ProjectorError;
use super::layout::unshifted;
use crate::journal::event::Recipe;
use crate::rules::levels::{Level, level_of};
use crate::rules::rewards::{Standing, level_of_id};
use crate::settings::Latest;
use crate::stats::symbols::{PERIOD_MIN_WINDOWS, SESSION_MIN_WINDOWS, WINDOW};

/// A session below this many correct characters is too short to be a record.
const RECORD_MIN_CORRECT: i64 = 100;
const RECENT_SESSIONS: i64 = 20;
/// A Shift cost needs this many timed presses of both characters of a key.
const SHIFT_MIN_SAMPLES: i64 = 5;
/// Code is slower than prose, so records of speed and accuracy leave it out with Zen (ADR-0017).
const RECORD_MODES: &str = "mode NOT IN ('zen', 'code', 'symbols')";

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct KeyRow {
    pub layout: String,
    pub code: String,
    pub presses: i64,
    pub samples: i64,
    pub mean_ms: Option<f64>,
    pub errors: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BigramRow {
    pub layout: String,
    pub first: String,
    pub second: String,
    pub presses: i64,
    pub samples: i64,
    pub mean_ms: Option<f64>,
    pub errors: i64,
    /// The last local date this transition was typed on.
    pub last_date: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DayRow {
    pub date: String,
    /// Code sessions have rows of their own, so the trends show text or code.
    pub code: bool,
    pub sessions: i64,
    /// All typing of the day, Zen included.
    pub duration_ms: f64,
    /// `None` on a day with only Zen. Exact sums of the day, not an average of sessions.
    pub wpm: Option<f64>,
    pub accuracy: Option<f64>,
    /// Weighted by characters, so a long session counts for more than a short one.
    pub rhythm: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Record {
    pub value: f64,
    pub sid: String,
    pub date: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Records {
    pub best_wpm: Option<Record>,
    pub best_accuracy: Option<Record>,
    pub fastest_recovery: Option<RecoveryRecord>,
}

/// The lowest recovery of one session after the symbol with the most windows of all time.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RecoveryRecord {
    pub symbol: String,
    pub value: f64,
    pub sid: String,
    pub date: String,
}

/// The symbol that cost a session the most time after it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Recovery {
    pub symbol: String,
    pub ms: f64,
    pub windows: i64,
}

/// What a summary says about errors and symbols (ADR-0017).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SessionDetails {
    pub substitutions: i64,
    pub omissions: i64,
    pub transpositions: i64,
    pub shift_errors: i64,
    /// `None` without a symbol of enough windows.
    pub recovery: Option<Recovery>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct ErrorKinds {
    pub substitutions: i64,
    pub omissions: i64,
    pub transpositions: i64,
}

/// A symbol over a period.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SymbolRow {
    pub symbol: String,
    pub presses: i64,
    pub samples: i64,
    pub mean_ms: Option<f64>,
    pub errors: i64,
    pub shift_errors: i64,
    pub windows: i64,
    /// `None` below the windows a period needs.
    pub recovery_ms: Option<f64>,
    /// How much slower than the plain character of its key, for a character that needs Shift.
    pub shift_cost_ms: Option<f64>,
}

/// Accuracy in one minute of practice time, across the sessions that reached it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MinuteRow {
    /// Counted from 1, as the chart labels it.
    pub minute: i64,
    pub sessions: i64,
    pub accuracy: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SessionRow {
    pub sid: String,
    pub ts: String,
    pub mode: String,
    /// `None` when the app was closed before the session ended.
    pub reason: Option<String>,
    pub duration_ms: f64,
    pub chars: i64,
    pub correct: i64,
    pub backspaces: i64,
    pub cpm: f64,
    pub wpm: f64,
    pub accuracy: Option<f64>,
    pub rhythm: Option<f64>,
    /// What the session typed, so a saved summary can say so.
    pub source: Value,
    /// The targets of an adaptive session, focus first, or the focus of a Symbols session. Empty for
    /// every other mode.
    pub targets: Vec<SessionTarget>,
    /// Only for a single session read for its summary.
    pub details: Option<SessionDetails>,
}

/// One target of an adaptive or a Symbols session: the estimate at the start and what the session
/// measured.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SessionTarget {
    pub gram: String,
    /// `None` when the brain knew too little about it at the start.
    pub before_ms: Option<f64>,
    /// The same estimate for the text of this session, which the gain is counted from (ADR-0029).
    pub expected_ms: Option<f64>,
    pub presses: i64,
    pub samples: i64,
    /// Mean time in this session, from any number of samples. The UI decides what is enough.
    pub ms: Option<f64>,
    pub errors: i64,
}

/// Lines the projector could not use, so damage is reported instead of hidden.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct Skipped {
    pub bad_lines: i64,
    pub unknown: i64,
    pub duplicates: i64,
    pub orphans: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct StatsOverview {
    pub keys: Vec<KeyRow>,
    pub bigrams: Vec<BigramRow>,
    pub days: Vec<DayRow>,
    pub records: Records,
    pub recent: Vec<SessionRow>,
    pub skipped: Skipped,
    pub error_kinds: ErrorKinds,
    pub symbols: Vec<SymbolRow>,
    pub fatigue: Vec<MinuteRow>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LastSetup {
    pub mode: String,
    pub sid: String,
    pub ts: String,
    pub source: Value,
    /// Tells Home that a file is on another computer rather than deleted.
    pub this_device: bool,
}

/// `from_date` is a local `YYYY-MM-DD`, which the UI knows and sorts correctly as text. `None` means
/// all time. Records and recent sessions ignore the period.
pub fn overview(
    connection: &Connection,
    from_date: Option<&str>,
) -> Result<StatsOverview, ProjectorError> {
    Ok(StatsOverview {
        keys: keys(connection, from_date)?,
        bigrams: bigrams(connection, from_date)?,
        days: days(connection, from_date)?,
        records: Records {
            best_wpm: record(connection, "wpm")?,
            best_accuracy: record(connection, "accuracy")?,
            fastest_recovery: fastest_recovery(connection)?,
        },
        recent: recent(connection)?,
        skipped: skipped(connection)?,
        error_kinds: error_kinds(connection, from_date)?,
        symbols: symbols(connection, from_date)?,
        fatigue: fatigue(connection, from_date)?,
    })
}

/// Every session, as an import counts them (ADR-0028).
pub fn session_count(connection: &Connection) -> Result<u64, ProjectorError> {
    let count: i64 = connection.query_row("SELECT COUNT(*) FROM sessions", [], |row| row.get(0))?;
    Ok(count.unsigned_abs())
}

fn mean_ms(sum_us: i64, samples: i64) -> Option<f64> {
    (samples > 0).then(|| sum_us as f64 / samples as f64 / 1000.0)
}

fn keys(connection: &Connection, from_date: Option<&str>) -> Result<Vec<KeyRow>, ProjectorError> {
    let mut statement = connection.prepare_cached(
        "SELECT layout, code, SUM(presses), SUM(samples), SUM(sum_us), SUM(errors)
         FROM key_stats
         WHERE ?1 IS NULL OR date >= ?1
         GROUP BY layout, code
         ORDER BY layout, code",
    )?;
    let rows = statement.query_map(params![from_date], |row| {
        let samples = row.get(3)?;
        Ok(KeyRow {
            layout: row.get(0)?,
            code: row.get(1)?,
            presses: row.get(2)?,
            samples,
            mean_ms: mean_ms(row.get(4)?, samples),
            errors: row.get(5)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

fn bigrams(
    connection: &Connection,
    from_date: Option<&str>,
) -> Result<Vec<BigramRow>, ProjectorError> {
    let mut statement = connection.prepare_cached(
        "SELECT layout, first, second, SUM(presses), SUM(samples), SUM(sum_us), SUM(errors),
             MAX(date)
         FROM bigram_stats
         WHERE ?1 IS NULL OR date >= ?1
         GROUP BY layout, first, second
         ORDER BY layout, first, second",
    )?;
    let rows = statement.query_map(params![from_date], |row| {
        let samples = row.get(4)?;
        Ok(BigramRow {
            layout: row.get(0)?,
            first: row.get(1)?,
            second: row.get(2)?,
            presses: row.get(3)?,
            samples,
            mean_ms: mean_ms(row.get(5)?, samples),
            errors: row.get(6)?,
            last_date: row.get(7)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

fn days(connection: &Connection, from_date: Option<&str>) -> Result<Vec<DayRow>, ProjectorError> {
    let mut statement = connection.prepare_cached(
        "SELECT date, sessions, duration_ms, typed_ms, correct, judged, judged_correct,
             rhythm_weighted, rhythm_chars, code
         FROM daily_stats
         WHERE ?1 IS NULL OR date >= ?1
         ORDER BY date, code",
    )?;
    let rows = statement.query_map(params![from_date], |row| {
        let typed_ms: f64 = row.get(3)?;
        let correct: i64 = row.get(4)?;
        let judged: i64 = row.get(5)?;
        let judged_correct: i64 = row.get(6)?;
        let rhythm_weighted: f64 = row.get(7)?;
        let rhythm_chars: i64 = row.get(8)?;
        Ok(DayRow {
            date: row.get(0)?,
            code: row.get(9)?,
            sessions: row.get(1)?,
            duration_ms: row.get(2)?,
            wpm: (typed_ms > 0.0).then(|| correct as f64 / (typed_ms / 60_000.0) / 5.0),
            accuracy: (judged > 0).then(|| 100.0 * judged_correct as f64 / judged as f64),
            rhythm: (rhythm_chars > 0).then(|| rhythm_weighted / rhythm_chars as f64),
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// `column` is one of two fixed names, never user input.
fn record(connection: &Connection, column: &str) -> Result<Option<Record>, ProjectorError> {
    let sql = format!(
        "SELECT {column}, sid, date FROM sessions
         WHERE {RECORD_MODES} AND reason = 'completed' AND correct >= ?1
             AND {column} IS NOT NULL
         ORDER BY {column} DESC, started_ms DESC
         LIMIT 1"
    );
    let found = connection
        .prepare_cached(&sql)?
        .query_row([RECORD_MIN_CORRECT], |row| {
            Ok(Record {
                value: row.get(0)?,
                sid: row.get(1)?,
                date: row.get(2)?,
            })
        })
        .optional()?;
    Ok(found)
}

/// Recovery in ms from the sums of the tables: the mean excess of a window gap, over a window.
/// The last change of each setting on each device. A value that is not JSON can only be damage, and
/// is left out.
pub fn latest_settings(connection: &Connection) -> Result<Vec<Latest>, ProjectorError> {
    let mut statement =
        connection.prepare_cached("SELECT key, device, ts_us, value FROM settings_latest")?;
    let rows = statement.query_map([], |row| {
        Ok((
            row.get(0)?,
            row.get(1)?,
            row.get(2)?,
            row.get::<_, String>(3)?,
        ))
    })?;
    let mut found = Vec::new();
    for row in rows {
        let (key, device, ts_us, value) = row?;
        if let Ok(value) = serde_json::from_str(&value) {
            found.push(Latest {
                key,
                device,
                ts_us,
                value,
            });
        }
    }
    Ok(found)
}

pub(super) const RECOVERY_SQL: &str =
    "4.0 * SUM(excess_us) / SUM(CASE WHEN excess_us IS NULL THEN 0 ELSE gaps END) / 1000.0";

fn fastest_recovery(connection: &Connection) -> Result<Option<RecoveryRecord>, ProjectorError> {
    let found = connection
        .prepare_cached(&format!(
            "WITH common AS (
                 SELECT symbol FROM session_symbols
                 GROUP BY symbol
                 HAVING SUM(windows) > 0
                 ORDER BY SUM(windows) DESC, symbol
                 LIMIT 1
             )
             SELECT y.symbol, {RECOVERY_SQL} AS ms, s.sid, s.date
             FROM session_symbols AS y
             JOIN common USING (symbol)
             JOIN sessions AS s USING (sid)
             WHERE s.reason = 'completed' AND y.excess_us IS NOT NULL
             GROUP BY s.sid
             HAVING SUM(y.windows) >= ?1
             ORDER BY ms, s.started_ms DESC
             LIMIT 1"
        ))?
        .query_row([PERIOD_MIN_WINDOWS], |row| {
            Ok(RecoveryRecord {
                symbol: row.get(0)?,
                value: row.get(1)?,
                sid: row.get(2)?,
                date: row.get(3)?,
            })
        })
        .optional()?;
    Ok(found)
}

fn error_kinds(
    connection: &Connection,
    from_date: Option<&str>,
) -> Result<ErrorKinds, ProjectorError> {
    let found = connection
        .prepare_cached(
            "SELECT COALESCE(SUM(substitutions), 0), COALESCE(SUM(omissions), 0),
                 COALESCE(SUM(transpositions), 0)
             FROM sessions
             WHERE ?1 IS NULL OR date >= ?1",
        )?
        .query_row(params![from_date], |row| {
            Ok(ErrorKinds {
                substitutions: row.get(0)?,
                omissions: row.get(1)?,
                transpositions: row.get(2)?,
            })
        })?;
    Ok(found)
}

fn symbols(
    connection: &Connection,
    from_date: Option<&str>,
) -> Result<Vec<SymbolRow>, ProjectorError> {
    let mut statement = connection.prepare_cached(&format!(
        "SELECT y.symbol, SUM(y.presses), SUM(y.samples), SUM(y.sum_us), SUM(y.errors),
             SUM(y.shift_errors), SUM(y.windows), {RECOVERY_SQL},
             SUM(CASE WHEN y.excess_us IS NULL THEN 0 ELSE y.windows END)
         FROM session_symbols AS y
         JOIN sessions AS s USING (sid)
         WHERE ?1 IS NULL OR s.date >= ?1
         GROUP BY y.symbol
         ORDER BY SUM(y.presses) DESC, y.symbol"
    ))?;
    let mut rows: Vec<SymbolRow> = statement
        .query_map(params![from_date], |row| {
            let samples: i64 = row.get(2)?;
            let windows: i64 = row.get(6)?;
            let recovery: Option<f64> = row.get(7)?;
            // Windows of a session without a base cannot be measured, so they do not count here.
            let measured: i64 = row.get(8)?;
            Ok(SymbolRow {
                symbol: row.get(0)?,
                presses: row.get(1)?,
                samples,
                mean_ms: mean_ms(row.get(3)?, samples),
                errors: row.get(4)?,
                shift_errors: row.get(5)?,
                windows,
                recovery_ms: recovery.filter(|_| measured >= PERIOD_MIN_WINDOWS),
                shift_cost_ms: None,
            })
        })?
        .collect::<Result<_, _>>()?;
    let means: Vec<(String, i64, Option<f64>)> = rows
        .iter()
        .map(|row| (row.symbol.clone(), row.samples, row.mean_ms))
        .collect();
    let timed = |symbol: &str| {
        means
            .iter()
            .find(|(other, samples, _)| other == symbol && *samples >= SHIFT_MIN_SAMPLES)
            .and_then(|(_, _, mean)| *mean)
    };
    for row in &mut rows {
        // Symbols come from every layout, but only en-qwerty is typed so far.
        if let Some(plain) = unshifted(super::layout::EN_QWERTY, &row.symbol) {
            row.shift_cost_ms = timed(&row.symbol)
                .zip(timed(plain))
                .map(|(shifted, plain)| shifted - plain);
        }
    }
    Ok(rows)
}

fn fatigue(
    connection: &Connection,
    from_date: Option<&str>,
) -> Result<Vec<MinuteRow>, ProjectorError> {
    let mut statement = connection.prepare_cached(
        "SELECT m.minute, COUNT(*), SUM(m.judged), SUM(m.correct)
         FROM session_minutes AS m
         JOIN sessions AS s USING (sid)
         WHERE (?1 IS NULL OR s.date >= ?1) AND m.judged > 0
         GROUP BY m.minute
         ORDER BY m.minute",
    )?;
    let rows = statement.query_map(params![from_date], |row| {
        let minute: i64 = row.get(0)?;
        let judged: i64 = row.get(2)?;
        let correct: i64 = row.get(3)?;
        Ok(MinuteRow {
            minute: minute + 1,
            sessions: row.get(1)?,
            accuracy: 100.0 * correct as f64 / judged as f64,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

fn details(connection: &Connection, sid: &str) -> Result<Option<SessionDetails>, ProjectorError> {
    let found = connection
        .prepare_cached(
            "SELECT substitutions, omissions, transpositions, shift_errors, base_samples,
                 base_sum_us
             FROM sessions WHERE sid = ?1",
        )?
        .query_row([sid], |row| {
            Ok((
                SessionDetails {
                    substitutions: row.get(0)?,
                    omissions: row.get(1)?,
                    transpositions: row.get(2)?,
                    shift_errors: row.get(3)?,
                    recovery: None,
                },
                row.get::<_, i64>(4)?,
                row.get::<_, i64>(5)?,
            ))
        })
        .optional()?;
    let Some((mut details, base_samples, base_sum_us)) = found else {
        return Ok(None);
    };
    if base_samples > 0 {
        let base_ms = base_sum_us as f64 / base_samples as f64 / 1000.0;
        let mut statement = connection.prepare_cached(
            "SELECT symbol, windows, gaps, gap_sum_us FROM session_symbols
             WHERE sid = ?1 AND windows >= ?2 AND gaps > 0",
        )?;
        details.recovery = statement
            .query_map(params![sid, SESSION_MIN_WINDOWS], |row| {
                let gaps: i64 = row.get(2)?;
                let gap_sum_us: i64 = row.get(3)?;
                Ok(Recovery {
                    symbol: row.get(0)?,
                    ms: f64::from(WINDOW) * (gap_sum_us as f64 / gaps as f64 / 1000.0 - base_ms),
                    windows: row.get(1)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?
            .into_iter()
            .max_by(|a, b| a.ms.total_cmp(&b.ms).then_with(|| b.symbol.cmp(&a.symbol)));
    }
    Ok(Some(details))
}

fn session_row(row: &Row<'_>) -> rusqlite::Result<SessionRow> {
    let source: String = row.get(12)?;
    Ok(SessionRow {
        sid: row.get(0)?,
        ts: row.get(1)?,
        mode: row.get(2)?,
        reason: row.get(3)?,
        duration_ms: row.get(4)?,
        chars: row.get(5)?,
        correct: row.get(6)?,
        backspaces: row.get(7)?,
        cpm: row.get(8)?,
        wpm: row.get(9)?,
        accuracy: row.get(10)?,
        rhythm: row.get(11)?,
        // Written by the projector, so this only fails on a damaged database.
        source: serde_json::from_str(&source).unwrap_or(Value::Null),
        targets: Vec::new(),
        details: None,
    })
}

/// The targets in the order of the recipe, which puts the focus first.
fn add_targets(connection: &Connection, rows: &mut [SessionRow]) -> Result<(), ProjectorError> {
    let mut statement = connection.prepare_cached(
        "SELECT gram, before_ms, presses, samples, sum_us, errors, expected_ms
         FROM session_targets
         WHERE sid = ?1",
    )?;
    for row in rows
        .iter_mut()
        .filter(|row| row.mode == "adaptive" || row.mode == "symbols")
    {
        let mut found: Vec<SessionTarget> = statement
            .query_map([&row.sid], |r| {
                let samples: i64 = r.get(3)?;
                let sum_us: i64 = r.get(4)?;
                Ok(SessionTarget {
                    gram: r.get(0)?,
                    before_ms: r.get(1)?,
                    expected_ms: r.get(6)?,
                    presses: r.get(2)?,
                    samples,
                    ms: (samples > 0).then(|| sum_us as f64 / samples as f64 / 1000.0),
                    errors: r.get(5)?,
                })
            })?
            .collect::<Result<_, _>>()?;
        let order: Vec<String> = row
            .source
            .pointer("/recipe")
            .and_then(|recipe| serde_json::from_value::<Recipe>(recipe.clone()).ok())
            .map(|recipe| recipe.target_grams())
            .unwrap_or_default();
        found.sort_by_key(|t| {
            order
                .iter()
                .position(|g| *g == t.gram)
                .unwrap_or(usize::MAX)
        });
        row.targets = found;
    }
    Ok(())
}

const SESSION_COLUMNS: &str = "sid, ts, mode, reason, duration_ms, chars, correct, backspaces, cpm,
     wpm, accuracy, rhythm, source";

/// One saved session, for opening its summary from a table.
pub fn session(connection: &Connection, sid: &str) -> Result<Option<SessionRow>, ProjectorError> {
    let found = connection
        .prepare_cached(&format!(
            "SELECT {SESSION_COLUMNS} FROM sessions WHERE sid = ?1"
        ))?
        .query_row([sid], session_row)
        .optional()?;
    let mut rows: Vec<SessionRow> = found.into_iter().collect();
    add_targets(connection, &mut rows)?;
    for row in &mut rows {
        row.details = details(connection, sid)?;
    }
    Ok(rows.pop())
}

/// The keys of one starting test, for its result screen. Empty for any other session, and until
/// the projector reaches it.
pub fn session_keys(connection: &Connection, sid: &str) -> Result<Vec<KeyRow>, ProjectorError> {
    let mut statement = connection.prepare_cached(
        "SELECT layout, code, presses, samples, sum_us, errors FROM session_keys
         WHERE sid = ?1
         ORDER BY layout, code",
    )?;
    let rows = statement.query_map([sid], |row| {
        let samples = row.get(3)?;
        Ok(KeyRow {
            layout: row.get(0)?,
            code: row.get(1)?,
            presses: row.get(2)?,
            samples,
            mean_ms: mean_ms(row.get(4)?, samples),
            errors: row.get(5)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

fn recent(connection: &Connection) -> Result<Vec<SessionRow>, ProjectorError> {
    let mut statement = connection.prepare_cached(&format!(
        "SELECT {SESSION_COLUMNS}
         FROM sessions
         WHERE chars > 0
         ORDER BY started_ms DESC, sid DESC
         LIMIT ?1"
    ))?;
    let mut rows: Vec<SessionRow> = statement
        .query_map([RECENT_SESSIONS], session_row)?
        .collect::<Result<_, _>>()?;
    add_targets(connection, &mut rows)?;
    Ok(rows)
}

fn skipped(connection: &Connection) -> Result<Skipped, ProjectorError> {
    let found = connection
        .prepare_cached(
            "SELECT COALESCE(SUM(bad_lines), 0), COALESCE(SUM(unknown), 0),
                 COALESCE(SUM(duplicates), 0), COALESCE(SUM(orphans), 0)
             FROM projected_files",
        )?
        .query_row([], |row| {
            Ok(Skipped {
                bad_lines: row.get(0)?,
                unknown: row.get(1)?,
                duplicates: row.get(2)?,
                orphans: row.get(3)?,
            })
        })?;
    Ok(found)
}

/// The last setup of each mode. `device` is this computer's journal folder.
pub fn last_setups(
    connection: &Connection,
    device: &str,
) -> Result<Vec<LastSetup>, ProjectorError> {
    let mut statement = connection
        .prepare_cached("SELECT mode, sid, ts, source, device FROM last_setups ORDER BY mode")?;
    let rows = statement.query_map([], |row| {
        let source: String = row.get(3)?;
        let owner: String = row.get(4)?;
        Ok(LastSetup {
            mode: row.get(0)?,
            sid: row.get(1)?,
            ts: row.get(2)?,
            // Written by the projector, so this only fails on a damaged database.
            source: serde_json::from_str(&source).unwrap_or(Value::Null),
            this_device: owner == device,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// All XP earned and the highest level granted, for the rules engine.
pub fn standing(connection: &Connection) -> Result<Standing, ProjectorError> {
    // Sessions earn XP, and so do quests.
    let total: i64 = connection
        .prepare_cached(
            "SELECT (SELECT COALESCE(SUM(xp), 0) FROM sessions)
                  + (SELECT COALESCE(SUM(xp), 0) FROM rewards)",
        )?
        .query_row([], |row| row.get(0))?;
    let mut statement = connection.prepare_cached("SELECT id FROM rewards WHERE kind = 'level'")?;
    let granted_level = statement
        .query_map([], |row| row.get::<_, String>(0))?
        .filter_map(Result::ok)
        .filter_map(|id| level_of_id(&id))
        .max()
        .unwrap_or(0);
    Ok(Standing {
        total_xp: total.max(0).cast_unsigned(),
        granted_level,
    })
}

/// The level for Home and the top bar.
pub fn level(connection: &Connection) -> Result<Level, ProjectorError> {
    let standing = standing(connection)?;
    Ok(level_of(standing.total_xp, standing.granted_level))
}

/// The XP of one session, in the parts its summary shows.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SessionXp {
    pub mode: String,
    /// `None` until the session has ended, while its XP can still grow.
    pub reason: Option<String>,
    pub practice_ms: f64,
    pub accuracy: Option<f64>,
    pub base: i64,
    pub bonus: i64,
    pub xp: i64,
    /// The weekly event it ran under, and the extra XP of it inside `xp`.
    pub event: Option<String>,
    pub event_xp: i64,
    /// The level this session reached, when it crossed into a new one. Counted from the XP of this
    /// session, every one before it and the quests granted before it started, so later sessions do
    /// not change an old summary.
    pub new_level: Option<u32>,
    /// Ids of the achievements this session earned, oldest first.
    pub achievements: Vec<String>,
}

/// Rewards written this long after the last key still belong to the session: the projector and the
/// rules engine run a little behind typing, more so while they catch up.
const REWARD_GRACE_MS: f64 = 600_000.0;

pub fn session_xp(connection: &Connection, sid: &str) -> Result<Option<SessionXp>, ProjectorError> {
    let found = connection
        .prepare_cached(
            "SELECT mode, practice_ms, accuracy, xp_base, xp_bonus, xp, started_ms, reason,
                 duration_ms, event, xp_event
             FROM sessions WHERE sid = ?1",
        )?
        .query_row([sid], |row| {
            Ok((
                SessionXp {
                    mode: row.get(0)?,
                    reason: row.get(7)?,
                    practice_ms: row.get(1)?,
                    accuracy: row.get(2)?,
                    base: row.get(3)?,
                    bonus: row.get(4)?,
                    xp: row.get(5)?,
                    event: row.get(9)?,
                    event_xp: row.get(10)?,
                    new_level: None,
                    achievements: Vec::new(),
                },
                row.get::<_, i64>(6)?,
                row.get::<_, f64>(8)?,
            ))
        })
        .optional()?;
    let Some((mut found, started_ms, duration_ms)) = found else {
        return Ok(None);
    };
    // The quests granted before this session started count as well.
    let until: i64 = connection
        .prepare_cached(
            "SELECT (SELECT COALESCE(SUM(xp), 0) FROM sessions
                     WHERE started_ms < ?1 OR (started_ms = ?1 AND sid <= ?2))
                  + (SELECT COALESCE(SUM(xp), 0) FROM rewards WHERE ts_ms < ?1)",
        )?
        .query_row(params![started_ms, sid], |row| row.get(0))?;
    let after = level_of(until.max(0).cast_unsigned(), 0).level;
    let before = level_of((until - found.xp).max(0).cast_unsigned(), 0).level;
    found.new_level = (after > before).then_some(after);
    // The achievements written while it ran or just after, and before the next session started.
    let until = started_ms.saturating_add((duration_ms + REWARD_GRACE_MS) as i64);
    found.achievements = connection
        .prepare_cached(
            "SELECT id FROM rewards
             WHERE kind = 'achievement' AND ts_ms >= ?1 AND ts_ms <= ?2
               AND ts_ms < COALESCE(
                   (SELECT MIN(started_ms) FROM sessions
                    WHERE started_ms > ?1 OR (started_ms = ?1 AND sid > ?3)),
                   ?2 + 1)
             ORDER BY ts_ms, id",
        )?
        .query_map(params![started_ms, until, sid], |row| row.get(0))?
        .collect::<Result<_, _>>()?;
    Ok(Some(found))
}

/// Every table and view as text, with a fixed order, so two databases can be compared exactly.
#[cfg(test)]
pub fn dump(connection: &Connection) -> String {
    use std::fmt::Write;

    use rusqlite::types::ValueRef;

    let mut out = String::new();
    for (table, order) in [
        ("projected_files", "1, 2"),
        ("session_state", "1"),
        ("sessions", "1"),
        ("key_stats", "1, 2, 3"),
        ("bigram_stats", "1, 2, 3, 4"),
        ("trigram_stats", "1, 2, 3, 4, 5, 6"),
        ("model_state", "1, 2"),
        ("session_targets", "1, 2"),
        ("session_keys", "1, 2, 3"),
        ("session_symbols", "1, 2"),
        ("session_minutes", "1, 2"),
        ("rewards", "1"),
        ("settings_latest", "1, 2"),
        ("daily_stats", "1, 2"),
        ("last_setups", "1"),
    ] {
        writeln!(out, "# {table}").unwrap();
        let mut statement = connection
            .prepare(&format!("SELECT * FROM {table} ORDER BY {order}"))
            .unwrap();
        let names: Vec<String> = statement.column_names().map(ToString::to_string).collect();
        writeln!(out, "{}", names.join(" | ")).unwrap();
        let mut rows = statement.query([]).unwrap();
        while let Some(row) = rows.next().unwrap() {
            let cells: Vec<String> = (0..names.len())
                .map(|index| match row.get_ref(index).unwrap() {
                    ValueRef::Null => "NULL".to_owned(),
                    ValueRef::Integer(value) => value.to_string(),
                    ValueRef::Real(value) => format!("{value:?}"),
                    // Zen journals Enter as a character, and a dump keeps one row per line.
                    ValueRef::Text(value) => String::from_utf8_lossy(value).replace('\n', "\\n"),
                    ValueRef::Blob(_) => "BLOB".to_owned(),
                })
                .collect();
            writeln!(out, "{}", cells.join(" | ")).unwrap();
        }
    }
    out
}
