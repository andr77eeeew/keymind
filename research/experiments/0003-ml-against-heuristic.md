# Experiment 0003: ML against the heuristic on a real typist

- Status: running, waiting for sessions
- Registered: 2027-01-01, before the first compared session with a result
- Decision it serves: ADR-0031, whether the learned model is worth keeping

## Question

Experiment 0002 shows that the bandit finds better targets on made-up typists. Does it find better ones
for a real typist than the heuristic does?

## Method

- The comparison of the app, with both policies on: one session each in every two, in random order.
- The reward, the weights and the episodes are those of ADR-0031, frozen after experiment 0002.
- Data: one real journal. Only totals leave the app.

## Criteria

- A verdict is looked for at 30, 60, 90 and so on sessions with a result on each side, at most ten times.
  It takes a lead of 2.6 standard errors and half a percent.
- **ML ahead:** it stays, and the text about it may say that it helps.
- **The heuristic ahead:** the app gives it four sessions in five by itself, and a new experiment looks
  for the reason.
- **No verdict after 100 sessions on each side:** the two are reported as too close to call. ML is not
  called better.
- A change to the reward, the features or the turns ends this experiment. What it found until then is
  reported, and a new one starts from zero.

## What it cannot say

- It is one typist, who knows that two sides take turns and can see which one chose a session.
- 17 sessions of the real journal had a reward when this was registered, with a scatter of 3.6%. A lead of
  3% then takes about 30 sessions on each side, one of 2% about 80, and a smaller one may never show.

## Results

None yet.
