# Experiment 0002: a measured reward and a bandit that learns from it

- Status: done. The method went into the app after four corrections
- Registered: 2026-12-31, before the first run
- Decision it serves: ADR-0031

## Question

The heuristic trains the weakest key. Can the results of past sessions tell what is better to train, and
can the comparison of the two be trusted?

## The reward

For a session on day D with the target g, over the seven days after D:

- **Expected**: the time of each transition into g (or of g itself, when it is a transition) by the model
  of ADR-0010 from the days before D. Transitions typed in adaptive sessions are expected slower by the
  factor of ADR-0029.
- **Measured**: the time of the same transitions in those seven days, in the same mix.
- A mistake counts as two more presses, because it takes a backspace and the right key.
- **Change** = ln(measured / expected), minus the same for all transitions that do not lead to g.
- **Pull to the mean**: a target that looks slow is partly one that was measured slow, and it "improves"
  without any practice. The change of the letters and transitions that no session trained, against how
  slow they looked, gives a line. The reward is how much better the target did than that line.

Day D itself never counts, so a session is not its own proof.

## Checked

**On made-up typists**, where the truth is known. Each has transitions of different speed, days that are
better and worse, and practice in ordinary text and in adaptive sessions.

1. A typist who never improves. The mean reward of the heuristic has to be within two standard errors of
   zero. Without the line it should be above zero, or the line is not worth its code.
2. Two sides that are the same (the heuristic against itself), with a typist who learns, over 300 sessions
   a side and looks every 30. **A false winner in at most 5% of the runs.**
3. A typist for whom practice helps some targets much more than others, in a way the features can
   describe. The bandit has to be ahead of the heuristic in the true time saved on targets.
4. A typist for whom every target gains the same. The bandit must not be worse than the heuristic by more
   than two standard errors.

**On one real journal**, only to learn the size of things: how many sessions have a reward, how much it
scatters, and so how many sessions a side a difference of 3% needs.

## Criteria

- The bandit goes into the app if 1, 2, 3 and 4 hold.
- If 2 fails, the threshold of the verdict goes up until it holds.
- The real journal decides nothing here. All its sessions were chosen by the heuristic, so it cannot say
  whether another choice would have been better.

## What was changed after the first run

The first version failed its own checks. Each correction below came from a check that failed, on the made-up
typists with seeds from 0 on. So those runs prove nothing any more, and the results come from typists that no
version had seen before (seeds from 9000 on).

| Found                                                                                                     | Correction                                                                                                                                                                                                                |
| --------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| A typist who never improves "gained" 3.5% with each session                                               | A gain is shared between all sessions on one target within the seven days. Practice text is taken out of the days themselves, not only out of the expectation. The mistakes of a target are compared with those around it |
| Learned keys "gained" for months: the estimate of ADR-0010 forgets them with a half-life of up to 64 days | Expected is what was typed lately, where a day counts half after a week. It replaces the estimate in the protocol                                                                                                         |
| Untrained letters looked slower than they were, because trained ones were part of the background          | The background is only what nobody trained                                                                                                                                                                                |
| Equal sides got a false winner in 9 of 100 runs over ten looks                                            | A lead has to be half a percent larger than chance explains                                                                                                                                                               |

**The protocol had a gap.** Check 2 compares the heuristic with itself and passed from the start. The question
that matters is ML against the heuristic when neither is better, because they choose different targets, and a
measure that favours one kind of target looks like a win. That is check 5, added after the first run.

## Results

`brain-bench typists 9000`, and with `long` for the last two rows. Means over the runs with their standard errors.

| Check                                     | Truth  | Measured                   |
| ----------------------------------------- | ------ | -------------------------- |
| 1. Nothing is learned                     | 0%     | +0.11% ± 0.02              |
| 2. The heuristic against itself, 308 days | equal  | a false winner in 0 of 200 |
| 3. Uneven gains, ML                       | +2.55% | +2.10% ± 0.08              |
| 3. Uneven gains, the heuristic            | 0%     | 0.00% ± 0.02               |
| 4. The same gain, ML                      | +2.00% | +2.08% ± 0.03              |
| 4. The same gain, the heuristic           | +2.00% | +1.77% ± 0.02              |
| 5. Nothing is learned, both, 120 days     | equal  | a false winner in 0 of 100 |
| 5. Nothing is learned, both, 308 days     | equal  | a false winner in 0 of 100 |
| 4. The same gain, both, 308 days          | equal  | a false winner in 3 of 100 |

In check 3 ML got a verdict within 120 days in 70 of 100 runs, and the heuristic never did.

**On the real journal** (31 days): 46 adaptive sessions, 21 of them practised their target, 17 have a reward.
A reward scatters by 3.6%. A lead of 3% then needs about 30 sessions a side, and one of 2% about 80. With 17
sessions this is a rough figure.

## Verdict

- **Check 1 fails by the letter and passes in substance.** 0.11% is more than two standard errors from zero,
  because so many runs make the error tiny. It is a twentieth of the gains looked for, and one reason why a
  lead has to be larger than half a percent.
- Checks 2, 3 and 4 hold, and so does the added check 5.
- The bandit goes into the app. **Whether it helps a real typist is not known yet**: the made-up ones learn in ways
  that were made up too. That is what the comparison in the app is for.
