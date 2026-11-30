# ADR-0013: Rules engine, XP and rewards

- Status: accepted
- Date: 2026-11-30

## Context

Stage 4 adds gamification: XP and levels, goals, quests, achievements, challenges and the ghost. SPEC
asks that XP pay for the quality of practice, not for time alone, and that a granted reward is
written to the journal as `reward_granted`, so that it is never granted twice or lost when the rules
change. Achievements, quests and challenges are data in `content/*.toml` (architecture rule 7), and
everything can be turned off: with Gamification off the app is in clean mode.

Rewards that happen during a session appear in the reward band of the typing screen
(`design/README.md`, "Rewards"). The typing screen must never lag (rule 5), and until this stage the
projector caught up only after a session ended (ADR-0008).

This first part of stage 4 lays down the engine, XP, levels, the band and clean mode. Goals, the
streak and quests follow in part 2, achievements in part 3, challenges and the ghost in part 4
(ADR-0014).

## Options

**What is derived and what is written.**

- Write every number into the journal: XP per session, the level, quest progress. Then a change to
  the formula cannot be applied to the past, and two devices write two versions of one number.
- Derive everything from SQLite, rewards included. A rule that changes later then takes back a
  reward that was already shown.
- Derive what is counted, and write what is granted. XP, the streak and progress are counted from
  the tables, so a rebuild gives the same numbers. A level, an achievement or a quest is written
  once, at the moment it is reached, and stays.

**Where the engine runs.**

- In the UI after a session. It would repeat the projector's definitions in a second language.
- In a command that the summary calls. Nothing would be granted while no screen asks.
- In the projector thread, right after each pass, the same way the student model is refreshed
  (ADR-0010). It sees the tables as soon as they change and never touches the input path.

**Conditions of achievements and quests** (an open question in SPEC).

- An expression language such as `sessions >= 10 && accuracy >= 0.96`. Flexible, but it needs a
  parser, errors show only when a rule is evaluated, and a progress bar such as "6 of 10" cannot be
  derived from an arbitrary expression.
- A fixed set of typed condition kinds with parameters: `sessions`, `practice_minutes`, `streak`,
  `keys_under` and so on. Each kind is checked when the file loads and knows its own progress. A new
  kind is a change in Rust with a test.

**Rewards during a session.**

- Show nothing until the summary. Simple, but the band of the mockups would stay empty.
- Count XP live in the UI. It would be a second copy of the rule, and it would not know the
  accuracy factor until the end.
- Let the projector pass during a session as well, rarely, and send what the engine grants to the
  UI as an event.

## Decision

**Derive what is counted, write what is granted.**

- XP of each session is stored in `sessions` (`practice_ms`, `xp_base`, `xp_bonus`, `xp`) and summed
  for the level. A rebuild gives the same XP.
- A level, achievement or quest that is reached is appended as
  `reward_granted {id, kind: level | achievement | quest, xp?}`. The projector keeps it in the
  `rewards` table. When two devices grant the same id, the earliest `(ts, device)` wins, so every
  device ends up with the same row. A kind this version does not know is read as `unknown` and
  skipped, so an older version keeps working.
- The level shown is the higher of the level by XP and the highest level granted. It never goes
  down, even when the formula changes.

**XP of a session.**

- Practice time is the active time of the session, with each gap between counted presses (a
  character or Backspace) taken up to 2 s. A clock that runs while nobody types earns nothing. The
  gap starts again after a pause.
- base = floor(practice ms / 6000), so ten XP for each minute of practice.
- The base is scaled by accuracy (97% gives × 0.97). Zen has nothing to check against, so it is
  scaled by 0.5 instead.
- An adaptive session with a measured gain on its focus key gets one XP for each millisecond of
  gain, up to 20. The gain is rounded on each side as the summary rounds its two columns, and it
  needs at least 5 samples. A loss takes nothing away.
- total = round(base × factor) + bonus. A session under 10 s of practice earns 0.
- Achievements give no XP, so one piece of practice is not paid twice. Quests give fixed XP from
  their file (part 2).

**Levels.** Going from level L to L + 1 takes 300 + 200·L XP. So level 2 takes 500 XP (about 50
minutes of practice), level 10 takes about 20 hours, and the step from 14 to 15 is 3,100 XP.

**The engine** lives in `src-tauri/src/rules/` as pure functions. The projector service runs an
`after` hook after each pass. The hook reads the standing (total XP and the highest granted level),
asks the ledger what is due, appends the rewards to the journal and emits a Tauri `reward` event.
When the hook wrote something, the projector passes once more, so the new rows are in `rewards`
before it reports Idle. An in-memory ledger stops a reward from being written twice before the
projector has read it back. Nothing is granted while Gamification is off. When it is turned back
on, a catch-up grants what was reached meanwhile, with that day's date.

**Conditions are typed kinds.** This closes the open question in SPEC. Rule files and the `toml`
crate come with the first rules that are data, the quests of part 2: levels are a formula, not a
list.

**The projector passes during a session, at most every 30 s.** `append_events` asks for a live
catch-up when Gamification is on and the batch does not end the session. A pass costs a few
milliseconds on the projector thread. The load bench of ADR-0008 shows typing unaffected even by a
whole rebuild running beside it.

- This amends ADR-0008, where statistics updated only after a session. Screens still do: statuses
  that arrive during typing are held and delivered when the typing screen closes, so no store reads
  the database while a key can be pressed.
- The `reward` event goes to a small progress store. On the typing screen it adds an item to the
  band, elsewhere it makes the level be read again.

**The band.** A reward takes no focus and moves no layout. It sits at the bottom edge, in the space
`--reward-band` keeps free, as in the mockup without a keyboard. A level is on the right, in the
accent. Each reward animates only `opacity` and `transform`, and leaves when its animation ends,
with a timer as a fallback. With `prefers-reduced-motion`, or with the Reward animations policy
off, it appears and fades without movement. The contour ripple of the mockup waits for the keyboard
of stage 12, because it runs through the keyboard band.

**Clean mode.** The Gamification policy sets `data-gam="off"` on the root, and everything marked
`gam` is hidden. No rewards are granted. XP is still counted in the tables, so turning it back on
shows the true level.

## Consequences

- The schema version is 5: `sessions` gains the practice time and XP columns, and `rewards` is new.
  Existing databases are rebuilt from the journals on the next start.
- The `progress` table of SPEC becomes these columns and tables, plus the ones of later parts.
- Changing the XP formula changes the XP of past sessions on the next rebuild, while levels already
  granted stay. This is deliberate.
- `reward_granted` is an event that the core writes on its own, not the result of a key press.
  Every device may write one for the same level; the duplicate is harmless and resolved by the
  earliest one.
- A reward can arrive up to about 30 s after it was earned during a session. The summary shows the
  exact XP once the projector reaches the end of the session.
- The input latency bench is run again with rewards forced into the band before the stage is done
  (ADR-0004).
