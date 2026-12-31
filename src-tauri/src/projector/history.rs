//! Reads what the student model learns from, day by day (ADR-0030).

use std::collections::BTreeMap;

use rusqlite::{Connection, Row};

use super::ProjectorError;
use crate::brain::model::{Day, day_number};
use crate::brain::student::PracticeDay;
use crate::brain::{letter_of, letter_of_code};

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
    let mut rows = pairs.query([layout])?;
    while let Some(row) = rows.next()? {
        if let (Some(counts), Some(first), Some(second)) = (
            counts(row)?,
            letter_of(text(row, 6)?),
            letter_of(text(row, 7)?),
        ) {
            let day = of_day(&mut days, counts.day);
            day.pairs.push(((first, second), counts));
        }
    }
    Ok(days.into_values().collect())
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
