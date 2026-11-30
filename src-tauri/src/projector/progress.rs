//! What the progress screens and the rules engine read from the derived tables: the streak, the
//! goals and the quests of today and this week (ADR-0013). Everything here is counted on demand
//! from `sessions`, `session_targets` and `rewards`, so it is never stale after a rebuild.

use std::collections::{BTreeMap, HashSet};

use rusqlite::{Connection, params};
use serde::Serialize;
use time::Date;

use super::ProjectorError;
use super::queries::level;
use crate::journal::event::RewardGranted;
use crate::rules::calendar::{Period, day_id, parse_day};
use crate::rules::goals::{Goals, SUGGEST_DAYS, suggest_minutes};
use crate::rules::levels::Level;
use crate::rules::quests::{
    ENOUGH_SAMPLES, PersonalFacts, QuestBoard, QuestFile, RuleError, SessionFacts, board,
};
use crate::rules::streak::{Streak, streak};
use crate::rules::xp::MIN_PRACTICE_MS;

const MS_PER_MINUTE: f64 = 60_000.0;

/// The policies that change what is counted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Policies {
    pub streak_freeze: bool,
    pub goal_minutes: u32,
    pub goal_sessions: u32,
}

/// Home, the summary and the Progress screen.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Progress {
    pub level: Level,
    pub streak: Streak,
    pub goals: Goals,
    /// `None` when the rule file has an error, which `quests_error` then names.
    pub quests: Option<QuestBoard>,
    pub quests_error: Option<String>,
}

/// Practice time of each local date.
pub fn daily_practice(connection: &Connection) -> Result<BTreeMap<Date, f64>, ProjectorError> {
    let mut statement =
        connection.prepare_cached("SELECT date, SUM(practice_ms) FROM sessions GROUP BY date")?;
    let rows = statement.query_map([], |row| Ok((row.get::<_, String>(0)?, row.get(1)?)))?;
    let mut days = BTreeMap::new();
    for row in rows {
        let (date, ms) = row?;
        if let Some(date) = parse_day(&date) {
            days.insert(date, ms);
        }
    }
    Ok(days)
}

/// The sessions that started from `first` to `last`, local dates.
pub fn session_facts(
    connection: &Connection,
    first: Date,
    last: Date,
) -> Result<Vec<SessionFacts>, ProjectorError> {
    let mut statement = connection.prepare_cached(
        "SELECT date, mode, reason, practice_ms, accuracy, chars, backspaces, xp_bonus
         FROM sessions WHERE date BETWEEN ?1 AND ?2 ORDER BY started_ms, sid",
    )?;
    let rows = statement.query_map(params![day_id(first), day_id(last)], |row| {
        Ok((
            row.get::<_, String>(0)?,
            SessionFacts {
                date: first,
                mode: row.get(1)?,
                completed: row.get::<_, Option<String>>(2)?.as_deref() == Some("completed"),
                practice_ms: row.get(3)?,
                accuracy: row.get(4)?,
                chars: row.get(5)?,
                backspaces: row.get(6)?,
                bonus: u32::try_from(row.get::<_, i64>(7)?).unwrap_or(0),
            },
        ))
    })?;
    let mut facts = Vec::new();
    for row in rows {
        let (date, mut session) = row?;
        if let Some(date) = parse_day(&date) {
            session.date = date;
            facts.push(session);
        }
    }
    Ok(facts)
}

/// The personal quest of a week: the focus of its first adaptive session that had an estimate for
/// it, and that key's time in each adaptive session of the week with enough samples.
pub fn personal_facts(
    connection: &Connection,
    week: &Period,
) -> Result<Option<PersonalFacts>, ProjectorError> {
    let (first, last) = (day_id(week.first), day_id(week.last));
    let start = connection
        .prepare_cached(
            "SELECT t.gram, t.before_ms
             FROM sessions s
             JOIN session_targets t
               ON t.sid = s.sid AND t.gram = json_extract(s.source, '$.recipe.focus')
             WHERE s.mode = 'adaptive' AND s.date BETWEEN ?1 AND ?2 AND t.before_ms IS NOT NULL
             ORDER BY s.started_ms, s.sid
             LIMIT 1",
        )?
        .query_map(params![first, last], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, f64>(1)?))
        })?
        .next()
        .transpose()?;
    let Some((gram, before_ms)) = start else {
        return Ok(None);
    };
    let mut statement = connection.prepare_cached(
        "SELECT t.sum_us, t.samples
         FROM sessions s
         JOIN session_targets t ON t.sid = s.sid AND t.gram = ?3
         WHERE s.mode = 'adaptive' AND s.date BETWEEN ?1 AND ?2 AND t.samples >= ?4
         ORDER BY s.started_ms, s.sid",
    )?;
    let measured_ms = statement
        .query_map(params![first, last, gram, ENOUGH_SAMPLES], |row| {
            let sum_us: i64 = row.get(0)?;
            let samples: i64 = row.get(1)?;
            Ok(sum_us as f64 / samples as f64 / 1000.0)
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Some(PersonalFacts {
        gram,
        before_ms,
        measured_ms,
    }))
}

/// Ids of every reward in the journal.
pub fn granted_ids(connection: &Connection) -> Result<HashSet<String>, ProjectorError> {
    let mut statement = connection.prepare_cached("SELECT id FROM rewards")?;
    let ids = statement
        .query_map([], |row| row.get::<_, String>(0))?
        .collect::<Result<HashSet<_>, _>>()?;
    Ok(ids)
}

fn goals(
    connection: &Connection,
    days: &BTreeMap<Date, f64>,
    today: Date,
    week: &Period,
    policies: Policies,
) -> Result<Goals, ProjectorError> {
    let week_sessions: i64 = connection
        .prepare_cached(
            "SELECT COUNT(*) FROM sessions WHERE date BETWEEN ?1 AND ?2 AND practice_ms >= ?3",
        )?
        .query_row(
            params![day_id(week.first), day_id(week.last), MIN_PRACTICE_MS],
            |row| row.get(0),
        )?;
    // Suggest looks back from yesterday, since today is not over.
    let recent: Vec<f64> = days
        .range(..today)
        .rev()
        .filter(|(_, ms)| **ms > 0.0)
        .take(SUGGEST_DAYS)
        .map(|(_, ms)| ms / MS_PER_MINUTE)
        .collect();
    Ok(Goals {
        today_minutes: days.get(&today).copied().unwrap_or(0.0) / MS_PER_MINUTE,
        goal_minutes: policies.goal_minutes,
        week_sessions: u32::try_from(week_sessions).unwrap_or(0),
        goal_sessions: policies.goal_sessions,
        suggested_minutes: suggest_minutes(&recent),
    })
}

/// The quests of `day` and of `week`.
pub fn quest_board(
    connection: &Connection,
    file: &QuestFile,
    day: &Period,
    week: &Period,
) -> Result<QuestBoard, ProjectorError> {
    let first = day.first.min(week.first);
    let last = day.last.max(week.last);
    let sessions = session_facts(connection, first, last)?;
    let personal = personal_facts(connection, week)?;
    Ok(board(file, day, week, &sessions, personal.as_ref()))
}

pub fn progress(
    connection: &Connection,
    quests: Result<&QuestFile, &RuleError>,
    today: Date,
    policies: Policies,
) -> Result<Progress, ProjectorError> {
    let days = daily_practice(connection)?;
    let week = Period::week(today);
    let (quests, quests_error) = match quests {
        Ok(file) => (
            Some(quest_board(connection, file, &Period::day(today), &week)?),
            None,
        ),
        Err(error) => (None, Some(error.0.clone())),
    };
    Ok(Progress {
        level: level(connection)?,
        streak: streak(&days, today, policies.streak_freeze),
        goals: goals(connection, &days, today, &week, policies)?,
        quests,
        quests_error,
    })
}

/// Finished quests not granted yet. Yesterday and last week count too, so a session that ends just
/// after midnight still gets the quest it finished. Older ones have expired.
pub fn due_quests(
    connection: &Connection,
    file: &QuestFile,
    today: Date,
    ts: &str,
) -> Result<Vec<(RewardGranted, String)>, ProjectorError> {
    let granted = granted_ids(connection)?;
    let day = Period::day(today);
    let week = Period::week(today);
    let mut due = quest_board(connection, file, &day, &week)?.due(&granted, ts);
    due.extend(quest_board(connection, file, &day.previous(), &week.previous())?.due(&granted, ts));
    Ok(due)
}
