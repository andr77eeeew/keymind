//! Reads what the brain learns from: days of typing (ADR-0030), and the adaptive sessions with what
//! they trained (ADR-0031).

use std::collections::{BTreeMap, BTreeSet};

use rusqlite::{Connection, Row, Rows};
use serde::Serialize;

use super::ProjectorError;
use super::gain::day_factors;
use crate::brain::decide::Side;
use crate::brain::gram::Gram;
use crate::brain::model::{Day, day_number};
use crate::brain::next::{Standing, Typed};
use crate::brain::reward::Trained;
use crate::brain::student::PracticeDay;
use crate::brain::{letter_of, letter_of_code};
use crate::generator::adaptive::USUAL_SHARES;
use crate::journal::event::TextSource;

/// A session with fewer timed presses of its target did not practise it.
const LEAST_PRACTICE: i64 = 20;

/// Every day of practice on `layout`, oldest first.
pub fn practice_days(
    connection: &Connection,
    layout: &str,
) -> Result<Vec<PracticeDay>, ProjectorError> {
    let mut days: BTreeMap<i32, PracticeDay> = BTreeMap::new();
    let mut keys = connection.prepare_cached(
        "SELECT date, presses, samples, sum_us, sum_sq_us, errors, code FROM key_stats
         WHERE layout = ?1 ORDER BY date, layout, code",
    )?;
    let mut rows = keys.query([layout])?;
    while let Some(row) = rows.next()? {
        if let (Some(counts), Some(letter)) = (counts(row)?, letter_of_code(text(row, 6)?)) {
            of_day(&mut days, counts.day).keys.push((letter, counts));
        }
    }

    let mut pairs = connection.prepare_cached(
        "SELECT date, presses, samples, sum_us, sum_sq_us, errors, first, second FROM bigram_stats
         WHERE layout = ?1 ORDER BY date, layout, first, second",
    )?;
    read_pairs(&mut pairs.query([layout])?, &mut days)?;
    Ok(days.into_values().collect())
}

/// The same days with the part of them that was practice text, and how much slower that is.
pub fn typed(connection: &Connection, layout: &str) -> Result<Typed, ProjectorError> {
    let mut practice: BTreeMap<i32, PracticeDay> = BTreeMap::new();
    let mut pairs = connection.prepare_cached(
        "SELECT date, SUM(presses), SUM(samples), SUM(sum_us), SUM(sum_sq_us), SUM(errors),
             first, second
         FROM trigram_stats WHERE mode = 'adaptive' AND layout = ?1
         GROUP BY date, first, second ORDER BY date, first, second",
    )?;
    read_pairs(&mut pairs.query([layout])?, &mut practice)?;
    let wanted: BTreeSet<i32> = practice.keys().copied().collect();
    Ok(Typed {
        days: practice_days(connection, layout)?,
        practice: practice.into_values().collect(),
        factors: day_factors(connection, layout, &wanted)?,
    })
}

/// Every adaptive session so far, with what it trained and who chose it.
pub fn standing(connection: &Connection, layout: &str) -> Result<Standing, ProjectorError> {
    let mut statement = connection.prepare_cached(
        "SELECT s.sid, s.date, s.source, COALESCE(t.samples, 0) FROM sessions AS s
         LEFT JOIN session_targets AS t
             ON t.sid = s.sid AND t.gram = json_extract(s.source, '$.recipe.focus')
         WHERE s.mode = 'adaptive' AND s.layout = ?1 ORDER BY s.started_ms, s.sid",
    )?;
    let mut rows = statement.query([layout])?;
    let mut found = Standing::default();
    while let Some(row) = rows.next()? {
        // A source of a newer version is still a session, but nothing is known about it.
        let sid: String = row.get(0)?;
        found.sessions += 1;
        found.last_sid.clone_from(&sid);
        let Ok(TextSource::Adaptive { recipe, .. }) = serde_json::from_str(text(row, 2)?) else {
            continue;
        };
        let side = Side::parse(&recipe.brain);
        if recipe.compare {
            match side {
                Side::Ml => found.started.ml += 1,
                Side::Heuristic => found.started.heuristic += 1,
            }
        }
        let (Some(day), Some(target)) = (day_number(text(row, 1)?), Gram::parse(&recipe.focus))
        else {
            continue;
        };
        if row.get::<_, i64>(3)? >= LEAST_PRACTICE {
            found.trained.push(Trained {
                sid,
                day,
                target,
                shares: recipe
                    .shares
                    .unwrap_or_else(|| USUAL_SHARES.with_review(!recipe.review.is_empty())),
                side,
                compared: recipe.compare,
            });
        }
    }
    // A clock or a time zone may have been set back.
    found.trained.sort_by_key(|session| session.day);
    Ok(found)
}

/// The sessions of one side of the comparison, whether or not their results are known.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize)]
pub struct Taken {
    /// Sessions that ended.
    pub ended: u32,
    /// Those typed to the end of their text.
    pub finished: u32,
    /// Their mean speed. Only for context: it is not what the sides are compared by.
    pub wpm: Option<f64>,
}

/// What each side of the comparison has had so far.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize)]
pub struct Sides {
    pub ml: Taken,
    pub heuristic: Taken,
}

pub fn compared_sides(connection: &Connection, layout: &str) -> Result<Sides, ProjectorError> {
    let mut statement = connection.prepare_cached(
        "SELECT json_extract(source, '$.recipe.brain'), COUNT(*), SUM(reason = 'completed'),
             AVG(CASE WHEN correct > 0 THEN wpm END)
         FROM sessions
         WHERE mode = 'adaptive' AND layout = ?1 AND reason IS NOT NULL
             AND json_extract(source, '$.recipe.compare') = 1
         GROUP BY 1",
    )?;
    let mut rows = statement.query([layout])?;
    let mut found = Sides::default();
    while let Some(row) = rows.next()? {
        let taken = Taken {
            ended: row.get(1)?,
            finished: row.get(2)?,
            wpm: row.get(3)?,
        };
        match text(row, 0)? {
            "ml" => found.ml = taken,
            "heuristic" => found.heuristic = taken,
            _ => {}
        }
    }
    Ok(found)
}

/// Adds rows of counters and two letters to their days.
fn read_pairs(rows: &mut Rows<'_>, days: &mut BTreeMap<i32, PracticeDay>) -> rusqlite::Result<()> {
    while let Some(row) = rows.next()? {
        if let (Some(counts), Some(first), Some(second)) = (
            counts(row)?,
            letter_of(text(row, 6)?),
            letter_of(text(row, 7)?),
        ) {
            let day = of_day(days, counts.day);
            day.pairs.push(((first, second), counts));
        }
    }
    Ok(())
}

fn of_day(days: &mut BTreeMap<i32, PracticeDay>, day: i32) -> &mut PracticeDay {
    days.entry(day).or_insert_with(|| PracticeDay {
        day,
        ..PracticeDay::default()
    })
}

fn text<'a>(row: &'a Row<'_>, index: usize) -> rusqlite::Result<&'a str> {
    Ok(row.get_ref(index)?.as_str().unwrap_or_default())
}

/// The counters after the date. `None` for a date that cannot be read.
fn counts(row: &Row<'_>) -> rusqlite::Result<Option<Day>> {
    let Some(day) = day_number(text(row, 0)?) else {
        return Ok(None);
    };
    Ok(Some(Day {
        day,
        presses: row.get(1)?,
        samples: row.get(2)?,
        sum_us: row.get(3)?,
        sum_sq_us: row.get(4)?,
        errors: row.get(5)?,
    }))
}
