# ADR-0020: Weekly events

- Status: accepted and built
- Date: 2026-12-21

## Context

SPEC asks for events: themes for a limited time, with dates in content files, that work offline. The
first mockup showed an event of a month, double XP for brackets and Shift pairs, an extra streak
freeze as a reward, and a result ("+4 points") that nothing counts. XP belongs to a whole session
(ADR-0013), and freezes are derived from the streak, so parts of that mockup could not be built.

## Options

**Dates.** Any dates, or whole weeks. Any dates allow a month or a weekend, but need their own rules for
overlaps and wording. Weeks share their borders with weekly quests and the weekly goal.

**Double XP.** For single characters, for Symbols and Code sessions, for Symbols sessions only, or none.
Single characters do not fit a formula that counts a session.

**Reward.** An achievement, an achievement and a streak freeze, or XP alone. A granted freeze would
turn the streak from a derived value into one with its own events.

## Decision

- An event is one ISO week, Monday to Sunday, by the local date.
- An event names one mode with double XP. In Symbol week it is Symbols. The whole XP of the session,
  bonus included, is doubled, and the summary shows the extra XP as its own row.
- The first task is the main one, and its achievement is the only reward besides XP. Freezes stay as
  ADR-0013 has them.
- The Events tab shows the event of this week, up to three to come and up to three past ones. The result
  of a past event is the progress of its main task.
- Events have their own switch under Progress. Off hides the tab and the extra XP.

## Consequences

- The adaptive mode does not change during an event. A symbol is practised in Symbols.
- An event achievement can be earned only in a week of its event.
- Turning events off after a week must not change XP already counted.

## How it is built

Decided on 2026-12-31, when the core was written.

**Where the extra XP is stored.** XP is counted from the journal, never written, so it needs a fact that
stays.

- Ask the setting and the event file when XP is counted. A change of either then rewrites the past.
- Grant the extra XP as a reward after the session. It would be one more event per session, and the
  summary would have to put the two back together.
- **Mark the session.** `session_started` carries `event: {id, xp}`, as a challenge session carries its
  rule (ADR-0014). The projector multiplies by that number and nothing else.

The core writes the mark as it journals the start, and overwrites whatever the window sent: the core has
the file, and no screen can forget it. Batches of key presses are not touched. The local date a session
starts on picks the week, so one begun on Sunday just before midnight counts whole. A version older than
this one ignores the field and shows the XP without the extra part.

The whole XP of the session is multiplied. `sessions.xp` is the total, `xp_event` the extra part inside
it, and `xp_bonus` stays the plain focus gain that quests read.

**Dates.** `content/rules/events.toml` names the ISO weeks of each event. A rule such as "every third week
in turn" would never run out, but adding a theme to the list would move every past week. Written weeks end
one day, and then the tab says that nothing is planned.

- An event runs every third week. More often, double XP would be the usual XP.
- The first themes are Symbol, Long text, Code, Number and Rhythm week, all on things the app already
  measures. Home row and Capital week of the mockup are left out: no mode trains the home row, and
  capitals are not counted on their own.
- Two events in one week, a week that its year does not have, an unknown mode or a repeated id is an
  error when the file loads. An error turns off events only.

**Rewards.**

- Each event has one achievement, `achievement-event-<id>`, whichever week it is earned in. An event
  returns, so one that was missed can still be earned. Until then it is on the Events tab only; the
  Achievements tab lists an event achievement once it is earned.
- The second task is granted as `quest-<week>-event-<id>` with 60 XP, each time the event runs. It counts
  as a finished quest.
- Tasks of the last week are still granted, as with quests, so a session that ends after midnight on
  Sunday is not lost.
- Past weeks before the first session are not listed. Nobody missed them.

**Conditions.** Events use the condition kinds of quests (ADR-0013), with two new ones, `symbols` (count
and set, typed right in any mode) and `session_rhythm`, and an optional mode for `practice_minutes` and
`session_accuracy`. Quests can use them too, and the modes `code` and `symbols`, which their check did not
know before.

**Numbers.** A main task takes about 30 to 40 minutes over the week. The Symbols generator gives about 23
symbols in 100 characters, or 29 digits in the Digits set, so both weeks ask for 1,500, not the 2,000 of
the mockup. A task must also fit the sessions the app offers. A built-in passage takes one or two minutes,
so the second task of Long text week is ten sessions at 96%, not three of five minutes. Practice ends with
the last key, so "two minutes" of rhythm is 1.9 in the file, or a timer of 120 seconds would miss it.

**Screens.**

- The Start button of the tab repeats the last setup of the mode of the event. When the main task counts
  one set of symbols, as in Number week, it changes the set too, because the last one would hardly move the
  task.
- The tab has the figure of the mode of its event (ADR-0022), and the sphere in a week without one.
- Home shows the event beside the quests, or the next one. The mode with extra XP says so on Home and in the
  session setup. The typing screen does not change: nothing there may pull the eye.
- The summary has a row for the extra XP and a meter for the main task. The factor in the row comes from the
  two numbers, so an event that has left the file is still worded right.
- "14 of 40 achievements" counts only those that can be earned at any time. Those of events are listed with
  them and counted apart.

The schema version of the database is 11.
