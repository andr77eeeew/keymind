# ADR-0030: Boosted trees refine the student model

- Status: accepted and built
- Date: 2026-12-31
- Extends: ADR-0010 (the student model)
- Evidence: [experiment 0001](../../research/experiments/0001-boosted-prior.md)

## Context

The student model of ADR-0010 starts a transition it knows little about from the time of its second key.
It cannot know that `ed` takes longer than `ek`, because one finger has to do both keys. SPEC asks for
gradient boosted trees that see the fingers and the rows, so that what was learned on one transition
carries over to others that are typed alike.

Three questions follow: how the trees meet the model that is there, what builds them, and when the brain
may trust them.

## Options

**The place of the trees.** (1) They replace the estimate. (2) **They give its starting point**, and the
transition's own samples take over as they come.

**The library.** (1) LightGBM or XGBoost: fast and proven, but C++ to build and ship on Windows. (2) A
Rust crate: a dependency that decides whether the same journal still gives the same model after an
update. (3) **Our own**, small enough to read in one sitting.

**The threshold.** (1) A fixed number of presses or sessions. It says that there is data, not that the
trees are any good. (2) **A check on days they have not seen.**

## Decision

**A prior, not a replacement.** The trees forecast by how much a transition differs from the estimate of
its second key. That ratio times the key's estimate becomes the prior of the estimate of ADR-0010,
which is otherwise unchanged. Alone the trees are worse than the old model, and as its prior they are
better than it. A ratio stays right when the typist gets faster.

**Only time.** The trees forecast errors worse than the key's estimate does, so errors keep their prior.

**Features**, chosen by the experiment: the two fingers, whether they are the same or on one hand, and
how far apart; the rows; the speed of each key against the general one; the days since the transition was
typed. The features that SPEC also names are left out:

- the character before, the place in the word and the mode did not make the forecast better;
- the minutes since the start of a session move the time by less than 2%;
- Shift does not occur, because Adaptive types lowercase letters only.

**Our own boosting** (`brain/trees.rs`): 100 trees of depth 4 on values sorted into at most 32 bins,
squared error weighted by timed presses. There is no randomness, so a journal always gives the same
trees. Each training row is described only by what was known before its day.

**The self-check** (`brain/check.rs`) closes the open question of SPEC about the threshold. The last 14
days of practice are held back. Trees fitted to the days before them and the old model forecast the same
transitions, and the trees may be used only when their squared error is smaller by more than two standard
errors over those days. It needs 21 days of practice, and it is repeated at every training, so trees that
stop helping are put away. When they pass, they are fitted again to every day.

**Training** (`brain/trainer.rs`) runs on its own thread at the lowest priority: at the start of the app
and after each session, never while keys arrive. The model stays in memory. It follows from the
tables alone, so a file would save a second and could disagree with the journal. Until the first training
is over, and whenever the check fails, the brain works as before.

`windows-sys` becomes a direct dependency, for the thread priority. Tauri already brings that version.

## Consequences

- On the author's journal the typical error falls from 45.8 to 44.2 ms. 36.6 ms of both is the scatter of
  single presses, which no forecast can remove. Of the squared error above it the trees take away about
  a fifth. The check would have passed on every evening since the 21st day of practice.
- **Nothing changes for the user yet.** The heuristic keeps the old estimates, because it is the baseline
  that ML will be compared with. The decision model of the next part uses the trees.
- A better forecast of times is not yet a better choice of what to train. Only the A/B comparison can
  show that.
- Training takes about 0.5 s on 31 days of practice and 3.7 s on 334 days with a million presses. Days
  older than 360 are not used, which bounds it. A session that starts during a training is typed beside
  it, at a higher priority. The latency bench has not been run with it.
- Journals that arrive through sync or a ZIP are learned from after the next session or start.
- The research tool is the Rust bench `brain-bench`, which runs the code of the app, instead of notebooks
  with a second copy of the model in Python.
