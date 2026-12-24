# ADR-0021: The figure in the app

- Status: accepted; the shapes, the change between scenes and the corner are extended by ADR-0022
- Date: 2026-12-22

## Context

ADR-0019 gives every screen one airbrushed figure on grainy paper, live everywhere but on the typing
screen. The mockups draw it with the script of the design system, one canvas as tall as the page, and
every page load starts anew. The app differs in three ways:

1. **It is one page.** Every screen change would create a canvas, compile the shader and leave a WebGL
   context behind. A browser keeps only a few of them and drops the oldest.
2. **Its pages are long.** Statistics is about 3000 px high, so a canvas of that height redraws 30
   times a second for one figure in the corner.
3. **It runs beside other work,** often on a laptop on battery, for as long as the window is open.

## Options

**How the figure moves.**

- Always live, as in the mockups. The look is right, but it costs power on a laptop.
- Always one frame. Free, but the paper no longer answers the pointer, which is part of the system.
- **Both, as a setting.** Live by default, "Power saving" draws one frame.

**Where the canvas lives.**

- One per screen. The simplest component, with the problem of contexts above.
- **One for the app, handed from screen to screen.** The shader compiles once.

**How the paper covers a long page.**

- A canvas as tall as the page, as in the mockups.
- A canvas fixed to the window. The figure has to follow the scroll, and it lags a frame behind it.
- **A canvas one window high at the top of the page, and a tile of the same grain below it.**

## Decision

- `src/figure/shader.ts` is a port of the system's script to TypeScript, with the three shapes the app
  uses (sphere, glow, halo) and without the change between scenes. The script and the design system
  belong to the author of Keymind, so the port is MIT like the rest of the code.
- `src/figure/paper.ts` owns the one canvas. `PaperFigure.vue` hands it to a screen on mount and gives
  it back on unmount.
- **The policy `paper_figure`** is `live` (default) or `still`, and it is journaled like every setting.
  Live runs at 30 frames a second, up to 60 while the paint follows the pointer or a ripple runs. The
  loop stops while the window is hidden or not in use, while the paper is scrolled out of view, and
  with `prefers-reduced-motion`. Still draws one frame, and again for a new size, theme or screen.
- **The typing screen is always still,** whatever the policy says (ADR-0004).
- There the figure stands in the top right corner, or above the text in Zen. ADR-0022 lets it follow the
  mode, the text and the user's choice. The figures of the session sit on a solid pill, so they stay
  readable over the paint.
- The grain below the canvas is a 256 px tile. The same shader draws it once with the figure out of
  sight. Its noise has no pattern, so the edge of the canvas does not show.
- **A canvas layout keeps a slot for the figure** (`FigureSlot.vue`), and the figure takes its size and
  place from it. The room beside the text changes with the window, the fonts and the words, so numbers
  in the code would put the figure under text sooner or later. A screen without a slot keeps the
  corner. The cost is one more box to read for each frame, and nothing else moves then.
- **The light under the pointer is a layer of the page and not part of the shader.** The system's script
  mixes white into the paper there. On dark paper that took the text from 16:1 to 1.6:1, the spot grew
  with the window, and it was cut where the canvas ends. The layer is fixed to the window, has one size,
  and is moved with a transform, so it needs no loop. A test holds it to 12:1 for the ink and 4.5:1 for
  the muted text.
- The paint leans by a fifteenth of the figure at most, so it never reaches the controls beside its slot.
  A ripple fades out above the lower edge of the canvas, which a scrolled page shows.
- The paints come from the tokens, so the canvas and the styles cannot drift apart.
- The canvas asks for the low-power graphics card.

## The streak flame

The header shows whether today already counts: a full flame when it does, an outline until then.
`streak.today` was already in the overview, so the core does not change. The overview is also read
again when the window comes back on another day. Otherwise a window left open overnight would show
yesterday's flame, which is the very question the flame answers.

During a session the header is not there, so the reward band says it once, at the moment today gets its
five minutes: "Day 23, today counts for your streak". The core compares each pass of the projector
with the one before (`DayWatch`) and emits `day-counted`.

- It is a message, not a reward: nothing is written to the journal. The streak stays derived, so a
  rebuild or a change of its rules has nothing to take back.
- It comes with the live pass, up to about 30 s late. Counting the five minutes in the window would be
  exact, but it would be a second copy of the rule for practice time.
- A day that already counts when the app opens gives no message. The flame in the header says it.
- It is off with Streaks or Gamification.

## Consequences

- One more policy in the settings table of SPEC.
- Without WebGL the figure is a soft gradient, and in the high contrast mode of Windows it is hidden.
- The figure does not flow from one paint to the next between screens, as the system can. The two
  scenes can come back to the shader if we want it.
- The app and the mockups now have two copies of the shader. The mockups' copy stays unchanged.
