# Design: Paper & Airbrush

The look of Keymind (ADR-0019, ADR-0022). The rules on behaviour, such as data states, messages and
summaries, are in `../README.md`. The look comes from the design system Paper & Airbrush: cream paper with
grain, one airbrushed figure per screen, ink rules 1.5px, pill buttons with an ink fill, a marker behind the
words to read first, Piazzolla for headings and figures, Golos Text for everything else.

Open `screens/index.html` through a local web server: the figure script and the fonts are separate
files, which a browser does not load from `file://`. Any static server on `design/` works, for
example `python -m http.server 4180 -d design`, then `http://localhost:4180/paper/screens/`.

| Path                        | What it is                                                                     |
| --------------------------- | ------------------------------------------------------------------------------ |
| `screens/`                  | All mockups, `index.html` is the gallery, `components.html` the state matrix   |
| `tokens.css`, `tokens.json` | Colours, paints, fonts, spacing, radii and motion for both themes, generated   |
| `screens/figure-lab.html`   | A page to try and choose the figures, see "Figure lab"; opens from the file system |
| `_build/`                   | Generators: the tokens, the component sheet, the gallery, `figure-lab/`        |
| `screens/assets/`           | `screens.css` and `figure.js` by hand, `paper-airbrush.js` vendored, the fonts |

Regenerate with `node design/paper/_build/build.mjs`. It checks 96 contrast pairs and exits with an
error if one fails.

Each group of screens has its own generator in `_build/`: typing, session, data, practice, progress and
settings. `base.mjs` has the markup they share, and `lib.mjs` adds the layouts. The app imports `tokens.css`,
and `src/styles/paper.css` has the parts of `screens.css` it uses. Findings of the last audit are in `AUDIT.md`.

## Principles

The seven principles of `../README.md`, and:

- **The paper carries one figure.** It sits behind the content, at the top, and its paint says what the
  screen is about. Text sits low, as in the system, where the figure leaves room.
- **The marker says what to read first.** It is never the only signal: the words say the same.
- **Ink is the primary action.** One filled pill per screen, and the chosen option of a segmented
  control is ink too. Amber marks what is happening now: the current character, the next key and the
  mode open in setup.
- **High contrast in Windows keeps the meaning.** A `forced-colors` block redraws what a fill said:
  the cursor, errors, meters, switches and the chosen option. The figure goes.
- **Errors are calm.** A row under a heavier ink rule, with a "!" and words that say what is safe. The words
  and the shape carry the meaning. Coral may say it too: the figure turns coral while a screen shows an
  error (ADR-0022). The `bad` role is for data about errors, such as "too many errors" on a letter.
- **A message is a row,** like the rows around it: the words on the left, what to do on the right, an ink
  rule above. A filled card is only for a sheet that lies over the page, such as the pause.

## Canvas layouts

Every screen outside typing follows the reference canvas. Text sits on the paper with no cards, and a
screen is built from five pieces, which `_build/lib.mjs` writes and `screens.css` styles:

| Piece               | Helper            | What it is                                                             |
| ------------------- | ----------------- | ---------------------------------------------------------------------- |
| Opening, two columns | `hero()`         | One big idea with its action on the left, rows on the right            |
| Opening, one column | `head()`          | The same idea for a screen that goes straight on to its data           |
| Big idea            | `huge()`, `display()` | A letter or a figure set huge, or a few words. One per screen      |
| Rows                | `lines()`, `line()` | A name in Piazzolla, a quiet line, then a figure or Start on the right |
| Tiles               | `tiles()`         | Two to four figures under one ink rule                                 |

`part()` puts a small label over a group, and `band()` starts a wide section with a large title.

- **The figure has a slot.** An opening keeps an empty box for it, `[data-figure-slot]`, and
  `figure.js` draws the figure inside. The layout keeps it off the text at every window size, so no
  screen places its figure by hand. In a narrow window the slot moves to the top right corner.
- **The action stays above the fold,** from 720 × 480 up. Rows and bands go below it.
- **One-sided lines are borders or backgrounds,** never inset shadows: those leave a hairline down the
  side at 125% Windows scaling.
- **A long book title** in the big idea is cut after three lines, two in a short window; the full title
  is in the tooltip.

## Typing screens

Every typing screen, with or without the keyboard, and the starting test. What sets it apart:

- **The text is Piazzolla 500,** and the screen opens without the on-screen keyboard; the Mockup
  control brings it back as the stage 12 variant.
- **A still figure in the top right corner,** an amber sphere in the mockups (a glow above the text in Zen).
  In the app it follows the mode or the choice in Settings and gains paint with each fifth (ADR-0022). It is
  drawn once and again only on a resize or a theme change. The figures of the session sit on a solid
  glass pill, so they stay readable over the paint. Video has no figure: the player is the picture,
  and its sample frame is a still figure too.
- **The mode is a heading** in Piazzolla; the figures stay in Golos Text with tabular digits.
- **The progress line has five segments,** like the story bar of the system: each is a fifth of the
  words, the text or the time. The fill moves in half-second steps.
- **Without the keyboard the text is larger,** 30 to 40 px with the window width, in the same
  column.
- **Nothing moves on its own.** The wave across the keyboard band is gone; a reward appears and
  leaves in one step, with no fade; keys do not ease.
- **Code wraps** long lines instead of scrolling sideways (note 8), and a window under 800 px high
  shows eight lines of code above the keyboard instead of ten.
- **The smallest window** keeps the mode and the figures in the bar; the hints, such as "Esc to pause"
  and the code settings, give way.

What is special to each mode:

- **Code:** a tab is an arrow four characters wide, a space of an indent is a dot. The name of the
  snippet gives way first, so the recovery figure is never cut; under 78 rem "Auto-indent" goes too.
- **Symbols:** the pieces are in the code font, where a bracket, a quote and a backtick are easy to
  tell apart. Before the first figure the bar says "— recovery after symbols", so nothing jumps.
- **A challenge** names itself in place of the mode, and its rule stands in the slot under the text,
  where a whole sentence fits. Blind mode has only the time; Speed ladder shows its target.
- **A ghost** is a 3px lilac mark under the character it has reached. It jumps from character to
  character, the cursor covers it, and it waits at the start until the first press.

The keyboard does not fit a 720 × 480 window. It arrives with stage 12, which needs its own small-window
layout; the screens without the keyboard are the ones the app has now.

## Session screens

Setup, the summaries of Words, Texts and Zen, saved summaries and onboarding.

- **Amber for what comes next** (setup, the theme and layout steps), **teal for a result** (summaries,
  the starting test). A figure never carries text on its paint, because light ink on a bright paint
  fails contrast in the dark theme.
- **A summary opens with its result,** set huge: the speed, or the time in Zen. The other figures are
  tiles beside it.
- **The modes in setup are rows of names,** with the marker on the open one. In a short window they
  step down in size, so all eight and Start fit at 720 × 480 without scrolling. A ghost race is not a
  mode: it starts from a summary or from Challenges (ADR-0014).
- **A folder with code is a link,** so its row shows the path and can say "Not found". What the journal
  keeps stands beside "Add a folder", before the choice is made.
- **Summaries of practice** (`summary-practice`) add XP, errors and goals in a band under the result,
  in that order. A challenge opens with its result and a race with its margin; "Try again" is the
  primary only after a challenge.
- **The layout step sizes its keyboard to the window,** so Continue stays in view.
- **The menu bar is clear while the page is at its top,** so the figure shows through it. Once the
  page scrolls, the bar fills with paper. In the app the fill fades out below the bar, because a straight
  edge cut the figure in two.
- **The next step is a big pill:** the primary action and Change setup at 56 px, Back to home a
  link.

## Data screens

Home in its three stages, the adaptive summary, Statistics and the Brain.

- **The figure follows the section:** amber on Home, blue on Statistics, lilac on the Brain, teal on
  the adaptive summary. `shell()` picks it from the menu item, so a new screen in a section gets it
  without asking. The Brain has the halo, every other section the sphere. The app goes further: each
  screen and mode has a figure of its own (ADR-0022), as the figure lab shows.
- **Home** opens with the key the next session works on. The five other modes, each with what it would
  repeat, and Recent sessions are the rows beside it; the painted
  keyboard, level, streak, goals, quests and the event follow in bands.
- **The adaptive summary** opens with the gain on the focus key, and the targets are its rows. XP,
  Errors, Goals and the tip follow in that order. The tip stands after every session, and in the app it
  counts the last 14 days, not the last five sessions (ADR-0025).
- **Statistics** opens with the latest day of the trends right below it. Records and Recent sessions
  are rows, not tables. Trends show text, or code and symbols, never both in one line. The symbols are a
  table, because four figures are compared down each column.
- **The Brain** opens with the key in focus and who chose it. The open letters are tiles: amber is
  slow, coral has too many errors, green is within the bar, and the words under each say the same.
- **A flame says whether today counts for the streak.** Full, coral with an ink edge, once today has its
  five minutes; an outline in muted ink until then. It stands by the number in the bar, on Home and on
  Quests, in summaries beside the goals, and as a reward when the day starts to count. The words beside
  it say the same, and a screen reader hears them too. A day that does not count yet is not in the
  number. The Mockup control "Streak today" or `?streak=open` switches it.
- **Level and streak sit on a glass pill,** like the figures of a typing session, because the figure
  is behind them.
- **Paint under the weak keys** (`sprayKeys()`): amber, and denser for a weaker key, on Home and after the
  starting test. Each key also shows its number, for speed or for errors, so nothing rests on the paint. With
  fewer than ten sessions the paint is thinner. In high contrast a line under the key replaces it. The app
  sprays it with the shader of the figure, the mockups lay a smooth gradient in the same places.
- **Every other key is heat** on Statistics, where the numbers are compared across the whole keyboard.

## Progress, settings and the tray

- **Progress has the lilac figure,** like the Brain: quests, achievements, events and challenges are
  the special part of the app.
- **Each tab has its own big idea:** 14 achievements, a streak of 23 days, the event itself, the name of
  the challenges. Quests, rewards, past events and challenges are rows.
- **A tier is counted in petals,** one for bronze up to four for platinum, in the lilac paint when earned and as
  an outline until then. The word stands beside it.
- **Settings keeps the paper bare.** A screen of controls has nothing to illustrate; the tray page,
  which lives under Settings, has none either.
- The reminder notifications shrink to the window, so the tray page fits 720 px.
- **Quests, achievements and challenges are the real ones** of `content/rules/`. The meter of a best
  result says "Best run" for a challenge and "Best speed" for a session, not "Best session".
- **Sync picks its folder in the dialog of Windows** and shows the path, where the mockup has a text field
  (ADR-0026). A path that is chosen exists.
  The address of a Git repository has a line of its own, because it is longer than other fields, and
  sync starts only when Connect has worked (ADR-0027).
- **Export and import name the texts and the risk.** The mockup speaks of journals and settings; the row
  also says that the ZIP is not encrypted and where it was saved, and import says how much it added
  (ADR-0028).
- **Goals are edited in Settings,** minutes a day and sessions a week. Quests link to them.
- **An event is a week** (ADR-0020): its tasks and what it gives stand side by side, then up to three
  events to come and three past. Without an event the tab opens with the next one. Only Symbol week
  comes from SPEC, the other names are samples. The real events are in `content/rules/events.toml`, and the
  app gives the tab the figure of the mode of the event.

## The figure

`figure.js` mounts the system's script on `<canvas class="paper" data-figure="sphere" data-paint="amber">`
inside a parent with `class="has-paper"` (or `.shell`, `.app`, `.ob`, which isolate on their own).

| Attribute    | Meaning                                                                           |
| ------------ | --------------------------------------------------------------------------------- |
| `data-figure`| dunes, sphere, ribbons, fan, rings, curtains, petals, stripes, glow, halo         |
| `data-paint` | amber, blue, lilac, coral, teal                                                   |
| `data-x`     | Centre as a fraction of the width                                                 |
| `data-y`     | Centre in pixels from the top                                                     |
| `data-size`  | Size in pixels at 1100 px wide; narrower windows draw it smaller, down to 60%     |
| `data-slot`  | Draw inside the visible `[data-figure-slot]`, `start` or `end`. The three above stay for a window with no slot in view |
| `data-sky`   | Minute of the day: the sun, dusk or moon of that hour, in place of a shape        |
| `data-still` | Draw once, again only on a resize or a theme change. Every typing screen uses it |

The live figure redraws 30 times a second and leans toward the pointer, which the typing screen cannot
afford (ADR-0004). A still figure is one shader frame. Without WebGL the script paints a soft gradient.

| Paint | Means                                    | Where                           |
| ----- | ---------------------------------------- | ------------------------------- |
| amber | Now: the session, the key in focus       | Home, typing                    |
| teal  | A result                                 | Summaries                       |
| lilac | What the brain picked, something special | Brain, Progress                 |
| blue  | History                                  | Statistics                      |
| coral | A warning about data                     | Rare: too many errors, an error of the app, and the streak flame |

## Figure lab

`screens/figure-lab.html` is the prototype ADR-0022 was decided on, not a screen of the app. It is one file with its
fonts and scripts inside, so a double click opens it without a server. Its sources are in
`_build/figure-lab/`, and the build puts them together.

- **Screens:** a figure and a paint for each screen and mode, and the flow from one to the next.
- **Events:** what the figure does on an import, a rebuild, an error, a reward and Start, always with words.
- **Typing:** the figure in single frames, one at each fifth of the text, with a count of the frames drawn.
- **Light:** its strength for each theme, with the contrast read from the drawn pixels.
- **After Relief** (the look before this one): the keyboard with sprayed paint, tiers as petals, messages as rows, three app icons.
- **Copy choices** gives all of it as text. What was chosen is in ADR-0022.

Its shader is that of the system with four additions: paint ends inside the room the layout keeps for the
figure, the light has a strength and a size in pixels, the fan has any number of sheets, and paint can lie
under single keys. The vendored script stays as it is.

## Tokens

Components use role names and never raw values. Beside the common ones (`--color-paper`, `-ink`, `-muted`,
`-rule`, `-accent`, `-focus`, the `--space-*` and `--text-*` scales):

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

No state changes the width or height of a character, so the stored line breaks stay right (redesign
note 1). Each state differs in shape as well as colour.

| State    | Shape                                                                  |
| -------- | ---------------------------------------------------------------------- |
| Upcoming | Muted ink                                                              |
| Target   | Lilac underline, 3px                                                   |
| Current  | Amber block with a 3px ink mark under it                               |
| Done     | Full ink                                                               |
| Error    | Coral block, a 4px ink mark under it, the typed key in an ink pill above |
| Fixed    | Dotted underline                                                       |
| Skipped  | Struck through                                                         |
| Ghost    | Lilac underline, 3px, on one character that moves                      |
| Tab      | An arrow to a stop, four characters wide                               |

## Fonts

Golos Text 400 to 700 and JetBrains Mono 400 and 500, the files the app bundles, and Piazzolla as one
variable file. All SIL OFL 1.1, recorded in `content/LICENSES.md`.
