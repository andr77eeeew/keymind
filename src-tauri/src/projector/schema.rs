//! The derived tables, and opening the database file. See ADR-0008.
//!
//! There are no migrations. The journal holds everything, so a file of another schema version is
//! simply deleted and rebuilt. Any change to these tables, or to the meaning of a number in them,
//! must raise `SCHEMA_VERSION`.

use std::fs;
use std::io;
use std::path::Path;
use std::time::Duration;

use rusqlite::{Connection, OpenFlags};

use super::ProjectorError;

pub const SCHEMA_VERSION: i64 = 13;

const BUSY_TIMEOUT: Duration = Duration::from_secs(5);

const TABLES: &str = "
CREATE TABLE projected_files (
    device     TEXT NOT NULL,
    file       TEXT NOT NULL,
    bytes      INTEGER NOT NULL,
    events     INTEGER NOT NULL,
    bad_lines  INTEGER NOT NULL,
    unknown    INTEGER NOT NULL,
    duplicates INTEGER NOT NULL,
    orphans    INTEGER NOT NULL,
    PRIMARY KEY (device, file)
) WITHOUT ROWID;

CREATE TABLE session_state (
    sid      TEXT PRIMARY KEY,
    last_seq INTEGER NOT NULL,
    state    TEXT
) WITHOUT ROWID;

CREATE TABLE sessions (
    sid            TEXT PRIMARY KEY,
    device         TEXT NOT NULL,
    ts             TEXT NOT NULL,
    started_ms     INTEGER NOT NULL,
    date           TEXT NOT NULL,
    mode           TEXT NOT NULL,
    layout         TEXT NOT NULL,
    source         TEXT NOT NULL,
    reason         TEXT,
    duration_ms    REAL NOT NULL,
    chars          INTEGER NOT NULL,
    correct        INTEGER NOT NULL,
    judged         INTEGER NOT NULL,
    judged_correct INTEGER NOT NULL,
    backspaces     INTEGER NOT NULL,
    cpm            REAL NOT NULL,
    wpm            REAL NOT NULL,
    accuracy       REAL,
    rhythm         REAL,
    -- XP (ADR-0013): practice time with each gap capped at the gap limit, XP for that time before
    -- accuracy, the bonus for the focus key and the total. event is the weekly event the session ran
    -- under, xp_factor how many times it counts the session and xp_event the extra XP it brought,
    -- which is part of the total (ADR-0020). The bonus of an adaptive session depends on the days
    -- before it, so it is added after each pass, not with the session (ADR-0029).
    practice_ms    REAL NOT NULL DEFAULT 0,
    xp_base        INTEGER NOT NULL DEFAULT 0,
    xp_bonus       INTEGER NOT NULL DEFAULT 0,
    xp             INTEGER NOT NULL DEFAULT 0,
    event          TEXT,
    xp_factor      INTEGER NOT NULL DEFAULT 1,
    xp_event       INTEGER NOT NULL DEFAULT 0,
    -- Challenges and the ghost (ADR-0014): the challenge as the session ran it, as JSON; the
    -- session it raced; the identity of its text when that text can be typed again, never for a
    -- challenge; and the characters it reached before its first error.
    challenge      TEXT,
    ghost          TEXT,
    text_key       TEXT,
    clean_chars    INTEGER NOT NULL DEFAULT 0,
    -- Symbols and errors (ADR-0017): the gaps of ordinary typing that recovery is measured
    -- against, the first error of each run by kind, and presses of the right key with the wrong
    -- Shift.
    base_samples   INTEGER NOT NULL DEFAULT 0,
    base_sum_us    INTEGER NOT NULL DEFAULT 0,
    substitutions  INTEGER NOT NULL DEFAULT 0,
    omissions      INTEGER NOT NULL DEFAULT 0,
    transpositions INTEGER NOT NULL DEFAULT 0,
    shift_errors   INTEGER NOT NULL DEFAULT 0
) WITHOUT ROWID;
CREATE INDEX sessions_by_date ON sessions (date);
CREATE INDEX sessions_by_start ON sessions (started_ms);
CREATE INDEX sessions_by_text ON sessions (text_key) WHERE text_key IS NOT NULL;

CREATE TABLE key_stats (
    date      TEXT NOT NULL,
    layout    TEXT NOT NULL,
    code      TEXT NOT NULL,
    presses   INTEGER NOT NULL,
    samples   INTEGER NOT NULL,
    sum_us    INTEGER NOT NULL,
    sum_sq_us INTEGER NOT NULL,
    errors    INTEGER NOT NULL,
    PRIMARY KEY (date, layout, code)
) WITHOUT ROWID;

CREATE TABLE bigram_stats (
    date      TEXT NOT NULL,
    layout    TEXT NOT NULL,
    first     TEXT NOT NULL,
    second    TEXT NOT NULL,
    presses   INTEGER NOT NULL,
    samples   INTEGER NOT NULL,
    sum_us    INTEGER NOT NULL,
    sum_sq_us INTEGER NOT NULL,
    errors    INTEGER NOT NULL,
    PRIMARY KEY (date, layout, first, second)
) WITHOUT ROWID;

-- Transitions by the kind of text and the character before them (ADR-0029). The presses are those of
-- bigram_stats, so the rows of a day add up to it. before is empty where the run of presses began, at
-- the start of a text or after a pause or a correction. mode comes first in the key, because the
-- correction for practice text reads the adaptive rows alone.
CREATE TABLE trigram_stats (
    mode      TEXT NOT NULL,
    layout    TEXT NOT NULL,
    date      TEXT NOT NULL,
    before    TEXT NOT NULL,
    first     TEXT NOT NULL,
    second    TEXT NOT NULL,
    presses   INTEGER NOT NULL,
    samples   INTEGER NOT NULL,
    sum_us    INTEGER NOT NULL,
    sum_sq_us INTEGER NOT NULL,
    errors    INTEGER NOT NULL,
    PRIMARY KEY (mode, layout, date, before, first, second)
) WITHOUT ROWID;

-- The student model, folded from key_stats and bigram_stats (ADR-0010), and from session_symbols for
-- symbols (ADR-0018). A gram is a letter, two letters or a symbol.
-- Sums are decayed to last_date, so the table does not depend on when it was computed.
CREATE TABLE model_state (
    layout        TEXT NOT NULL,
    gram          TEXT NOT NULL,
    half_life     REAL NOT NULL,
    last_date     TEXT NOT NULL,
    samples       REAL NOT NULL,
    sum_ms        REAL NOT NULL,
    sum_sq_ms     REAL NOT NULL,
    presses       REAL NOT NULL,
    errors        REAL NOT NULL,
    mastered      INTEGER NOT NULL,
    total_samples INTEGER NOT NULL,
    PRIMARY KEY (layout, gram)
) WITHOUT ROWID;

-- The targets of each adaptive session: the brain's estimate at the start, and what the session
-- measured with the definitions of key_stats and bigram_stats (ADR-0010). before_ms is NULL for a
-- target the brain knew too little about. expected_ms is the same estimate for the text of the
-- session: practice text is slower, so its gain is counted from there (ADR-0029). A Symbols session
-- expects its estimate as it is.
CREATE TABLE session_targets (
    sid       TEXT NOT NULL,
    gram      TEXT NOT NULL,
    before_ms REAL,
    expected_ms REAL,
    presses   INTEGER NOT NULL,
    samples   INTEGER NOT NULL,
    sum_us    INTEGER NOT NULL,
    errors    INTEGER NOT NULL,
    PRIMARY KEY (sid, gram)
) WITHOUT ROWID;

-- The keys of each starting test on their own, counted like key_stats, so its result shows
-- that minute alone. Other modes add nothing here.
CREATE TABLE session_keys (
    sid       TEXT NOT NULL,
    layout    TEXT NOT NULL,
    code      TEXT NOT NULL,
    presses   INTEGER NOT NULL,
    samples   INTEGER NOT NULL,
    sum_us    INTEGER NOT NULL,
    errors    INTEGER NOT NULL,
    PRIMARY KEY (sid, layout, code)
) WITHOUT ROWID;

-- Each symbol of each session (ADR-0017): its own time and errors like a key, and its recovery
-- window. excess_us is how far the gaps of its windows lie above the base of that session, so
-- sessions add up; NULL when the session had no base. The student model folds these rows by day
-- (ADR-0018), so they keep the squares of the gaps too.
CREATE TABLE session_symbols (
    sid           TEXT NOT NULL,
    symbol        TEXT NOT NULL,
    presses       INTEGER NOT NULL,
    samples       INTEGER NOT NULL,
    sum_us        INTEGER NOT NULL,
    sum_sq_us     INTEGER NOT NULL,
    errors        INTEGER NOT NULL,
    shift_errors  INTEGER NOT NULL,
    windows       INTEGER NOT NULL,
    gaps          INTEGER NOT NULL,
    gap_sum_us    INTEGER NOT NULL,
    excess_us     INTEGER,
    window_errors INTEGER NOT NULL,
    PRIMARY KEY (sid, symbol)
) WITHOUT ROWID;

-- Judged presses by minute of practice time, for the fatigue curve (ADR-0017).
CREATE TABLE session_minutes (
    sid     TEXT NOT NULL,
    minute  INTEGER NOT NULL,
    judged  INTEGER NOT NULL,
    correct INTEGER NOT NULL,
    PRIMARY KEY (sid, minute)
) WITHOUT ROWID;

-- Rewards from reward_granted events (ADR-0013). A reward written by two devices keeps the earliest
-- line, so every device shows the same date. ts_ms is the same moment as a number, to put the XP of
-- a quest in time order with sessions; NULL when the time cannot be read.
CREATE TABLE rewards (
    id     TEXT PRIMARY KEY,
    kind   TEXT NOT NULL,
    ts     TEXT NOT NULL,
    ts_ms  INTEGER,
    device TEXT NOT NULL,
    xp     INTEGER NOT NULL
) WITHOUT ROWID;

-- The last change of each setting on each device (ADR-0026). The core picks the latest one over all
-- devices, or over this one for a setting that belongs to a computer. value is JSON.
CREATE TABLE settings_latest (
    key    TEXT NOT NULL,
    device TEXT NOT NULL,
    ts_us  INTEGER NOT NULL,
    value  TEXT NOT NULL,
    PRIMARY KEY (key, device)
) WITHOUT ROWID;

-- Views, because a second stored copy of the same numbers could drift from the first.
-- Zen has no text to measure against, so speed, accuracy and rhythm leave it out. Code is slower
-- than prose, so its days are apart and the trends show one or the other (ADR-0017). Symbols
-- sessions type pieces of code, so they count as code (ADR-0018).
CREATE VIEW daily_stats AS
SELECT
    date,
    mode IN ('code', 'symbols') AS code,
    COUNT(*) AS sessions,
    SUM(duration_ms) AS duration_ms,
    SUM(CASE WHEN mode <> 'zen' THEN duration_ms ELSE 0 END) AS typed_ms,
    SUM(CASE WHEN mode <> 'zen' THEN correct ELSE 0 END) AS correct,
    SUM(judged) AS judged,
    SUM(judged_correct) AS judged_correct,
    SUM(CASE WHEN mode <> 'zen' AND rhythm IS NOT NULL THEN rhythm * chars ELSE 0 END)
        AS rhythm_weighted,
    SUM(CASE WHEN mode <> 'zen' AND rhythm IS NOT NULL THEN chars ELSE 0 END) AS rhythm_chars
FROM sessions
WHERE chars > 0
GROUP BY date, mode IN ('code', 'symbols');

-- A challenge has its own Start on the Challenges tab, so it never becomes the setup Home repeats.
-- Nor does a source of a later version, which reads as 'unknown': Home repeats the last setup of the
-- mode that this version can start.
CREATE VIEW last_setups AS
SELECT mode, sid, device, ts, source
FROM (
    SELECT
        mode, sid, device, ts, source,
        ROW_NUMBER() OVER (PARTITION BY mode ORDER BY started_ms DESC, sid DESC) AS position
    FROM sessions
    WHERE challenge IS NULL AND json_extract(source, '$.kind') <> 'unknown'
)
WHERE position = 1;
";

/// Opens the database for writing. Returns the connection and whether it is new, which means every
/// journal has to be read again. A damaged file or one of another version is replaced.
///
/// The caller must make sure no other connection is open, because Windows cannot delete an open
/// file.
pub fn open_writer(path: &Path, force_new: bool) -> Result<(Connection, bool), ProjectorError> {
    if !force_new {
        match open_existing(path) {
            Ok(Some(connection)) => return Ok((connection, false)),
            Ok(None) => {}
            Err(cause) if cause.is_damage() => {}
            Err(cause) => return Err(cause),
        }
    }
    remove_database(path)?;
    Ok((create(path)?, true))
}

/// `Ok(None)` when the file is not of the current version, which covers an absent file too.
fn open_existing(path: &Path) -> Result<Option<Connection>, ProjectorError> {
    let connection = Connection::open(path)?;
    let version: i64 = connection.pragma_query_value(None, "user_version", |row| row.get(0))?;
    if version != SCHEMA_VERSION {
        return Ok(None);
    }
    configure(&connection)?;
    Ok(Some(connection))
}

fn create(path: &Path) -> Result<Connection, ProjectorError> {
    let mut connection = Connection::open(path)?;
    configure(&connection)?;
    let transaction = connection.transaction()?;
    transaction.execute_batch(TABLES)?;
    transaction.pragma_update(None, "user_version", SCHEMA_VERSION)?;
    transaction.commit()?;
    Ok(connection)
}

/// WAL lets readers work during a long rebuild. `synchronous = NORMAL` can lose the last commits on
/// a power cut but never breaks the file, and a lost commit took its file offset with it, so the
/// next run simply reads those lines again.
fn configure(connection: &Connection) -> Result<(), ProjectorError> {
    connection.busy_timeout(BUSY_TIMEOUT)?;
    connection.pragma_update_and_check(None, "journal_mode", "WAL", |_| Ok(()))?;
    connection.pragma_update(None, "synchronous", "NORMAL")?;
    Ok(())
}

fn remove_database(path: &Path) -> Result<(), ProjectorError> {
    let name = path.as_os_str();
    for suffix in ["", "-wal", "-shm"] {
        let mut file = name.to_os_string();
        file.push(suffix);
        match fs::remove_file(&file) {
            Ok(()) => {}
            Err(cause) if cause.kind() == io::ErrorKind::NotFound => {}
            Err(cause) => {
                return Err(ProjectorError::Remove {
                    path: file.into(),
                    source: cause,
                });
            }
        }
    }
    Ok(())
}

/// A short read-only connection. Fails with `NotReady` until the database has the current schema.
pub fn open_reader(path: &Path) -> Result<Connection, ProjectorError> {
    if !path.exists() {
        return Err(ProjectorError::NotReady);
    }
    let connection = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    connection.busy_timeout(BUSY_TIMEOUT)?;
    let version: i64 = connection.pragma_query_value(None, "user_version", |row| row.get(0))?;
    if version != SCHEMA_VERSION {
        return Err(ProjectorError::NotReady);
    }
    Ok(connection)
}
