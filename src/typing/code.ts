import type { Settings } from "./types";

const MAX_LANG_BUTTONS = 6;

/** The languages of the built-in snippets, as folders of `content/code/`. */
export const CODE_LANGS = [
  { id: "python", label: "Python" },
  { id: "typescript", label: "TypeScript" },
  { id: "vue", label: "Vue" },
  { id: "rust", label: "Rust" },
  { id: "sql", label: "SQL" },
  { id: "go", label: "Go" },
] as const;

/** Languages that only the user's own folders can have. The core knows their files. */
const OWN_LANGS: Record<string, string> = {
  javascript: "JavaScript",
  svelte: "Svelte",
  html: "HTML",
  css: "CSS",
  c: "C",
  cpp: "C++",
  csharp: "C#",
  java: "Java",
  kotlin: "Kotlin",
  swift: "Swift",
  dart: "Dart",
  php: "PHP",
  ruby: "Ruby",
  shell: "Shell",
  lua: "Lua",
};

/** The name of a language, or its id for one a later version added. */
export function langLabel(id: string): string {
  return (
    CODE_LANGS.find((lang) => lang.id === id)?.label ?? OWN_LANGS[id] ?? id
  );
}

/** Buttons for the languages of a folder: the most common ones, and the chosen one in any case. */
export function folderLangs(
  counts: readonly { id: string }[],
  chosen: string | null,
): { value: string | null; label: string }[] {
  const shown = counts
    .map(({ id }) => id)
    .filter((id, index) => index < MAX_LANG_BUTTONS || id === chosen);
  return [
    { value: null, label: "Any" },
    ...shown.map((id) => ({ value: id, label: langLabel(id) })),
  ];
}

/** The language of a snippet is the first part of its id: `rust/rolling-mean`. */
export function snippetLang(id: string): string {
  return id.split("/")[0];
}

/**
 * Turns each level of indent into one tab. Spaces that do not fill a level stay spaces, as an
 * editor leaves them.
 */
export function withTabs(text: string, indent: number): string {
  return text.replace(/^ +/gm, (spaces) => {
    const levels = Math.floor(spaces.length / indent);
    return "\t".repeat(levels) + " ".repeat(spaces.length - levels * indent);
  });
}

const SYMBOL = /^[^A-Za-z0-9\s]$/;

/** What each character of code is drawn as: an indent, a line end, a symbol or nothing special. */
export function codeKinds(text: string): string[] {
  const kinds: string[] = [];
  let inIndent = true;
  for (const c of text) {
    if (c === "\n") {
      kinds.push("nl");
      inIndent = true;
      continue;
    }
    inIndent &&= c === " " || c === "\t";
    if (inIndent) {
      kinds.push(c === "\t" ? "ind ind--tab" : "ind");
    } else {
      kinds.push(SYMBOL.test(c) ? "sym" : "");
    }
  }
  return kinds;
}

type PlacedPolicies = Pick<Settings, "code_indents" | "code_brackets">;

/**
 * Marks the characters the app places by itself: indents, and the closing bracket of each pair
 * (ADR-0015). Runs once before a session, so a press only reads the marks.
 */
export function placedPositions(
  text: string,
  policies: PlacedPolicies,
): Uint8Array {
  const placed = new Uint8Array(text.length);
  if (policies.code_indents === "auto") {
    for (const indent of text.matchAll(/^[ \t]+/gm)) {
      placed.fill(1, indent.index, indent.index + indent[0].length);
    }
  }
  if (policies.code_brackets) {
    for (const closing of pairedClosings(text)) {
      placed[closing] = 1;
    }
  }
  return placed;
}

const OPENING: Record<string, string> = { ")": "(", "]": "[", "}": "{" };

/**
 * Closing brackets whose opening one comes before them. A lone one, such as `":)"` in a string, is
 * typed like any character: nothing would have placed it.
 */
function pairedClosings(text: string): number[] {
  const closings: number[] = [];
  const open: string[] = [];
  for (let pos = 0; pos < text.length; pos += 1) {
    const c = text[pos];
    if (c === "(" || c === "[" || c === "{") {
      open.push(c);
    } else if (c in OPENING && open[open.length - 1] === OPENING[c]) {
      open.pop();
      closings.push(pos);
    }
  }
  return closings;
}
