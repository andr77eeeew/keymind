# ADR-0017: Symbol metrics

- Status: accepted
- Date: 2026-12-05

## Context

SPEC names the problem the code mode solves: after `{` and other symbols the rhythm breaks and errors
grow. Stage 5 has to measure that, so that the summary, the statistics and later the Symbols mode
(part 4) and the tips (stage 6) can say which symbol costs the most. Stage 2 also left two sections
of the statistics mockup empty, because nothing counted their data: the kinds of errors and the
fatigue curve.

All of it has to come from the journal as it is. Old sessions get the numbers on a rebuild, and no
new event is needed.

Five questions:

1. What is a symbol.
2. How recovery after a symbol is measured, and against what.
3. How a Shift error and the cost of Shift are told apart from a symbol error.
4. How an error is sorted into substitution, omission or transposition.
5. How code, which is slower by nature, is kept from dragging down the trends and the records.

## Options

**Recovery baseline.**

- A fixed number, such as the user's mean key time over all history. One number for prose and code,
  so code would always look slow.
- The rest of the same session. Code against code, prose against prose. A session needs some
  ordinary typing, or there is nothing to compare with.

**Recovery result.**

- A ratio: windows are 1.3 times slower. Hard to read, and two ratios of different bases do not add.
- Milliseconds lost over the window. Reads as "410 ms after `{`", and the excess of each window adds
  up over sessions.

**Error kinds.**

- Align the typed text with the asked text, as a diff does. Exact, but the journal has the
  position of every press, so an alignment is not needed.
- Look at the press after the first error. Cheap, and works the same live and in the projector.

**Code in the trends.**

- Everything together, as before. A week of code makes speed look like it fell.
- Code apart: its own rows in the daily view, a Text and Code switch on the trends, and speed and
  accuracy records from text only.

## Decision

**Symbols.** Any printable ASCII character that is not a letter or a space: brackets, operators,
punctuation and digits. A line end and a tab are not symbols. The time after them is spent reading
the next line, so their gaps are left out of every rhythm figure, and a window ends at them.

**Recovery window.** After a correctly typed symbol, the next `WINDOW = 4` presses (SPEC asks for 3
to 5). A window ends early at the next symbol, which starts its own, at a line end, at a broken gap
(over 2 s or negative), at a Backspace and at a pause. Gaps are timed as in the projector: a gap
after a wrong press is not timed. Wrong presses in a window are counted as its errors. A window counts
once it has timed at least one gap.

**Base.** The timed gaps of the same session that are neither into a symbol nor inside a window.

**Recovery** = 4 × (mean gap in the windows − mean base gap), in ms: the time lost over the window.
The projector stores the excess per symbol and session in integer µs,
`gap_sum − round(gaps × base_sum / base_samples)`, so a period adds up excess and gaps from sessions
with different bases. It is `NULL` for a session without a base.

**Enough data.** One session names a symbol from 3 windows (the live figure and the summary). A
period on the statistics needs 5 windows, counting only sessions with a base. Recovery below zero is
shown as 0 ms: a symbol that cost nothing did not save time either.

**Shift.** A wrong press is a Shift error when its key is the key of the asked character: `[` for
`{`, and also `a` for `A`. The cost of Shift is the mean time of a shifted symbol minus the mean time
of the plain character on its key (`{` against `[`), shown when both have 5 timed samples. The 21
pairs of en-qwerty live in `projector/layout.rs`.

**Error kinds.** Only the first error of a run counts; a run ends at a correct press. One skipped
letter in the stop policy would otherwise count as many errors as the presses that follow. The first
error waits for the first later press at a greater position; greater rather than next, because code
skips the indents the app placed.

- The typed character is the next one in the text, and the press after the error is the skipped one:
  **transposition**.
- The typed character is the next one in the text, and the skipped one did not come: **omission**.
- Anything else, an extra press included, and an error still waiting at the end: **substitution**.

**Fatigue.** Judged and correct presses by minute of practice time: each gap counts up to 2 s and a
pause stops the clock, as for XP. The curve shows a minute once 5 sessions reached it.

**Code apart.** `daily_stats` groups by date and by `mode = 'code'` and has a `code` column. The
trends have a Text and Code switch, shown once there is code in the period. Speed and accuracy
records leave out Zen and code.

**Fastest recovery record.** For the symbol with the most windows of all time, the completed session
with the lowest recovery among those with at least 5 windows of it. One symbol, so the record keeps
its meaning as the history grows.

**Live figure.** In code sessions only, the typing screen shows "410 ms recovery after {": the
symbol of the session with the highest recovery and 3 windows or more. The figure follows the live
figures setting. `src/typing/recovery.ts` repeats the rules of `stats/symbols.rs` for the live
figure, at a few comparisons per press, and the live timer looks for the slowest symbol every
500 ms. Both are checked by the same examples in `src-tauri/testdata/recovery.json`.

**Tables.** `sessions` gains the base, the three kinds of errors and Shift errors.
`session_symbols` holds per session and symbol: presses, timed samples, errors, Shift errors, windows,
window gaps, their sum, the excess and window errors. `session_minutes` holds per session and minute:
judged and correct presses. `SCHEMA_VERSION` 8 rebuilds the database; the journal is unchanged.

## Consequences

- Every number comes from keystrokes already in the journal, so sessions typed before stage 5 have
  them after the automatic rebuild.
- A session of symbols only has no base, so it has no recovery. That is honest: there is nothing to
  compare with. The Symbols mode (part 4) mixes symbols into words for this reason.
- The rule lives twice, in Rust and in TypeScript. The shared examples keep them in step; a change to
  one without the other fails a test.
- The base is the user's own typing in the same session, so recovery says how much a symbol costs
  this user, not how fast they are.
- Error kinds look at one press after the error, so a long burst of wrong presses that happens to
  match the text later can be sorted as a substitution. The kinds show proportions, not a verdict on
  each press.
- Speed and accuracy records set by code sessions before this change stop being records.
- The latency bench gets a Code row with the live figure on (ADR-0004), measured when the machine is
  free.
