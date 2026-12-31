# ADR-0031: The brain chooses by results, and is compared with the heuristic

- Status: accepted and built
- Date: 2026-12-31
- Extends: ADR-0010 (the heuristic), ADR-0011 (recipes), ADR-0030 (the trees)
- Evidence: [experiment 0002](../../research/experiments/0002-choosing-by-results.md)

## Context

The heuristic trains the weakest key. Nothing says that this helps most: a key may be slow because of
the hand and stay so, while a common transition would get faster at once. SPEC asks for a decision model
that learns from results, rewarded with the gain on targets and never with WPM, and for an honest
comparison with the heuristic.

One person types a few adaptive sessions a day. So a result has to be read out of very noisy data, and
whatever learns from it has to do with tens of examples.

## Options

**What counts as a result.** (1) The session against the estimate before it, like Target gain. It mostly
shows how the day went and rewards easy text. (2) **The target in the seven days after the session.**

**What learns.** (1) A bandit with one arm for each letter and transition: hundreds of arms with one or
two examples each. (2) A network or trees: far too few examples. (3) **A linear model over ten numbers
that describe a target**, with Thompson sampling, so what one target teaches holds for others like it.

**How long to compare.** (1) Until one side looks better. Between two equal sides that moment always
comes. (2) A fixed number of sessions, and no answer before it. (3) **A few planned looks with a higher
bar for each.**

## Decision

### The reward (`brain/reward.rs`)

The time of a press with its mistakes, a mistake counted as two more presses, over the seven days after
the session, against the weeks before it. Then what the session did not do is taken out:

| Taken out                                                           | Why                                                                        |
| ------------------------------------------------------------------- | -------------------------------------------------------------------------- |
| The day of the session                                              | A session is not its own proof                                             |
| The slowness of practice text (ADR-0029)                            | A target looks slow while it is trained, and fast afterwards               |
| The change of letters nobody trained                                | A good week is not a gain                                                  |
| What an untrained target with the same looks does                   | A target is chosen because it looked slow, and part of that is one bad day |
| The share of other sessions on the same target, also of recent ones | One gain is paid once                                                      |

"The weeks before" are a mean in which a day counts half after a week. The estimate of ADR-0010 would not
do: it remembers a learned key for months, so it would find the same old gain after every session.

### The choice (`brain/decide.rs`, `brain/bandit.rs`)

**Candidates** are the open letters, and the transitions between them that at least 20 practice words
have and that were timed 50 times or more. Each comes with four ways to share out the words. Which
letters are open and what is due for review stays with the rules of ADR-0010.

**Ten numbers** describe a candidate: how slow it is, how much slower than the trees expect, its mistakes,
how common it is, how long ago it was in focus, how little is known, whether it is a transition, the two
shares, and a constant.

**The model** starts with weights that act like the heuristic and are not sure of themselves. Every past
session with a reward moves them, those of the heuristic too. For each session one set of weights is
drawn from what is still possible, and the best candidate under it is chosen. So it tries things while
it knows little, and stops by itself. The draw depends on the history alone: the Brain screen and the
session always agree, and a restart changes nothing.

**When it may choose**: the switch is on, the first training of this run is over, and the self-check of
ADR-0030 passed. Otherwise the heuristic chooses and the session takes no part in the comparison.

### The comparison (`brain/compare.rs`)

**Turns.** In every two sessions each side gets one, in an order decided by chance. Once there is a
winner it gets four of five, and the fifth keeps checking it.

**The verdict** is looked at when each side has 30, 60, 90 and so on up to 300 sessions with a result. It
takes a lead of 2.6 standard errors, which is right for ten looks, **plus half a percent**, because the
reward itself is only that exact. Sessions on one target within two weeks count as one piece of evidence.
A later look may take the verdict back.

Sessions that were broken off count when they had 20 timed presses of their target.

**Switches**, both on: "ML brain" and "Compare with the heuristic". Without the second the winner chooses,
or ML while there is none. The starting test, Symbols and reminders stay with the rules.

### What the Brain screen shows

It says who chose the next session, what drove the pick, and how the two sides stand.

- **What drove the pick** is the share of each of the ten numbers in what spoke for the choice, against
  the average candidate, and in words what spoke against it. The names say what a number is about and not
  whether it was high or low: the model may learn that a rare target is worth more than a common one, and
  "it is common" would then be wrong.
- **The verdict** comes with the lead so far and the lead that a verdict takes now. "Within chance" alone
  would not say how far away an answer is.
- **The gain is a percentage** and not milliseconds as in the mockup, because that is what the sides are
  compared by. 10 ms are much on a fast transition and little on a slow one.
- **Sessions with a result of all that ended**, and how many of them were typed to the end. A side whose
  sessions are given up more often would otherwise look better than it is.
- **The weekly chart** keeps empty weeks, so distances on it are time. A week rests on a few sessions and
  jumps, so the verdict never reads it.
- **Every state has its words:** ML off, still learning, too few days, a check that failed, no comparison,
  too early, too close, a winner, and no difference after the last look.

The list of experiments is data in `content/rules/experiments.toml`, because the protocols in
`research/experiments/` do not ship with the app. A test holds the two together.

### Recipe version 2

A recipe of the decision model says `brain: "ml"`, may have a transition in focus, and carries its shares
and what spoke for the choice (`why`). `compare` marks sessions whose side was decided by chance. The
heuristic still writes version 1, and version 1 gives the same text as ever. An app that does not know a
version cannot rebuild its text, so it offers no ghost for it. Nothing in SQLite changes: the rewards
and the weights are computed from the daily tables after each session, like the trees.

## Consequences

- **An answer takes months.** That is a property of the data, not of the code. The numbers for one real
  journal are in experiment 0002.
- The first version of the reward was wrong in five ways, and every one of them looked plausible. Only
  made-up typists, for whom the truth is known, showed it. A change of the reward has to pass
  `brain-bench typists` with new seeds.
- With ML the focus is not always the weakest key, so letters that open one after another may open more
  slowly. ML needs 21 days of practice, and by then most letters are open.
- The focus changes more often than under the heuristic. A personal quest is about the first focus of the
  week, so it may come up again less often.
- The features of old sessions use trees that were fitted later. That affects only what the model
  believes, not the comparison.
- A session on the second computer counts here once it is synced. Two computers that are not synced may
  give the same turn twice, which leaves the sides slightly uneven and no less random.
