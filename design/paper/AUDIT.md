# Audit of every screen, 21 December 2026

All 37 screen pages in all their variants, data states and both themes. Checked against the app
(`src/`), `docs/SPEC.md`, `content/rules/` and the ADRs. The events page is left out of the content
check, because its texts are the subject of part 4.

Found later, in part 4: the bonus for the focus key was 12 XP for a gain of 24 ms, and a Symbols session
had none. SPEC gives 1 XP for each ms, 20 at most.

How it was measured: 2,200 states, each in a frame of 720×480, 1100×720, 1366×768 and 1920×1080, and at the
sizes Windows scaling leaves of a full screen: 1093×614 and 1536×864 (125%), 911×512 and 1280×720
(150%). Looked for: sideways scroll, cut text, text under the figure, a primary button below the
fold, more than one primary, text contrast, targets under 24 px, headings, names of controls, and links
to a page, variant or anchor that does not exist.

## Fixed

The content fixes and the tab under the cursor landed with part 3, the rest with this audit.

| Severity | Screen | Finding | Fix |
| -------- | ------ | ------- | --- |
| High | Everywhere | Windows high contrast removes backgrounds, so the typing cursor, meters and switches disappeared | A `forced-colors` block draws them in system colours |
| High | Code with tabs | The tab under the cursor was 1.1:1 on amber in the dark theme | The cursor's own ink colour |
| High | Settings | A switch was called only "On" for a screen reader | It takes the title of its row |
| High | Settings | Auto-close brackets was on; SPEC has it off | Off, and the heading says what starts off |
| High | Quests, summaries | A goal for accuracy and quests that do not exist | Two goals, and quests of `content/rules/quests.toml` |
| High | Achievements | 62 achievements, 9 hidden, invented titles | 42, five hidden, real titles and texts |
| Medium | Adaptive and Text typing | No progress line, though the app shows one in every mode but Zen | Added |
| Medium | Every typing screen | The label with the wrong key was cut at the top on the first line | It sits lower, inside the window |
| Medium | Theme choice | At 720×480 a save error pushed Continue 42 px below the fold | Smaller figure and message in a short window |
| Medium | Achievements, empty | Start session was 50 px below the fold, under a filter with nothing to filter | The filter hides until there are achievements |
| Medium | Layout choice | "Planned" was 2:1 | Muted, not faded |
| Medium | Video, Music | Past lines were 3.3:1 | Muted, not faded |
| Medium | Adaptive summary | Level 15 reached beside "Level 14" in the bar; e at 388 ms with its quest "under 392 ms" not done | Both agree now |
| Medium | Home, Achievements | Level 14 to 15 took 3,000 XP; the formula of ADR-0013 gives 3,100 | 3,100 |
| Low | Everywhere | Text links were 22 px high; WCAG 2.2 asks for 24 | 24 px |
| Low | Theme choice | The word under the marker moved sideways when chosen | The marker hangs outside the word |
| Low | Code, Video | A cut name had no full version | In the tooltip |
| Low | Home, Brain | The same key was "slowest" on one and "weakest" on the other. It is picked for errors too | "Weakest" on both |
| Low | Settings | "This PC" here, "this computer" elsewhere | "This computer" |
| Low | Typing | Two ways to write a source | `Walden (1854)`, as the app has it |

## Checked, nothing to fix

- No sideways scroll and no text under the figure at any size. One primary on every screen.
- Every link leads to a page, a variant and an anchor that exist.
- Colour is never the only signal: heat has numbers, letters in the Brain have words, errors have a
  mark and the typed key, a finished quest says "Done".
- Reduced motion stops the figure, the skeleton, the busy line and the idle cursor.

## Decided after the audit

1. **Symbols stay in the code font,** JetBrains Mono, like Code. Everything else is set in the fonts of
   the design system, Piazzolla and Golos Text.
2. **"Best run"** is the label on the meters of challenge achievements.
3. **The tip after a session names no drill.** SPEC has none; tips may get an action at stage 6.
4. **ML against the heuristic** opens with a plain line, "Too close to call", and the interval follows.

## Not covered

- A real screen reader and real high contrast mode in the app: names and roles were read from the
  markup, and high contrast was looked at in Edge on three screens.
- The keyboard on screen at 720×480, which needs its own layout at stage 12.
- The component sheet scrolls sideways at 720 px. It is a reference page, not a screen.
