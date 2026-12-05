# ADR-0018: Symbols mode

- Status: accepted
- Date: 2026-12-05

## Context

SPEC lists a "Символы и цифры" mode for stage 5: practice of symbols, digits and Shift pairs. ADR-0017
already measures every symbol: its own time, its errors, and the time lost in the four presses after
it. The code mode types whole snippets, so a weak symbol comes up only as often as the snippet has
it. The new mode should put the weakest symbol in front of the user on purpose, as the adaptive mode
does for letters.

Five questions:

1. What text a session types.
2. Which symbols a session can work on.
3. How the brain picks the symbol in focus, and what "weak" means for a symbol.
4. What the journal records, so the text and the gain can be read back.
5. Where the sessions count: trends, records, XP and the adaptive mode.

## Options

**Text.**

- Symbols alone, such as `{ } ( ) [ ]` in random order. Easy to build, but a symbol is never followed
  by the letters it is followed by in real code, so recovery has nothing to measure and nothing to
  train. ADR-0017 also needs ordinary typing in the same session for the base.
- Real code snippets picked for the symbol. Real transitions, but the built-in set has 72 snippets
  and many symbols are rare in all of them.
- Short pieces from code-like templates, such as `W += N` or `{ W: 'W' }`, filled with common words
  and numbers. The transitions look like code, every symbol of a set has templates, and the text can
  be rebuilt from a seed.

**What makes a symbol weak.**

- Its own time and errors only, as for letters. A symbol typed quickly that throws the next keys off
  would never come into focus, and that is exactly the problem SPEC names.
- Its own time plus its share of the time lost after it. One number in the same student model, so
  the estimate, the forgetting and the upper bound of ADR-0010 work as they are.

**Unlocking.** Letters open one by one (ADR-0010). Symbols could too, but a user who types code
already meets all of them, and the set is chosen by the user. No unlocking.

**Adaptive mode.** It could mix symbols into its sessions. Its bar and the opening of letters are
tuned for letters, and mixing two kinds of targets is a decision for the bandit of stage 8. The
adaptive mode stays on letters.

## Decision

**Sets.** Six, chosen on the setup screen. `All` is the union of the first four.

| Set         | Symbols                  |
| ----------- | ------------------------ |
| Brackets    | `()[]{}<>`               |
| Operators   | `+-*/=<>!&\|%^~`         |
| Punctuation | ``.,;:'"?`@#$_\``        |
| Digits      | `0`–`9`                  |
| Shift       | `!@#$%^&*()_+{}\|:"<>?~` |

The sets live in `journal::event::SymbolSet`. The setup screen has its own copy in
`src/typing/symbols.ts`; `src-tauri/testdata/symbol_sets.json` is checked by a test on each side, so the
two cannot drift. A set from a later version reads as `unknown`, has no symbols and starts nothing.

**Text.** `generator/symbols.rs` fills about 90 templates. `W` is a word of 2 to 7 letters from the
1000 most common, and `N` a number of 1 to 3 digits without a leading zero. A template fits a set
when all its symbols are in the set; one with `N` needs all digits in the set. About two pieces of
three hold the focus symbol, a digit in focus is put into the number, and the same template never
comes twice in a row. Pieces are joined by spaces on one line and typed with the ordinary renderer;
Enter is never asked for, and closing brackets are typed, never placed.

Length is a number of pieces (10, 25, 50, 100) or a time (15, 30, 60, 120 s). A timed session gets
400 pieces, more than anyone types in two minutes.

**Focus.** `brain/symbols.rs` picks the symbol of the set with the highest weakness by the same
student model as letters (ADR-0010): `max(ms_upper / bar, error_upper / bar)`. The prior of a symbol
never typed is pooled from the other symbols, or empty when there are none, so unknown symbols come
first. A tie goes to the first symbol of the set.

**Cost of a symbol.** Each timed sample of a symbol counts its own gap plus its share of the time lost
after it: `share = max(0, round(excess / windows))`, from the `session_symbols` columns of ADR-0017.
`Day::with_recovery` shifts the sum and the sum of squares by the share for each sample, so the spread
is kept. A session without a base has no excess, and its samples count their own time only.
`session_symbols` gains `sum_sq_us` for this. The model reads symbol days from `session_symbols`
rather than `key_stats`, because a key is not a symbol: `[` and `{` share one.

**Journal.** `session_started` gets the source
`{kind: "symbols", seed, set, focus, before?, count | seconds}`. `before` is the estimate of the focus
in ms at the start, written only once the model has 5 samples of it, as in adaptive recipes. The text
is not journaled: the seed, the set, the focus, the length and the word list give it again
(`replay_symbols`). The templates are therefore part of the text, and changing them needs the same
care as the adaptive recipe.

**Measured gain.** The projector writes the focus into `session_targets` with the same cost rule:
presses, timed samples, errors, and the sum of own gaps plus the share of this session. The summary
and the saved summary show it as a target, "You moved { by 24 ms", and the recent sessions table has
its Target gain. The XP focus bonus of ADR-0013 (+1 XP per ms, at most 20) applies too.

**Where it counts.** Symbols sessions join code in `daily_stats` (the `code` column), so the trend
switch reads "Text / Code & symbols". Speed and accuracy records leave them out, as they leave out
code. Their symbols feed the symbol table, recovery and the brain's estimates like any session.

**Screens.** A Symbols item in the setup rail with the set and the length; a Symbols row on Home that
repeats the set and the length with a new focus; "Focus on {" beside the mode and the live recovery
figure on the typing screen. There is no mockup, so the UI uses the existing components.

## Consequences

- One student model covers letters and symbols, so the panel of the brain and stage 8 can read both
  the same way.
- The cost of a symbol mixes two times. A symbol in focus can be slow to type or slow to recover
  from, and the summary does not say which; the symbol table of the statistics shows both.
- The share depends on the base of each session. In a Symbols session most letters fall into windows,
  so the base is thinner than in prose; a session with no base at all counts own time only.
- Rebuilt texts depend on the templates and the word list. A change to either changes old texts,
  which only matters for checks, because the ghost does not race Symbols.
- The adaptive mode stays on letters until the bandit of stage 8 can weigh both kinds of targets.
- `SCHEMA_VERSION` 9 rebuilds the database. The journal gains only the new source kind.
- `TextSource` has no fallback for a kind it does not know, so a version older than this one counts
  the `session_started` line of a Symbols session as damaged and leaves the session out. The code
  kinds of ADR-0015 and ADR-0016 behave the same, although those records say otherwise. It matters
  once journals are synced between devices with different versions (stage 7).
