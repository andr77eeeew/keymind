//! What the tips read from the derived tables (ADR-0025). Nothing is stored for them.

use std::collections::{BTreeMap, HashMap};

use rusqlite::{Connection, params};
use time::{Date, Duration};

use super::ProjectorError;
use super::layout::{EN_QWERTY, Finger, finger_of_letter};
use super::queries::RECOVERY_SQL;
use crate::rules::calendar::day_id;
use crate::rules::tips::{self, Facts, Minute, PairTiming, SymbolLoss, TIP_DAYS, Timing, Tip};

/// The tip for a session that has just ended.
pub fn session_tip(connection: &Connection, today: Date) -> Result<Option<Tip>, ProjectorError> {
    let first = day_id(today.saturating_sub(Duration::days(TIP_DAYS - 1)));
    let turn = connection.query_row("SELECT COUNT(*) FROM sessions", [], |row| row.get(0))?;
    Ok(tips::choose(&facts(connection, &first)?, turn))
}

fn facts(connection: &Connection, first: &str) -> Result<Facts, ProjectorError> {
    Ok(Facts {
        fingers: fingers(connection, first)?,
        pairs: pairs(connection, first)?,
        symbols: symbols(connection, first)?,
        sessions: minutes(connection, first)?,
    })
}

fn fingers(connection: &Connection, first: &str) -> Result<Vec<(Finger, Timing)>, ProjectorError> {
    let mut statement = connection.prepare_cached(
        "SELECT code, SUM(samples), SUM(sum_us) FROM key_stats
         WHERE layout = ?1 AND date >= ?2 AND code LIKE 'Key_'
         GROUP BY code",
    )?;
    let rows = statement.query_map(params![EN_QWERTY, first], |row| {
        let timing = Timing {
            samples: row.get(1)?,
            sum_us: row.get(2)?,
        };
        Ok((row.get::<_, String>(0)?, timing))
    })?;
    let mut fingers: BTreeMap<Finger, Timing> = BTreeMap::new();
    for row in rows {
        let (code, timing) = row?;
        let letter = code.chars().last().map(|c| c.to_ascii_lowercase());
        if let Some(finger) = letter.and_then(finger_of_letter) {
            fingers.entry(finger).or_default().add(timing);
        }
    }
    Ok(fingers.into_iter().collect())
}

/// Lowercase letters only, because Shift takes its own time. A letter typed twice is left out: the
/// finger does not move.
fn pairs(connection: &Connection, first: &str) -> Result<Vec<PairTiming>, ProjectorError> {
    let mut statement = connection.prepare_cached(
        "SELECT first, second, SUM(samples), SUM(sum_us) FROM bigram_stats
         WHERE layout = ?1 AND date >= ?2 AND first <> second
         GROUP BY first, second HAVING SUM(samples) > 0
         ORDER BY first, second",
    )?;
    let rows = statement.query_map(params![EN_QWERTY, first], |row| {
        let timing = Timing {
            samples: row.get(2)?,
            sum_us: row.get(3)?,
        };
        Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?, timing))
    })?;
    let mut pairs = Vec::new();
    for row in rows {
        let (a, b, timing) = row?;
        if let (Some(from), Some(to)) = (finger_of(&a), finger_of(&b)) {
            pairs.push(PairTiming {
                pair: format!("{a}{b}"),
                same_finger: from == to,
                timing,
            });
        }
    }
    Ok(pairs)
}

fn finger_of(text: &str) -> Option<Finger> {
    let mut chars = text.chars();
    let letter = chars.next()?;
    chars
        .next()
        .is_none()
        .then(|| finger_of_letter(letter))
        .flatten()
}

/// Sessions without a base cannot measure the time after a symbol, so their uses do not count.
fn symbols(connection: &Connection, first: &str) -> Result<Vec<SymbolLoss>, ProjectorError> {
    let mut statement = connection.prepare_cached(&format!(
        "SELECT symbol, SUM(windows), {RECOVERY_SQL}
         FROM session_symbols JOIN sessions USING (sid)
         WHERE date >= ?1 AND excess_us IS NOT NULL AND gaps > 0
         GROUP BY symbol
         ORDER BY symbol"
    ))?;
    let rows = statement.query_map([first], |row| {
        Ok(SymbolLoss {
            symbol: row.get(0)?,
            windows: row.get(1)?,
            lost_ms: row.get(2)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

fn minutes(connection: &Connection, first: &str) -> Result<Vec<Vec<Minute>>, ProjectorError> {
    let mut statement = connection.prepare_cached(
        "SELECT sid, minute, session_minutes.judged, session_minutes.correct
         FROM session_minutes JOIN sessions USING (sid)
         WHERE date >= ?1 AND session_minutes.judged > 0",
    )?;
    let rows = statement.query_map([first], |row| {
        let minute = Minute {
            minute: row.get(1)?,
            judged: row.get(2)?,
            correct: row.get(3)?,
        };
        Ok((row.get::<_, String>(0)?, minute))
    })?;
    let mut sessions: HashMap<String, Vec<Minute>> = HashMap::new();
    for row in rows {
        let (sid, minute) = row?;
        sessions.entry(sid).or_default().push(minute);
    }
    Ok(sessions.into_values().collect())
}
