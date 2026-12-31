import type { CodeFolder, ImportedText, LastSetupRow } from "./api";
import { langLabel } from "./code";
import { symbolsLine } from "./symbols";
import type { Mode, TextSource } from "./types";

/** What a mode last ran, from the journal or from a session that just ended. */
export interface Used {
  mode: Mode;
  source: TextSource;
  /** Tells a deleted file from one on another computer. */
  thisDevice: boolean;
}

/** Why a remembered setup cannot start again, in the words of ADR-0007. */
export interface NoRepeat {
  heading: string;
  /** The line under the heading on Home. */
  why: string;
  /** The primary on Home. */
  primary: string;
  /** The same case in a row of Other sessions. */
  rowText: string;
  rowAction: string;
}

/** The largest words on Home: a big figure with what it counts, or a title. */
export interface Lead {
  /** A number, or the key in focus. */
  big?: string;
  headline?: string;
  title?: string;
  body?: string;
  /** The part of the body the marker goes over, and what follows it. */
  marked?: string;
  after?: string;
}

/** A mode as Home shows it: what it would start, or why it cannot. */
export interface Choice {
  used: Used;
  name: string;
  /** One line about the setup. */
  line: string;
  /** The same setup in the lead of Home, when this mode is the next session. */
  lead: Lead;
  noRepeat: NoRepeat | null;
}

/** The modes Home offers. Adaptive comes first, so it is the primary on first launch. */
export const MODES: readonly Mode[] = [
  "adaptive",
  "words",
  "texts",
  "code",
  "symbols",
  "zen",
];

export const MODE_NAMES: Record<Mode, string> = {
  adaptive: "Adaptive",
  words: "Words",
  texts: "Texts",
  code: "Code",
  symbols: "Symbols",
  zen: "Zen",
  test: "Starting test",
};

const DEFAULTS: Record<Mode, TextSource> = {
  adaptive: {
    kind: "adaptive",
    seed: 0,
    recipe: {
      v: 1,
      brain: "heuristic",
      letters: "",
      focus: "",
      words: 0,
      before: {},
    },
  },
  test: { kind: "test", passages: [], seconds: 60 },
  // The seed is a placeholder, because a repeat always draws a new one.
  words: { kind: "words", seed: 0, pool: 1000, count: 25 },
  texts: { kind: "passage", id: "" },
  code: { kind: "code", id: "" },
  // The brain picks the focus each time, so it is only a placeholder too.
  symbols: { kind: "symbols", seed: 0, set: "all", focus: "", count: 25 },
  zen: { kind: "zen" },
};

export function defaultUsed(mode: Mode): Used {
  return { mode, source: DEFAULTS[mode], thisDevice: true };
}

export function poolText(pool: number): string {
  return pool.toLocaleString("en");
}

export function wordsLine(
  pool: number,
  count?: number,
  seconds?: number,
): string {
  return seconds !== undefined
    ? `${seconds} seconds, words from the ${poolText(pool)} most common`
    : `${count ?? 0} words from the ${poolText(pool)} most common`;
}

const DIFFICULTIES: Record<number, string> = {
  1: "An easy passage",
  2: "A medium passage",
  3: "A hard passage",
};

export function passageLine(difficulty: number | null | undefined): string {
  return (
    (difficulty !== null &&
      difficulty !== undefined &&
      DIFFICULTIES[difficulty]) ||
    "A passage of any difficulty"
  );
}

export function codeLine(lang: string | null | undefined): string {
  return lang ? `A ${langLabel(lang)} snippet` : "A snippet in any language";
}

export function ownCodeLine(
  folder: CodeFolder,
  lang: string | null | undefined,
): string {
  return `${lang ? langLabel(lang) : "Your code"} from ${folder.name}`;
}

export function isFinished(item: ImportedText): boolean {
  return item.chars > 0 && item.offset >= item.chars;
}

export function readPercent(offset: number, chars: number): number {
  return chars === 0 ? 0 : Math.floor((offset / chars) * 100);
}

export function importLine(item: ImportedText): string {
  return item.offset === 0
    ? `${item.title}, from the beginning`
    : `${item.title}, continues at ${readPercent(item.offset, item.chars)}%`;
}

function pasteNoRepeat(): NoRepeat {
  return {
    heading: "Paste a new text",
    why: "A pasted text is not kept, so the last one cannot start again.",
    primary: "Paste a text",
    rowText: "A pasted text is not kept",
    rowAction: "Paste",
  };
}

function fileNoRepeat(
  thisDevice: boolean,
  imports: readonly ImportedText[],
): NoRepeat {
  const rowText = "The file is not on this computer";
  if (thisDevice) {
    return {
      heading: "Choose a new text",
      why: "The file from your last session was deleted.",
      primary: "Choose a text",
      rowText,
      rowAction: "Choose",
    };
  }
  const heading = "Your file is on another computer";
  return imports.length > 0
    ? {
        heading,
        why: "Files stay on the computer they were added to.",
        primary: "Choose a text",
        rowText,
        rowAction: "Choose",
      }
    : {
        heading,
        why: "Files stay on the computer they were added to, and this one has none yet.",
        primary: "Add a file",
        rowText,
        rowAction: "Add a file",
      };
}

function finishedNoRepeat(title: string): NoRepeat {
  const heading = `You finished ${title}`;
  return {
    heading,
    why: "Choose what to read next, or read it again.",
    primary: "Choose a text",
    rowText: heading,
    rowAction: "Choose",
  };
}

function folderNoRepeat(
  thisDevice: boolean,
  folders: readonly CodeFolder[],
): NoRepeat {
  const choose =
    folders.length > 0
      ? { primary: "Choose a folder", rowAction: "Choose" }
      : { primary: "Add a folder", rowAction: "Add a folder" };
  return thisDevice
    ? {
        heading: "Choose a folder with code",
        why: "The folder from your last session is no longer on your list.",
        rowText: "The folder is no longer on your list",
        ...choose,
      }
    : {
        heading: "Your code is on another computer",
        why: "Folders stay on the computer they were added on.",
        rowText: "The folder is not on this computer",
        ...choose,
      };
}

function missingNoRepeat(folder: CodeFolder): NoRepeat {
  const heading = `${folder.name} was not found`;
  return {
    heading,
    why: "The folder was moved or deleted, or its drive is not connected.",
    primary: "Choose a folder",
    rowText: heading,
    rowAction: "Choose",
  };
}

/**
 * Says what a mode would start. A file is looked up here, since only the library has its title.
 * `folders` is `null` while the list is not known, and then nothing can be said to be missing.
 */
export function describe(
  used: Used,
  imports: readonly ImportedText[],
  folders: readonly CodeFolder[] | null = null,
): Choice {
  const { source } = used;
  const name = MODE_NAMES[used.mode];
  const plain = (line: string, lead: Lead = { title: line }): Choice => ({
    used,
    name,
    line,
    lead,
    noRepeat: null,
  });
  /** "25 words from…" with the 25 set apart. */
  const big = (line: string, count: number, body?: string): Choice =>
    plain(line, {
      big: String(count),
      headline: line.slice(String(count).length + 1),
      body,
    });
  const stuck = (noRepeat: NoRepeat): Choice => ({
    used,
    name,
    line: noRepeat.why,
    lead: { title: noRepeat.heading, body: noRepeat.why },
    noRepeat,
  });

  switch (source.kind) {
    case "words":
      return big(
        wordsLine(source.pool, source.count, source.seconds),
        source.seconds ?? source.count ?? 0,
      );
    case "passage":
      return plain(
        source.difficulty
          ? passageLine(source.difficulty)
          : "A passage from a public-domain book",
      );
    case "paste":
      return stuck(pasteNoRepeat());
    case "import": {
      const item = imports.find((entry) => entry.id === source.id);
      if (!item) {
        return stuck(fileNoRepeat(used.thisDevice, imports));
      }
      return isFinished(item)
        ? stuck(finishedNoRepeat(item.title))
        : plain(importLine(item), {
            title: item.title,
            body:
              item.offset === 0
                ? "From the beginning."
                : `Continues at ${readPercent(item.offset, item.chars)}%.`,
          });
    }
    case "code":
      return plain(codeLine(source.lang), {
        title: codeLine(source.lang),
        body: "Another one each time, so the same snippet does not come twice in a row.",
      });
    case "code_folder": {
      if (folders === null) {
        return plain("Code from your folder");
      }
      const folder = folders.find((entry) => entry.id === source.id);
      if (!folder) {
        return stuck(folderNoRepeat(used.thisDevice, folders));
      }
      return folder.found
        ? plain(ownCodeLine(folder, source.lang), {
            title: ownCodeLine(folder, source.lang),
            body: "Another part of your files each time.",
          })
        : stuck(missingNoRepeat(folder));
    }
    case "symbols":
      return big(
        symbolsLine(source.set, source.count, source.seconds),
        source.seconds ?? source.count ?? 0,
        "The brain picks the weakest symbol of the set each time.",
      );
    case "zen":
      return plain("No setup and no figures", {
        title: "Zen",
        body: "No setup and no figures.",
      });
    case "adaptive":
      return plain("The brain picks the session");
    case "test":
      return plain("One minute of natural text");
  }
}

/** The core reads a source of a later version as this kind, which nothing here can repeat. */
const LATER_SOURCE = "unknown";

function asUsed(row: LastSetupRow): Used | null {
  return MODES.includes(row.mode as Mode) &&
    row.source !== null &&
    (row.source.kind as string) !== LATER_SOURCE
    ? {
        mode: row.mode as Mode,
        source: row.source,
        thisDevice: row.this_device,
      }
    : null;
}

/**
 * Newest first, with one entry per mode. `local` holds sessions that ended in this run, because the
 * projector reaches them a moment later. A row from a newer version of the app is left out.
 */
export function mergeUsed(
  rows: readonly LastSetupRow[],
  local: readonly Used[],
): Used[] {
  const fromJournal = [...rows]
    .sort((a, b) => Date.parse(b.ts) - Date.parse(a.ts))
    .map(asUsed)
    .filter((used) => used !== null);
  const merged: Used[] = [];
  for (const used of [...local, ...fromJournal]) {
    if (!merged.some((entry) => entry.mode === used.mode)) {
      merged.push(used);
    }
  }
  return merged;
}

export interface HomeChoices {
  primary: Choice;
  others: Choice[];
}

/** The first choice takes the lead and the other modes take the rows, the recently used first. */
export function homeChoices(
  used: readonly Used[],
  imports: readonly ImportedText[],
  folders: readonly CodeFolder[] | null = null,
): HomeChoices {
  const ordered = [...used];
  for (const mode of MODES) {
    if (!ordered.some((entry) => entry.mode === mode)) {
      ordered.push(defaultUsed(mode));
    }
  }
  const [primary, ...others] = ordered.map((entry) =>
    describe(entry, imports, folders),
  );
  return { primary, others };
}

export interface FailedImport {
  head: string;
  text: string;
}

/** Says why a folder was not added. */
export function explainFolderError(message: string): string {
  return message.includes("no code to type")
    ? "Nothing to type was found in that folder, so it was not added. It needs source files with blocks of 5 to 15 lines."
    : "That folder could not be added. Your list is unchanged. Try again.";
}

/** Turns the sentence of a failed import into the row the mockups draw. */
export function explainImportError(message: string): FailedImport {
  if (message.includes("DRM")) {
    return {
      head: "This book is protected by DRM",
      text: "Its text cannot be read, so nothing was added. A DRM-free or TXT copy will work.",
    };
  }
  if (message.includes("no text that can be typed")) {
    return {
      head: "Nothing here can be typed yet",
      text: "The text has no characters on the English layout, the only one available for now. Nothing was added.",
    };
  }
  if (message.includes("128 MB")) {
    return {
      head: "This file is too large",
      text: "The limit is 128 MB. Nothing was added, and your library is unchanged.",
    };
  }
  if (message.includes("not supported")) {
    return {
      head: "This file type is not supported",
      text: "Use a TXT or EPUB file. Nothing was added, and your library is unchanged.",
    };
  }
  return {
    head: "This file could not be read",
    text: "Nothing was added, and your library is unchanged. If it opens elsewhere, try saving it as TXT.",
  };
}
