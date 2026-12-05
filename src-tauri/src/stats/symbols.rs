//! Symbols, Shift, the kinds of errors and fatigue in one session (ADR-0017).
//!
//! Like `SessionStats`, it takes events one at a time and can be saved between any two, so the
//! projector gets the same numbers from one pass and from many. Times are integer microseconds for
//! the same reason as in the projector: float sums depend on their order.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::GAP_LIMIT_MS;
use crate::journal::event::{Ignored, KeyKind, Keystroke};
use crate::journal::{Event, EventBody};
use crate::projector::layout::key_for_char;

/// Presses after a symbol that make up its recovery window. SPEC asks for 3 to 5.
pub const WINDOW: u8 = 4;
/// Windows below this in one session are too few to name a symbol, live or in a summary.
pub const SESSION_MIN_WINDOWS: i64 = 3;
/// The same over a period on the statistics screen.
pub const PERIOD_MIN_WINDOWS: i64 = 5;
const MINUTE_MS: f64 = 60_000.0;

/// A symbol is any printable character that is not a letter or a space: brackets, operators,
/// punctuation and digits.
pub fn is_symbol(character: &str) -> bool {
    let mut chars = character.chars();
    matches!((chars.next(), chars.next()), (Some(c), None) if c.is_ascii_graphic() && !c.is_ascii_alphabetic())
}

/// Line ends and tabs of code. The pause after them is spent reading the next line, so they are no
/// part of the rhythm.
fn is_line_break(character: &str) -> bool {
    character == "\n" || character == "\t"
}

/// What one session measured for one symbol.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SymbolCounters {
    pub presses: i64,
    /// Timed gaps into the symbol, as for a key.
    pub samples: i64,
    pub sum_us: i64,
    /// Squares of the same gaps, for the spread of the student model (ADR-0018).
    #[serde(default)]
    pub sum_sq_us: i64,
    pub errors: i64,
    /// The right key with the wrong Shift: `[` for `{`.
    pub shift_errors: i64,
    /// Windows that timed at least one gap.
    pub windows: i64,
    /// Timed gaps inside its windows.
    pub gaps: i64,
    pub gap_sum_us: i64,
    /// Wrong presses inside its windows.
    pub window_errors: i64,
}

impl SymbolCounters {
    /// The time lost after the symbol, in ms: how much slower a window is than the rest of the
    /// session, times the length of a window. `None` without a window or without a base.
    pub fn recovery_ms(&self, base: Base) -> Option<f64> {
        let base_ms = base.mean_ms()?;
        (self.gaps > 0).then(|| {
            f64::from(WINDOW) * (self.gap_sum_us as f64 / self.gaps as f64 / 1000.0 - base_ms)
        })
    }

    /// The gaps of the windows above the base, in µs, so sessions with different bases add up.
    pub fn excess_us(&self, base: Base) -> Option<i64> {
        if base.samples == 0 {
            return None;
        }
        let expected = i128::from(self.gaps) * i128::from(base.sum_us);
        let rounded = (2 * expected + i128::from(base.samples)) / (2 * i128::from(base.samples));
        i64::try_from(i128::from(self.gap_sum_us) - rounded).ok()
    }
}

/// The time a symbol costs after it, per window, in µs: how far its windows lie above the base,
/// shared out over them. A symbol typed faster after itself costs nothing, as recovery shows 0.
pub fn recovery_share_us(windows: i64, excess_us: i64) -> i64 {
    if windows <= 0 || excess_us <= 0 {
        return 0;
    }
    (2 * excess_us + windows) / (2 * windows)
}

/// What a symbol cost in one session, as the student model counts it (ADR-0018): its own time and
/// the time lost in the window after it, on every timed sample.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Cost {
    pub presses: i64,
    pub samples: i64,
    pub sum_us: i64,
    pub errors: i64,
}

/// Gaps of ordinary typing: no symbol, no window, no line end.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Base {
    pub samples: i64,
    pub sum_us: i64,
}

impl Base {
    pub fn mean_ms(&self) -> Option<f64> {
        (self.samples > 0).then(|| self.sum_us as f64 / self.samples as f64 / 1000.0)
    }
}

/// The first error of each run of errors, by kind.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ErrorKinds {
    pub substitutions: i64,
    pub omissions: i64,
    pub transpositions: i64,
}

/// Presses judged in one minute of practice time, for the fatigue curve.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Minute {
    pub judged: i64,
    pub correct: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Press {
    t: f64,
    correct: bool,
    line_break: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Window {
    symbol: String,
    left: u8,
    timed: bool,
}

/// The first wrong press of a run, waiting for what comes after it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Pending {
    pos: u64,
    typed: String,
    expected: String,
    /// The next character typed after it, Backspaces aside.
    next: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SymbolStats {
    layout: String,
    previous: Option<Press>,
    window: Option<Window>,
    symbols: BTreeMap<String, SymbolCounters>,
    base: Base,
    kinds: ErrorKinds,
    in_run: bool,
    pending: Option<Pending>,
    shift_errors: i64,
    /// Practice time as XP counts it: each gap up to the gap limit, pauses left out.
    clock_ms: f64,
    last_press_t: Option<f64>,
    minutes: BTreeMap<u32, Minute>,
}

impl SymbolStats {
    pub fn new(layout: impl Into<String>) -> Self {
        Self {
            layout: layout.into(),
            ..Self::default()
        }
    }

    /// Feeds one event. The caller drops repeated events, as for `SessionStats`.
    pub fn push(&mut self, event: &Event) {
        match &event.body {
            EventBody::Keystroke(key) => self.push_key(key),
            EventBody::SessionPaused(_) | EventBody::SessionResumed(_) => {
                self.previous = None;
                self.window = None;
                self.last_press_t = None;
            }
            _ => {}
        }
    }

    fn push_key(&mut self, key: &Keystroke) {
        if matches!(key.ignored, Some(Ignored::Layout | Ignored::Policy)) {
            return;
        }
        match key.kind {
            KeyKind::Modifier => {}
            KeyKind::Backspace => {
                self.tick(key.t);
                self.previous = None;
                self.window = None;
            }
            KeyKind::Char => {
                self.tick(key.t);
                self.push_char(key);
            }
        }
    }

    fn tick(&mut self, t: f64) {
        if let Some(previous) = self.last_press_t {
            self.clock_ms += (t - previous).clamp(0.0, GAP_LIMIT_MS);
        }
        self.last_press_t = Some(t);
    }

    fn push_char(&mut self, key: &Keystroke) {
        let correct = key.correct != Some(false);
        let typed = key.key.clone().unwrap_or_default();
        let character = key.expected.clone().unwrap_or_else(|| typed.clone());
        let symbol = is_symbol(&character);
        let line_break = is_line_break(&character);

        if let Some(judged) = key.correct {
            // Truncation is the minute the press falls in.
            let minute = (self.clock_ms / MINUTE_MS) as u32;
            let entry = self.minutes.entry(minute).or_default();
            entry.judged += 1;
            entry.correct += i64::from(judged);
        }
        self.classify(key, &typed, correct);
        let shift_error = !correct
            && key.expected.is_some()
            && key_for_char(&self.layout, &character) == Some(key.code.as_str());
        self.shift_errors += i64::from(shift_error);

        // The gap into this press, counted like a key's time in the projector.
        let (interval_us, broken) = match &self.previous {
            Some(before) => {
                let gap = key.t - before.t;
                let broken = !(0.0..=GAP_LIMIT_MS).contains(&gap);
                let timed = correct && before.correct && !broken && !before.line_break;
                (timed.then(|| (gap * 1000.0).round() as i64), broken)
            }
            None => (None, true),
        };
        let interval_us = interval_us.filter(|_| !line_break);

        if symbol {
            let counters = self.symbols.entry(character.clone()).or_default();
            counters.presses += 1;
            counters.errors += i64::from(!correct);
            counters.shift_errors += i64::from(shift_error);
            if let Some(us) = interval_us {
                counters.samples += 1;
                counters.sum_us += us;
                counters.sum_sq_us += us * us;
            }
        }

        // A window ends at a symbol, which starts its own, at a line end, and at a break.
        if symbol || line_break || broken {
            self.window = None;
        }
        if let Some(window) = self.window.as_mut() {
            let counters = self.symbols.entry(window.symbol.clone()).or_default();
            counters.window_errors += i64::from(!correct);
            if let Some(us) = interval_us {
                counters.gaps += 1;
                counters.gap_sum_us += us;
                if !window.timed {
                    window.timed = true;
                    counters.windows += 1;
                }
            }
            window.left -= 1;
            if window.left == 0 {
                self.window = None;
            }
        } else if !symbol && let Some(us) = interval_us {
            self.base.samples += 1;
            self.base.sum_us += us;
        }
        if symbol && correct {
            self.window = Some(Window {
                symbol: character,
                left: WINDOW,
                timed: false,
            });
        }
        self.previous = Some(Press {
            t: key.t,
            correct,
            line_break,
        });
    }

    /// Only the first error of a run is a mistake. The ones after it follow from it.
    fn classify(&mut self, key: &Keystroke, typed: &str, correct: bool) {
        if let Some(pending) = self.pending.as_mut() {
            if pending.next.is_none() {
                pending.next = Some(typed.to_owned());
            }
            // The first press further on tells which character came next in the text. Further, not
            // next: in code the cursor can jump over an indent the app placed.
            if key.pos.is_some_and(|pos| pos > pending.pos) {
                let next_in_text = key.expected.as_deref().unwrap_or_default();
                let skipped_ahead = pending.typed == next_in_text;
                if !skipped_ahead {
                    self.kinds.substitutions += 1;
                } else if pending.next.as_deref() == Some(pending.expected.as_str()) {
                    self.kinds.transpositions += 1;
                } else {
                    self.kinds.omissions += 1;
                }
                self.pending = None;
            }
        }
        if correct {
            self.in_run = false;
            return;
        }
        if self.in_run {
            return;
        }
        self.in_run = true;
        match (key.pos, &key.expected) {
            (Some(pos), Some(expected)) => {
                if self.pending.take().is_some() {
                    self.kinds.substitutions += 1;
                }
                self.pending = Some(Pending {
                    pos,
                    typed: typed.to_owned(),
                    expected: expected.clone(),
                    next: None,
                });
            }
            _ => self.kinds.substitutions += 1,
        }
    }

    pub fn symbols(&self) -> &BTreeMap<String, SymbolCounters> {
        &self.symbols
    }

    pub fn base(&self) -> Base {
        self.base
    }

    /// An error still waiting for what follows it is a substitution, since nothing showed otherwise.
    pub fn error_kinds(&self) -> ErrorKinds {
        let mut kinds = self.kinds;
        kinds.substitutions += i64::from(self.pending.is_some());
        kinds
    }

    pub fn shift_errors(&self) -> i64 {
        self.shift_errors
    }

    pub fn minutes(&self) -> &BTreeMap<u32, Minute> {
        &self.minutes
    }

    /// What the symbol cost in this session. Nothing when it was not typed.
    pub fn cost(&self, symbol: &str) -> Option<Cost> {
        let counters = self.symbols.get(symbol)?;
        let share = counters
            .excess_us(self.base)
            .map_or(0, |excess| recovery_share_us(counters.windows, excess));
        Some(Cost {
            presses: counters.presses,
            samples: counters.samples,
            sum_us: counters.sum_us + counters.samples * share,
            errors: counters.errors,
        })
    }

    /// The symbol that cost the most time in this session, with enough windows to say so.
    pub fn slowest_recovery(&self) -> Option<(&str, f64)> {
        self.symbols
            .iter()
            .filter(|(_, counters)| counters.windows >= SESSION_MIN_WINDOWS)
            .filter_map(|(symbol, counters)| {
                Some((symbol.as_str(), counters.recovery_ms(self.base)?))
            })
            .max_by(|a, b| a.1.total_cmp(&b.1))
    }
}

#[cfg(test)]
mod tests {
    use serde::Deserialize;

    use super::*;
    use crate::journal::event::SessionMark;

    /// One press of a shared example: `"120 a"` types `a` at 120 ms as asked, `"120 b a"` types `b`
    /// where `a` was asked, `"120 <bs>"` is Backspace and `"120 <pause>"` a pause.
    #[derive(Deserialize)]
    struct Example {
        name: String,
        presses: Vec<String>,
        base_ms: Option<f64>,
        recovery: BTreeMap<String, ExpectedRecovery>,
        #[serde(default)]
        slowest: Option<String>,
    }

    #[derive(Deserialize)]
    struct ExpectedRecovery {
        windows: i64,
        ms: Option<f64>,
        #[serde(default)]
        window_errors: i64,
    }

    fn event(seq: u64, press: &str, pos: &mut u64) -> Event {
        let parts: Vec<&str> = press.split(' ').collect();
        let t: f64 = parts[0].parse().unwrap();
        let mark = || SessionMark {
            sid: "s".to_owned(),
            seq,
            t,
        };
        let unescape = |s: &str| match s {
            "<nl>" => "\n".to_owned(),
            "<tab>" => "\t".to_owned(),
            "<sp>" => " ".to_owned(),
            other => other.to_owned(),
        };
        let (kind, typed, expected) = match parts[1] {
            "<pause>" => return Event::new(EventBody::SessionPaused(mark())),
            "<resume>" => return Event::new(EventBody::SessionResumed(mark())),
            "<bs>" => {
                *pos = pos.saturating_sub(1);
                (KeyKind::Backspace, None, None)
            }
            typed => {
                let typed = unescape(typed);
                let expected = parts.get(2).map_or_else(|| typed.clone(), |e| unescape(e));
                (KeyKind::Char, Some(typed), Some(expected))
            }
        };
        let at = *pos;
        if kind == KeyKind::Char {
            *pos += 1;
        }
        Event::new(EventBody::Keystroke(Keystroke {
            sid: "s".to_owned(),
            seq,
            t,
            kind,
            code: typed
                .as_deref()
                .and_then(|c| key_for_char("en-qwerty", c))
                .unwrap_or("Backspace")
                .to_owned(),
            correct: typed.as_ref().map(|typed| Some(typed) == expected.as_ref()),
            key: typed,
            expected,
            pos: (kind == KeyKind::Char).then_some(at),
            mods: Vec::new(),
            ignored: None,
        }))
    }

    fn run(presses: &[&str]) -> SymbolStats {
        let mut stats = SymbolStats::new("en-qwerty");
        let mut pos = 0;
        for (seq, press) in presses.iter().enumerate() {
            stats.push(&event(seq as u64 + 1, press, &mut pos));
        }
        stats
    }

    /// The same examples check the live figure in `src/typing/recovery.ts`.
    #[test]
    fn the_shared_recovery_examples_hold() {
        let examples: Vec<Example> =
            serde_json::from_str(include_str!("../../testdata/recovery.json")).unwrap();
        for example in examples {
            let presses: Vec<&str> = example.presses.iter().map(String::as_str).collect();
            let stats = run(&presses);
            assert_eq!(stats.base().mean_ms(), example.base_ms, "{}", example.name);
            let found: BTreeMap<&str, (i64, Option<f64>, i64)> = stats
                .symbols()
                .iter()
                .filter(|(_, c)| c.windows > 0 || c.window_errors > 0)
                .map(|(s, c)| {
                    (
                        s.as_str(),
                        (c.windows, c.recovery_ms(stats.base()), c.window_errors),
                    )
                })
                .collect();
            let expected: BTreeMap<&str, (i64, Option<f64>, i64)> = example
                .recovery
                .iter()
                .map(|(s, e)| (s.as_str(), (e.windows, e.ms, e.window_errors)))
                .collect();
            assert_eq!(found, expected, "{}", example.name);
            assert_eq!(
                stats.slowest_recovery().map(|(s, _)| s.to_owned()),
                example.slowest,
                "{}",
                example.name
            );
        }
    }

    #[test]
    fn symbols_are_everything_printable_but_letters_and_spaces() {
        for symbol in ["{", "7", ",", "~", "\"", "\\"] {
            assert!(is_symbol(symbol), "{symbol}");
        }
        for other in ["a", "Z", " ", "\n", "\t", "ab", "", "\u{436}"] {
            assert!(!is_symbol(other), "{other:?}");
        }
    }

    #[test]
    fn the_right_key_with_the_wrong_shift_is_a_shift_error() {
        let stats = run(&["0 a", "100 [ {", "200 <bs>", "300 {", "400 A a", "500 x y"]);
        assert_eq!(stats.shift_errors(), 2);
        assert_eq!(stats.symbols()["{"].shift_errors, 1);
        assert_eq!(stats.symbols()["{"].errors, 1);
        assert_eq!(stats.symbols()["{"].presses, 2);
    }

    #[test]
    fn a_swap_of_two_characters_is_a_transposition() {
        // "form" typed as "from", the cursor moving on after each error.
        let kept_going = run(&["0 f", "100 r o", "200 o r", "300 m"]);
        assert_eq!(kept_going.error_kinds().transpositions, 1);
        assert_eq!(kept_going.error_kinds().substitutions, 0);
        // The same swap where an error holds the cursor: r is refused, o and r go in.
        let mut stopped = SymbolStats::new("en-qwerty");
        let lines = [
            (0.0, "f", "f", 0),
            (100.0, "r", "o", 1),
            (200.0, "o", "o", 1),
            (300.0, "r", "r", 2),
            (400.0, "m", "m", 3),
        ];
        for (seq, (t, typed, expected, pos)) in lines.into_iter().enumerate() {
            stopped.push(&Event::new(EventBody::Keystroke(Keystroke {
                sid: "s".to_owned(),
                seq: seq as u64 + 1,
                t,
                kind: KeyKind::Char,
                code: key_for_char("en-qwerty", typed).unwrap().to_owned(),
                key: Some(typed.to_owned()),
                expected: Some(expected.to_owned()),
                correct: Some(typed == expected),
                pos: Some(pos),
                mods: Vec::new(),
                ignored: None,
            })));
        }
        assert_eq!(stopped.error_kinds().transpositions, 1);
    }

    #[test]
    fn a_skipped_character_is_an_omission_and_anything_else_a_substitution() {
        // "fast" typed as "fst...": a skipped, s typed where a was asked.
        let skipped = run(&["0 f", "100 s a", "200 t s", "300 x t"]);
        assert_eq!(
            skipped.error_kinds(),
            ErrorKinds {
                substitutions: 0,
                omissions: 1,
                transpositions: 0
            },
            "the errors after the first belong to it"
        );
        let wrong = run(&["0 f", "100 q a", "200 s", "300 t"]);
        assert_eq!(wrong.error_kinds().substitutions, 1);
        // An error at the very end has nothing after it.
        let last = run(&["0 f", "100 q a"]);
        assert_eq!(last.error_kinds().substitutions, 1);
    }

    #[test]
    fn minutes_follow_practice_time() {
        let mut presses: Vec<String> = (0..70).map(|i| format!("{} a", i * 1000)).collect();
        presses[69] = "69000 b a".to_owned();
        let refs: Vec<&str> = presses.iter().map(String::as_str).collect();
        let stats = run(&refs);
        assert_eq!(
            stats.minutes()[&0],
            Minute {
                judged: 60,
                correct: 60
            }
        );
        assert_eq!(
            stats.minutes()[&1],
            Minute {
                judged: 10,
                correct: 9
            }
        );
        // A long gap counts as the gap limit, a pause as nothing.
        let slow = run(&[
            "0 a",
            "100000 a",
            "100001 <pause>",
            "900000 <resume>",
            "900100 a",
        ]);
        assert_eq!(slow.minutes().keys().copied().collect::<Vec<_>>(), [0]);
    }

    #[test]
    fn a_saved_state_goes_on_exactly_where_it_stopped() {
        let presses: Vec<String> = (0u32..60)
            .map(|i| {
                let t = f64::from(i) * 137.3;
                match i % 9 {
                    0 => format!("{t} {{"),
                    4 => format!("{t} x a"),
                    7 => format!("{t} ;"),
                    _ => format!("{t} a"),
                }
            })
            .collect();
        let mut pos = 0;
        let events: Vec<Event> = presses
            .iter()
            .enumerate()
            .map(|(i, p)| event(i as u64 + 1, p, &mut pos))
            .collect();
        let mut whole = SymbolStats::new("en-qwerty");
        for e in &events {
            whole.push(e);
        }
        for split in 0..events.len() {
            let mut stats = SymbolStats::new("en-qwerty");
            for e in &events[..split] {
                stats.push(e);
            }
            let mut restored: SymbolStats =
                serde_json::from_str(&serde_json::to_string(&stats).unwrap()).unwrap();
            for e in &events[split..] {
                restored.push(e);
            }
            assert_eq!(restored, whole);
        }
    }

    #[test]
    fn excess_adds_up_across_sessions() {
        let counters = SymbolCounters {
            gaps: 3,
            gap_sum_us: 600_000,
            ..SymbolCounters::default()
        };
        let base = Base {
            samples: 3,
            sum_us: 400_000,
        };
        // 3 gaps of 200 ms against a base of 133.33 ms.
        assert_eq!(counters.excess_us(base), Some(200_000));
        assert_eq!(counters.excess_us(Base::default()), None);
    }

    #[test]
    fn the_time_lost_after_a_symbol_is_shared_over_its_windows() {
        assert_eq!(recovery_share_us(4, 1_000_000), 250_000);
        assert_eq!(recovery_share_us(3, 1_000_000), 333_333);
        // Faster after it, or never measured, costs nothing.
        assert_eq!(recovery_share_us(4, -50_000), 0);
        assert_eq!(recovery_share_us(0, 50_000), 0);
    }

    #[test]
    fn the_cost_of_a_symbol_holds_the_time_after_it() {
        // Base 100 ms. `{` takes 200 ms itself, and its window of 4 gaps runs 150 ms each.
        let stats = run(&[
            "0 a", "100 b", "200 c", "300 d", "500 {", "650 e", "800 f", "950 g", "1100 h",
        ]);
        let cost = stats.cost("{").unwrap();
        assert_eq!((cost.presses, cost.samples, cost.errors), (1, 1, 0));
        // 200 ms of its own and 4 × 50 ms lost after it.
        assert_eq!(cost.sum_us, 400_000);
        assert_eq!(stats.symbols()["{"].sum_sq_us, 200_000 * 200_000);
        assert!(stats.cost("}").is_none());
    }
}
