# ADR-0015: Code mode

- Status: accepted
- Date: 2026-12-02

## Context

Stage 5 adds typing code (SPEC, "Режимы набора"). Code is not like the texts before it: it has lines,
indents and brackets that an editor partly types for you. SPEC asks for settings: automatic or typed
indents, tabs or spaces, auto-closed brackets, visible symbols. The snippets are written for the
project.

The typing path so far knew one flat line of characters. Enter worked only in Zen, and Tab was
blocked. Whatever is added must keep a press O(1) (rule 5) and the journal readable by older versions
(rule 3).

## Options

**Automatic indents and brackets.**

- Remove them from the text and draw them around it. The text in the journal would no longer match
  the snippet, and positions would need a map between the two.
- Insert them while typing, like an editor. The text would change under the cursor, and the renderer
  would have to add and move glyphs on a press.
- Keep the whole text and mark the characters that are placed for the user. The cursor jumps over
  them.

**Where snippets live.**

- One TOML file. Code inside strings needs escapes, and no editor or linter understands it.
- Real source files, one folder per language.

**Long lines.**

- Scroll sideways. The whole text moves under the eyes while typing.
- Wrap. A wrapped line looks less like code, but nothing moves.

**Auto-closed brackets by default.** The rule is that policies are on by default, and the mockup
shows it on. But then `)`, `]` and `}` are never typed, and closing brackets are half of the symbols
this mode exists for.

## Decision

**Placed characters.** `placedPositions` (`src/typing/code.ts`) computes a mask before the session
starts. `TypingEngine` moves the cursor over marked positions after a press and after Backspace, so a
press costs one array read per skipped character. Placed characters:

- are not presses: the journal, WPM and accuracy never see them;
- follow from the text and the policies in `session_started`, so the journal needs no new field;
- are the spaces or tabs at the start of a line with automatic indents, and closing brackets with
  auto-close. Only a bracket with an opening partner is placed. A lone one, like `":)"` in a string,
  is typed.

Enter is always typed, also before a bracket on its own line. A wrong key at a line end moves on like
any wrong key, and Backspace jumps back over the indent.

**Keys.** Enter and Tab are characters only where the text has them, so Tab keeps its usual meaning
elsewhere. In the journal they are ordinary keystrokes: `key: "\n", code: "Enter"` (as Zen already
wrote) and `key: "\t", code: "Tab"`. The projector's layout learned both keys, so an Enter pressed
for another character is charged to the right key.

**Text.** The core returns lines joined with `\n`, indented with spaces, plus the width of one level.
The page turns levels into tabs only when the user types indents as tabs. So "Indent with" means
nothing with automatic indents, and the setting is inactive then. Go files hold real tabs, which load
as four spaces.

**Snippets** are files, `content/code/<language>/<name>.<extension>`: 12 for each of Python,
TypeScript, Vue, Rust, SQL and Go. `content/README.md` has the rules for writing one, and a Rust test
checks them. The core refuses a file with characters that the layout cannot type. `pick_snippet`
takes a language or none, a seed, and the snippet to avoid, which is the last one typed.

**Journal.** `mode: "code"` and `source: {kind: "code", id, lang?}`. The `id` is the snippet, such as
`rust/rolling-mean`. `lang` is what the user asked for, and it is missing for "Any". Both are needed:
the first names what was typed, the second is the setup to repeat.

**Drawing.** The renderer has a code view with a fixed number of lines: 10, or 6 in a low window. The
cursor rests on the fifth line, so the lines above it give context, and the end of the snippet stops
at the bottom of the window. A whole snippet is in the DOM, because it is short. Indents, line ends
and symbols are classes, and "Show special symbols" is one attribute on the root, so switching it
redraws nothing. Hidden line ends keep their place: the cursor needs somewhere to stand.

**Policies:** `code_indents` (`auto`), `code_indent_with` (`spaces`), `code_symbols` (on) and
`code_brackets`. The last one is **off** by default, the one exception to rule 6, agreed with the
user for the reason above.

## Consequences

- Text modes run the same code as before. Their mask is empty.
- Letters typed in code feed the statistics and the brain, like any mode. SPEC says so, and code is
  slower than prose, so someone who types only code gets slower estimates.
- Records and the WPM trend mix code and text for now. Part 3 of the stage separates them.
- Transitions to and from a line end or a tab are left out of "slowest transitions". The pause there
  is for reading the next line, not for reaching a key.
- Quests do not ask for code sessions until part 5, when the new conditions arrive.
- Code has no ghost and no challenges.
- There is no syntax highlighting. Color already says what was typed, what is wrong and where the
  cursor is.
- On a window narrower than a line, a wrap may split a token such as `->`.
- An older version of the app reads the new source as unknown and still counts the session.
