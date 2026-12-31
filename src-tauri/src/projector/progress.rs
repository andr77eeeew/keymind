//! What the progress screens and the rules engine read from the derived tables: the streak, the
//! goals, the quests of today and this week, the achievements (ADR-0013) and the weekly events
//! (ADR-0020). Everything here is
//! counted on demand from `sessions`, `session_targets`, `model_state` and `rewards`, so it is never
//! stale after a rebuild.

use std::collections::{BTreeMap, HashMap, HashSet};

use rusqlite::{Connection, params};
use serde::Serialize;
use time::format_description::well_known::Rfc3339;
use time::{Date, OffsetDateTime};

use super::ProjectorError;
use super::challenges::{challenge_bests, ghost_wins};
use super::model::knowledge;
use super::queries::level;
use crate::brain::LAYOUT;
use crate::brain::model::{PRIOR_SAMPLES, Prior, Trace, estimate, pooled};
use crate::journal::event::RewardGranted;
use crate::rules::achievements::{self, AchievementBoard, AchievementFile, Lifetime, Measured};
use crate::rules::calendar::{Period, day_id, parse_day};
use crate::rules::events::{self, EventBoard, EventFacts, EventFile};
use crate::rules::goals::{Goals, SUGGEST_DAYS, suggest_minutes};
use crate::rules::levels::Level;
use crate::rules::quests::{
    ENOUGH_SAMPLES, PersonalFacts, QuestBoard, QuestFile, RuleError, SessionFacts, board,
};
use crate::rules::reminders::HABIT_DAYS;
use crate::rules::streak::{Streak, streak};
use crate::rules::xp::MIN_PRACTICE_MS;
use crate::settings::ClockTime;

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

/// The first start of each of the last practice days before `today`, for the usual time of a reminder
/// (ADR-0024). Today is left out, so practising now does not move the reminder of today.
pub fn first_starts(
    connection: &Connection,
    today: Date,
) -> Result<Vec<ClockTime>, ProjectorError> {
    // SQLite takes `ts` from the row that holds the minimum.
    let mut statement = connection.prepare_cached(
        "SELECT ts, MIN(started_ms) FROM sessions WHERE date < ?1 AND practice_ms >= ?2
         GROUP BY date ORDER BY date DESC LIMIT ?3",
    )?;
    let limit = i64::try_from(HABIT_DAYS).unwrap_or(i64::MAX);
    let rows = statement.query_map(params![day_id(today), MIN_PRACTICE_MS, limit], |row| {
        row.get::<_, String>(0)
    })?;
    let mut starts = Vec::new();
    for row in rows {
        // The offset stays as it was written, so a trip keeps the habit in local time.
        if let Ok(start) = OffsetDateTime::parse(&row?, &Rfc3339) {
            starts.push(ClockTime::of(start.time()));
        }
    }
    Ok(starts)
}

/// The sessions that started from `first` to `last`, local dates, with the symbols each one typed
/// right.
fn period_facts(
    connection: &Connection,
    first: Date,
    last: Date,
) -> Result<Vec<SessionFacts>, ProjectorError> {
    let sessions = rows_of(connection, Some(first), Some(last))?;
    let mut statement = connection.prepare_cached(
        "SELECT s.sid, y.symbol, y.presses - y.errors
         FROM sessions s JOIN session_symbols y ON y.sid = s.sid
         WHERE s.date BETWEEN ?1 AND ?2 AND y.presses > y.errors",
    )?;
    let rows = statement.query_map(params![day_id(first), day_id(last)], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, i64>(2)?,
        ))
    })?;
    let mut typed: HashMap<String, BTreeMap<char, u32>> = HashMap::new();
    for row in rows {
        let (sid, symbol, count) = row?;
        if let Some(symbol) = symbol.chars().next() {
            let count = u32::try_from(count).unwrap_or(0);
            typed.entry(sid).or_default().insert(symbol, count);
        }
    }
    Ok(sessions
        .into_iter()
        .map(|(sid, mut session)| {
            session.symbols = typed.remove(&sid).unwrap_or_default();
            session
        })
        .collect())
}

/// Every session. Their symbols stay empty: over a long history they are many rows, and no
/// achievement asks for them.
fn all_facts(connection: &Connection) -> Result<Vec<SessionFacts>, ProjectorError> {
    let rows = rows_of(connection, None, None)?;
    Ok(rows.into_iter().map(|(_, session)| session).collect())
}

/// The sessions that started from `first` to `last`, local dates, each with its id. Both open reads
/// every session.
fn rows_of(
    connection: &Connection,
    first: Option<Date>,
    last: Option<Date>,
) -> Result<Vec<(String, SessionFacts)>, ProjectorError> {
    let mut statement = connection.prepare_cached(
        "SELECT sid, date, mode, reason, practice_ms, accuracy, chars, correct,
             judged - judged_correct, backspaces, wpm, rhythm, xp_bonus
         FROM sessions
         WHERE (?1 IS NULL OR date >= ?1) AND (?2 IS NULL OR date <= ?2)
         ORDER BY started_ms, sid",
    )?;
    let rows = statement.query_map(params![first.map(day_id), last.map(day_id)], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, String>(1)?,
            SessionFacts {
                date: Date::MIN,
                mode: row.get(2)?,
                completed: row.get::<_, Option<String>>(3)?.as_deref() == Some("completed"),
                practice_ms: row.get(4)?,
                accuracy: row.get(5)?,
                chars: row.get(6)?,
                correct: row.get(7)?,
                errors: row.get(8)?,
                backspaces: row.get(9)?,
                wpm: row.get(10)?,
                rhythm: row.get(11)?,
                bonus: u32::try_from(row.get::<_, i64>(12)?).unwrap_or(0),
                symbols: BTreeMap::new(),
            },
        ))
    })?;
    let mut facts = Vec::new();
    for row in rows {
        let (sid, date, mut session) = row?;
        if let Some(date) = parse_day(&date) {
            session.date = date;
            facts.push((sid, session));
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
            "SELECT t.gram, t.expected_ms
             FROM sessions s
             JOIN session_targets t
               ON t.sid = s.sid AND t.gram = json_extract(s.source, '$.recipe.focus')
             WHERE s.mode = 'adaptive' AND s.date BETWEEN ?1 AND ?2 AND t.expected_ms IS NOT NULL
             ORDER BY s.started_ms, s.sid
             LIMIT 1",
        )?
        .query_map(params![first, last], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, f64>(1)?))
        })?
        .next()
        .transpose()?;
    let Some((gram, expected_ms)) = start else {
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
        expected_ms,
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
    let sessions = period_facts(connection, first, last)?;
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

/// Ids of every reward in the journal, with the time it was written.
pub fn granted_times(connection: &Connection) -> Result<HashMap<String, String>, ProjectorError> {
    let mut statement = connection.prepare_cached("SELECT id, ts FROM rewards")?;
    let times = statement
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<Result<HashMap<_, _>, _>>()?;
    Ok(times)
}

/// The brain's estimates on `today` that rest on enough recent samples to mean something.
fn measured<'a>(
    traces: impl IntoIterator<Item = &'a Trace>,
    prior: Prior,
    today: i32,
) -> Vec<Measured> {
    traces
        .into_iter()
        .map(|trace| estimate(Some(trace), prior, today))
        .filter(|found| found.samples >= PRIOR_SAMPLES)
        .map(|found| Measured {
            ms: found.ms,
            error: found.error,
        })
        .collect()
}

/// The whole history, for the achievements. `streaks` off leaves the streak out.
pub fn lifetime(
    connection: &Connection,
    today: Date,
    streaks: bool,
    freeze: bool,
) -> Result<Lifetime, ProjectorError> {
    let days = daily_practice(connection)?;
    let known = knowledge(connection, LAYOUT)?;
    let day = today.to_julian_day();
    // The brain's prior for an unknown letter or pair: what is known of every letter.
    let prior = pooled(known.keys.values(), day);
    let quests: i64 = connection
        .prepare_cached("SELECT COUNT(*) FROM rewards WHERE kind = 'quest'")?
        .query_row([], |row| row.get(0))?;
    let letters = known
        .opened
        .iter()
        .filter(|c| c.is_ascii_lowercase())
        .count();
    Ok(Lifetime {
        sessions: all_facts(connection)?,
        longest_streak: streaks.then(|| streak(&days, today, freeze).longest),
        days: days.into_values().filter(|ms| *ms > 0.0).collect(),
        level: level(connection)?.level,
        quests: u32::try_from(quests).unwrap_or(0),
        letters: u32::try_from(letters).unwrap_or(0),
        keys: measured(known.keys.values(), prior, day),
        pairs: measured(known.pairs.values(), prior, day),
        challenge_bests: challenge_bests(connection)?,
        ghost_wins: ghost_wins(connection)?,
    })
}

/// Every achievement with its progress, for the Achievements tab, with the earned ones of events.
pub fn achievement_board(
    connection: &Connection,
    file: &AchievementFile,
    events: Option<&EventFile>,
    today: Date,
    streaks: bool,
    freeze: bool,
) -> Result<AchievementBoard, ProjectorError> {
    let life = lifetime(connection, today, streaks, freeze)?;
    Ok(achievements::board(
        file,
        events,
        &life,
        &granted_times(connection)?,
    ))
}

/// Achievements whose condition holds and that were never granted.
pub fn due_achievements(
    connection: &Connection,
    file: &AchievementFile,
    today: Date,
    streaks: bool,
    freeze: bool,
    ts: &str,
) -> Result<Vec<(RewardGranted, String)>, ProjectorError> {
    let granted = granted_ids(connection)?;
    let all_granted = file
        .achievement
        .iter()
        .all(|rule| granted.contains(&achievements::reward_id(rule)));
    if all_granted {
        return Ok(Vec::new());
    }
    let life = lifetime(connection, today, streaks, freeze)?;
    Ok(achievements::due(file, &life, &granted, ts))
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

/// The event of this week, the ones to come and the past ones, for the Events tab and Home.
pub fn event_board(
    connection: &Connection,
    file: &EventFile,
    today: Date,
) -> Result<EventBoard, ProjectorError> {
    let week = Period::week(today);
    let first_day: Option<String> = connection
        .prepare_cached("SELECT MIN(date) FROM sessions")?
        .query_row([], |row| row.get(0))?;
    let xp_so_far = match file.in_week(&week) {
        Some(rule) => connection
            .prepare_cached(
                "SELECT COALESCE(SUM(xp_event), 0) FROM sessions
                 WHERE event = ?1 AND date BETWEEN ?2 AND ?3",
            )?
            .query_row(
                params![rule.id, day_id(week.first), day_id(week.last)],
                |row| row.get(0),
            )?,
        None => 0,
    };
    let facts = EventFacts {
        first_day: first_day.as_deref().and_then(parse_day),
        sessions: period_facts(connection, events::board_starts(file, today), week.last)?,
        granted: granted_times(connection)?,
        xp_so_far,
    };
    Ok(events::board(file, today, &facts))
}

/// Finished event tasks not granted yet, of this week and of the last one, as with the quests.
pub fn due_event_rewards(
    connection: &Connection,
    file: &EventFile,
    today: Date,
    ts: &str,
) -> Result<Vec<(RewardGranted, String)>, ProjectorError> {
    let week = Period::week(today);
    let last = week.previous();
    if file.in_week(&week).is_none() && file.in_week(&last).is_none() {
        return Ok(Vec::new());
    }
    let sessions = period_facts(connection, last.first, week.last)?;
    let granted = granted_ids(connection)?;
    let mut due = events::due(file, &week, &sessions, &granted, ts);
    due.extend(events::due(file, &last, &sessions, &granted, ts));
    Ok(due)
}
