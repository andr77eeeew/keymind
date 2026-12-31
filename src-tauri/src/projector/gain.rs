//! What adaptive sessions were expected to measure on their targets, and the XP of the gain on the
//! focus. See ADR-0029.
//!
//! Both depend on the days before a session, and those may be read later than the session itself: a
//! journal from another computer brings old days. So they are computed again from the tables after
//! every pass, like `model_state`, and a rebuild gives the same bytes.

use std::collections::{BTreeMap, BTreeSet};

use rusqlite::{Connection, Transaction, params};

use super::ProjectorError;
use crate::brain::model::day_number;
use crate::brain::practice::{PairDay, factors};
use crate::rules::xp::{XpInput, focus_gain, session_xp};

/// The factor of each layout and day with an adaptive session.
type Factors = BTreeMap<(String, i32), f64>;

struct Session {
    sid: String,
    layout: String,
    day: Option<i32>,
    practice_ms: f64,
    accuracy: Option<f64>,
    xp_factor: u32,
    /// The estimate for the focus at the start, and what the session measured on it.
    before_ms: Option<f64>,
    samples: i64,
    sum_us: i64,
}

pub fn refresh(transaction: &Transaction<'_>) -> Result<(), ProjectorError> {
    let sessions = adaptive_sessions(transaction)?;
    if sessions.is_empty() {
        return Ok(());
    }
    let factors = read_factors(transaction, &sessions)?;

    // Only what changed is written, so a pass after one session writes one session.
    let mut expect = transaction.prepare_cached(
        "UPDATE session_targets SET expected_ms = before_ms * ?2
         WHERE sid = ?1 AND expected_ms IS NOT before_ms * ?2",
    )?;
    let mut pay = transaction.prepare_cached(
        "UPDATE sessions SET xp_bonus = ?2, xp_event = ?3, xp = ?4
         WHERE sid = ?1 AND (xp_bonus <> ?2 OR xp_event <> ?3 OR xp <> ?4)",
    )?;
    for session in &sessions {
        let factor = session
            .day
            .and_then(|day| factors.get(&(session.layout.clone(), day)))
            .copied()
            .unwrap_or(1.0);
        expect.execute(params![session.sid, factor])?;
        let xp = session_xp(&XpInput {
            zen: false,
            practice_ms: session.practice_ms,
            accuracy: session.accuracy,
            focus_gain_ms: focus_gain(
                session.before_ms.map(|before| before * factor),
                session.samples,
                session.sum_us,
            ),
        })
        .times(session.xp_factor);
        pay.execute(params![session.sid, xp.bonus, xp.event, xp.total])?;
    }
    Ok(())
}

fn adaptive_sessions(connection: &Connection) -> Result<Vec<Session>, ProjectorError> {
    // The first target is the focus. The first recipes had no list of targets.
    let mut statement = connection.prepare_cached(
        "SELECT s.sid, s.layout, s.date, s.practice_ms, s.accuracy, s.xp_factor,
             t.before_ms, COALESCE(t.samples, 0), COALESCE(t.sum_us, 0)
         FROM sessions AS s
         LEFT JOIN session_targets AS t ON t.sid = s.sid AND t.gram = COALESCE(
             json_extract(s.source, '$.recipe.targets[0]'), json_extract(s.source, '$.recipe.focus'))
         WHERE s.mode = 'adaptive'
         ORDER BY s.sid",
    )?;
    let sessions = statement
        .query_map([], |row| {
            Ok(Session {
                sid: row.get(0)?,
                layout: row.get(1)?,
                day: day_number(&row.get::<_, String>(2)?),
                practice_ms: row.get(3)?,
                accuracy: row.get(4)?,
                xp_factor: u32::try_from(row.get::<_, i64>(5)?).unwrap_or(1),
                before_ms: row.get(6)?,
                samples: row.get(7)?,
                sum_us: row.get(8)?,
            })
        })?
        .collect::<Result<_, _>>()?;
    Ok(sessions)
}

fn read_factors(connection: &Connection, sessions: &[Session]) -> Result<Factors, ProjectorError> {
    let mut wanted: BTreeMap<&str, BTreeSet<i32>> = BTreeMap::new();
    for session in sessions {
        if let Some(day) = session.day {
            wanted.entry(&session.layout).or_default().insert(day);
        }
    }
    let mut found = Factors::new();
    for (layout, days) in wanted {
        for (day, factor) in day_factors(connection, layout, &days)? {
            found.insert((layout.to_owned(), day), factor);
        }
    }
    Ok(found)
}

/// How much slower practice text was expected to be on each of `days`.
pub(super) fn day_factors(
    connection: &Connection,
    layout: &str,
    days: &BTreeSet<i32>,
) -> Result<BTreeMap<i32, f64>, ProjectorError> {
    let practice = read_pairs(
        connection,
        "SELECT date, first, second, samples, sum_us FROM trigram_stats
         WHERE mode = 'adaptive' AND layout = ?1 ORDER BY mode, layout, date, before, first, second",
        layout,
    )?;
    let all = read_pairs(
        connection,
        "SELECT date, first, second, samples, sum_us FROM bigram_stats
         WHERE layout = ?1 ORDER BY date, layout, first, second",
        layout,
    )?;
    Ok(factors(&practice, &all, days))
}

fn read_pairs(
    connection: &Connection,
    query: &str,
    layout: &str,
) -> Result<Vec<PairDay>, ProjectorError> {
    let mut statement = connection.prepare_cached(query)?;
    let mut rows = statement.query([layout])?;
    let mut pairs = Vec::new();
    // Thousands of rows in a row share a date, so it is read once.
    let mut date = String::new();
    let mut day = None;
    while let Some(row) = rows.next()? {
        let found = row.get_ref(0)?.as_str().unwrap_or_default();
        if found != date {
            found.clone_into(&mut date);
            day = day_number(found);
        }
        if let Some(day) = day {
            pairs.push(PairDay {
                day,
                pair: (row.get(1)?, row.get(2)?),
                samples: row.get(3)?,
                sum_us: row.get(4)?,
            });
        }
    }
    Ok(pairs)
}
