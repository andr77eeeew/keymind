# ADR-0022: Leaving Relief, figures and reactions

- Status: accepted; the painted keyboard, petals, message rows and the icon are done, the figures per
  screen, the reactions and the typing figure follow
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

**Figures per screen** (next)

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

One scene flows into the next when the screen or the chosen mode changes. Paint ends inside the room the
layout keeps for the figure, so figures that fill an area never reach the text.

**Reactions** (after that), under a policy **Reactions**, on by default

- An import is a fan that gains a sheet for each file, a rebuild is spreading rings, and a reward or Start
  sends a ripple. With several at once the order is error, import, rebuild, the screen's own figure.
- **An error of the app may be coral.** Until now coral was only for errors in the data. The rule that stays
  is the one that matters: words and shape carry the meaning, and the colour only repeats it.
- No percentage for an import. The core does not report one, and an invented bar would lie.

**The typing figure** (last): "By mode" or a figure and a paint of the user's choice. It changes in single
frames, at each fifth of the text, on a pause and at the end, and each step adds paint and turns the light.
If the latency bench shows that the steps miss the targets of ADR-0004, the steps go and the choice stays.

The light under the pointer stays as it is, held by a test to 12:1 for ink and 4.5:1 for muted text
(ADR-0021).

## Consequences

- Home and Statistics show the same steps of one scale, so a key cannot be weak on one and fine on the
  other. The old map had a scale of its own.
- The keyboard needs the width of the page. At 720 px its names of modifier keys are small, and the measured
  keys keep 11 px numbers.
- Paint shows only the weakest 24 keys, the number of spots the shader takes. More would be one blot.
- The achievement "Flat map" is now "No weak keys". Its id stays, so an earned one is kept.
- Three more policies will join the settings table of SPEC: Reactions, Typing figure and Typing colour.
