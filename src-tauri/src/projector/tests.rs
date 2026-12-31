use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::mpsc;
use std::time::Duration;

use super::challenges;
use super::queries::{self, dump, overview};
use super::*;
use crate::journal::event::{
    ChallengeRule, ChallengeRun, KeyKind, Keystroke, Recipe, RewardGranted, RewardKind,
    SessionEnded, SessionStarted, Shares, TextSource,
};
use crate::journal::{Event, EventBody, JournalService};
use crate::rules::calendar::{Period, parse_day};
use crate::rules::challenges::ChallengeKind;
use crate::rules::tips::Tip;

fn golden_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden")
}

fn golden_cases() -> Vec<PathBuf> {
    let mut cases: Vec<_> = fs::read_dir(golden_root())
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.is_dir())
        .collect();
    cases.sort();
    assert!(cases.len() >= 9, "golden cases are missing");
    cases
}

/// Every journal file of a case, in the order the projector reads them, as (relative path, bytes).
fn case_files(case: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut found = Vec::new();
    for device in fs::read_dir(case).unwrap() {
        let device = device.unwrap().path();
        if !device.is_dir() {
            continue;
        }
        for file in fs::read_dir(&device).unwrap() {
            let file = file.unwrap().path();
            let relative = file.strip_prefix(case).unwrap().to_path_buf();
            found.push((relative, fs::read(&file).unwrap()));
        }
    }
    found.sort();
    found
}

fn catch_up(database: &Path, journal: &Path, chunk_bytes: usize) -> String {
    let (projector, _) = Projector::open(database, journal, false).unwrap();
    let mut projector = projector.with_chunk_bytes(chunk_bytes);
    projector.catch_up(&mut |_| {}).unwrap();
    dump(projector.connection())
}

fn one_pass(files: &[(PathBuf, Vec<u8>)]) -> String {
    let dir = tempfile::tempdir().unwrap();
    let journal = dir.path().join("journal");
    write_files(&journal, files);
    catch_up(&dir.path().join("derived.sqlite"), &journal, CHUNK_BYTES)
}

fn write_files(journal: &Path, files: &[(PathBuf, Vec<u8>)]) {
    for (relative, bytes) in files {
        let path = journal.join(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
    }
}

/// The files as they looked when only the first `cut` bytes of the whole journal were written.
fn prefix(files: &[(PathBuf, Vec<u8>)], cut: usize) -> Vec<(PathBuf, Vec<u8>)> {
    let mut left = cut;
    let mut out = Vec::new();
    for (relative, bytes) in files {
        if left == 0 {
            break;
        }
        let take = left.min(bytes.len());
        out.push((relative.clone(), bytes[..take].to_vec()));
        left -= take;
    }
    out
}

/// Every line end, plus the middle of every line, which is what a read during a write can see.
fn cut_points(files: &[(PathBuf, Vec<u8>)]) -> Vec<usize> {
    let mut cuts = Vec::new();
    let mut base = 0;
    let mut previous_end = 0;
    for (_, bytes) in files {
        for (index, byte) in bytes.iter().enumerate() {
            if *byte == b'\n' {
                let end = base + index + 1;
                cuts.push(previous_end + (end - previous_end) / 2);
                cuts.push(end);
                previous_end = end;
            }
        }
        base += bytes.len();
    }
    cuts
}

// ---- Golden files -----------------------------------------------------------------------------

#[test]
fn each_golden_journal_gives_the_expected_tables() {
    let update = std::env::var_os("UPDATE_GOLDEN").is_some();
    for case in golden_cases() {
        let actual = one_pass(&case_files(&case));
        let expected_path = case.join("expected.txt");
        if update {
            fs::write(&expected_path, &actual).unwrap();
            continue;
        }
        let expected = fs::read_to_string(&expected_path).unwrap();
        assert_eq!(actual, expected, "case {}", case.display());
    }
}

/// The main invariant of ADR-0008: it does not matter where a catch-up stopped.
#[test]
fn a_catch_up_cut_anywhere_gives_the_same_tables_as_one_pass() {
    // Hundreds of small databases, so each case has a thread of its own.
    std::thread::scope(|scope| {
        for case in golden_cases() {
            scope.spawn(move || {
                let files = case_files(&case);
                let whole = one_pass(&files);
                for cut in cut_points(&files) {
                    let dir = tempfile::tempdir().unwrap();
                    let journal = dir.path().join("journal");
                    let database = dir.path().join("derived.sqlite");

                    write_files(&journal, &prefix(&files, cut));
                    catch_up(&database, &journal, CHUNK_BYTES);

                    write_files(&journal, &files);
                    let resumed = catch_up(&database, &journal, CHUNK_BYTES);
                    assert_eq!(resumed, whole, "case {} cut at {cut}", case.display());
                }
            });
        }
    });
}

#[test]
fn chunk_size_changes_nothing() {
    for case in golden_cases() {
        let files = case_files(&case);
        let whole = one_pass(&files);
        for chunk_bytes in [1, 50, 300] {
            let dir = tempfile::tempdir().unwrap();
            let journal = dir.path().join("journal");
            write_files(&journal, &files);
            let database = dir.path().join("derived.sqlite");
            let dumped = catch_up(&database, &journal, chunk_bytes);
            assert_eq!(dumped, whole, "case {} chunk {chunk_bytes}", case.display());
        }
    }
}

#[test]
fn a_rebuild_gives_the_same_tables_byte_for_byte() {
    for case in golden_cases() {
        let files = case_files(&case);
        let dir = tempfile::tempdir().unwrap();
        let journal = dir.path().join("journal");
        write_files(&journal, &files);
        let database = dir.path().join("derived.sqlite");
        let first = catch_up(&database, &journal, CHUNK_BYTES);
        let (projector, created) = Projector::open(&database, &journal, true).unwrap();
        assert!(created);
        drop(projector);
        assert_eq!(catch_up(&database, &journal, CHUNK_BYTES), first);
    }
}

#[test]
fn a_journal_arriving_from_another_device_later_changes_nothing() {
    let files = case_files(&golden_root().join("two_devices"));
    let whole = one_pass(&files);

    let dir = tempfile::tempdir().unwrap();
    let journal = dir.path().join("journal");
    let database = dir.path().join("derived.sqlite");
    // The second device first, which is the opposite of the order of a rebuild.
    write_files(&journal, &files[1..]);
    catch_up(&database, &journal, CHUNK_BYTES);
    write_files(&journal, &files[..1]);
    assert_eq!(catch_up(&database, &journal, CHUNK_BYTES), whole);
}

// ---- Numbers worked out by hand ---------------------------------------------------------------

fn golden_overview(case: &str) -> queries::StatsOverview {
    let dir = tempfile::tempdir().unwrap();
    let journal = dir.path().join("journal");
    write_files(&journal, &case_files(&golden_root().join(case)));
    let (mut projector, _) =
        Projector::open(&dir.path().join("derived.sqlite"), &journal, false).unwrap();
    projector.catch_up(&mut |_| {}).unwrap();
    overview(projector.connection(), None).unwrap()
}

/// `(presses, samples, mean_ms, errors)`
fn key(stats: &queries::StatsOverview, code: &str) -> (i64, i64, Option<f64>, i64) {
    let row = stats
        .keys
        .iter()
        .find(|row| row.code == code)
        .unwrap_or_else(|| panic!("no row for {code}"));
    (row.presses, row.samples, row.mean_ms, row.errors)
}

fn bigram(
    stats: &queries::StatsOverview,
    first: &str,
    second: &str,
) -> (i64, i64, Option<f64>, i64) {
    let row = stats
        .bigrams
        .iter()
        .find(|row| row.first == first && row.second == second)
        .unwrap_or_else(|| panic!("no row for {first}{second}"));
    (row.presses, row.samples, row.mean_ms, row.errors)
}

fn has_key(stats: &queries::StatsOverview, code: &str) -> bool {
    stats.keys.iter().any(|row| row.code == code)
}

#[test]
fn a_wrong_press_counts_against_the_expected_key_and_breaks_the_timing() {
    // t h [r for e] space a, at 0, 150, 300, 500, 640.
    let stats = golden_overview("words");
    assert_eq!(key(&stats, "KeyT"), (1, 0, None, 0));
    assert_eq!(key(&stats, "KeyH"), (1, 1, Some(150.0), 0));
    assert_eq!(key(&stats, "KeyE"), (1, 0, None, 1));
    assert!(
        !has_key(&stats, "KeyR"),
        "the key pressed by mistake is not to blame"
    );
    assert_eq!(key(&stats, "Space"), (1, 0, None, 0));
    assert_eq!(key(&stats, "KeyA"), (1, 1, Some(140.0), 0));

    assert_eq!(bigram(&stats, "t", "h"), (1, 1, Some(150.0), 0));
    assert_eq!(bigram(&stats, "h", "e"), (1, 0, None, 1));
    assert_eq!(bigram(&stats, " ", "a"), (1, 1, Some(140.0), 0));
    assert_eq!(stats.bigrams.len(), 3, "e then space follows a wrong press");

    let day = &stats.days[0];
    assert_eq!(day.sessions, 1);
    assert_eq!(day.duration_ms, 640.0);
    assert_eq!(day.wpm, Some(75.0));
    assert_eq!(day.accuracy, Some(80.0));
}

#[test]
fn a_modifier_does_not_break_the_timing_and_capitals_keep_their_case() {
    let stats = golden_overview("texts");
    assert_eq!(key(&stats, "KeyH"), (1, 1, Some(120.0), 0));
    assert_eq!(key(&stats, "KeyI"), (1, 1, Some(180.0), 0));
    assert!(!has_key(&stats, "ShiftRight"));
    assert_eq!(bigram(&stats, "h", "I"), (1, 1, Some(180.0), 0));
}

#[test]
fn zen_counts_key_times_but_stays_out_of_the_trends() {
    let stats = golden_overview("zen");
    assert_eq!(key(&stats, "KeyB"), (1, 1, Some(100.0), 0));
    assert_eq!(key(&stats, "KeyC"), (1, 1, Some(150.0), 0));
    assert_eq!(key(&stats, "KeyD"), (1, 0, None, 0), "follows a Backspace");
    assert_eq!(key(&stats, "KeyE"), (1, 1, Some(100.0), 0));
    assert_eq!(bigram(&stats, "a", "b"), (1, 1, Some(100.0), 0));
    assert_eq!(bigram(&stats, "d", "e"), (1, 1, Some(100.0), 0));
    assert_eq!(stats.bigrams.len(), 3, "nothing crosses the Backspace");

    let day = &stats.days[0];
    assert_eq!(day.sessions, 1);
    assert_eq!(day.duration_ms, 500.0);
    assert_eq!((day.wpm, day.accuracy, day.rhythm), (None, None, None));
}

#[test]
fn a_pause_a_correction_and_a_long_gap_each_leave_the_timing() {
    let stats = golden_overview("breaks");
    assert_eq!(key(&stats, "KeyB"), (1, 1, Some(100.0), 0));
    assert_eq!(key(&stats, "KeyC"), (1, 0, None, 0), "follows a pause");
    assert_eq!(key(&stats, "KeyD"), (1, 1, Some(100.0), 0));
    assert_eq!(
        key(&stats, "KeyE"),
        (1, 1, Some(100.0), 0),
        "an ignored press changes nothing"
    );
    assert_eq!(
        key(&stats, "KeyF"),
        (2, 0, None, 1),
        "wrong, then corrected"
    );
    assert_eq!(
        key(&stats, "KeyG"),
        (1, 0, None, 0),
        "the gap is over the limit"
    );

    assert!(
        stats.bigrams.iter().all(|row| row.first != "b"),
        "a pause breaks a transition"
    );
    assert_eq!(bigram(&stats, "e", "f"), (1, 0, None, 1));
    assert_eq!(
        bigram(&stats, "f", "g"),
        (1, 0, None, 0),
        "the long gap has no time"
    );
}

#[test]
fn stop_mode_counts_every_wrong_press_on_the_key_and_one_on_the_transition() {
    let stats = golden_overview("stop_on_error");
    assert_eq!(key(&stats, "KeyB"), (3, 0, None, 2));
    assert_eq!(key(&stats, "KeyC"), (1, 1, Some(100.0), 0));
    assert_eq!(bigram(&stats, "a", "b"), (1, 0, None, 1));
    assert_eq!(bigram(&stats, "b", "c"), (1, 1, Some(100.0), 0));
}

#[test]
fn damage_is_counted_and_a_session_stays_on_the_day_it_started() {
    let stats = golden_overview("damage");
    assert_eq!(stats.skipped.duplicates, 2);
    assert_eq!(stats.skipped.bad_lines, 1);
    assert_eq!(stats.days.len(), 1);
    assert_eq!(stats.days[0].date, "2026-11-06");
    assert_eq!(key(&stats, "KeyC"), (1, 1, Some(200.0), 0));
    assert_eq!(stats.recent[0].reason.as_deref(), Some("completed"));
}

#[test]
fn two_devices_add_up_exactly() {
    let stats = golden_overview("two_devices");
    assert_eq!(key(&stats, "KeyB"), (2, 2, Some(150.0), 0));
    let day = &stats.days[0];
    assert_eq!(day.sessions, 2);
    assert_eq!(day.duration_ms, 300.0);
    // 4 correct characters over 300 ms, from the sums and not from the mean of two session speeds.
    assert_eq!(day.wpm, Some(4.0 / (300.0 / 60_000.0) / 5.0));
    // Instants decide, not the clock on the wall: 08:30+01:00 comes after 09:00+02:00.
    assert_eq!(stats.recent[0].sid, "b1");
}

#[test]
fn an_interrupted_session_stays_without_a_reason() {
    let stats = golden_overview("aborted");
    let row = |sid: &str| stats.recent.iter().find(|row| row.sid == sid).unwrap();
    assert_eq!(row("k1").reason, None);
    assert_eq!(row("k1").chars, 2);
    assert_eq!(row("k2").reason.as_deref(), Some("aborted"));
    assert_eq!(key(&stats, "KeyB"), (1, 1, Some(100.0), 0));
}

#[test]
fn a_saved_session_reads_back_with_its_source() {
    let stats = golden_overview("aborted");
    let row = stats.recent.iter().find(|row| row.sid == "k2").unwrap();
    assert!(row.source.get("kind").is_some());
    assert!(stats.bigrams.iter().all(|row| row.last_date.len() == 10));
}

#[test]
fn an_adaptive_session_measures_its_targets_like_the_daily_tables() {
    let stats = golden_overview("adaptive");
    let row = stats.recent.iter().find(|row| row.sid == "a2").unwrap();
    let targets: Vec<_> = row
        .targets
        .iter()
        .map(|t| {
            (
                t.gram.as_str(),
                t.before_ms,
                t.presses,
                t.samples,
                t.ms,
                t.errors,
            )
        })
        .collect();
    // `a` is pressed 7 times; the wrong press counts against it and has no time.
    assert_eq!(
        targets,
        vec![
            ("a", Some(600.0), 7, 6, Some(450.0), 1),
            ("ea", Some(420.0), 7, 6, Some(450.0), 1),
            ("ta", None, 0, 0, None, 0),
        ]
    );

    // An early recipe without a list follows its focus.
    let early = stats.recent.iter().find(|row| row.sid == "a1").unwrap();
    assert_eq!(early.targets.len(), 1);
    assert_eq!(early.targets[0].gram, "e");
    assert_eq!(early.targets[0].before_ms, Some(600.0));

    // Other modes have none.
    let words = golden_overview("words");
    assert!(words.recent.iter().all(|row| row.targets.is_empty()));
}

#[test]
fn a_symbols_session_reads_back_its_focus_with_the_time_after_it() {
    let stats = golden_overview("symbols_mode");
    let focus = |sid: &str| {
        let row = stats.recent.iter().find(|row| row.sid == sid).unwrap();
        assert_eq!(row.targets.len(), 1, "{sid}");
        let t = &row.targets[0];
        (t.gram.clone(), t.before_ms, t.samples, t.ms)
    };
    // 250 ms of its own and 160 ms lost after it, in each of six samples.
    assert_eq!(focus("m2"), ("(".to_owned(), Some(512.3), 6, Some(410.0)));
    assert_eq!(focus("m1"), ("(".to_owned(), None, 6, Some(500.0)));
    // Symbols are slower by nature, so they set no record of speed or accuracy.
    assert!(stats.records.best_wpm.is_none());
    assert!(stats.records.best_accuracy.is_none());
}

#[test]
fn what_this_version_cannot_use_changes_no_number() {
    let stats = golden_overview("unknown_lines");
    assert_eq!(stats.skipped.unknown, 1);
    assert_eq!(stats.skipped.bad_lines, 1);
    // A press with no start, a press after the end, a start with a bad time and its press.
    assert_eq!(stats.skipped.orphans, 4);
    assert_eq!(stats.recent.len(), 1);
    assert_eq!(key(&stats, "KeyB"), (1, 1, Some(100.0), 0));
    assert!(
        !has_key(&stats, "KeyC"),
        "the press after the end does not count"
    );
    assert!(
        !has_key(&stats, "KeyZ"),
        "the press of a lost session does not count"
    );
}

// ---- Agreement with the summary screen --------------------------------------------------------

fn start_event(sid: &str, ts: &str, mode: &str, source: TextSource) -> Event {
    Event::new(EventBody::SessionStarted(SessionStarted {
        sid: sid.to_owned(),
        seq: 1,
        ts: ts.to_owned(),
        mode: mode.to_owned(),
        layout: "en-qwerty".to_owned(),
        source,
        settings: serde_json::json!({}),
        app: "0.1.0".to_owned(),
        challenge: None,
        ghost: None,
        event: None,
    }))
}

fn press_event(sid: &str, seq: u64, t: f64, pos: u64, correct: bool) -> Event {
    Event::new(EventBody::Keystroke(Keystroke {
        sid: sid.to_owned(),
        seq,
        t,
        kind: KeyKind::Char,
        code: "KeyA".to_owned(),
        key: Some(if correct { "a" } else { "s" }.to_owned()),
        expected: Some("a".to_owned()),
        correct: Some(correct),
        pos: Some(pos),
        mods: Vec::new(),
        ignored: None,
    }))
}

fn end_event(sid: &str, seq: u64, t: f64, reason: &str) -> Event {
    Event::new(EventBody::SessionEnded(SessionEnded {
        sid: sid.to_owned(),
        seq,
        t,
        reason: reason.to_owned(),
        duration: t,
    }))
}

/// A session of `count` presses spaced `step` ms apart.
fn session(sid: &str, ts: &str, count: u64, step: f64, reason: &str) -> Vec<Event> {
    let words = TextSource::Words {
        seed: 1,
        pool: 1000,
        count: Some(10),
        seconds: None,
    };
    let mut events = vec![start_event(sid, ts, "words", words)];
    for i in 0..count {
        events.push(press_event(sid, i + 2, i as f64 * step, i, i % 11 != 3));
    }
    events.push(end_event(sid, count + 2, count as f64 * step, reason));
    events
}

#[test]
fn a_session_row_equals_the_summary_on_the_same_journal() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("journal");
    let service = JournalService::start(root.join("dev-a")).unwrap();
    service
        .append(session(
            "s",
            "2026-11-05T10:00:00+02:00",
            40,
            137.3,
            "completed",
        ))
        .unwrap();
    let summary = service.take_summary("s".to_owned()).unwrap().unwrap();

    let (mut projector, _) = Projector::open(&dir.path().join("d.sqlite"), &root, false).unwrap();
    projector.catch_up(&mut |_| {}).unwrap();
    let stats = overview(projector.connection(), None).unwrap();
    let row = &stats.recent[0];

    assert_eq!(row.sid, summary.sid);
    assert_eq!(row.reason, summary.reason);
    assert_eq!(row.duration_ms, summary.duration_ms);
    assert_eq!(row.chars.cast_unsigned(), summary.chars);
    assert_eq!(row.correct.cast_unsigned(), summary.correct);
    assert_eq!(row.backspaces.cast_unsigned(), summary.backspaces);
    assert_eq!(row.cpm, summary.cpm);
    assert_eq!(row.wpm, summary.wpm);
    assert_eq!(row.accuracy, summary.accuracy);
    assert_eq!(row.rhythm, summary.rhythm);
}

// ---- Queries ----------------------------------------------------------------------------------

fn adaptive_source(before: f64) -> TextSource {
    let recipe = Recipe {
        brain: "heuristic".to_owned(),
        letters: "etaoin".to_owned(),
        focus: "a".to_owned(),
        targets: vec!["a".to_owned()],
        before: [("a".to_owned(), before)].into_iter().collect(),
        ..Recipe::default()
    };
    TextSource::Adaptive {
        seed: 1,
        recipe: Box::new(recipe),
    }
}

/// `count` correct presses of `a`, `step` ms apart.
fn typed(sid: &str, ts: &str, mode: &str, source: TextSource, count: u64, step: f64) -> Vec<Event> {
    let mut events = vec![start_event(sid, ts, mode, source)];
    for i in 0..count {
        events.push(press_event(sid, i + 2, i as f64 * step, i, true));
    }
    events.push(end_event(sid, count + 2, count as f64 * step, "completed"));
    events
}

#[test]
fn the_history_of_the_decision_model_names_sides_targets_and_practice() {
    let ml = |focus: &str, compare| TextSource::Adaptive {
        seed: 1,
        recipe: Box::new(Recipe {
            v: 2,
            brain: "ml".to_owned(),
            compare,
            letters: "etaoin".to_owned(),
            focus: focus.to_owned(),
            shares: Some(Shares {
                focus: 0.8,
                review: 0.1,
            }),
            targets: vec![focus.to_owned()],
            ..Recipe::default()
        }),
    };
    let at = |hour: u32| format!("2026-11-05T{hour}:00:00+02:00");
    let mut events = typed(
        "rules",
        &at(10),
        "adaptive",
        adaptive_source(300.0),
        30,
        300.0,
    );
    events.extend(typed(
        "pair",
        &at(11),
        "adaptive",
        ml("aa", true),
        40,
        300.0,
    ));
    // Too short to have practised anything, but it had its turn.
    events.extend(typed("short", &at(12), "adaptive", ml("a", true), 5, 300.0));
    let words = TextSource::Words {
        seed: 1,
        pool: 1000,
        count: Some(10),
        seconds: None,
    };
    events.extend(typed("words", &at(13), "words", words, 50, 200.0));
    let (_dir, projector) = projected(&events);
    let connection = projector.connection();

    let standing = super::history::standing(connection, "en-qwerty").unwrap();
    assert_eq!(
        (standing.sessions, standing.last_sid.as_str()),
        (3, "short")
    );
    assert_eq!((standing.started.ml, standing.started.heuristic), (2, 0));
    let of: Vec<_> = standing
        .trained
        .iter()
        .map(|s| {
            (
                s.sid.as_str(),
                s.target.to_string(),
                s.side.name(),
                s.compared,
            )
        })
        .collect();
    assert_eq!(
        of,
        vec![
            ("rules", "a".to_owned(), "heuristic", false),
            ("pair", "aa".to_owned(), "ml", true),
        ]
    );
    // Version 1 has no shares: they were fixed, and nothing was due.
    assert_eq!(standing.trained[0].shares.focus, 0.6);
    assert_eq!(standing.trained[0].shares.review, 0.0);
    assert_eq!(standing.trained[1].shares.focus, 0.8);

    let sides = super::history::compared_sides(connection, "en-qwerty").unwrap();
    assert_eq!((sides.ml.ended, sides.ml.finished), (2, 2));
    assert!(sides.ml.wpm.is_some_and(|wpm| wpm > 10.0));
    // It chose a session, but outside the comparison.
    assert_eq!(sides.heuristic, super::history::Taken::default());

    let typed = super::history::typed(connection, "en-qwerty").unwrap();
    assert_eq!((typed.days.len(), typed.practice.len()), (1, 1));
    let presses = |day: &crate::brain::student::PracticeDay| day.pairs[0].1.presses;
    assert_eq!(presses(&typed.days[0]) - presses(&typed.practice[0]), 49);
    assert!(typed.factors.contains_key(&typed.days[0].day));
}

#[test]
fn a_session_earns_xp_for_its_practice_and_its_focus_gain() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("journal");
    // 120 presses 400 ms apart: 47.6 s of practice, 7 XP, and `a` at 400 ms against 600 before.
    let mut events = typed(
        "fast",
        "2026-11-05T10:00:00+02:00",
        "adaptive",
        adaptive_source(600.0),
        120,
        400.0,
    );
    // The same in Zen earns half and no bonus.
    events.extend(typed(
        "zen",
        "2026-11-05T11:00:00+02:00",
        "zen",
        TextSource::Zen,
        120,
        400.0,
    ));
    // A gap of a minute counts as two seconds.
    events.extend(typed(
        "slow",
        "2026-11-05T12:00:00+02:00",
        "words",
        TextSource::Words {
            seed: 1,
            pool: 1000,
            count: Some(10),
            seconds: None,
        },
        6,
        60_000.0,
    ));
    project(&root, "dev-a", "2026-11-05", &events);
    let (mut projector, _) = Projector::open(&dir.path().join("d.sqlite"), &root, false).unwrap();
    projector.catch_up(&mut |_| {}).unwrap();
    let connection = projector.connection();

    let fast = queries::session_xp(connection, "fast").unwrap().unwrap();
    assert_eq!(fast.practice_ms, 47_600.0);
    assert_eq!((fast.base, fast.bonus, fast.xp), (7, 20, 27));
    assert_eq!(fast.new_level, None);

    let zen = queries::session_xp(connection, "zen").unwrap().unwrap();
    assert_eq!((zen.base, zen.bonus, zen.xp), (7, 0, 4));

    let slow = queries::session_xp(connection, "slow").unwrap().unwrap();
    assert_eq!(slow.practice_ms, 10_000.0);
    assert_eq!(slow.xp, 1);

    assert!(
        queries::session_xp(connection, "missing")
            .unwrap()
            .is_none()
    );
    let standing = queries::standing(connection).unwrap();
    assert_eq!(standing.total_xp, 32);
    assert_eq!(standing.granted_level, 0);
    assert_eq!(queries::level(connection).unwrap().level, 1);
}

/// A day of ordinary text at 200 ms a key, and an adaptive session at `step` ms.
fn practice_day(day: u32, step: f64) -> Vec<Event> {
    let mut events = typed(
        &format!("text{day}"),
        &format!("2026-11-{day:02}T09:00:00+02:00"),
        "words",
        TextSource::Words {
            seed: 1,
            pool: 1000,
            count: Some(10),
            seconds: None,
        },
        5_000,
        200.0,
    );
    events.extend(typed(
        &format!("own{day}"),
        &format!("2026-11-{day:02}T10:00:00+02:00"),
        "adaptive",
        adaptive_source(200.0),
        600,
        step,
    ));
    events
}

fn expected_and_bonus(connection: &rusqlite::Connection, sid: &str) -> (f64, i64) {
    connection
        .query_row(
            "SELECT t.expected_ms, s.xp_bonus FROM sessions AS s
             JOIN session_targets AS t ON t.sid = s.sid WHERE s.sid = ?1",
            [sid],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .unwrap()
}

#[test]
fn practice_text_that_is_always_slower_is_no_loss_and_a_real_gain_shows() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("journal");
    for day in 1..=15 {
        let step = if day == 15 { 215.0 } else { 230.0 };
        let date = format!("2026-11-{day:02}");
        project(&root, "dev-a", &date, &practice_day(day, step));
    }
    let (mut projector, _) = Projector::open(&dir.path().join("d.sqlite"), &root, false).unwrap();
    projector.catch_up(&mut |_| {}).unwrap();
    let connection = projector.connection();

    // Nothing is known on the first day, so the bare estimate stands.
    assert_eq!(expected_and_bonus(connection, "own1"), (200.0, 0));
    // The fourteenth day measures 230 ms again. That is what such text takes, so nothing was lost.
    let (expected, bonus) = expected_and_bonus(connection, "own14");
    assert!((222.0..=230.0).contains(&expected), "{expected}");
    assert_eq!(bonus, 0);
    // Fifteen milliseconds faster than usual, although still slower than the estimate.
    let (expected, bonus) = expected_and_bonus(connection, "own15");
    assert!((222.0..=230.0).contains(&expected), "{expected}");
    assert_eq!(bonus, expected.round() as i64 - 215);
    let row = queries::session(connection, "own15").unwrap().unwrap();
    assert_eq!(row.targets[0].before_ms, Some(200.0));
    assert_eq!(row.targets[0].expected_ms, Some(expected));

    // The personal quest asks for a tenth of what practice text takes too.
    let week = Period::week(parse_day("2026-11-15").unwrap());
    let facts = progress::personal_facts(connection, &week)
        .unwrap()
        .unwrap();
    assert_eq!(facts.expected_ms, expected_and_bonus(connection, "own9").0);
}

#[test]
fn days_that_arrive_late_change_a_gain_as_a_rebuild_would() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("journal");
    let database = dir.path().join("d.sqlite");
    project(&root, "dev-b", "2026-11-09", &practice_day(9, 230.0));
    let first = catch_up(&database, &root, CHUNK_BYTES);
    // Another computer hands over older days.
    for day in 1..=4 {
        let date = format!("2026-11-{day:02}");
        project(&root, "dev-a", &date, &practice_day(day, 230.0));
    }
    let late = catch_up(&database, &root, CHUNK_BYTES);
    assert_ne!(late, first);
    let (projector, _) = Projector::open(&database, &root, false).unwrap();
    assert!(expected_and_bonus(projector.connection(), "own9").0 > 210.0);
    drop(projector);
    assert_eq!(
        late,
        catch_up(&dir.path().join("fresh.sqlite"), &root, CHUNK_BYTES)
    );
}

#[test]
fn trigrams_are_the_transitions_split_by_text_and_the_character_before() {
    for case in golden_cases() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("journal");
        write_files(&root, &case_files(&case));
        let (mut projector, _) =
            Projector::open(&dir.path().join("d.sqlite"), &root, false).unwrap();
        projector.catch_up(&mut |_| {}).unwrap();
        let differing: i64 = projector
            .connection()
            .query_row(
                "SELECT (SELECT COUNT(*) FROM (
                     SELECT date, layout, first, second, SUM(presses), SUM(samples), SUM(sum_us),
                         SUM(sum_sq_us), SUM(errors)
                     FROM trigram_stats GROUP BY 1, 2, 3, 4
                     EXCEPT SELECT * FROM bigram_stats))
                 + (SELECT COUNT(*) FROM (SELECT DISTINCT date, layout, first, second FROM bigram_stats
                     EXCEPT SELECT DISTINCT date, layout, first, second FROM trigram_stats))",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(differing, 0, "case {}", case.display());
    }
}

#[test]
fn the_history_of_the_student_model_is_the_letters_of_each_day() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("journal");
    write_files(&root, &case_files(&golden_root().join("adaptive")));
    let (mut projector, _) = Projector::open(&dir.path().join("d.sqlite"), &root, false).unwrap();
    projector.catch_up(&mut |_| {}).unwrap();
    let days = history::practice_days(projector.connection(), "en-qwerty").unwrap();

    let texts: Vec<_> = days
        .iter()
        .filter_map(|day| crate::brain::model::date_text(day.day))
        .collect();
    assert_eq!(texts, ["2026-11-05", "2026-11-07"]);
    let keys: String = days[0].keys.iter().map(|(key, _)| *key).collect();
    assert_eq!(keys, "aet");
    // Transitions to and from a space are not between letters.
    let pairs: Vec<_> = days[1].pairs.iter().map(|(pair, _)| *pair).collect();
    assert_eq!(pairs, [('a', 't'), ('e', 'a'), ('t', 'e')]);
    let (_, ea) = days[1].pairs[1];
    assert_eq!((ea.presses, ea.samples, ea.errors), (7, 6, 1));
    assert_eq!(ea.sum_us, 2_700_000);
    assert!(
        history::practice_days(projector.connection(), "ru")
            .unwrap()
            .is_empty()
    );
}

#[test]
fn the_session_that_crosses_a_level_says_so_and_a_granted_level_stays() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("journal");
    // Each session: 1199 gaps of 499 ms, 598.3 s of practice, 99 XP at full accuracy.
    let mut events = Vec::new();
    for hour in 10..16 {
        events.extend(typed(
            &format!("s{hour}"),
            &format!("2026-11-05T{hour}:00:00+02:00"),
            "words",
            TextSource::Words {
                seed: 1,
                pool: 1000,
                count: Some(10),
                seconds: None,
            },
            1200,
            499.0,
        ));
    }
    events.push(Event::new(EventBody::RewardGranted(RewardGranted {
        ts: "2026-11-05T16:00:00Z".to_owned(),
        id: "level-4".to_owned(),
        kind: RewardKind::Level,
        xp: None,
    })));
    project(&root, "dev-a", "2026-11-05", &events);
    let (mut projector, _) = Projector::open(&dir.path().join("d.sqlite"), &root, false).unwrap();
    projector.catch_up(&mut |_| {}).unwrap();
    let connection = projector.connection();

    let levels: Vec<_> = (10..16)
        .map(|hour| {
            queries::session_xp(connection, &format!("s{hour}"))
                .unwrap()
                .unwrap()
                .new_level
        })
        .collect();
    // 99 a session: 495 after five, 594 after six.
    assert_eq!(levels, [None, None, None, None, None, Some(2)]);
    let level = queries::level(connection).unwrap();
    assert_eq!((level.level, level.total, level.into), (4, 594, 0));
}

fn project(root: &Path, device: &str, day: &str, events: &[Event]) {
    let folder = root.join(device);
    fs::create_dir_all(&folder).unwrap();
    let mut text = String::new();
    for event in events {
        text.push_str(&serde_json::to_string(event).unwrap());
        text.push('\n');
    }
    fs::write(folder.join(format!("{day}.jsonl")), text).unwrap();
}

#[test]
fn a_day_uses_exact_sums_and_rhythm_is_weighted_by_characters() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("journal");
    let mut events = session("long", "2026-11-05T10:00:00+02:00", 100, 100.0, "completed");
    events.extend(session(
        "short",
        "2026-11-05T11:00:00+02:00",
        5,
        400.0,
        "completed",
    ));
    project(&root, "dev-a", "2026-11-05", &events);

    let (mut projector, _) = Projector::open(&dir.path().join("d.sqlite"), &root, false).unwrap();
    projector.catch_up(&mut |_| {}).unwrap();
    let stats = overview(projector.connection(), None).unwrap();
    let day = &stats.days[0];

    let row = |sid: &str| stats.recent.iter().find(|row| row.sid == sid).unwrap();
    let (long, short) = (row("long"), row("short"));
    let correct = (long.correct + short.correct) as f64;
    let minutes = (long.duration_ms + short.duration_ms) / 60_000.0;
    assert_eq!(day.wpm, Some(correct / minutes / 5.0));
    assert_ne!(day.wpm, Some((long.wpm + short.wpm) / 2.0));

    let weighted =
        long.rhythm.unwrap() * long.chars as f64 + short.rhythm.unwrap() * short.chars as f64;
    let expected = weighted / (long.chars + short.chars) as f64;
    assert!((day.rhythm.unwrap() - expected).abs() < 1e-9);
}

#[test]
fn a_period_starts_on_its_date_and_records_ignore_it() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("journal");
    project(
        &root,
        "dev-a",
        "2026-11-01",
        &session("old", "2026-11-01T10:00:00+02:00", 150, 100.0, "completed"),
    );
    project(
        &root,
        "dev-a",
        "2026-11-05",
        &session("new", "2026-11-05T10:00:00+02:00", 150, 200.0, "completed"),
    );
    let (mut projector, _) = Projector::open(&dir.path().join("d.sqlite"), &root, false).unwrap();
    projector.catch_up(&mut |_| {}).unwrap();

    let all = overview(projector.connection(), None).unwrap();
    assert_eq!(all.days.len(), 2);
    let recent = overview(projector.connection(), Some("2026-11-05")).unwrap();
    assert_eq!(recent.days.len(), 1);
    assert_eq!(recent.days[0].date, "2026-11-05");
    assert_eq!(recent.keys[0].presses, 150);
    assert_eq!(recent.records.best_wpm.as_ref().unwrap().sid, "old");
}

#[test]
fn a_record_needs_a_completed_session_of_a_hundred_correct_characters() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("journal");
    let mut events = session("short", "2026-11-05T10:00:00+02:00", 50, 10.0, "completed");
    events.extend(session(
        "left",
        "2026-11-05T11:00:00+02:00",
        200,
        10.0,
        "aborted",
    ));
    project(&root, "dev-a", "2026-11-05", &events);
    let (mut projector, _) = Projector::open(&dir.path().join("d.sqlite"), &root, false).unwrap();
    projector.catch_up(&mut |_| {}).unwrap();
    let stats = overview(projector.connection(), None).unwrap();
    assert_eq!(stats.records.best_wpm, None);
    assert_eq!(stats.records.best_accuracy, None);

    project(
        &root,
        "dev-a",
        "2026-11-06",
        &session("good", "2026-11-06T10:00:00+02:00", 200, 150.0, "completed"),
    );
    projector.catch_up(&mut |_| {}).unwrap();
    let stats = overview(projector.connection(), None).unwrap();
    assert_eq!(stats.records.best_wpm.as_ref().unwrap().sid, "good");
    assert_eq!(stats.records.best_accuracy.as_ref().unwrap().sid, "good");
}

#[test]
fn the_last_setup_of_each_mode_knows_its_device_and_skips_a_later_source() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("journal");
    let words = |seed| TextSource::Words {
        seed,
        pool: 1000,
        count: Some(25),
        seconds: None,
    };
    project(
        &root,
        "dev-a",
        "2026-11-05",
        &[
            start_event("w1", "2026-11-05T09:00:00+02:00", "words", words(1)),
            start_event("w2", "2026-11-05T10:00:00+02:00", "words", words(2)),
            // A later version typed words from a source this one does not know.
            start_event(
                "w3",
                "2026-11-05T11:00:00+02:00",
                "words",
                TextSource::Unknown,
            ),
            start_event("z1", "2026-11-05T08:00:00+02:00", "zen", TextSource::Zen),
        ],
    );
    project(
        &root,
        "dev-b",
        "2026-11-05",
        &[start_event(
            "t1",
            "2026-11-05T07:00:00+02:00",
            "texts",
            TextSource::Import {
                id: "abc".to_owned(),
                offset: 40,
            },
        )],
    );
    let (mut projector, _) = Projector::open(&dir.path().join("d.sqlite"), &root, false).unwrap();
    projector.catch_up(&mut |_| {}).unwrap();

    let setups = queries::last_setups(projector.connection(), "dev-a").unwrap();
    let modes: Vec<_> = setups.iter().map(|setup| setup.mode.as_str()).collect();
    assert_eq!(modes, ["texts", "words", "zen"]);
    assert_eq!(setups[1].sid, "w2");
    assert_eq!(setups[1].source["seed"], 2);
    assert!(setups[1].this_device);
    assert!(!setups[0].this_device);
    assert_eq!(setups[0].source["id"], "abc");
}

// ---- Symbols, error kinds and fatigue (ADR-0017) ----------------------------------------------

/// Correct presses of `text`: 100 ms apart, `before(symbol)` before a symbol and 100 + `extra` in
/// the four presses after it, so recovery after each symbol is 4 × `extra`.
fn symbol_session(
    sid: &str,
    ts: &str,
    mode: &str,
    text: &str,
    extra: f64,
    before: impl Fn(char) -> f64,
) -> Vec<Event> {
    let source = if mode == "code" {
        TextSource::Code {
            id: "rust/x".to_owned(),
            lang: Some("rust".to_owned()),
        }
    } else {
        TextSource::Passage {
            id: "walden-1".to_owned(),
            difficulty: None,
        }
    };
    let mut events = vec![start_event(sid, ts, mode, source)];
    let (mut t, mut window) = (0.0, 0_u8);
    for (i, ch) in text.chars().enumerate() {
        let symbol = crate::stats::symbols::is_symbol(&ch.to_string());
        if i > 0 {
            t += if symbol {
                before(ch)
            } else if window > 0 {
                100.0 + extra
            } else {
                100.0
            };
        }
        window = if symbol { 4 } else { window.saturating_sub(1) };
        let character = ch.to_string();
        events.push(Event::new(EventBody::Keystroke(Keystroke {
            sid: sid.to_owned(),
            seq: i as u64 + 2,
            t,
            kind: KeyKind::Char,
            code: super::layout::key_for_char(super::layout::EN_QWERTY, &character)
                .unwrap()
                .to_owned(),
            key: Some(character.clone()),
            expected: Some(character),
            correct: Some(true),
            pos: Some(i as u64),
            mods: Vec::new(),
            ignored: None,
        })));
    }
    let end = text.chars().count() as u64 + 2;
    events.push(end_event(sid, end, t + 100.0, "completed"));
    events
}

#[test]
fn the_summary_names_the_symbol_that_cost_the_most_and_the_kinds_of_errors() {
    // Worked out by hand in the golden case: 13 window gaps of 1.9 s against a base of 125 ms.
    let dir = tempfile::tempdir().unwrap();
    let journal = dir.path().join("journal");
    write_files(&journal, &case_files(&golden_root().join("symbols")));
    let (mut projector, _) =
        Projector::open(&dir.path().join("derived.sqlite"), &journal, false).unwrap();
    projector.catch_up(&mut |_| {}).unwrap();
    let details = queries::session(projector.connection(), "y1")
        .unwrap()
        .unwrap()
        .details
        .unwrap();
    assert_eq!(
        (
            details.substitutions,
            details.omissions,
            details.transpositions,
            details.shift_errors
        ),
        (1, 0, 1, 1)
    );
    let recovery = details.recovery.unwrap();
    assert_eq!((recovery.symbol.as_str(), recovery.windows), ("{", 4));
    assert!((recovery.ms - 4.0 * (1_900_000.0 / 13.0 / 1000.0 - 125.0)).abs() < 1e-9);

    // Four windows are enough for one session and too few for a period.
    let stats = overview(projector.connection(), None).unwrap();
    let brace = stats.symbols.iter().find(|row| row.symbol == "{").unwrap();
    assert_eq!(
        (brace.presses, brace.windows, brace.recovery_ms),
        (5, 4, None)
    );
    assert_eq!(stats.records.fastest_recovery, None);
    assert_eq!(stats.error_kinds.transpositions, 1);
}

#[test]
fn the_recovery_record_is_the_best_session_after_the_most_common_symbol() {
    let plain = |_| 100.0;
    let braces = "abcd{abcde".repeat(6);
    let mut events = symbol_session(
        "slow",
        "2026-11-05T10:00:00+02:00",
        "code",
        &braces,
        50.0,
        plain,
    );
    events.extend(symbol_session(
        "fast",
        "2026-11-05T11:00:00+02:00",
        "code",
        &braces,
        20.0,
        plain,
    ));
    // Faster still, but with too few windows to count.
    let few = "abcd{abcde".repeat(3);
    events.extend(symbol_session(
        "few",
        "2026-11-05T12:00:00+02:00",
        "code",
        &few,
        0.0,
        plain,
    ));
    // A rarer symbol does not compete, however fast.
    let parens = "abcd(abcde".repeat(5);
    events.extend(symbol_session(
        "rare",
        "2026-11-05T13:00:00+02:00",
        "code",
        &parens,
        -50.0,
        plain,
    ));
    let (_dir, projector) = projected(&events);
    let stats = overview(projector.connection(), None).unwrap();

    let record = stats.records.fastest_recovery.unwrap();
    assert_eq!((record.symbol.as_str(), record.sid.as_str()), ("{", "fast"));
    assert!((record.value - 80.0).abs() < 1e-9);

    // The period adds up the excess of every window: (24 × 50 + 24 × 20 + 12 × 0) / 60 gaps.
    let brace = stats.symbols.iter().find(|row| row.symbol == "{").unwrap();
    assert_eq!(brace.windows, 15);
    assert!((brace.recovery_ms.unwrap() - 4.0 * 28.0).abs() < 1e-9);
    let paren = stats.symbols.iter().find(|row| row.symbol == "(").unwrap();
    assert!((paren.recovery_ms.unwrap() + 200.0).abs() < 1e-9);
}

#[test]
fn shift_cost_compares_a_character_with_the_plain_one_on_its_key() {
    let before = |ch| if ch == '{' { 250.0 } else { 150.0 };
    let text = "ab{ab[".repeat(5);
    let (_dir, projector) = projected(&symbol_session(
        "s",
        "2026-11-05T10:00:00+02:00",
        "code",
        &text,
        0.0,
        before,
    ));
    let stats = overview(projector.connection(), None).unwrap();
    let row = |symbol: &str| {
        stats
            .symbols
            .iter()
            .find(|row| row.symbol == symbol)
            .unwrap()
    };
    assert!((row("{").shift_cost_ms.unwrap() - 100.0).abs() < 1e-9);
    assert_eq!(
        row("[").shift_cost_ms,
        None,
        "a plain character has no Shift"
    );

    // Below five samples of either one, there is no cost.
    let short = "ab{ab[".repeat(4);
    let (_dir, projector) = projected(&symbol_session(
        "s",
        "2026-11-05T10:00:00+02:00",
        "code",
        &short,
        0.0,
        before,
    ));
    let stats = overview(projector.connection(), None).unwrap();
    let brace = stats.symbols.iter().find(|row| row.symbol == "{").unwrap();
    assert_eq!(brace.shift_cost_ms, None);
}

#[test]
fn fatigue_counts_each_minute_of_practice_over_the_sessions_that_reached_it() {
    // 70 presses a second apart reach the second minute; 30 do not.
    let mut events = pressed(
        "a",
        "2026-11-05T10:00:00+02:00",
        70,
        1000.0,
        &[65],
        "completed",
    );
    events.extend(pressed(
        "b",
        "2026-11-05T11:00:00+02:00",
        70,
        1000.0,
        &[],
        "completed",
    ));
    events.extend(pressed(
        "c",
        "2026-11-05T12:00:00+02:00",
        30,
        1000.0,
        &[],
        "completed",
    ));
    let (_dir, projector) = projected(&events);
    let fatigue = overview(projector.connection(), None).unwrap().fatigue;
    assert_eq!(
        fatigue,
        [
            queries::MinuteRow {
                minute: 1,
                sessions: 3,
                accuracy: 100.0
            },
            queries::MinuteRow {
                minute: 2,
                sessions: 2,
                accuracy: 95.0
            },
        ]
    );
}

#[test]
fn code_has_trend_rows_of_its_own_and_stays_out_of_the_records() {
    let text = "abcde".repeat(30);
    let mut events = symbol_session(
        "prose",
        "2026-11-05T10:00:00+02:00",
        "texts",
        &text,
        0.0,
        |_| 100.0,
    );
    let code = "abcd{".repeat(30);
    events.extend(symbol_session(
        "code",
        "2026-11-05T11:00:00+02:00",
        "code",
        &code,
        0.0,
        |_| 10.0,
    ));
    let (_dir, projector) = projected(&events);
    let stats = overview(projector.connection(), None).unwrap();

    let split: Vec<(bool, i64)> = stats
        .days
        .iter()
        .map(|day| (day.code, day.sessions))
        .collect();
    assert_eq!(split, [(false, 1), (true, 1)]);
    let code_wpm = stats.days[1].wpm.unwrap();
    let best = stats.records.best_wpm.unwrap();
    assert_eq!(best.sid, "prose");
    assert!(
        best.value < code_wpm,
        "the faster code session is not a record"
    );
}

// ---- Challenges and the ghost (ADR-0014) -------------------------------------------------------

fn with_challenge(mut events: Vec<Event>, id: &str, rule: ChallengeRule) -> Vec<Event> {
    if let EventBody::SessionStarted(start) = &mut events[0].body {
        start.challenge = Some(Box::new(ChallengeRun {
            id: id.to_owned(),
            rule,
        }));
    }
    events
}

fn with_ghost(mut events: Vec<Event>, ghost: &str) -> Vec<Event> {
    if let EventBody::SessionStarted(start) = &mut events[0].body {
        start.ghost = Some(ghost.to_owned());
    }
    events
}

/// `count` presses `step` ms apart, wrong at the positions in `wrong`.
fn pressed(sid: &str, ts: &str, count: u64, step: f64, wrong: &[u64], reason: &str) -> Vec<Event> {
    let source = TextSource::Passage {
        id: "walden-1".to_owned(),
        difficulty: None,
    };
    let mut events = vec![start_event(sid, ts, "texts", source)];
    for i in 0..count {
        events.push(press_event(
            sid,
            i + 2,
            i as f64 * step,
            i,
            !wrong.contains(&i),
        ));
    }
    events.push(end_event(sid, count + 2, count as f64 * step, reason));
    events
}

fn projected(events: &[Event]) -> (tempfile::TempDir, Projector) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("journal");
    project(&root, "dev-a", "2026-11-05", events);
    let (mut projector, _) = Projector::open(&dir.path().join("d.sqlite"), &root, false).unwrap();
    projector.catch_up(&mut |_| {}).unwrap();
    (dir, projector)
}

#[test]
fn a_challenge_keeps_its_best_run_and_stays_out_of_the_last_setups() {
    let file = crate::rules::challenges::parse(
        "[[challenge]]\nid = \"no-errors\"\ntitle = \"No errors\"\ntext = \"x\"\nrule = { kind = \"no_errors\" }\n\
         [[challenge]]\nid = \"blind\"\ntitle = \"Blind\"\ntext = \"x\"\nrule = { kind = \"blind\" }\n",
    )
    .unwrap();
    let mut events = Vec::new();
    // Failed after 30 clean characters, then passed with 20, then left with Esc.
    events.extend(with_challenge(
        pressed(
            "c1",
            "2026-11-05T09:00:00+02:00",
            40,
            100.0,
            &[30],
            "completed",
        ),
        "no-errors",
        ChallengeRule::NoErrors,
    ));
    events.extend(with_challenge(
        pressed(
            "c2",
            "2026-11-05T09:10:00+02:00",
            20,
            100.0,
            &[],
            "completed",
        ),
        "no-errors",
        ChallengeRule::NoErrors,
    ));
    events.extend(with_challenge(
        pressed("c3", "2026-11-05T09:20:00+02:00", 90, 100.0, &[], "aborted"),
        "no-errors",
        ChallengeRule::NoErrors,
    ));
    let (_dir, projector) = projected(&events);
    let connection = projector.connection();

    let board = challenges::challenge_board(connection, &file).unwrap();
    assert_eq!(board[0].runs, 2, "a run left with Esc has no result");
    let best = board[0].best.unwrap();
    assert_eq!((best.value, best.passed), (20.0, Some(true)));
    assert_eq!((board[1].runs, board[1].best), (0, None));

    let first = challenges::session_challenge(connection, "c1")
        .unwrap()
        .unwrap();
    assert_eq!(first.result.unwrap().value, 30.0);
    assert_eq!(first.best_before, None);
    let second = challenges::session_challenge(connection, "c2")
        .unwrap()
        .unwrap();
    assert_eq!(second.best_before.unwrap().value, 30.0);
    let third = challenges::session_challenge(connection, "c3")
        .unwrap()
        .unwrap();
    assert_eq!(third.result, None);

    let bests = challenges::challenge_bests(connection).unwrap();
    assert_eq!(bests[&ChallengeKind::NoErrors], 20.0);
    assert!(
        queries::last_setups(connection, "dev-a")
            .unwrap()
            .is_empty()
    );
    let keys: i64 = connection
        .query_row(
            "SELECT COUNT(*) FROM sessions WHERE text_key IS NOT NULL",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(keys, 0, "a challenge is never a ghost");
}

#[test]
fn the_ghost_is_the_fastest_completed_run_and_a_race_knows_its_margin() {
    let mut events = Vec::new();
    events.extend(pressed(
        "slow",
        "2026-11-05T09:00:00+02:00",
        30,
        200.0,
        &[],
        "completed",
    ));
    events.extend(pressed(
        "fast",
        "2026-11-05T09:10:00+02:00",
        30,
        150.0,
        &[],
        "completed",
    ));
    events.extend(pressed(
        "left",
        "2026-11-05T09:20:00+02:00",
        30,
        100.0,
        &[],
        "aborted",
    ));
    events.extend(with_ghost(
        pressed(
            "race",
            "2026-11-05T09:30:00+02:00",
            30,
            140.0,
            &[],
            "completed",
        ),
        "fast",
    ));
    events.extend(with_ghost(
        pressed(
            "lost",
            "2026-11-05T09:40:00+02:00",
            30,
            160.0,
            &[],
            "completed",
        ),
        "race",
    ));
    let (_dir, projector) = projected(&events);
    let connection = projector.connection();

    assert_eq!(
        challenges::ghost_for(connection, "slow")
            .unwrap()
            .unwrap()
            .sid,
        "race"
    );
    let won = challenges::race(connection, "race").unwrap().unwrap();
    assert_eq!((won.ghost.as_str(), won.won), ("fast", Some(true)));
    // Active time runs from the first press to the last: 29 gaps, 10 ms each.
    assert!((won.margin_ms - 290.0).abs() < 1e-6, "{}", won.margin_ms);
    assert_eq!(
        challenges::race(connection, "lost").unwrap().unwrap().won,
        Some(false)
    );
    assert_eq!(challenges::race(connection, "slow").unwrap(), None);
    assert_eq!(challenges::ghost_wins(connection).unwrap(), 1);

    let recent = challenges::recent_ghosts(connection, 5).unwrap();
    assert_eq!(recent.len(), 1, "one text");
    assert_eq!(recent[0].ghost.sid, "race");
    assert_eq!(recent[0].runs, 4, "the run left with Esc does not count");
    assert_eq!(recent[0].last_ts, "2026-11-05T09:40:00+02:00");
}

// ---- Failure and recovery ---------------------------------------------------------------------

#[test]
fn a_missing_journal_gives_empty_statistics() {
    let dir = tempfile::tempdir().unwrap();
    let (mut projector, created) = Projector::open(
        &dir.path().join("derived.sqlite"),
        &dir.path().join("no-such-folder"),
        false,
    )
    .unwrap();
    assert!(created);
    projector.catch_up(&mut |_| {}).unwrap();
    let stats = overview(projector.connection(), None).unwrap();
    assert!(stats.keys.is_empty());
    assert!(stats.days.is_empty());
    assert_eq!(stats.records.best_wpm, None);
}

#[test]
fn another_schema_version_is_replaced() {
    let dir = tempfile::tempdir().unwrap();
    let database = dir.path().join("derived.sqlite");
    let journal = dir.path().join("journal");
    {
        let old = rusqlite::Connection::open(&database).unwrap();
        old.execute_batch("CREATE TABLE sessions (old TEXT); PRAGMA user_version = 999;")
            .unwrap();
    }
    let (projector, created) = Projector::open(&database, &journal, false).unwrap();
    assert!(created);
    assert!(overview(projector.connection(), None).is_ok());
}

#[test]
fn a_file_of_the_current_version_is_kept() {
    let dir = tempfile::tempdir().unwrap();
    let database = dir.path().join("derived.sqlite");
    let journal = dir.path().join("journal");
    drop(Projector::open(&database, &journal, false).unwrap());
    let (_, created) = Projector::open(&database, &journal, false).unwrap();
    assert!(!created);
}

#[test]
fn a_damaged_file_is_replaced() {
    let dir = tempfile::tempdir().unwrap();
    let database = dir.path().join("derived.sqlite");
    fs::write(&database, b"this is certainly not a database, only text").unwrap();
    let (projector, created) =
        Projector::open(&database, &dir.path().join("journal"), false).unwrap();
    assert!(created);
    assert!(overview(projector.connection(), None).is_ok());
}

#[test]
fn a_shrunk_or_missing_journal_file_calls_for_a_rebuild() {
    let files = case_files(&golden_root().join("words"));
    for damage in [true, false] {
        let dir = tempfile::tempdir().unwrap();
        let journal = dir.path().join("journal");
        write_files(&journal, &files);
        let database = dir.path().join("derived.sqlite");
        catch_up(&database, &journal, CHUNK_BYTES);

        let path = journal.join(&files[0].0);
        if damage {
            fs::write(&path, b"{}\n").unwrap();
        } else {
            fs::remove_file(&path).unwrap();
        }
        let (mut projector, _) = Projector::open(&database, &journal, false).unwrap();
        let error = projector.catch_up(&mut |_| {}).unwrap_err();
        assert!(matches!(error, ProjectorError::JournalRewritten));
        assert!(error.calls_for_rebuild());
    }
}

#[test]
fn a_bad_saved_state_calls_for_a_rebuild() {
    let files = case_files(&golden_root().join("aborted"));
    let dir = tempfile::tempdir().unwrap();
    let journal = dir.path().join("journal");
    write_files(&journal, &files);
    let database = dir.path().join("derived.sqlite");
    catch_up(&database, &journal, CHUNK_BYTES);

    let (mut projector, _) = Projector::open(&database, &journal, false).unwrap();
    projector
        .connection()
        .execute(
            "UPDATE session_state SET state = 'garbage' WHERE sid = 'k1'",
            [],
        )
        .unwrap();
    let path = journal.join(&files[0].0);
    let mut bytes = files[0].1.clone();
    bytes.extend_from_slice(
        br#"{"v":1,"type":"keystroke","sid":"k1","seq":9,"t":200.0,"kind":"char","code":"KeyC"}
"#,
    );
    fs::write(path, bytes).unwrap();
    let error = projector.catch_up(&mut |_| {}).unwrap_err();
    assert!(error.calls_for_rebuild());
}

// ---- The thread -------------------------------------------------------------------------------

struct Started {
    service: ProjectorService,
    statuses: mpsc::Receiver<ProjectorStatus>,
    _dir: tempfile::TempDir,
    journal: PathBuf,
    database: PathBuf,
}

fn start_service(before: impl FnOnce(&Path, &Path)) -> Started {
    let dir = tempfile::tempdir().unwrap();
    let journal = dir.path().join("journal");
    let database = dir.path().join("derived.sqlite");
    before(&journal, &database);
    let (sender, statuses) = mpsc::channel();
    let sender = Mutex::new(sender);
    let service = ProjectorService::start(&database, &journal, move |status| {
        let _ = sender.lock().unwrap().send(status.clone());
    })
    .unwrap();
    Started {
        service,
        statuses,
        _dir: dir,
        journal,
        database,
    }
}

impl Started {
    fn wait_until(&self, wanted: impl Fn(&ProjectorStatus) -> bool) -> ProjectorStatus {
        loop {
            let status = self
                .statuses
                .recv_timeout(Duration::from_secs(30))
                .expect("the projector did not report in time");
            if wanted(&status) {
                return status;
            }
        }
    }

    fn wait_idle(&self) {
        self.wait_until(|status| matches!(status, ProjectorStatus::Idle));
    }

    fn sessions(&self) -> usize {
        self.service
            .read(|connection| overview(connection, None))
            .unwrap()
            .recent
            .len()
    }
}

#[test]
fn the_service_catches_up_at_start_and_on_request() {
    let started = start_service(|journal, _| {
        project(
            journal,
            "dev-a",
            "2026-11-05",
            &session("one", "2026-11-05T10:00:00+02:00", 5, 100.0, "completed"),
        );
    });
    started.wait_idle();
    assert_eq!(started.sessions(), 1);

    project(
        &started.journal,
        "dev-a",
        "2026-11-06",
        &session("two", "2026-11-06T10:00:00+02:00", 5, 100.0, "completed"),
    );
    started.service.request_catch_up();
    started.wait_until(|status| matches!(status, ProjectorStatus::Working { .. }));
    started.wait_idle();
    assert_eq!(started.sessions(), 2);
}

#[test]
fn the_service_rebuilds_on_request_with_the_same_result() {
    let started = start_service(|journal, _| {
        project(
            journal,
            "dev-a",
            "2026-11-05",
            &session("one", "2026-11-05T10:00:00+02:00", 5, 100.0, "completed"),
        );
    });
    started.wait_idle();
    let before = started
        .service
        .read(|connection| Ok(dump(connection)))
        .unwrap();

    started.service.request_rebuild();
    started.wait_until(|status| matches!(status, ProjectorStatus::Rebuilding { .. }));
    started.wait_idle();
    let after = started
        .service
        .read(|connection| Ok(dump(connection)))
        .unwrap();
    assert_eq!(after, before);
}

#[test]
fn the_service_starts_over_on_a_damaged_file_and_on_a_rewritten_journal() {
    let started = start_service(|journal, database| {
        project(
            journal,
            "dev-a",
            "2026-11-05",
            &session("one", "2026-11-05T10:00:00+02:00", 5, 100.0, "completed"),
        );
        fs::write(database, b"not a database at all, just some text").unwrap();
    });
    started.wait_idle();
    assert_eq!(started.sessions(), 1);

    project(
        &started.journal,
        "dev-a",
        "2026-11-05",
        &session("new", "2026-11-05T10:00:00+02:00", 1, 100.0, "completed"),
    );
    started.service.request_catch_up();
    started.wait_until(|status| matches!(status, ProjectorStatus::Rebuilding { .. }));
    started.wait_idle();
    let stats = started
        .service
        .read(|connection| overview(connection, None))
        .unwrap();
    assert_eq!(stats.recent[0].sid, "new");
    assert_eq!(stats.recent.len(), 1);
}

#[test]
fn a_failure_is_reported_and_the_next_request_recovers() {
    let started = start_service(|_, database| {
        // A folder where the database file should be cannot be opened, or removed as a file.
        fs::create_dir_all(database).unwrap();
    });
    started.wait_until(|status| matches!(status, ProjectorStatus::Failed { .. }));
    assert!(matches!(
        started.service.status().unwrap(),
        ProjectorStatus::Failed { .. }
    ));

    fs::remove_dir(&started.database).unwrap();
    started.service.request_catch_up();
    started.wait_idle();
    assert_eq!(started.sessions(), 0);
}

#[test]
fn reading_before_the_database_exists_says_not_ready() {
    let dir = tempfile::tempdir().unwrap();
    let error = schema::open_reader(&dir.path().join("derived.sqlite")).unwrap_err();
    assert!(matches!(error, ProjectorError::NotReady));
}

#[test]
fn the_brain_reads_its_traces_and_every_opened_letter() {
    let dir = tempfile::tempdir().unwrap();
    let journal = dir.path().join("journal");
    write_files(&journal, &case_files(&golden_root().join("adaptive")));
    let (mut projector, _) =
        Projector::open(&dir.path().join("derived.sqlite"), &journal, false).unwrap();
    projector.catch_up(&mut |_| {}).unwrap();
    let knowledge = super::model::knowledge(projector.connection(), "en-qwerty").unwrap();

    // The second session opened `s`, and letters never close.
    assert_eq!(knowledge.opened.iter().collect::<String>(), "aeinost");
    let e = knowledge.keys[&'e'];
    // Seven samples at 200 ms, halved by two days, then seven at 450 ms.
    assert_eq!(e.samples, 10.5);
    assert_eq!(e.sum_ms, 3850.0);
    assert_eq!(e.half_life, 1.0);
    assert!(e.mastered);
    assert_eq!(knowledge.pairs[&('e', 'a')].errors, 1.0);
    // Only letters take part: the space is in no trace.
    assert_eq!(knowledge.keys.len(), 3);
    assert!(
        super::model::knowledge(projector.connection(), "ru")
            .unwrap()
            .keys
            .is_empty()
    );
}

#[test]
fn what_the_hook_writes_is_read_back_before_idle() {
    let dir = tempfile::tempdir().unwrap();
    let journal = dir.path().join("journal");
    let database = dir.path().join("derived.sqlite");
    project(
        &journal,
        "dev-a",
        "2026-11-05",
        &session("one", "2026-11-05T10:00:00+02:00", 5, 100.0, "completed"),
    );
    let writer = JournalService::start(journal.join("dev-a")).unwrap();
    let calls = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let counted = calls.clone();
    let (sender, statuses) = mpsc::channel();
    let sender = Mutex::new(sender);
    let service = ProjectorService::start_with(
        &database,
        &journal,
        move |status| {
            let _ = sender.lock().unwrap().send(status.clone());
        },
        move |connection| {
            counted.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            let granted = queries::standing(connection).unwrap().granted_level;
            if granted > 0 {
                return false;
            }
            writer
                .append(vec![Event::new(EventBody::RewardGranted(RewardGranted {
                    ts: "2026-11-05T10:00:00Z".to_owned(),
                    id: "level-2".to_owned(),
                    kind: RewardKind::Level,
                    xp: None,
                }))])
                .unwrap();
            true
        },
    )
    .unwrap();
    loop {
        let status = statuses.recv_timeout(Duration::from_secs(30)).unwrap();
        if matches!(status, ProjectorStatus::Idle) {
            break;
        }
    }
    let granted = service.read(queries::standing).unwrap().granted_level;
    assert_eq!(granted, 2, "the reward is in the tables by idle");
    assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 2);
}

#[test]
fn a_live_catch_up_is_asked_for_at_most_once_per_interval() {
    let started = start_service(|_, _| {});
    started.wait_idle();
    project(
        &started.journal,
        "dev-a",
        "2026-11-05",
        &session("one", "2026-11-05T10:00:00+02:00", 5, 100.0, "completed"),
    );
    started
        .service
        .request_live_catch_up(Duration::from_secs(3600));
    started.wait_idle();
    assert_eq!(started.sessions(), 1);

    project(
        &started.journal,
        "dev-a",
        "2026-11-06",
        &session("two", "2026-11-06T10:00:00+02:00", 5, 100.0, "completed"),
    );
    started
        .service
        .request_live_catch_up(Duration::from_secs(3600));
    assert!(
        started
            .statuses
            .recv_timeout(Duration::from_millis(500))
            .is_err(),
        "the second request waits for the interval"
    );
    assert_eq!(started.sessions(), 1);
}

// ---- Progress: streak, goals, quests ----------------------------------------------------------

const TEST_QUESTS: &str = r#"
daily_xp = 20
weekly_xp = 60
personal_xp = 30
pick = 1

[[daily]]
id = "one"
title = "Finish a session"
when = { kind = "sessions", count = 1 }

[[weekly]]
id = "three-days"
title = "Practice 5 minutes on three days"
when = { kind = "days", count = 3, minutes = 5 }
"#;

fn words() -> TextSource {
    TextSource::Words {
        seed: 1,
        pool: 1000,
        count: Some(10),
        seconds: None,
    }
}

/// Monday to Wednesday about 5.8 minutes each, then a short session on Thursday 5 November.
fn a_week_of_practice() -> Vec<Event> {
    let mut events = Vec::new();
    for day in 2..=4 {
        let ts = format!("2026-11-0{day}T10:00:00+02:00");
        events.extend(typed(&format!("d{day}"), &ts, "words", words(), 700, 499.0));
    }
    events.extend(typed(
        "today",
        "2026-11-05T10:00:00+02:00",
        "words",
        words(),
        100,
        499.0,
    ));
    events
}

#[test]
fn the_first_start_of_each_earlier_day_makes_the_habit() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("journal");
    // The later session comes first in the file, and a burst of a few keys is no practice.
    let mut monday = session("late", "2026-11-02T21:00:00+02:00", 200, 100.0, "completed");
    monday.extend(session(
        "usual",
        "2026-11-02T19:10:00+02:00",
        200,
        100.0,
        "completed",
    ));
    monday.extend(session(
        "burst",
        "2026-11-02T07:00:00+02:00",
        5,
        100.0,
        "aborted",
    ));
    project(&root, "dev-a", "2026-11-02", &monday);
    // On a trip the habit stays at the local time.
    let tuesday = session("trip", "2026-11-03T19:30:00-05:00", 200, 100.0, "completed");
    project(&root, "dev-a", "2026-11-03", &tuesday);
    let today = session(
        "today",
        "2026-11-04T06:00:00+02:00",
        200,
        100.0,
        "completed",
    );
    project(&root, "dev-a", "2026-11-04", &today);

    let (mut projector, _) = Projector::open(&dir.path().join("d.sqlite"), &root, false).unwrap();
    projector.catch_up(&mut |_| {}).unwrap();
    let starts =
        progress::first_starts(projector.connection(), time::macros::date!(2026 - 11 - 04))
            .unwrap();
    let starts: Vec<_> = starts.iter().map(ToString::to_string).collect();
    assert_eq!(starts, ["19:30", "19:10"], "the latest day first");
}

/// A session that types `text` with the gap before each letter that `gap` gives.
fn spaced(sid: &str, ts: &str, text: &str, gap: impl Fn(char, char) -> f64) -> Vec<Event> {
    let words = TextSource::Words {
        seed: 1,
        pool: 1000,
        count: Some(10),
        seconds: None,
    };
    let mut events = vec![start_event(sid, ts, "words", words)];
    let (mut t, mut before, mut seq) = (0.0, ' ', 1);
    for (pos, letter) in text.chars().enumerate() {
        t += gap(before, letter);
        seq += 1;
        events.push(Event::new(EventBody::Keystroke(Keystroke {
            sid: sid.to_owned(),
            seq,
            t,
            kind: KeyKind::Char,
            code: layout::key_for_char(layout::EN_QWERTY, &letter.to_string())
                .unwrap()
                .to_owned(),
            key: Some(letter.to_string()),
            expected: Some(letter.to_string()),
            correct: Some(true),
            pos: Some(pos as u64),
            mods: Vec::new(),
            ignored: None,
        })));
        before = letter;
    }
    events.push(end_event(sid, seq + 1, t, "completed"));
    events
}

#[test]
fn a_tip_reads_two_weeks_and_no_more() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("journal");
    let text = "the quick brown fox jumps over a lazy dog as we all look on ".repeat(20);
    // The ring finger of the left hand is slow, but only in the older session.
    let slow = |_: char, to: char| {
        if "wsx".contains(to) { 250.0 } else { 150.0 }
    };
    let old = spaced("old", "2026-12-01T10:00:00+02:00", &text, slow);
    project(&root, "dev-a", "2026-12-01", &old);
    let new = spaced("new", "2026-12-20T10:00:00+02:00", &text, |_, _| 150.0);
    project(&root, "dev-a", "2026-12-20", &new);

    let (mut projector, _) = Projector::open(&dir.path().join("d.sqlite"), &root, false).unwrap();
    projector.catch_up(&mut |_| {}).unwrap();
    let on = |day| tips::session_tip(projector.connection(), day).unwrap();
    assert_eq!(on(time::macros::date!(2026 - 12 - 20)), None);
    // 14 days with the first of December in them, and the later session as well.
    let Some(Tip::SlowFinger {
        finger, presses, ..
    }) = on(time::macros::date!(2026 - 12 - 14))
    else {
        panic!("no tip");
    };
    assert_eq!(finger, layout::Finger::LeftRing);
    assert!(presses >= 100);
}

const POLICIES: progress::Policies = progress::Policies {
    streak_freeze: true,
    goal_minutes: 15,
    goal_sessions: 5,
};

#[test]
fn the_streak_and_the_goals_come_from_the_sessions() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("journal");
    project(&root, "dev-a", "2026-11-05", &a_week_of_practice());
    let (mut projector, _) = Projector::open(&dir.path().join("d.sqlite"), &root, false).unwrap();
    projector.catch_up(&mut |_| {}).unwrap();
    let file = crate::rules::quests::parse(TEST_QUESTS).unwrap();
    let today = time::macros::date!(2026 - 11 - 05);

    let shown = progress::progress(projector.connection(), Ok(&file), today, POLICIES).unwrap();

    // Thursday has under five minutes so far, which does not break the streak yet.
    assert_eq!(
        (shown.streak.days, shown.streak.longest, shown.streak.today),
        (3, 3, false)
    );
    assert_eq!(shown.goals.week_sessions, 4);
    assert!((shown.goals.today_minutes - 99.0 * 0.499 / 60.0).abs() < 1e-9);
    // Three days of about six minutes: rounded to five, then raised to the ten-minute floor.
    assert_eq!(shown.goals.suggested_minutes, Some(10));

    let quests = shown.quests.unwrap();
    assert_eq!(quests.daily[0].id, "quest-2026-11-05-one");
    assert!(quests.daily[0].done);
    assert_eq!(quests.weekly[0].id, "quest-2026-W45-three-days");
    assert_eq!((quests.weekly[0].value, quests.weekly[0].goal), (3.0, 3.0));
    assert!(quests.weekly[0].done);
    assert!(quests.personal.is_none(), "no adaptive session this week");

    let broken = crate::rules::quests::RuleError("quests.toml: bad".to_owned());
    let shown = progress::progress(projector.connection(), Err(&broken), today, POLICIES).unwrap();
    assert!(shown.quests.is_none());
    assert_eq!(shown.quests_error.as_deref(), Some("quests.toml: bad"));
    assert_eq!(
        shown.streak.days, 3,
        "a broken rule file leaves the streak alone"
    );
}

#[test]
fn finished_quests_are_due_once_and_their_xp_counts_towards_the_level() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("journal");
    let mut events = a_week_of_practice();
    project(&root, "dev-a", "2026-11-05", &events);
    let (mut projector, _) = Projector::open(&dir.path().join("d.sqlite"), &root, false).unwrap();
    projector.catch_up(&mut |_| {}).unwrap();
    let file = crate::rules::quests::parse(TEST_QUESTS).unwrap();
    let today = time::macros::date!(2026 - 11 - 05);
    let before = queries::standing(projector.connection()).unwrap().total_xp;

    let ts = "2026-11-05T12:00:00Z";
    let due = progress::due_quests(projector.connection(), &file, today, ts).unwrap();
    let mut ids: Vec<&str> = due.iter().map(|(reward, _)| reward.id.as_str()).collect();
    ids.sort_unstable();
    // Yesterday's quest still counts; last week had no practice.
    assert_eq!(
        ids,
        [
            "quest-2026-11-04-one",
            "quest-2026-11-05-one",
            "quest-2026-W45-three-days"
        ]
    );
    assert!(
        due.iter()
            .all(|(reward, _)| reward.kind == RewardKind::Quest)
    );
    let titles: Vec<&str> = due.iter().map(|(_, title)| title.as_str()).collect();
    assert!(titles.contains(&"Practice 5 minutes on three days"));

    events.extend(
        due.into_iter()
            .map(|(reward, _)| Event::new(EventBody::RewardGranted(reward))),
    );
    project(&root, "dev-a", "2026-11-05", &events);
    projector.catch_up(&mut |_| {}).unwrap();
    let connection = projector.connection();
    assert!(
        progress::due_quests(connection, &file, today, ts)
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        queries::standing(connection).unwrap().total_xp,
        before + 20 + 20 + 60
    );
}

#[test]
fn the_personal_quest_follows_the_focus_of_the_first_adaptive_session() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("journal");
    // `a` was estimated at 600 ms and typed at 400 ms.
    let events = typed(
        "adaptive",
        "2026-11-03T10:00:00+02:00",
        "adaptive",
        adaptive_source(600.0),
        120,
        400.0,
    );
    project(&root, "dev-a", "2026-11-03", &events);
    let (mut projector, _) = Projector::open(&dir.path().join("d.sqlite"), &root, false).unwrap();
    projector.catch_up(&mut |_| {}).unwrap();
    let file = crate::rules::quests::parse(TEST_QUESTS).unwrap();

    let today = time::macros::date!(2026 - 11 - 05);
    let shown = progress::progress(projector.connection(), Ok(&file), today, POLICIES).unwrap();
    let personal = shown.quests.unwrap().personal.unwrap();
    assert_eq!(personal.id, "quest-2026-W45-personal");
    assert_eq!(personal.gram.as_deref(), Some("a"));
    assert_eq!(personal.target_ms, Some(540.0));
    assert_eq!(personal.now_ms, Some(400.0));
    assert!(personal.done);
    assert_eq!(personal.xp, 30);

    // The next week starts without one.
    let monday = time::macros::date!(2026 - 11 - 09);
    let shown = progress::progress(projector.connection(), Ok(&file), monday, POLICIES).unwrap();
    assert!(shown.quests.unwrap().personal.is_none());
}

// ---- Achievements -----------------------------------------------------------------------------

const TEST_ACHIEVEMENTS: &str = r#"
[[achievement]]
id = "first"
title = "First steps"
text = "Finish your first session."
tier = 1
when = { kind = "sessions", count = 1 }

[[achievement]]
id = "three-days"
title = "Three days running"
text = "Keep a 3-day streak."
tier = 1
when = { kind = "streak", days = 3 }

[[achievement]]
id = "clean"
title = "Clean run"
text = "Finish a session of 200 characters without one error."
tier = 2
hidden = true
when = { kind = "flawless", chars = 200 }

[[achievement]]
id = "quick-a"
title = "Quick a"
text = "Bring one letter under 520 ms."
tier = 2
when = { kind = "keys_under", ms = 520, count = 1 }

[[achievement]]
id = "letters"
title = "Six letters"
text = "Open 6 letters in Adaptive."
tier = 1
when = { kind = "letters", count = 6 }

[[achievement]]
id = "long"
title = "Five minutes"
text = "Practice for 5 minutes in one session."
tier = 1
when = { kind = "session_minutes", minutes = 5 }
"#;

fn achievement(id: &str, ts: &str) -> Event {
    Event::new(EventBody::RewardGranted(RewardGranted {
        ts: ts.to_owned(),
        id: id.to_owned(),
        kind: RewardKind::Achievement,
        xp: None,
    }))
}

#[test]
fn achievements_count_the_whole_history_and_are_due_once() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("journal");
    let mut events = a_week_of_practice();
    project(&root, "dev-a", "2026-11-05", &events);
    let (mut projector, _) = Projector::open(&dir.path().join("d.sqlite"), &root, false).unwrap();
    projector.catch_up(&mut |_| {}).unwrap();
    let file = crate::rules::achievements::parse(TEST_ACHIEVEMENTS).unwrap();
    let today = time::macros::date!(2026 - 11 - 05);
    let ts = "2026-11-05T12:00:00Z";
    let ids = |due: &[(RewardGranted, String)]| -> Vec<String> {
        due.iter().map(|(reward, _)| reward.id.clone()).collect()
    };

    let due =
        progress::due_achievements(projector.connection(), &file, today, true, true, ts).unwrap();
    // Every letter was typed at 499 ms with no error, and no adaptive session opened letters.
    assert_eq!(
        ids(&due),
        [
            "achievement-first",
            "achievement-three-days",
            "achievement-clean",
            "achievement-quick-a",
            "achievement-long"
        ]
    );
    assert!(
        due.iter()
            .all(|(reward, _)| reward.kind == RewardKind::Achievement && reward.xp.is_none())
    );
    let streaks_off =
        progress::due_achievements(projector.connection(), &file, today, false, true, ts).unwrap();
    assert!(!ids(&streaks_off).contains(&"achievement-three-days".to_owned()));

    let before = queries::standing(projector.connection()).unwrap().total_xp;
    events.extend(
        due.into_iter()
            .map(|(reward, _)| Event::new(EventBody::RewardGranted(reward))),
    );
    project(&root, "dev-a", "2026-11-05", &events);
    projector.catch_up(&mut |_| {}).unwrap();
    let connection = projector.connection();
    assert!(
        progress::due_achievements(connection, &file, today, true, true, ts)
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        queries::standing(connection).unwrap().total_xp,
        before,
        "achievements give no XP"
    );

    let board = progress::achievement_board(connection, &file, None, today, true, true).unwrap();
    let clean = &board.items[2];
    assert_eq!(clean.earned.as_deref(), Some(ts));
    assert_eq!(clean.title.as_deref(), Some("Clean run"));
    let letters = &board.items[4];
    assert_eq!(letters.earned, None);
    assert_eq!(
        (letters.value, letters.goal, letters.unit),
        (Some(0.0), Some(6.0), Some("letters"))
    );
}

#[test]
fn a_summary_names_the_achievements_written_while_its_session_ran() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("journal");
    let mut events = a_week_of_practice();
    // d4 starts at 08:00Z on 4 November and types for about six minutes; "today" starts at 08:00Z
    // the next day.
    events.extend([
        achievement("achievement-during", "2026-11-04T08:03:00Z"),
        achievement("achievement-after", "2026-11-04T08:08:00Z"),
        achievement("achievement-hours-later", "2026-11-04T12:00:00Z"),
        achievement("achievement-next", "2026-11-05T08:00:30Z"),
    ]);
    project(&root, "dev-a", "2026-11-05", &events);
    let (mut projector, _) = Projector::open(&dir.path().join("d.sqlite"), &root, false).unwrap();
    projector.catch_up(&mut |_| {}).unwrap();
    let connection = projector.connection();

    let d4 = queries::session_xp(connection, "d4").unwrap().unwrap();
    assert_eq!(d4.achievements, ["achievement-during", "achievement-after"]);
    let today = queries::session_xp(connection, "today").unwrap().unwrap();
    assert_eq!(today.achievements, ["achievement-next"]);
    let d3 = queries::session_xp(connection, "d3").unwrap().unwrap();
    assert!(d3.achievements.is_empty());
}

// ---- Weekly events ---------------------------------------------------------------------------

const TEST_EVENTS: &str = r#"
second_xp = 60

[[event]]
id = "letter-week"
title = "Letter week"
text = "Type words for 10 minutes during Letter week."
tier = 2
mode = "words"
xp = 2
weeks = ["2026-W45", "2026-W50"]
main = { title = "Type words for 10 minutes", when = { kind = "practice_minutes", minutes = 10, mode = "words" } }
second = { title = "Two sessions", when = { kind = "sessions", count = 2, mode = "words" } }
"#;

/// The week of practice as the core journals it with events on or off.
fn an_event_week(events_on: bool) -> Vec<Event> {
    let file = crate::rules::events::parse(TEST_EVENTS).unwrap();
    let mut events = a_week_of_practice();
    crate::rules::events::mark_starts(&mut events, events_on.then_some(&file));
    events
}

#[test]
fn an_event_doubles_the_xp_of_the_sessions_it_marked_and_nothing_else() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("journal");
    // Two sessions with events on, then the user turns them off.
    let mut journal = an_event_week(true);
    let third = journal
        .iter()
        .position(|event| matches!(&event.body, EventBody::SessionStarted(s) if s.sid == "d4"))
        .unwrap();
    journal.truncate(third);
    journal.extend(an_event_week(false).split_off(third));
    project(&root, "dev-a", "2026-11-05", &journal);
    let (mut projector, _) = Projector::open(&dir.path().join("d.sqlite"), &root, false).unwrap();
    projector.catch_up(&mut |_| {}).unwrap();
    let connection = projector.connection();
    let xp = |sid| queries::session_xp(connection, sid).unwrap().unwrap();

    let (marked, plain) = (xp("d2"), xp("d4"));
    assert!(plain.xp > 0);
    assert_eq!((plain.event.as_deref(), plain.event_xp), (None, 0));
    assert_eq!(marked.event.as_deref(), Some("letter-week"));
    assert_eq!((marked.event_xp, marked.xp), (plain.xp, 2 * plain.xp));
    assert_eq!(
        (marked.base, marked.bonus),
        (plain.base, plain.bonus),
        "the parts stay as they are without the event"
    );
    let sum = xp("d2").xp + xp("d3").xp + xp("d4").xp + xp("today").xp;
    assert_eq!(
        queries::standing(connection).unwrap().total_xp,
        sum.cast_unsigned()
    );
}

#[test]
fn an_event_board_counts_its_week_and_its_tasks_are_due_until_the_next_one_ends() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("journal");
    let mut journal = an_event_week(true);
    project(&root, "dev-a", "2026-11-05", &journal);
    let (mut projector, _) = Projector::open(&dir.path().join("d.sqlite"), &root, false).unwrap();
    projector.catch_up(&mut |_| {}).unwrap();
    let file = crate::rules::events::parse(TEST_EVENTS).unwrap();
    let thursday = time::macros::date!(2026 - 11 - 05);
    let ts = "2026-11-05T08:01:00Z";

    let connection = projector.connection();
    let board = progress::event_board(connection, &file, thursday).unwrap();
    let current = board.current.unwrap();
    assert!(current.main.done && current.second.done);
    assert_eq!((current.second.value, current.second.goal), (4.0, 2.0));
    assert_eq!(current.earned, None);
    let extra: i64 = ["d2", "d3", "d4", "today"]
        .iter()
        .map(|sid| {
            queries::session_xp(connection, sid)
                .unwrap()
                .unwrap()
                .event_xp
        })
        .sum();
    assert_eq!(current.xp_so_far, extra);
    assert_eq!(board.upcoming[0].first, "2026-12-07");
    assert!(board.past.is_empty());

    let ids = |due: &[(RewardGranted, String)]| {
        due.iter()
            .map(|(reward, _)| reward.id.clone())
            .collect::<Vec<_>>()
    };
    let expected = [
        "achievement-event-letter-week",
        "quest-2026-W45-event-letter-week",
    ];
    let due = |connection: &rusqlite::Connection, day| {
        progress::due_event_rewards(connection, &file, day, ts).unwrap()
    };
    assert_eq!(ids(&due(connection, thursday)), expected);
    let next_sunday = time::macros::date!(2026 - 11 - 15);
    assert_eq!(ids(&due(connection, next_sunday)), expected);
    let two_weeks_on = time::macros::date!(2026 - 11 - 16);
    assert!(due(connection, two_weeks_on).is_empty(), "it has expired");

    // Once granted, the achievement joins the others, and the past week keeps its result.
    let before = queries::standing(connection).unwrap().total_xp;
    let granted = due(connection, thursday);
    journal.extend(
        granted
            .into_iter()
            .map(|(reward, _)| Event::new(EventBody::RewardGranted(reward))),
    );
    project(&root, "dev-a", "2026-11-05", &journal);
    projector.catch_up(&mut |_| {}).unwrap();
    let connection = projector.connection();
    assert!(due(connection, thursday).is_empty());
    assert_eq!(
        queries::standing(connection).unwrap().total_xp,
        before + 60,
        "the second task pays like a weekly quest"
    );
    let rules = crate::rules::achievements::parse(TEST_ACHIEVEMENTS).unwrap();
    let shown =
        progress::achievement_board(connection, &rules, Some(&file), thursday, true, true).unwrap();
    let last = shown.items.last().unwrap();
    assert_eq!(last.title.as_deref(), Some("Letter week"));
    assert_eq!((last.event, last.earned.as_deref()), (true, Some(ts)));

    let later = progress::event_board(connection, &file, two_weeks_on).unwrap();
    assert!(later.current.is_none());
    assert!(later.past[0].main.as_ref().unwrap().done);
}

#[test]
fn an_event_counts_the_symbols_typed_right() {
    // The golden journal of the Symbols week, read as its events file would.
    let file = crate::rules::events::parse(
        &TEST_EVENTS
            .replace("2026-W45", "2027-W01")
            .replace(
                "minutes = 10, mode = \"words\"",
                "count = 16, set = \"brackets\"",
            )
            .replacen("practice_minutes", "symbols", 1),
    )
    .unwrap();
    let dir = tempfile::tempdir().unwrap();
    let journal = dir.path().join("journal");
    write_files(&journal, &case_files(&golden_root().join("events")));
    let (mut projector, _) =
        Projector::open(&dir.path().join("derived.sqlite"), &journal, false).unwrap();
    projector.catch_up(&mut |_| {}).unwrap();
    let monday = time::macros::date!(2027 - 01 - 04);
    let board = progress::event_board(projector.connection(), &file, monday).unwrap();
    // Two devices typed eight brackets each, one of them wrong. The Sunday before and the Monday
    // after are other weeks.
    let main = board.current.unwrap().main;
    assert_eq!((main.value, main.goal, main.done), (15.0, 16.0, false));
}
