# ADR-0019: Design direction Paper & Airbrush

- Status: accepted. ADR-0021 covers the figure in the app. ADR-0022 replaces the decision to keep the relief
- Date: 2026-12-15

## Context

The mockups in `design/screens/` follow the direction "Relief": quiet paper, one warm accent, and the
skill map, weak keys drawn as hills on a contour map. The user found the design system Paper & Airbrush
(cream paper with grain, one airbrushed WebGL figure per screen, ink rules, pill buttons, a marker for
the words to read first, Piazzolla and Golos Text) and asked to redesign every mockup in it.

The system was made for a Telegram web app that teaches English. Three things in it clash with
Keymind's rules:

1. **The figure never rests.** `mountPaper` draws 30 frames a second while the screen is idle and
   follows the pointer. The typing screen must carry no steady work (ADR-0004): a smooth progress line
   already doubled the share of slow frames, from 19% to 59%.
2. **The app imports `design/tokens.css` directly.** New values under the old file would restyle the
   running app at once, half done, while its layouts and fonts stay those of Relief.
3. **The skill map.** The relief is Relief's main idea and it carries data. The system has its own
   background, the figure, and the two compete on one screen.

## Options

**The figure on the typing screen.**

- Live, as on every other screen. Fails ADR-0004.
- No figure while typing. Safe, but the typing screen, the one seen most, would be the only one out
  of the system.
- **Still:** the shader draws one frame, and again only on a resize or a theme change. No
  `requestAnimationFrame` loop, no pointer listener.

**Where the new tokens live.**

- Replace the values of `design/tokens.css`. The app changes colour before anyone ports it.
- **A new folder, `design/paper/`, with the same role names.** The old tokens stay until the app is
  ported, and the port is a change of values, not of names.

**The relief.**

- Drop it for the heat keyboard and the figures. The skill map goes.
- Keep it as the background of Home. Two backgrounds on one screen.
- **Keep it as a data graphic** where it shows data (Home with statistics, Statistics, the starting
  test), drawn in ink on paper. The figure is the only background.

## Decision

- The direction for every mockup is Paper & Airbrush. Its files are in `design/paper/`, built by
  `node design/paper/_build/build.mjs`.
- `design/paper/tokens.css` keeps the role names of `design/tokens.css` and adds what the system
  brings: the paints of the figure, the marker tones, `ok` and `bad`, the ink stroke and the display
  weights.
- The figure is drawn by the system's own script, kept unchanged in
  `design/paper/screens/assets/paper-airbrush.js`, through `figure.js`. A canvas with `data-still`
  draws once. Every typing screen uses `data-still`.
- The relief stays where it carries data, redrawn in ink.
- The typing text is set in Piazzolla, as in the reference canvas: proportional, weight 500, with its
  line breaks measured once, and no state changes a glyph's width. (Part 2 had kept it in Golos Text;
  the canvas layouts replace that.) Live figures on the typing screen use Golos Text with tabular
  figures, so their width does not change twice a second.
- Typing screens open without the on-screen keyboard. It stays a switchable variant for stage 12.
- Screens follow the reference canvas: text sits on the paper with no cards, one big idea on the left,
  rows under ink rules on the right, and the rest of a screen in bands below. Home keeps everything
  SPEC puts on it; the relief map, level, streak, goals, quests and the event move below the fold.
- The layout reserves a box for the figure (`data-figure-slot`), and `figure.js` draws inside it. Fixed
  coordinates put the figure under the text at some window sizes; a box in the layout cannot.
- Nothing on the typing screen moves on its own. The text no longer glides to the next line, and the
  figure tick is gone.
- Symbols are typed in the code font, where a bracket, a quote and a backtick are easy to tell apart.
  Words, Texts and Zen keep Piazzolla.
- The rule of a challenge stands in the message slot under the text. A whole sentence does not fit the
  bar at 1100 px, and it has to stay readable while typing.
- The setup rail has only modes. A ghost race starts from a summary or from Challenges, as in the app
  (ADR-0014), so "Ghost" is not on it.
- A summary opens with one result: that of a challenge, the margin of a race, or the gain on the focus
  of an Adaptive or a Symbols session. The gain is huge only when there is one. Otherwise the speed
  opens the summary, and a slower focus is a row among the targets: a bad day is told, not shouted.
  While the projector still counts the result, the heading says only that the session ended, so a
  huge figure is never swapped for another one.
- Statistics opens with the latest day of its trends, in the period and of the kind (text, or code and
  symbols) the trends show. Records and Recent sessions are rows. A trend with one value is written
  and not drawn, because a line needs two.
- The transitions in focus are outlined in the matrix, and the longest streak is a record: what
  ADR-0009 left out for want of data. The rules keep the length of the streak and not its days, so its
  row says "Now" or "Of all time" and opens no session.
- The Brain opens with the key in focus. The open letters are tiles, and the words under a letter say
  what its marker says, so colour is never alone.
- Each tab of Progress opens with its own number: the achievements earned, or the days of the streak
  with the flame. Without one (nothing earned, streaks off, not read yet) it opens with its name.
  While today does not count for the streak, a meter says how much of the five minutes is done.
- The meter of an achievement says "Best run" only for a challenge. The core tells a session and a
  challenge apart by their units (`speed` and `wpm`, `accuracy` and `percent`), because the page
  cannot know which of the two a number in WPM came from.
- Settings keeps the paper bare and shows only the sections of the stages that are done. "Edit goals"
  and "Open data settings" open it at their section. In the clean mode the rows under Gamification are
  disabled, since they change nothing there.
- The primary button is filled with ink, as in the system. The accent, amber, marks what is "now":
  the current character, the next key and the current selection.

## Consequences

- The app does not change until it is ported. `design/tokens.css` and `design/screens/` stay as they
  are, and are removed once the app uses `design/paper/`.
- Piazzolla joins the bundled fonts: one variable woff2 of 32 KB, SIL OFL 1.1. The app will need
  `@fontsource-variable/piazzolla` when it is ported; the mockups carry a copy of the file.
- WebGL is needed for the figure. Without it the script paints a soft gradient in the same place, so
  the app stays usable.
- A still figure costs one shader frame at start and on a resize. The latency bench (ADR-0004) has to
  run again on the typing screen once the app draws it.
- Part 1 of the redesign changes the stylesheet only, so every Relief screen already wears the new
  look. Part 2 redraws the layouts group by group, and they then move to those of the canvas.
- The typing font changes from Golos Text to Piazzolla, so the latency bench and the line measuring
  have to run with Piazzolla when the app takes it.
