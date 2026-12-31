//! The ghost (ADR-0014): a race against your own best run on the same text.
//!
//! Only a text that can be built again from the journal can be raced: words by their seed, a
//! built-in passage, and an adaptive text by its recipe. A timed session has no finish line, a
//! pasted text is not kept, a file may have changed, and Zen and the starting test have no text of
//! their own to repeat.
//!
//! Everything here but `read_session` is pure. The trace is read from the ghost's journal lines
//! before the race starts, so the typing screen only walks a ready list on its timer.

use std::path::Path;

use serde::Serialize;

use crate::brain::session::replay;
use crate::generator::markov::Chain;
use crate::generator::{Passage, generate_words};
use crate::journal::JournalError;
use crate::journal::event::{KeyKind, TextSource};
use crate::journal::reader::{Deduper, read_file};
use crate::journal::writer::file_name;
use crate::journal::{Event, EventBody};
use crate::rules::calendar::parse_day;

/// The identity of a text that can be typed again, or `None`. Two sessions race each other when
/// their keys are equal.
pub fn text_key(source: &TextSource) -> Option<String> {
    match source {
        TextSource::Words {
            seed,
            pool,
            count: Some(count),
            seconds: None,
        } => Some(format!("words:{pool}:{count}:{seed}")),
        // A passage asked for by difficulty and the same passage picked at random are one text.
        TextSource::Passage { id, .. } => Some(format!("passage:{id}")),
        TextSource::Adaptive { seed, recipe } => {
            // Only version 2 has shares, so the keys of older sessions stay as they were.
            let shares = recipe
                .shares
                .map(|shares| format!(":{}:{}", shares.focus, shares.review))
                .unwrap_or_default();
            Some(format!(
                "adaptive:{}:{}:{}:{}:{}{shares}:{seed}",
                recipe.v,
                recipe.letters,
                recipe.focus,
                recipe.review.join(","),
                recipe.words
            ))
        }
        _ => None,
    }
}

/// The text of a source built again, with the passage it came from.
#[derive(Debug, Clone, PartialEq)]
pub struct Rebuilt {
    pub text: String,
    pub passage: Option<Passage>,
}

/// Builds the text of a source again from today's content, or `None` when the source cannot be
/// raced or its passage is gone. The caller still checks it against the ghost's presses.
pub fn rebuild(
    source: &TextSource,
    words: &[String],
    chain: &Chain,
    passages: &[Passage],
) -> Option<Rebuilt> {
    text_key(source)?;
    match source {
        TextSource::Words {
            seed,
            pool,
            count: Some(count),
            ..
        } => Some(Rebuilt {
            text: generate_words(words, *pool as usize, *count as usize, *seed),
            passage: None,
        }),
        TextSource::Passage { id, .. } => {
            let passage = passages.iter().find(|passage| passage.id == *id)?;
            Some(Rebuilt {
                text: passage.text.clone(),
                passage: Some(passage.clone()),
            })
        }
        TextSource::Adaptive { seed, recipe } => Some(Rebuilt {
            text: replay(recipe, *seed, words, chain)?,
            passage: None,
        }),
        _ => None,
    }
}

/// The journal lines of one session, in order. A session is written to the file of the day it was
/// typed on, which can differ from the date of its start by a day either way: a session that runs
/// past midnight, or a clock in another time zone. So three files are read, and a missing one is
/// simply empty.
pub fn read_session(device_dir: &Path, date: &str, sid: &str) -> Result<Vec<Event>, JournalError> {
    let Some(day) = parse_day(date) else {
        return Ok(Vec::new());
    };
    let mut deduper = Deduper::default();
    let mut events = Vec::new();
    for day in [day.previous_day(), Some(day), day.next_day()]
        .into_iter()
        .flatten()
    {
        let path = device_dir.join(file_name(day));
        if !path.exists() {
            continue;
        }
        read_file(&path, &mut deduper, &mut |event| {
            if event.session_key().is_some_and(|(id, _)| id == sid) {
                events.push(event);
            }
        })?;
    }
    Ok(events)
}

/// Where the ghost's cursor stood: from `t`, in milliseconds of active typing since its first
/// press, it was at `cursor`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Step {
    pub t: f64,
    pub cursor: u64,
}

/// The ghost's way through the text, from the lines of one session in journal order. With the
/// "stop" policy a wrong press does not move the cursor, so the policy of that session is read
/// from its settings.
pub fn trace(events: &[Event]) -> Vec<Step> {
    let mut steps = Vec::new();
    let mut stops = false;
    let mut first: Option<f64> = None;
    let mut paused = 0.0;
    let mut pause_started: Option<f64> = None;
    for event in events {
        match &event.body {
            EventBody::SessionStarted(start) => {
                stops = start.settings.get("on_error").and_then(|v| v.as_str()) == Some("stop");
            }
            EventBody::SessionPaused(mark) => pause_started = Some(mark.t),
            EventBody::SessionResumed(mark) => {
                if let Some(start) = pause_started.take() {
                    paused += (mark.t - start).max(0.0);
                }
            }
            EventBody::Keystroke(key) => {
                if key.ignored.is_some() || key.kind == KeyKind::Modifier {
                    continue;
                }
                let Some(pos) = key.pos else {
                    continue;
                };
                let cursor = match key.kind {
                    KeyKind::Char if stops && key.correct == Some(false) => pos,
                    KeyKind::Char => pos + 1,
                    _ => pos,
                };
                let start = *first.get_or_insert(key.t);
                let t = (key.t - start - paused).max(0.0);
                steps.push(Step { t, cursor });
            }
            _ => {}
        }
    }
    steps
}

/// True when the text agrees with every character the session was asked for. A text built again
/// from a changed word list or generator would put the ghost on other letters, so it is refused.
pub fn text_matches(text: &[char], events: &[Event]) -> bool {
    events.iter().all(|event| match &event.body {
        EventBody::Keystroke(key) if key.kind == KeyKind::Char && key.ignored.is_none() => {
            match (key.pos, key.expected.as_deref()) {
                (Some(pos), Some(expected)) => usize::try_from(pos)
                    .ok()
                    .and_then(|pos| text.get(pos))
                    .is_some_and(|c| expected.chars().eq(std::iter::once(*c))),
                _ => true,
            }
        }
        _ => true,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::journal::event::{Keystroke, Recipe, SessionMark, SessionStarted};

    fn start(on_error: &str) -> Event {
        Event::new(EventBody::SessionStarted(SessionStarted {
            sid: "g".to_owned(),
            seq: 1,
            ts: "2026-11-30T10:00:00+02:00".to_owned(),
            mode: "words".to_owned(),
            layout: "en-qwerty".to_owned(),
            source: TextSource::Zen,
            settings: serde_json::json!({ "on_error": on_error }),
            app: "0.1.0".to_owned(),
            challenge: None,
            ghost: None,
            event: None,
        }))
    }

    fn key(t: f64, kind: KeyKind, pos: u64, expected: &str, correct: bool) -> Event {
        Event::new(EventBody::Keystroke(Keystroke {
            sid: "g".to_owned(),
            seq: 2,
            t,
            kind,
            code: "KeyA".to_owned(),
            key: (kind == KeyKind::Char).then(|| "a".to_owned()),
            expected: (kind == KeyKind::Char).then(|| expected.to_owned()),
            correct: (kind == KeyKind::Char).then_some(correct),
            pos: Some(pos),
            mods: Vec::new(),
            ignored: None,
        }))
    }

    fn mark(t: f64, paused: bool) -> Event {
        let mark = SessionMark {
            sid: "g".to_owned(),
            seq: 3,
            t,
        };
        Event::new(if paused {
            EventBody::SessionPaused(mark)
        } else {
            EventBody::SessionResumed(mark)
        })
    }

    #[test]
    fn only_texts_that_can_be_built_again_have_a_key() {
        let words = |count, seconds| TextSource::Words {
            seed: 7,
            pool: 1000,
            count,
            seconds,
        };
        assert_eq!(
            text_key(&words(Some(25), None)).as_deref(),
            Some("words:1000:25:7")
        );
        assert_eq!(text_key(&words(None, Some(60))), None);
        let passage = |difficulty| TextSource::Passage {
            id: "walden-12".to_owned(),
            difficulty,
        };
        assert_eq!(text_key(&passage(None)), text_key(&passage(Some(2))));
        let adaptive = TextSource::Adaptive {
            seed: 3,
            recipe: Box::new(Recipe {
                letters: "etaoin".to_owned(),
                focus: "e".to_owned(),
                words: 40,
                ..Recipe::default()
            }),
        };
        assert_eq!(
            text_key(&adaptive).as_deref(),
            Some("adaptive:1:etaoin:e::40:3")
        );
        for none in [
            TextSource::Zen,
            TextSource::Paste { chars: 10 },
            TextSource::Code {
                id: "rust/flags".to_owned(),
                lang: None,
            },
            TextSource::CodeFolder {
                id: "f".to_owned(),
                typed: "rust".to_owned(),
                lang: None,
            },
            TextSource::Import {
                id: "f".to_owned(),
                offset: 0,
            },
            TextSource::Test {
                passages: vec!["a".to_owned()],
                seconds: 60,
            },
        ] {
            assert_eq!(text_key(&none), None);
        }
    }

    #[test]
    fn the_trace_counts_active_time_from_the_first_press() {
        let events = [
            start("continue"),
            key(1000.0, KeyKind::Char, 0, "a", true),
            key(1200.0, KeyKind::Char, 1, "b", false),
            mark(1300.0, true),
            mark(4300.0, false),
            key(4400.0, KeyKind::Backspace, 1, "", true),
            key(4600.0, KeyKind::Char, 1, "b", true),
        ];
        assert_eq!(
            trace(&events),
            vec![
                Step { t: 0.0, cursor: 1 },
                Step {
                    t: 200.0,
                    cursor: 2
                },
                Step {
                    t: 400.0,
                    cursor: 1
                },
                Step {
                    t: 600.0,
                    cursor: 2
                },
            ]
        );
    }

    #[test]
    fn with_the_stop_policy_a_wrong_press_does_not_move_the_ghost() {
        let events = [
            start("stop"),
            key(0.0, KeyKind::Char, 0, "a", false),
            key(300.0, KeyKind::Char, 0, "a", true),
        ];
        let cursors: Vec<u64> = trace(&events).iter().map(|s| s.cursor).collect();
        assert_eq!(cursors, vec![0, 1]);
    }

    #[test]
    fn a_session_is_read_from_the_files_around_its_date() {
        let dir = tempfile::tempdir().unwrap();
        let line = |event: &Event| {
            format!(
                "{}
",
                serde_json::to_string(event).unwrap()
            )
        };
        let mut other = key(0.0, KeyKind::Char, 0, "a", true);
        if let EventBody::Keystroke(key) = &mut other.body {
            key.sid = "other".to_owned();
        }
        let first = format!("{}{}", line(&start("continue")), line(&other));
        std::fs::write(dir.path().join("2026-11-30.jsonl"), first).unwrap();
        let mut late = key(100.0, KeyKind::Char, 0, "a", true);
        if let EventBody::Keystroke(key) = &mut late.body {
            key.seq = 9;
        }
        std::fs::write(dir.path().join("2026-12-01.jsonl"), line(&late)).unwrap();
        let events = read_session(dir.path(), "2026-11-30", "g").unwrap();
        assert_eq!(events.len(), 2);
        assert!(
            read_session(dir.path(), "not a date", "g")
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn a_text_must_agree_with_what_the_ghost_was_asked_for() {
        let events = [
            start("continue"),
            key(0.0, KeyKind::Char, 0, "a", true),
            key(100.0, KeyKind::Char, 1, "b", false),
        ];
        let text: Vec<char> = "ab".chars().collect();
        assert!(text_matches(&text, &events));
        let other: Vec<char> = "ac".chars().collect();
        assert!(!text_matches(&other, &events));
        let short: Vec<char> = "a".chars().collect();
        assert!(!text_matches(&short, &events));
    }
}
