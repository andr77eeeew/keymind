# Content licenses

The code of this project is MIT. Data in `content/` keeps its own license, and
share-alike data stays share-alike.

This file is written by `tools/content/build.py`, except where a section says otherwise.

## `en/words.json`

- **Source:** wordfreq 3.1.1, https://pypi.org/project/wordfreq/3.1.1/
- **License:** CC BY-SA 4.0, https://creativecommons.org/licenses/by-sa/4.0/.
  This file stays under that license. The required credits are in
  `licenses/wordfreq-attribution.md`.
- **Retrieved:** 2026-11-04
- **Processing:** the 20000 most frequent English words, keeping only a-z and only "a" and
  "i" among single letters, with the filter below applied. 19503 words remain.

## `en/passages.jsonl`

- **Source:** the works below, in the plain-text editions of the Project Gutenberg volunteers,
  through the mirror named in each row. The texts carry no mention of the distributor.
- **License:** public domain. All authors died more than 70 years ago, and all works were
  published before 1900.
- **Retrieved:** 2026-11-04
- **Processing:** the distributor's header and footer removed, headings and illustrations dropped,
  typography reduced to keyboard characters, the text cut into passages of 150-400
  characters at sentence boundaries, passages containing a filtered word removed, up to
  300 passages sampled per book, and difficulty scored. 2327 passages remain.

| Author | Title | Year | URL |
| --- | --- | --- | --- |
| Jane Austen | Pride and Prejudice | 1813 | https://aleph.pglaf.org/cache/epub/1342/pg1342.txt |
| Arthur Conan Doyle | The Adventures of Sherlock Holmes | 1892 | https://aleph.pglaf.org/cache/epub/1661/pg1661.txt |
| Lewis Carroll | Alice's Adventures in Wonderland | 1865 | https://aleph.pglaf.org/cache/epub/11/pg11.txt |
| Mary Shelley | Frankenstein | 1818 | https://aleph.pglaf.org/cache/epub/84/pg84.txt |
| Mark Twain | The Adventures of Tom Sawyer | 1876 | https://aleph.pglaf.org/cache/epub/74/pg74.txt |
| Herman Melville | Moby-Dick | 1851 | https://aleph.pglaf.org/cache/epub/2701/pg2701.txt |
| H. G. Wells | The War of the Worlds | 1898 | https://aleph.pglaf.org/cache/epub/36/pg36.txt |
| H. G. Wells | The Time Machine | 1895 | https://aleph.pglaf.org/cache/epub/35/pg35.txt |

## `code/` (hand-written)

- **Source:** written for Keymind, not taken from any project. Not generated, so this section is kept
  by hand in `tools/content/build.py`.
- **License:** MIT, like the code.
- **Use:** snippets for the Code mode (ADR-0015). `README.md` has the rules for writing one, and a
  test checks them.

## `rules/*.toml` (hand-written)

- **Source:** written for Keymind. Not generated, so this section is kept by hand in
  `tools/content/build.py`.
- **License:** MIT, like the code.
- **Use:** quest and achievement rules (ADR-0013), challenges (ADR-0014). The app checks each file when it loads it, and
  a test checks the files in the repository.

## Word filter (not distributed)

- **Source:** List of Dirty, Naughty, Obscene, and Otherwise Bad Words, commit `5faf2ba42d7b1c0977169ec3611df25a3c08eb13`,
  https://raw.githubusercontent.com/LDNOOBW/List-of-Dirty-Naughty-Obscene-and-Otherwise-Bad-Words/5faf2ba42d7b1c0977169ec3611df25a3c08eb13/en
- **License:** CC BY 4.0, https://creativecommons.org/licenses/by/4.0/
- **Retrieved:** 2026-11-04
- **Use:** only decides what is left out. The list itself is not part of `content/`.

## Fonts (bundled with the UI)

- **Golos Text**, the Golos Text Project Authors, SIL OFL 1.1, through `@fontsource/golos-text`.
  Full text: `licenses/OFL-golos-text.txt`.
- **JetBrains Mono**, the JetBrains Mono Project Authors, SIL OFL 1.1, through
  `@fontsource/jetbrains-mono`. Full text: `licenses/OFL-jetbrains-mono.txt`.
- **Piazzolla**, the Piazzolla Project Authors (Huerta Tipográfica), SIL OFL 1.1, through
  `@fontsource-variable/piazzolla` 5.3.1, file `piazzolla-latin-wght-normal.woff2`, retrieved 2026-12-15.
  Full text: `licenses/OFL-piazzolla.txt`. Used by the Paper & Airbrush mockups for headings and
  figures (ADR-0019); the app does not bundle it yet.
- `design/screens/assets/fonts/` and `design/paper/screens/assets/fonts/` hold copies of the same
  files, under the same licenses, so the mockups open without a network.
