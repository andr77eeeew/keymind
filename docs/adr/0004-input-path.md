# ADR-0004: Input path

- Status: accepted
- Date: 2026-11-04

## Context

SPEC requires the typing screen to never lag, on any length of text. A user-imported book can be a
million characters. The mockups use Golos Text for the typing text, a proportional font, so a line
break cannot be computed from a character count. Every keystroke also has to reach the journal,
without one IPC call per key.

## Options

**Who handles a key press**

1. **Plain TypeScript classes outside Vue.** The handler does a known, small amount of work. It costs
   some imperative DOM code that is harder to read than a template.
2. **Vue reactivity with `v-for` over characters.** Simplest to write, but every press goes through
   the scheduler and a diff, and the cost grows with the text.

**How the text is shown**

1. **A window of about two chunks in the DOM, with measured line breaks.** A press costs the same on
   any length. Measuring needs a layout, which happens once per chunk, outside the key handler.
2. **The whole text in the DOM.** No window logic, but a million spans make layout and memory
   unusable.
3. **Canvas.** Full control, but text rendering, selection of fonts and accessibility all have to be
   rebuilt, and the design is written in CSS.

**How events reach the core**

1. **Batches of up to 50 events or one per second.** One write per second at most, and a crash loses
   about a second of typing. A failed batch stays queued in order and is retried.
2. **One IPC call per key.** Forbidden by the architecture rules: it puts the IPC cost on the input
   path.

## Decision

- `TypingEngine` holds the text and one byte of state per position. `type` and `backspace` are O(1)
  and read nothing from the DOM. It is non-reactive and has no idea how it is shown.
- `TextRenderer` keeps a window of the text in the DOM: chunks of about 512 characters cut at a space,
  with a hard cut at 2048 for text without spaces. After a chunk is added, one pass reads `offsetTop`
  of its characters and stores each character's line.
- A press repaints at most two spans and sets one `transform`, reading only the stored line. New text
  is added and old text removed in a separate `setTimeout` task, never in the key handler.
- Removal cuts at a stored line start, so the remaining text cannot wrap differently. If Backspace
  goes past the window, the window is rebuilt around the cursor. A window width change rebuilds too.
- Words stay in a `white-space: nowrap` group unless they are over 40 characters.
- `ZenRenderer` appends to one text node, because Zen text only changes at its end. It keeps the last
  4000 characters when it passes 8000.
- `Batcher` never sends inside `push`. It keeps one batch in flight, backs off on failure up to 8 s,
  and reports health changes so the UI can show a calm warning.
- The time of a press is `event.timeStamp`, not `performance.now()` in the handler, so a busy main
  thread cannot distort the data the brain learns from.
- Live figures are written with `textContent` by a timer twice a second. They never run on a press.
- Measurement probes exist only in a build with `VITE_LATENCY_PROBE`. Vite replaces the flag at build
  time, so a normal build drops them entirely.

## Consequences

- Vue does not render the typing text. That part of the UI is imperative, which is the price for a
  flat cost, and it is contained in two files.
- A chunk measure forces one layout of about 512 characters in its own task. It is short, and the
  latency bench watches for long tasks.
- `requestAnimationFrame` and transitions run off the input path, so a line change animates without
  adding handler time.
- Greedy wrapping settles within a line, so a window rebuilt after a long Backspace can differ from
  the earlier layout in its first line only. Nobody sees this, as the text above the cursor scrolls.
- The input path can be unit-tested in jsdom except for real line positions, which tests fake. Real
  behaviour is checked by the latency bench and the end-to-end run against WebView2.

## Measurement

`scripts/latency-bench.mjs` drives a release build in the real WebView2 through the DevTools
Protocol. `Input.dispatchKeyEvent` goes through the normal input pipeline, and the journal is really
written, to a temporary folder. The run is 5000 presses per text: 40 at 20 per second, then 20 at 60
per second, with 2% wrong presses corrected by Backspace. Probes exist only in this build.

Results of 2026-11-04 on a 144 Hz laptop display, times in milliseconds:

| Text, characters | Queue p50 / p99 / max | Handler p50 / p99 / max | To next frame p50 / p95 / max | To paint: over 16 ms, p95, max | Long tasks |
| ---------------- | --------------------- | ----------------------- | ----------------------------- | ------------------------------ | ---------- |
| 1,000            | 0.2 / 0.6 / 1.6       | 0.0 / 0.2 / 3.9         | 0.5 / 6.2 / 8.8               | 18%, 16, 32                    | 0          |
| 100,000          | 0.2 / 0.5 / 2.4       | 0.0 / 0.2 / 0.3         | 0.5 / 6.3 / 8.6               | 20%, 16, 24                    | 0          |
| 1,000,000        | 0.2 / 0.6 / 3.0       | 0.0 / 0.2 / 0.3         | 0.5 / 6.3 / 8.6               | 19%, 16, 24                    | 0          |

All 15,004 presses reached the journal. At the end of each session the DOM held about 1,300
characters at most, on any length of text.

The targets were a queue p99 of 4 ms at most, a handler p99 of 2 ms at most, 33 ms at most to the
frame at p95 on a 60 Hz display, no long tasks, and no growth with length. All hold on this display,
and the figures do not depend on the length of the text.

The 60 Hz case was not measured. Queue and handler do not depend on the display. The wait for a frame
does: a frame lasts 16.7 ms at 60 Hz against 6.9 ms here, so the two frame columns would be higher.
With 33 ms as the target, the margin should cover that, but only a run on such a display shows it.

- **Queue** is `event.timeStamp` to the start of the handler. **Handler** is its own run time.
- **To next frame** ends at the next `requestAnimationFrame` callback. It shows that nothing blocks
  the frame, but a callback runs before the paint, so it understates what the eye sees.
- **To paint** comes from the Event Timing API, which ends at the paint. It has 8 ms steps and only
  reports events of 16 ms or more, which is why it gives a share over 16 ms rather than a median.

This does not cover the keyboard, the path through Windows or the delay of the monitor, which add
the same amount in any app. Synthetic input also skips the hardware message loop, so the feel on a
long text still needs a check by hand.

## After the design port

Results of 2026-11-05 with the screens from `design/`, on the same display and with the same targets,
now with Zen measured too. Times in milliseconds:

| Text, characters | Queue p50 / p99 / max | Handler p50 / p99 / max | To next frame p50 / p95 / max | To paint: over 16 ms, p95, max | Long tasks |
| ---------------- | --------------------- | ----------------------- | ----------------------------- | ------------------------------ | ---------- |
| 1,000            | 0.2 / 0.7 / 1.6       | 0.0 / 0.2 / 4.6         | 0.5 / 6.3 / 9.0               | 18%, 16, 24                    | 0          |
| 100,000          | 0.2 / 0.7 / 1.4       | 0.0 / 0.2 / 0.2         | 0.5 / 6.3 / 8.9               | 19%, 16, 24                    | 0          |
| 1,000,000        | 0.2 / 0.6 / 1.8       | 0.0 / 0.2 / 0.2         | 0.5 / 6.2 / 9.3               | 19%, 16, 24                    | 0          |
| Zen              | 0.2 / 0.4 / 3.2       | 0.3 / 0.6 / 0.9         | 0.7 / 6.1 / 8.7               | 15%, 16, 24                    | 0          |

The port first made paints later, though no target failed. With the mockup's 500 ms glide on the
progress hairline, 59% of paints on a text of 1,000 characters took over 16 ms, at a p95 of 24 ms and
a maximum of 48 ms. The share fell as the text grew, because the hairline moved less on a longer text.
Queue and handler did not change, so only a full run of the bench showed it. Turning the glide off
alone brought the old figures back, so the hairline now moves in steps with the timer that writes it.
The cost is a small visible step every half second. Anything that animates on the typing screen for
the whole session has to pass this bench first.

## After stage 3

Results of 2026-11-30, same display and targets, with the brain and the starting test in the app. The
Adaptive row types the texts the brain builds, about 700 characters each, so it takes several sessions
to reach 5000 presses, and the projector and the brain run after each one. Times in milliseconds:

| Text, characters | Queue p50 / p99 / max | Handler p50 / p99 / max | To next frame p50 / p95 / max | To paint: over 16 ms, p95, max | Long tasks |
| ---------------- | --------------------- | ----------------------- | ----------------------------- | ------------------------------ | ---------- |
| 1,000            | 0.2 / 0.8 / 2.2       | 0.1 / 0.2 / 4.6         | 0.5 / 6.4 / 8.9               | 20%, 16, 32                    | 0          |
| 100,000          | 0.2 / 0.8 / 4.1       | 0.0 / 0.2 / 0.5         | 0.5 / 6.4 / 8.8               | 21%, 16, 24                    | 0          |
| 1,000,000        | 0.2 / 0.7 / 1.3       | 0.0 / 0.2 / 0.3         | 0.5 / 6.4 / 8.7               | 20%, 16, 24                    | 0          |
| Zen              | 0.2 / 0.4 / 1.2       | 0.3 / 0.7 / 0.8         | 0.7 / 6.4 / 9.7               | 16%, 16, 24                    | 0          |
| Adaptive         | 0.2 / 0.8 / 2.7       | 0.1 / 0.2 / 2.6         | 0.5 / 6.3 / 9.0               | 18%, 16, 24                    | 0          |

Every target holds, and all 25,006 presses reached the journal.

**A long run of errors costs more.** A first version of the Adaptive run lost its place by one
character, so nearly every press after that was wrong. That case gave 84% of paints over 16 ms, a p95
of 32 ms to paint, and a queue p99 of 12–13 ms, against 0.8 ms when the presses are right. A
separate run on a plain text, shifted by one character, gave the same figures, so this is the cost of
errors and not of the mode. A trace shows a layout on every wrong press: the key the person typed
appears as a small label above the character (`.c.err::after`), a new box that needs layout, and the
browser then hit-tests a synthetic mouse move after that layout. Turning off hit testing on the text
(`pointer-events: none`) did not change the figures, so the layout and the paint are the cost.

It stays under one frame at 60 Hz, and a person who lost their place notices within a few keys, while
the bench kept going for thousands. So nothing changes now, but the case is known: a layout per wrong
press is the next thing to remove if the typing screen ever has to get faster.

## After stage 4

Results of 2026-12-02, same display and targets. Three rows are new, each on a text of 100,000
characters:

- **Rewards:** a reward appears in the band every 3 s, far more often than in real use. The bench
  checks that each one was drawn.
- **Ghost:** the marker of a ghost moves at about the speed of the typing, so it repaints on nearly
  every 100 ms tick.
- **Speed ladder:** the challenge with the most work, a ring of press times and a check on each tick.

Times in milliseconds:

| Text, characters | Queue p50 / p99 / max | Handler p50 / p99 / max | To next frame p50 / p95 / max | To paint: over 16 ms, p95, max | Long tasks |
| ---------------- | --------------------- | ----------------------- | ----------------------------- | ------------------------------ | ---------- |
| 1,000            | 0.2 / 0.8 / 2.0       | 0.0 / 0.2 / 4.3         | 0.5 / 6.3 / 8.8               | 20%, 16, 24                    | 0          |
| 100,000          | 0.2 / 0.8 / 3.6       | 0.0 / 0.2 / 0.3         | 0.5 / 6.4 / 8.7               | 20%, 16, 24                    | 0          |
| 1,000,000        | 0.2 / 0.6 / 2.4       | 0.0 / 0.2 / 0.4         | 0.5 / 6.3 / 9.0               | 20%, 16, 24                    | 0          |
| Zen              | 0.2 / 0.4 / 0.9       | 0.3 / 0.6 / 0.8         | 0.7 / 6.4 / 8.7               | 16%, 16, 24                    | 0          |
| Adaptive         | 0.2 / 0.8 / 2.1       | 0.0 / 0.2 / 2.9         | 0.5 / 6.4 / 8.7               | 19%, 16, 24                    | 0          |
| Rewards          | 0.2 / 0.7 / 3.9       | 0.0 / 0.2 / 0.4         | 3.4 / 6.8 / 8.4               | 29%, 16, 24                    | 0          |
| Ghost            | 0.2 / 3.3 / 5.7       | 0.0 / 0.2 / 0.4         | 0.5 / 6.7 / 9.7               | 26%, 16, 24                    | 0          |
| Speed ladder     | 0.2 / 0.8 / 1.3       | 0.0 / 0.2 / 0.3         | 0.5 / 6.3 / 8.8               | 20%, 16, 24                    | 0          |

Every target holds, and all 40,012 presses reached the journal.

The older rows did not move. The two effects that paint on their own have a small price:

- **Rewards:** the median wait for the next frame is 3.4 ms instead of 0.5, and 29% of paints take over
  16 ms instead of 20%. The p95 and the maximum to paint stay the same.
- **Ghost:** 26% of paints take over 16 ms, and the queue p99 is 3.3 ms, close to the limit of 4. So nothing more should be added to
  the tick of a ghost race without running this bench again.

## After Paper & Airbrush

Results of 2026-12-22, same display and targets. The typing screen moved to Piazzolla, a figure behind
the bar, drawn in one frame, and a step that hides the line that has just left the window (ADR-0021).
The version before the redesign ran first, on the same day and the same computer, so the two tables
differ only in the redesign. Code is measured here for the first time.

Before the redesign, times in milliseconds:

| Text, characters | Queue p50 / p99 / max | Handler p50 / p99 / max | To next frame p50 / p95 / max | To paint: over 16 ms, p95, max | Long tasks |
| ---------------- | --------------------- | ----------------------- | ----------------------------- | ------------------------------ | ---------- |
| 1,000            | 0.2 / 0.8 / 1.3       | 0.1 / 0.2 / 4.1         | 0.5 / 6.4 / 9.0               | 19%, 16, 24                    | 0          |
| 100,000          | 0.2 / 0.8 / 2.9       | 0.0 / 0.2 / 0.8         | 0.5 / 6.3 / 9.0               | 20%, 16, 24                    | 0          |
| 1,000,000        | 0.2 / 0.7 / 14.9      | 0.0 / 0.2 / 0.3         | 0.5 / 6.2 / 15.1              | 19%, 16, 24                    | 0          |
| Zen              | 0.2 / 0.4 / 2.0       | 0.3 / 0.6 / 2.1         | 0.8 / 6.4 / 9.2               | 16%, 16, 24                    | 0          |
| Adaptive         | 0.2 / 0.8 / 1.5       | 0.0 / 0.2 / 3.3         | 0.5 / 6.3 / 9.2               | 20%, 16, 24                    | 0          |
| Code             | 0.2 / 0.8 / 1.2       | 0.0 / 0.2 / 4.8         | 0.5 / 6.2 / 8.8               | 18%, 16, 24                    | 0          |
| Rewards          | 0.2 / 0.6 / 1.8       | 0.0 / 0.2 / 0.2         | 3.3 / 6.8 / 8.5               | 27%, 16, 24                    | 0          |
| Ghost            | 0.2 / 3.0 / 3.9       | 0.0 / 0.2 / 0.3         | 0.6 / 6.6 / 10.4              | 26%, 16, 24                    | 0          |
| Speed ladder     | 0.2 / 0.8 / 1.6       | 0.0 / 0.2 / 0.3         | 0.5 / 6.3 / 8.7               | 20%, 16, 24                    | 0          |

After it:

| Text, characters | Queue p50 / p99 / max | Handler p50 / p99 / max | To next frame p50 / p95 / max | To paint: over 16 ms, p95, max | Long tasks |
| ---------------- | --------------------- | ----------------------- | ----------------------------- | ------------------------------ | ---------- |
| 1,000            | 0.2 / 0.7 / 1.3       | 0.0 / 0.2 / 4.4         | 0.5 / 6.2 / 8.7               | 18%, 16, 24                    | 0          |
| 100,000          | 0.2 / 0.7 / 2.7       | 0.0 / 0.2 / 0.4         | 0.5 / 6.3 / 8.6               | 19%, 16, 24                    | 0          |
| 1,000,000        | 0.2 / 0.6 / 2.5       | 0.0 / 0.2 / 0.4         | 0.5 / 6.2 / 9.2               | 19%, 16, 24                    | 0          |
| Zen              | 0.2 / 0.4 / 0.8       | 0.3 / 0.6 / 2.7         | 0.8 / 6.2 / 9.2               | 16%, 16, 24                    | 0          |
| Adaptive         | 0.2 / 0.8 / 1.9       | 0.0 / 0.2 / 2.6         | 0.5 / 6.4 / 8.6               | 18%, 16, 24                    | 0          |
| Code             | 0.3 / 0.9 / 1.4       | 0.0 / 0.2 / 2.6         | 0.6 / 6.2 / 8.9               | 18%, 16, 24                    | 0          |
| Rewards          | 0.2 / 0.6 / 3.4       | 0.0 / 0.2 / 0.3         | 3.3 / 6.8 / 8.3               | 28%, 16, 24                    | 0          |
| Ghost            | 0.3 / 1.6 / 2.4       | 0.0 / 0.2 / 0.3         | 0.6 / 6.6 / 9.5               | 22%, 16, 40                    | 0          |
| Speed ladder     | 0.2 / 0.8 / 1.3       | 0.0 / 0.2 / 0.3         | 0.5 / 6.2 / 8.8               | 19%, 16, 24                    | 0          |

Every target holds, and all 45,012 presses of each run reached the journal. A press costs the same as
before: the figure, the new font and the hidden line do not show in any percentile. The queue p99 of a
ghost race fell from 3.0 to 1.6 ms, but one run of each does not say why, so the warning about its tick
stands. A maximum is a single press out of 5000 and moves between runs, as the 14.9 ms of the old
version and the 40 ms to paint of the new one show.
