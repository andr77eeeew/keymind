# Experiment 0001: boosted trees as the prior of the student model

- Status: done, the trees go in for time and not for errors
- Registered: 2026-12-31, before the first run of `brain-bench`
- Decision it serves: ADR-0030

## Question

The student model of ADR-0010 starts a transition it knows little about from the estimate of its second
key. Do boosted trees, which see the fingers, the hands and the rows, give a better start?

An earlier rough script said yes, by about 2%, with a simplified forgetting. This run uses the code of
the app.

## Method

- Data: one real journal, `en-qwerty`, transitions between two letters. Only totals leave the bench.
- A rolling forecast. For each day of practice after the first seven, everything is learned from the days
  before it, and the mean time of each transition typed that day is forecast.
- Error: root mean square, weighted by the timed presses. The general speed of the day is removed from
  every model in the same way, because the choice of a target depends on how transitions compare.
- The part of the error that no model can remove, the scatter of single presses, is printed beside it.
- The same for errors, with the log loss of the presses.

## Compared

1. The model of ADR-0010.
2. The trees alone.
3. The model of ADR-0010 with the trees as its prior.
4. The third without one group of features at a time: fingers and hands, rows, speed of the two keys, the
   character before and the place in the word, days since the last practice, the mode.

## Criteria

- The trees go into the app if the third beats the first by more than one standard error over the days
  of the forecast, for time. For errors the same rule decides on its own.
- A group of features stays if leaving it out makes the error larger. Otherwise the model without it is
  simpler and wins.
- Minutes since the start of a session are a property of a moment and not of a transition, so they can
  only take noise out of the training rows. They are checked first, apart: if the mean time against the
  mean of the same transition moves by less than 2% over the minutes, they are left out.

## Results

31 days of practice, so 24 days are forecast. "Better by" is the mean squared error removed against the
model of ADR-0010, with its standard error over the days.

First run, with all six groups of features:

| Model                | Typical error | Better by, ms² | Log loss of errors, lower is better |
| -------------------- | ------------- | -------------- | ----------------------------------- |
| The key alone        | 55.99 ms      | −1035 ± 113    | +0.0008 ± 0.0005                    |
| 1. ADR-0010          | 45.82 ms      | 0              | 0                                   |
| 2. Trees alone       | 46.77 ms      | −88 ± 30       | +0.0016 ± 0.0005                    |
| 3. ADR-0010 on trees | 44.41 ms      | +128 ± 28      | +0.0014 ± 0.0005                    |

| Left out of the third model     | Change of its squared error, ms² | Verdict  |
| ------------------------------- | -------------------------------- | -------- |
| Fingers and hands               | +83.6 ± 16.2                     | stays    |
| Days since the last practice    | +26.4 ± 9.0                      | stays    |
| Speed of the two keys           | +22.6 ± 11.3                     | stays    |
| Rows                            | +11.8 ± 9.6                      | stays    |
| Character before, place in word | −2.4 ± 4.6                       | left out |
| Mode                            | −19.1 ± 7.5                      | left out |

Minutes since the start: in sessions of at least three minutes the time against the mean of the same
transition is 0.984, 1.011, 1.006 and 1.012 in the first four minutes, each ± 0.01. That is under 2%, so
they are left out. Only three sessions reach a fifth minute.

With the four groups that stay, which is what the app has:

| Model                | Typical error | Better by, ms² |
| -------------------- | ------------- | -------------- |
| 2. Trees alone       | 46.60 ms      | −71 ± 28       |
| 3. ADR-0010 on trees | **44.22 ms**  | **+144 ± 29**  |

The scatter of single presses alone is 36.6 ms.

## Conclusions

- **Time:** the third model wins by five standard errors. The trees go in as the prior.
- **Errors:** the trees are worse, by almost three standard errors. Errors keep the prior of ADR-0010.
- The four groups were chosen on the same days that the second table is measured on, so its lead is a
  little too good. The self-check of the app judges the trees again on days they were not fitted to.
- One typist and one month. Another journal may say something else, which is why the app checks and does
  not assume.
