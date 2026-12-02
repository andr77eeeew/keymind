# ADR-0014: Challenges and the ghost

- Status: accepted
- Date: 2026-12-01

## Context

The last part of stage 4 adds challenges and the ghost (SPEC, "Режимы набора" and "Прогресс и
геймификация"):

- **Challenges** are sessions under a special rule: no errors, sudden death, blind mode and the
  speed ladder.
- **The ghost** is a race against your own best run on the same text.

Both run on the typing screen, which must never lag (rule 5), and both are gamification, so clean
mode hides them. Challenges are data in `content/rules/challenges.toml` (rule 7). There are no
mockups for the typing screen in a challenge or a race, so the UI is minimal and neutral.

## Options

**Where a rule is checked.**

- In the projector, after the session. It would know about a failed run only after the end, so
  sudden death could not end the run.
- On the typing path, inside `TypingSession`. The rule has to end the run at the right press, and the
  session already judges every press.

**What the journal keeps of a challenge.**

- Only its id. Then a change to `challenges.toml`, such as a new ladder step, silently changes old
  results.
- The whole rule, copied into `session_started`. The result of a run is read from its own copy.

**Which run is the ghost.**

- The last run on the text. It is easy to beat after a bad day, so a win means little.
- The best run on the text: the shortest completed duration, the earliest of equals.

**How the ghost moves.**

- On each of your presses. Then it stands still while you think, which is not a race.
- On a timer, by its own presses: at each tick it shows where its cursor stood after the same active
  time.

## Decision

**Challenges.** `content/rules/challenges.toml` gives each challenge an id, a title, a one-line text
and a rule. The code knows four kinds:

| Kind                                                | Text                                      | Ends                                                                 | Result                                                        |
| --------------------------------------------------- | ----------------------------------------- | -------------------------------------------------------------------- | ------------------------------------------------------------- |
| `no_errors`                                         | a random passage                          | at the first error or the end of the passage                         | characters before the first error; passed when there was none |
| `sudden_death` `{pool}`                             | 2,000 words from the most frequent `pool` | at the first error                                                   | characters before it                                          |
| `blind`                                             | a random passage                          | at the end of the passage                                            | accuracy                                                      |
| `speed_ladder` `{pool, start, step, every, window}` | 2,000 words                               | when the speed over the last `window` seconds falls below the target | the target of the last whole step it held                     |

- The file is checked when it is read: unique ids, a title and a text, numbers in range, and a
  `window` that fits in one step. A file with an error turns off the Challenges table, not the app.
- `session_started` gets an optional `challenge: {id, kind, ...numbers}`, the rule as the session ran
  it. A later version that does not know a kind reads it as `unknown` and gives no result.
- **The rule runs in `TypingSession`.** Every check costs O(1) per press:
  - A challenge always uses the "continue" error policy, whatever the setting says, and the journal's
    settings snapshot records it. With "stop", sudden death would end on a press the user never saw
    accepted.
  - `sudden_death` and `no_errors` finish at the first wrong press, `no_errors` and `blind` at the
    end of the text.
  - `blind` renders errors and corrections as plain typed text and hides the live WPM and accuracy.
  - The ladder keeps a ring of the active times of correct presses. On a 100 ms tick, once a whole
    window has passed, it drops the old presses from its head and compares their count with the
    target, `start + step * floor(elapsed / every)`. The live stat shows the target.
- **A run ended by its own rule is "completed".** Esc, then End session, is "aborted", and an
  aborted run has no result. So the failure of a run is in its result, not in how it ended.
- **Results are counted by the projector** from `sessions`: `clean_chars` (characters before the
  first error) is a new column, and the rest are the usual metrics. The ladder's held speed is read
  from `duration_ms`, the active time from the first press to the last.
- **The best run.** A passed `no_errors` run beats any failed one; otherwise the higher value wins,
  and of equals the earlier run stays. For achievements a failed run counts as 0.
- **What else a challenge is.** A challenge session keeps the mode `words` or `texts`. It earns XP
  and feeds the statistics and the brain like any session. It is not a remembered setup (`last_setups`
  skips it), and it has no ghost, because its rule, not its text, is what it is about.

**The ghost.**

- **Which texts.** Only a text that can be built again from the journal: words by count (pool, count
  and seed), a built-in passage by id, and an adaptive text by its recipe and seed. `text_key` is a
  new column with that identity. Not the others:
  - timed words have no finish line, so the shortest duration means nothing;
  - the starting test is a one-minute test with its own result screen, not practice to repeat;
  - a pasted text is not kept, an imported file may have changed, and Zen has no text.
- **The best run** is the completed run on the text with the shortest `duration_ms`, then the
  earliest start. It may be the session that just ended.
- **Reading it.** `ghost_race(sid)` builds the text again from today's content and reads the ghost's
  journal lines from the files of its date and the day either side, filtered by its sid. If the
  rebuilt text disagrees with any character the ghost was asked for, such as after the word list
  changed, the race is refused with a message instead of running on the wrong letters.
- **The trace** is a list of `(t, cursor)`: active milliseconds since its first press, paused time
  taken out, and where its cursor stood. With the "stop" policy a wrong press does not move it.
- **The marker.** `session_started` gets `ghost: sid`. The ghost starts at your first press. On the
  same 100 ms tick it walks its ready trace and moves a thin underline (`.c.ghost`) under one
  character. Before your first press it waits at position 0.
- **The result.** A race is won when its duration is shorter than the ghost's; the margin is the
  difference. A race left with Esc has no result.

**Screens.**

- The Challenges tab of Progress, after the mockup: the Challenges table with each best and a Start
  button, and the Ghost table with the five texts typed most recently that have a ghost.
- The summary shows the challenge result and "New best", or the race result ("You beat your ghost by
  1.8 s"), and a "Race your ghost" button when the text has one. A challenge summary's main button
  is "Try again". The saved summary shows the same results and the button.
- Two achievement conditions: `challenge_best {challenge, value}` and `ghost_wins {count}`.

## Consequences

- The schema version is 7: `sessions` gains `challenge`, `ghost`, `text_key` and `clean_chars`, so
  existing databases are rebuilt from the journals on the next start.
- Old journals load as before: both new `session_started` fields are optional. An older app ignores
  them, so a challenge typed on a newer device counts there as a plain session.
- The Challenges tab and the summaries count everything on demand from `sessions`, like the rest of
  Progress, so they are never stale after a rebuild.
- A race reads up to three journal files before it starts. That happens before the typing screen
  opens, never during typing.
- The ghost marker repaints two spans every 100 ms at most. The latency bench has a row
  for the marker and one for the speed ladder, and both hold every target (ADR-0004, "After stage 4").
- The ladder's held speed comes from the projector's `duration_ms`, and the end comes from the
  typing screen's active time. Both exclude pauses, so they agree up to the last press.
- A rebuilt adaptive text depends on the generator and the word list. After a change to either, the
  old ghosts of adaptive texts are refused instead of raced.
