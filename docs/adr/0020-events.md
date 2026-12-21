# ADR-0020: Weekly events

- Status: accepted for the mockups, to be built in stage 5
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
- An event achievement can be earned only in its week. How the Achievements tab treats one that was
  missed is not decided yet.
- Whether the second task pays XP like a weekly quest (the mockup says 60) is confirmed when events are
  built.
- Turning events off after a week must not change XP already counted. How that is stored is left to the
  implementation.
