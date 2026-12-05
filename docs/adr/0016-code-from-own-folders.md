# ADR-0016: Code from the user's own folders

- Status: accepted
- Date: 2026-12-03

## Context

SPEC names two sources for the code mode: built-in snippets (ADR-0015) and local folders with the
user's own code. Own code is the better practice, because it has the names and patterns the user
really types. It also is the first time the app reads files that were not handed to it one by one,
and it can be code of an employer, with passwords in it.

Three things have to be decided: how the app gets to a folder, what it takes from the files, and what
ends up in the journal.

## Options

**Access.**

- The page picks a folder with a dialog from JavaScript and sends the path to the core. Then any
  script in the page could ask the core to read any folder.
- The core opens the dialog and keeps the path. The page only knows the id of a folder.

**Copy or link.**

- Copy the code into the data folder, as imported books are. It goes stale, and a second copy of a
  work repository is something nobody asked for.
- Keep only the path. A moved folder is lost until it is added again.

**Cutting files into fragments.**

- A parser, such as tree-sitter. Exact, but every language needs its own grammar and its own list of
  nodes worth typing.
- Indents, blank lines and brackets. One set of rules for all languages. It sometimes cuts something
  that is correct but dull.

## Decision

**Folders.** `add_code_folder` opens the system dialog from the core through `tauri-plugin-dialog`.
No command takes a path, and the page has no permission for the plugin. The list lives in
`code-folders.json` in the data folder: an id and a path for each folder. The id is random, so it says
nothing about the path. Removing a folder forgets the link and touches no file. A folder that has
nothing to type is not added.

**Files.** The `ignore` crate walks the folder by the rules of `.gitignore`, also where there is no
Git. Hidden files, links, `node_modules`, `vendor`, `venv`, `__pycache__`, `target`, `dist`,
minified files and files over 256 KB are left out. Only known extensions of 21 languages are read. A walk stops
after 50,000 entries, and one pick opens at most 300 files. The walk runs for every pick and nothing
is cached, so the code is always fresh. On this repository a pick takes about 50 ms in a debug build.

**Fragments** (`imports/fragments.rs`):

- 5 to 15 lines that start and end at the edge of a block, with closed brackets and without the
  common indent;
- at most 100 characters wide, at least 60 characters without indents, and not mostly imports;
- the body of a function is not offered when the function with its header fits too;
- a comment with characters that the layout cannot type, such as a Russian one, is dropped. The same
  characters in code block the fragment;
- files that say they are generated give nothing.

**Secrets.** A line with a name like `password` or `token` and a quoted value, a line with a long run
of random characters, and the start of a key file are never offered. This is a guess and cannot catch
everything. Ignored and hidden files, where secrets should live, are the stronger protection.

**Journal.** `mode: "code"` and `source: {kind: "code_folder", id, typed, lang?}`. `typed` is the
language of the file, and `lang` is the one asked for, as in ADR-0015. The path, the name of the
folder and the name of the file stay out.

But every keystroke has its expected character, so **the typed fragment can be rebuilt from the
journal**. Pasted texts and books already work like this. A journal without the expected characters
would lose the statistics of mistakes, which is what the app is for. Instead the setup says it beside
"Add a folder". Sync at stage 7 takes journals off this computer, so it has to say it again there.

**Repeating.** Home repeats the folder and the language (ADR-0007). It opens the setup instead when
the folder was removed from the list, was not found, or belongs to another computer. The fragment
typed last is not given twice in a row. The journal does not name fragments, so the app remembers it
only while it runs.

**Dependencies.** `tauri-plugin-dialog` is the official plugin, pinned to `~2.8`: 2.9 needs Tauri
2.13, and an update of Tauri and the webview layer deserves its own latency bench. `ignore` is the
library behind ripgrep. `.gitignore` has enough special cases that an own version would be wrong
somewhere, and here an error means reading a file that was meant to be left alone.

## Consequences

- Own code has no ghost, because its text cannot be built again, and no challenges, as in ADR-0015.
- Without a parser, a bracket inside a string can hide a good fragment. The next one is taken.
- A list in an object or a few lines of markup can come up too. They are correct, only less
  interesting.
- The list of folders is not synced. Paths differ between computers.
- A folder on a slow network drive is slow to start from. The typing screen opens only when the
  fragment is ready, so typing itself never waits.
- A new language is one line in the table of `imports/code.rs` and its name in `src/typing/code.ts`.
- An older version of the app reads the new source as unknown and still counts the session.
