import type { Figure, Sheets } from "./scene";

/** What the app is doing that a figure can show (ADR-0022). */
export interface Happening {
  /** The screen shows an error. */
  error: boolean;
  /** An import, as the sheets of a fan. */
  reading: Sheets | null;
  /** The import has ended and left files out. */
  notAdded: boolean;
  rebuilding: boolean;
}

/**
 * The figure for what is happening, or the screen's own one. An error comes first, because it asks for
 * something. An import comes before a rebuild, because the user has just started it. A screen with bare
 * paper stays bare: it is all controls, and the words say the same.
 */
export function figureNow(own: Figure | null, now: Happening): Figure | null {
  if (own === null) {
    return null;
  }
  if (now.error) {
    return { ...own, paint: "coral" };
  }
  if (now.reading) {
    return {
      shape: "fan",
      paint: now.notAdded ? "coral" : "blue",
      sheets: now.reading,
    };
  }
  if (now.rebuilding) {
    return { shape: "rings", paint: "blue", spreading: true };
  }
  return own;
}

/** A fan of more sheets than this is a blot. */
const MOST_SHEETS = 8;
/** One file has nothing to count, so it gets the whole fan of the Texts mode. */
const ONE_FILE_SHEETS = 4;

/**
 * One sheet for each file. The sheet of the file that is being read hangs over the others and lands when
 * the file is in. The core does not say how far it is in one file, so there is nothing more to show.
 */
export function sheetsFor(files: number, done: number): Sheets {
  if (files === 1) {
    return { total: ONE_FILE_SHEETS, landed: ONE_FILE_SHEETS };
  }
  const total = Math.min(files, MOST_SHEETS);
  const landed = done === files ? done : done + 0.5;
  return { total, landed: (landed * total) / files };
}

/** The files that did get in, and one sheet to paint when none did. */
export function sheetsLeft(files: number, failed: number): Sheets {
  const { total } = sheetsFor(files, 0);
  return {
    total,
    landed: Math.max(1, Math.round((total * (files - failed)) / files)),
  };
}

/**
 * A line in the header about something that goes on behind the screen, or that has just ended. The name of
 * a file stands apart, because a narrow window shortens it and nothing else.
 */
export interface News {
  before: string;
  name: string;
  after: string;
  /** Bad news stays until it is read. */
  bad: boolean;
  /** It is about the library, so the line leads there. */
  library: boolean;
}

export function newsText({ before, name, after }: News): string {
  return before + name + after;
}

/** News without a file in it. */
export function plainNews(text: string): News {
  return { before: "", name: "", after: text, bad: false, library: false };
}

/** The name of a file as a title, as the core reads it. */
function title(name: string): string {
  return name.replace(/\.(txt|epub)$/i, "");
}

export function importing(names: readonly string[], done: number): News {
  const at = Math.min(done, names.length - 1);
  return {
    before: "Importing ",
    name: title(names[at]),
    after: names.length > 1 ? `, ${at + 1} of ${names.length}` : "",
    bad: false,
    library: true,
  };
}

export function imported(
  names: readonly string[],
  failed: readonly string[],
): News {
  const bad = failed.length > 0;
  const news = { before: "", name: "", bad, library: true };
  if (failed.length === 1) {
    return { ...news, name: title(failed[0]), after: " was not added" };
  }
  if (bad) {
    const after = `${failed.length} of ${names.length} files were not added`;
    return { ...news, after };
  }
  return names.length === 1
    ? { ...news, name: title(names[0]), after: " added" }
    : { ...news, after: `${names.length} files added` };
}
