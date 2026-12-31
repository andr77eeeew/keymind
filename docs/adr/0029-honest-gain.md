# ADR-0029: Gain measured against practice text

- Status: accepted and built
- Date: 2026-12-31
- Amends: ADR-0010 (what a session did to its targets), ADR-0013 (the XP bonus and the personal quest)

## Context

The gain of an adaptive session was its mean time on a target minus the brain's estimate at the start.
The estimate covers every mode. An adaptive session is made of rare words and pseudowords that all lean
on one key, and it is slower to type. On the author's journal the same transitions take about 15% longer
there than in passages. So a session showed a loss even when nothing was lost: on the focus the mean gain
was −4.7%, and 8 sessions of 26 had one.

It is more than a wrong figure on a summary. The XP bonus and the personal quest use the same comparison,
and stage 8 is about to learn from it.

## Options

1. Compare with the other keys of the same session. This also removes a good or a bad day. But it says
   how the key did against the rest and not whether it got faster, and the other keys are few.
2. Keep one estimate per mode. The most exact, and it needs data for every key in every mode, which a
   few minutes of practice a day never give.
3. **One factor: how much slower practice text is as a whole.** One number from all transitions, so a
   few sessions are enough. It assumes that every key slows down alike.

## Decision

Option 3. The expected time is the estimate times the factor, and the gain is the expected time minus the
measured one.

**The factor** compares the same transitions: for each one typed in adaptive sessions, its mean there
against its mean in every mode, weighted by how often it came up in practice. Every mode includes
practice, because the estimate does. Somebody who types nothing else gets a factor of one.

- It uses only the days before the session. A session does not move the scale it is measured with, and
  what is typed later changes no old gain.
- It starts from "no slower" with the weight of 1000 timed transitions, about two sessions. On the
  author's journal weights from 300 to 1000 forecast the next practice day equally well. The error that
  is left on average falls from 10% to 5%, because the first sessions have little to go on.
- A day counts half after 30 days. Half-lives of 14 and 90 days were no different.

**`trigram_stats`** is new: mode, layout, date, the character before the transition, and the transition,
with the counters of `bigram_stats`. The factor needs the mode, and the boosted trees of the next part
need the character before. The rows of a day add up to `bigram_stats`, and a test checks it.

**Computed after each pass**, like `model_state` (`projector/gain.rs`). Another computer can bring days
that are older than a session already here, so the expected time cannot be fixed when the session is
read. `session_targets.expected_ms` holds it, and the bonus of adaptive sessions is added there too. The
estimate as the brain gave it stays in `before_ms`.

**Symbols sessions** are compared as before. Nearly every use of a symbol comes from code and from
Symbols, so their estimate already describes that kind of text.

## Consequences

- On the author's journal the mean gain on the focus is now +0.6%, and 13 sessions of 26 have one. The
  bonus over two months goes from 154 to 209 XP.
- The XP of past adaptive sessions changes once, up or down. Levels and rewards that were granted are
  events and stay (ADR-0013). The size and the cap of the bonus are as they were.
- `SCHEMA_VERSION` is 13, so the database is rebuilt once. Journals do not change.
- The factor does not know about a good or a bad day. The reward of the decision model has to remove
  that itself, with the keys that were not trained.
- The database grows by about 2.4 MB for a month of practice. On a synthetic journal of a million
  presses a pass takes 0.12 s longer on the projector's thread, at most twice a minute while typing.
