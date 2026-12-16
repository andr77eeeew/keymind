# Design: Paper & Airbrush

The direction every mockup moves to (ADR-0019). It replaces "Relief", described in `../README.md`,
whose rules on data states, sessions, messages and summaries still hold unless this file says
otherwise. The look comes from the design system Paper & Airbrush: cream paper with grain, one
airbrushed figure per screen, ink rules 1.5px, pill buttons with an ink fill, a marker behind the
words to read first, Piazzolla for headings and figures, Golos Text for everything else.

Open `screens/index.html` through a local web server: the figure script and the fonts are separate
files, which a browser does not load from `file://`. Any static server on `design/` works, for
example `python -m http.server 4180 -d design`, then `http://localhost:4180/paper/screens/`.

| Path                        | What it is                                                                     |
| --------------------------- | ------------------------------------------------------------------------------ |
| `screens/`                  | All mockups, `index.html` is the gallery, `components.html` the state matrix   |
| `tokens.css`, `tokens.json` | Colours, paints, fonts, spacing, radii and motion for both themes, generated   |
| `_build/`                   | Generators: the tokens, the component sheet, the gallery                       |
| `screens/assets/`           | `screens.css` and `figure.js` by hand, `paper-airbrush.js` vendored, the fonts |

Regenerate with `node design/paper/_build/build.mjs`. It checks 96 contrast pairs and exits with an
error if one fails.

## Where the redesign stands

1. **Part 1, done:** tokens, fonts, the figure, the stylesheet and the components. The stylesheet
   keeps the class names of Relief, so `_build/build.mjs` writes every Relief screen with it, and each
   one already wears the new look. The layouts are still Relief's.
2. **Part 2, done:** every group of screens has its own generator in `_build/`: typing, the
   session, data, progress and settings. `../_build/lib.mjs` still provides the shared markup
   (keyboard, relief, tables), which `_build/lib.mjs` extends.
3. **Part 3:** the screens Relief never drew (see the redesign notes).
4. **Part 4:** events, once their open questions are answered.

The app keeps importing `../tokens.css` until it is ported. The role names here are the same, so the
port changes values, adds the new roles and swaps the stylesheet.

## Principles

The seven principles of Relief stand, with these changes:

- **The paper carries one figure.** It sits behind the content, at the top, and its paint says what the
  screen is about. Text sits low, as in the system, where the figure leaves room.
- **The marker says what to read first.** It is never the only signal: the words say the same.
- **Ink is the primary action.** One filled pill per screen, and the chosen option of a segmented
  control or a rail is ink too. Amber marks what is happening now: the current character and the
  next key.
- **Errors are calm.** A heavier ink edge and a "!" with a message, never red. Coral and the
  `bad` role are for data about errors, such as "too many errors" on a letter, and come with words.

## Canvas layouts

The screens move to the layouts of the reference canvas, group by group, starting with Home and the
typing screen.

- **Home:** the key the next session works on, set huge on the left, with Start session under it;
  Other sessions and Recent sessions as rows on the right; the amber sphere above the gap between
  them. The relief map, level, streak, goals, quests and the event follow in bands below the fold.
  The rows and bands are `.lines`, `.line` and `.cv-band` in `screens.css`.
- **Typing:** the text is Piazzolla 500, and the screen opens without the on-screen keyboard; the
  Mockup control brings it back as the stage 12 variant.

## Typing screens

Every typing screen, with or without the keyboard, and the starting test. The frame is Relief's, with
these changes:

- **A still figure in the top right corner,** an amber sphere (a glow above the text in Zen). It is
  drawn once and again only on a resize or a theme change. The figures of the session sit on a solid
  glass pill, so they stay readable over the paint. Video has no figure: the player is the picture,
  and its sample frame is a still figure too.
- **The mode is a heading** in Piazzolla; the figures stay in Golos Text with tabular digits.
- **The progress line has five segments,** like the story bar of the system: each is a fifth of the
  words, the text or the time. The fill moves in half-second steps.
- **Without the keyboard the text is larger,** 30 to 40 px with the window width, in the same
  column.
- **No contour ground under the keyboard.** The relief stays where it shows data.
- **Nothing moves on its own.** The wave across the keyboard band is gone; a reward appears and
  leaves in one step, with no fade; keys do not ease.
- **Code wraps** long lines instead of scrolling sideways (note 8), and a window under 800 px high
  shows eight lines of code above the keyboard instead of ten.
- **The smallest window** keeps the mode and the figures in the bar; the hints, such as "Esc to pause"
  and the code settings, give way.

The keyboard does not fit a 720 × 480 window. It arrives with stage 12, which needs its own small-window
layout; the screens without the keyboard are the ones the app has now.

## Session screens

Setup, the summaries of Words, Texts and Zen, saved summaries and onboarding. The adaptive summary
moves with the data group, the tray with progress.

- **Each screen has a live figure in its top right corner:** amber for what comes next (setup, the
  theme and layout steps), teal for a result (summaries, the starting relief). It sits clear of the
  text at every window size: a figure never carries text on its paint, because light ink on a bright
  paint fails contrast in the dark theme.
- **The menu bar is clear while the page is at its top,** so the figure shows through it. Once the
  page scrolls, the bar fills with paper over the first 48 px; the scroll position drives it, so
  nothing runs while the page is still.
- **The next step is a big pill:** the primary action and Change setup at 56 px, Back to home a
  link.

## Data screens

Home in its three stages, the adaptive summary, Statistics and the Brain.

- **The figure follows the section:** amber on Home, blue on Statistics, lilac on the Brain, teal on
  the adaptive summary. `shell()` picks it from the menu item, so a new screen in a section gets it
  without asking.
- **Level and streak sit on a glass pill,** like the figures of a typing session, because the figure
  is behind them.
- **The relief stays where it shows data:** the map on Home and the heat keyboard on Statistics are
  drawn in ink, with no figure under them.
- Start session on Home and Next session on the summary are big pills; Back to home is a link.

## Progress, settings and the tray

- **Progress has the lilac figure,** like the Brain: quests, achievements, events and challenges are
  the special part of the app.
- **Settings keeps the paper bare.** A screen of controls has nothing to illustrate; the tray page,
  which lives under Settings, has none either.
- The reminder notifications shrink to the window, so the tray page fits 720 px.
- The content waits for part 3 and part 4: the quests from the brain on code (stage 8), the rhythm
  quest that is not planned, the accuracy goal, Auto-close brackets and the event texts.

## The figure

`figure.js` mounts the system's script on `<canvas class="paper" data-figure="sphere" data-paint="amber">`
inside a parent with `class="has-paper"` (or `.shell`, `.app`, `.ob`, which isolate on their own).

| Attribute    | Meaning                                                                           |
| ------------ | --------------------------------------------------------------------------------- |
| `data-figure`| dunes, sphere, ribbons, fan, rings, curtains, petals, stripes, glow, halo         |
| `data-paint` | amber, blue, lilac, coral, teal                                                   |
| `data-x`     | Centre as a fraction of the width                                                 |
| `data-y`     | Centre in pixels from the top                                                     |
| `data-size`  | Size in pixels at 1100 px wide; narrower windows draw it smaller, down to 60%                                                                    |
| `data-sky`   | Minute of the day: the sun, dusk or moon of that hour, in place of a shape        |
| `data-still` | Draw once, again only on a resize or a theme change. Every typing screen uses it |

The live figure redraws 30 times a second and leans toward the pointer, which the typing screen cannot
afford (ADR-0004). A still figure is one shader frame. Without WebGL the script paints a soft gradient.

| Paint | Means                                    | Where                           |
| ----- | ---------------------------------------- | ------------------------------- |
| amber | Now: the session, the key in focus       | Home, typing                    |
| teal  | A result                                 | Summaries                       |
| lilac | What the brain picked, something special | Brain, quests and achievements  |
| blue  | History                                  | Statistics                      |
| coral | A warning about data                     | Rare: never for an app error    |

## Tokens

The role names of `../tokens.css`, with these additions:

| Group     | Names                                                                                     |
| --------- | ----------------------------------------------------------------------------------------- |
| Paints    | `--paint-amber`, `-blue`, `-lilac`, `-coral`, `-teal`, each with `-light`; both themes    |
| Marker    | `--color-mark-amber`, `-blue`, `-lilac`, `-coral`, `-teal`, `-ok`, `-bad`                 |
| Meaning   | `--color-ok`, `-ok-soft`, `-bad`, `-bad-soft`, `-glass`, `-caret-mark`, `-shadow`         |
| Type      | `--font-display` is Piazzolla; `--text-5xl`, `--text-hero`; `--weight-strong`, `-heavy`   |
| Shape     | `--radius-bar`, `-card`; `--control-lg`; `--stroke-hair`, `--stroke-ink`                  |

Chart colours, blue and orange, keep an OKLab distance of at least 21 under protanopia, deuteranopia
and tritanopia in both themes. Heat is amber from light to dark, and the number stays on each key.

## Typed text

The shapes of Relief, redrawn. No state changes the width or height of a character, so the stored
line breaks stay right (redesign note 1); the bold weight Relief gave to unseen symbols is gone for
the same reason.

| State    | Shape                                                                  |
| -------- | ---------------------------------------------------------------------- |
| Upcoming | Muted ink                                                              |
| Target   | Lilac underline, 3px                                                   |
| Current  | Amber block with a 3px ink mark under it                               |
| Done     | Full ink                                                               |
| Error    | Coral block, a 4px ink mark under it, the typed key in an ink pill above |
| Fixed    | Dotted underline                                                       |
| Skipped  | Struck through                                                         |

## Fonts

Golos Text 400 to 700 and JetBrains Mono 400 and 500, the files the app bundles, and Piazzolla as one
variable file. All SIL OFL 1.1, recorded in `content/LICENSES.md`.
