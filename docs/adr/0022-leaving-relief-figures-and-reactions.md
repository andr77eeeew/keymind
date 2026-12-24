# ADR-0022: Leaving Relief, figures and reactions

- Status: accepted; the painted keyboard, petals, message rows, the icon, the figures per screen and the
  reactions and the typing figure are done; the latency bench of its steps is still to run
- Date: 2026-12-24
- Replaces the decision of ADR-0019 to keep the relief as a data graphic

## Context

After the port to Paper & Airbrush an audit found three things:

1. **Relief was still visible.** The contour map on Home and after the starting test, achievement tiers
   drawn as contour rings, messages in filled cards, words about hills and ground, and the app icon.
2. **The screens look alike.** Only three of the ten figures of the design system are in the app, and
   most screens show a sphere.
3. **The look does not say what the app is doing.** An import, a rebuild and an error change nothing but
   one line of text.

A prototype, `design/paper/screens/figure-lab.html`, showed answers to all three. The user liked all of it
and left the open choices to the implementation. They are recorded here.

## Options

**How Home shows the weak keys.**

- Keep the contour map in ink. Two visual languages on one screen, and a hill says less than a number.
- The heat keyboard of Statistics. Readable, but then Home repeats a screen that is one click away.
- **A keyboard with sprayed paint under the weak keys, and the number on every key.** The paint is the
  language of the figure, and the number carries the data.

**How the paint is drawn.**

- Gradients in CSS. Smooth, so they look foreign beside a grainy figure.
- A second WebGL canvas. The same grain, but one more context for a picture that never moves.
- **One frame of the shared shader, copied to an ordinary canvas.** The same grain and no second context.
  The price: the figure's canvas is resized and drawn again after each copy, which happens on a new
  measure, size or theme, never while the page is still.

**How a tier is counted.** Rings of a contour map, stars, or **petals**: one to four, countable at 26 px,
and Petals is a figure of the system.

**How a message looks.** A filled card, or **a row under an ink rule**, like every other row.

## Decision

**What replaces Relief** (done with this ADR)

- `SprayKeys.vue` draws the keyboard on Home and on the result of the starting test. Paint starts at step 3
  of the heat scale (ADR-0009) and gets denser up to step 5, for speed or for errors. Below ten sessions
  it is thinner, and a line says it will shift. The paint is amber: "now", what the next session works on.
- Without WebGL the paint is a smooth gradient. In high contrast a line under the key replaces it. A
  screen reader hears the five weakest keys.
- A tier is one to four petals in `TierMark.vue`, and the word stands beside it.
- A message or an empty state is a row: the words on the left, the action on the right. An error has a
  heavier rule and a "!". The pause stays a sheet, because it lies over the text.
- The app icon is the current character of the typing screen, an amber key on its ink mark over amber
  spray. At 32 px and below the spray is left out.
- The mockups follow, and the Relief mockups, tokens and builders are deleted. Git keeps them.

**Figures per screen** (done)

| Where                            | Figure                  | Paint               |
| -------------------------------- | ----------------------- | ------------------- |
| Home                             | sphere                  | amber               |
| Adaptive, Brain                  | halo                    | lilac               |
| Words                            | ribbons                 | amber               |
| Texts                            | fan of sheets           | blue                |
| Code                             | stripes                 | coral               |
| Symbols                          | petals                  | lilac               |
| Zen                              | glow                    | amber               |
| Statistics                       | dunes                   | blue                |
| Summaries                        | rings                   | teal                |
| Achievements, Quests, Challenges | petals, sphere, stripes | lilac, coral, coral |
| Settings                         | none, the paper is bare |                     |

- **`src/figure/scenes.ts` holds this table** and nothing else, so a new screen or mode is one line there.
- **One figure flows into the next** in 1.1 s when the screen or the mode changes. Session setup shows the
  chosen mode. On Home and in setup a row under the pointer or the focus shows its own mode.
- **A flow is never cut short.** A figure asked for in the middle of one waits, the flow runs three times
  faster, and only the last one asked for is kept (`flow.ts`). Starting over from the middle showed as a
  jump, and a pointer that crosses the rows of Home asks for five figures in a second.
- **Paint ends inside the slot of the layout,** in a sprayed edge, so ribbons, stripes and dunes, which fill
  an area, never reach the text. A window without room for a slot has bare paper. The typing screen has
  no slot and keeps its corner.
- With power saving or reduced motion the next figure is simply there, in one frame.
- **The dots of bare paper have the colour of a rule,** not of the paint. So the tile below the canvas is
  the same on every screen and does not change during a flow.

**Reactions**, under a policy **Reactions**, on by default (`src/figure/mood.ts`, `src/stores/reactions.ts`)

- An import is a fan that gains a sheet for each file, a rebuild is spreading rings, and a reward or Start
  sends a ripple. With several at once the order is error, import, rebuild, the screen's own figure.
- **An error of the app may be coral.** Until now coral was only for errors in the data. The rule that stays
  is the one that matters: words and shape carry the meaning, and the colour only repeats it.
- No percentage for an import. The core does not report one, and an invented bar would lie. One file is the
  whole fan of the Texts mode. Of several files, the sheet of the one being read hangs over the others and
  lands when the file is in.
- **The header says every one of them in words,** also with the policy off: "Importing Walden, 1 of 3",
  "Walden added", "Rebuilding statistics". A line about files leads to the library. Good news leaves after six
  seconds on a screen, a file that was not added stays until the line is opened or its row is dismissed.
  In a narrow window the line takes the place of the level and the streak.
- **A figure stays for at least 2.2 seconds,** because most imports and rebuilds are over before the first
  sheet has landed. The words change at once. A rebuild that the core starts on its own shows only after half
  a second.
- Settings keeps its bare paper, the typing screen gets nothing at all (ADR-0004), and the starting steps
  show only errors, because they have no header to say the rest.
- A button pressed with a key ripples like one under the pointer. After Start there is little time to see
  it, and Start does not wait for it.
- **Files can be dropped on any screen that has the header.** The page takes them as an HTML5 drop, so it
  still sees no paths. For that the window has `dragDropEnabled: false`: otherwise Tauri takes the drop in
  WebView2 for itself and gives out paths. The other side is that the page has to refuse the drops it does not
  want, or WebView2 would open the file in place of the app.

**The typing figure** (`src/figure/typing.ts`)

- **Typing figure** is "By mode" or one of ten shapes, and **Typing colour** is "By figure" or one of five
  paints. Curtains are the tenth shape: they stand for no screen and are only there to choose. Settings shows
  each choice as a small print, drawn by the same shader and copied, like the paint under the keyboard.
- **It changes in single frames:** at each fifth of the text or the time, on a pause and at the end. Each
  fifth adds paint and turns the light, and a fan gains a sheet. A pause leaves 40% of the paint. Between
  the steps nothing is drawn. The live timer finds the step twice a second, never a press, and calls the
  canvas directly, so Vue does not render the screen for it.
- Paint that a text has earned stays when Backspace crosses a fifth. A restart begins with little paint again.
- With Reactions off the figure is whole and never changes. Zen has no end, so it has no steps either.
- **The paint ends where the text begins.** Until now the corner was only numbers, and shapes without an
  outline would run over a long snippet of code in a low window. Now the layout is asked for the top of the
  text. The cost is one more box to read in each of these few frames.
- In Zen the old lines go up under the figure while they fade out. A shape chosen for Zen is therefore drawn
  with 40% of its paint; its own glow is soft anyway.
- **If the latency bench shows that the steps miss the targets of ADR-0004, the steps go and the choice
  stays.** The bench has a run for it, with a step every half second, where a real text has five in all.

The light under the pointer stays as it is, held by a test to 12:1 for ink and 4.5:1 for muted text
(ADR-0021).

## Consequences

- Home and Statistics show the same steps of one scale, so a key cannot be weak on one and fine on the
  other. The old map had a scale of its own.
- The keyboard needs the width of the page. At 720 px its names of modifier keys are small, and the measured
  keys keep 11 px numbers.
- Paint shows only the weakest 24 keys, the number of spots the shader takes. More would be one blot.
- The achievement "Flat map" is now "No weak keys". Its id stays, so an earned one is kept.
- A frame costs less than before, because the shader works out no paint outside the slot. On the graphics
  card of the development laptop (RTX 4050, 1650 by 1080 pixels) it is 0.2 to 0.25 ms instead of 0.4, and
  0.4 to 0.5 ms during a flow, when there are two figures. No integrated card was at hand to measure.
- The mockups keep one shape per section. The figure lab shows the figures of this table.
- The policies Reactions, Typing figure and Typing colour are in the settings table of SPEC. An older
  version of the app skips a choice it does not know, like any setting.
