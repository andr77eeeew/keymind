import { describe, expect, it } from "vitest";
import type { ImportedText, LastSetupRow } from "./api";
import {
  codeLine,
  describe as describeChoice,
  explainFolderError,
  explainImportError,
  homeChoices,
  importLine,
  isFinished,
  mergeUsed,
  passageLine,
  wordsLine,
  type Used,
} from "./remembered";

const WALDEN: ImportedText = {
  id: "w",
  title: "Walden",
  chars: 1000,
  removed: 0,
  offset: 360,
};

function row(
  mode: string,
  ts: string,
  source: LastSetupRow["source"],
  thisDevice = true,
): LastSetupRow {
  return { mode, sid: "s", ts, source, this_device: thisDevice };
}

function used(source: Used["source"], thisDevice = true): Used {
  const mode =
    source.kind === "words"
      ? "words"
      : source.kind === "zen"
        ? "zen"
        : ("texts" as const);
  return { mode, source, thisDevice };
}

const WORDS = { kind: "words", seed: 3, pool: 1000, count: 25 } as const;

describe("mergeUsed", () => {
  it("orders by the instant, not by the text of a timestamp", () => {
    const merged = mergeUsed(
      [
        row("words", "2026-11-04T12:00:00+02:00", WORDS),
        // Later in time, though it sorts first as text.
        row("zen", "2026-11-04T11:30:00+00:00", { kind: "zen" }),
      ],
      [],
    );
    expect(merged.map((entry) => entry.mode)).toEqual(["zen", "words"]);
  });

  it("leaves out what a newer version wrote", () => {
    const merged = mergeUsed(
      [
        row("words", "2026-11-04T12:00:00+02:00", null),
        row("ghost", "2026-11-04T13:00:00+02:00", { kind: "zen" }),
      ],
      [],
    );
    expect(merged).toEqual([]);
  });

  it("leaves out a source of a kind this version does not know", () => {
    // The core reads a kind from a later version as `unknown`, and the session still counts.
    const later = { kind: "unknown" } as unknown as LastSetupRow["source"];
    const rows = [
      row("words", "2026-11-04T12:00:00+02:00", later),
      row("zen", "2026-11-04T11:00:00+02:00", { kind: "zen" }),
    ];
    expect(mergeUsed(rows, []).map((entry) => entry.mode)).toEqual(["zen"]);
    const { primary, others } = homeChoices(mergeUsed(rows, []), []);
    expect(primary.name).toBe("Zen");
    expect(others.find((choice) => choice.name === "Words")?.line).toBe(
      "25 words from the 1,000 most common",
    );
  });

  it("puts a session that just ended first and keeps one entry per mode", () => {
    const merged = mergeUsed(
      [
        row("words", "2026-11-04T12:00:00+02:00", WORDS),
        row("zen", "2026-11-04T13:00:00+02:00", { kind: "zen" }),
      ],
      [used({ ...WORDS, count: 50 })],
    );
    expect(merged.map((entry) => entry.mode)).toEqual(["words", "zen"]);
    expect(merged[0].source).toMatchObject({ count: 50 });
  });

  it("keeps which device a session came from", () => {
    const merged = mergeUsed(
      [
        row(
          "texts",
          "2026-11-04T12:00:00+02:00",
          { kind: "import", id: "x", offset: 0 },
          false,
        ),
      ],
      [],
    );
    expect(merged[0].thisDevice).toBe(false);
  });
});

describe("lines", () => {
  it("describes words by count and by time", () => {
    expect(wordsLine(1000, 25)).toBe("25 words from the 1,000 most common");
    expect(wordsLine(200, undefined, 60)).toBe(
      "60 seconds, words from the 200 most common",
    );
  });

  it("describes the difficulty of a passage", () => {
    expect(passageLine(null)).toBe("A passage of any difficulty");
    expect(passageLine(3)).toBe("A hard passage");
  });

  it("describes the language of code", () => {
    expect(codeLine("sql")).toBe("A SQL snippet");
    expect(codeLine(undefined)).toBe("A snippet in any language");
  });

  it("says where a file continues", () => {
    expect(importLine(WALDEN)).toBe("Walden, continues at 36%");
    expect(importLine({ ...WALDEN, offset: 0 })).toBe(
      "Walden, from the beginning",
    );
  });

  it("knows a finished book, and never calls an empty file finished", () => {
    expect(isFinished({ ...WALDEN, offset: 1000 })).toBe(true);
    expect(isFinished(WALDEN)).toBe(false);
    expect(isFinished({ ...WALDEN, chars: 0, offset: 0 })).toBe(false);
  });
});

describe("what a setup can do", () => {
  it("repeats words, a passage and Zen", () => {
    expect(describeChoice(used(WORDS), []).noRepeat).toBeNull();
    expect(describeChoice(used({ kind: "zen" }), []).line).toBe(
      "No setup and no figures",
    );
    const passage = used({ kind: "passage", id: "p" });
    expect(describeChoice(passage, []).line).toBe(
      "A passage from a public-domain book",
    );
    expect(
      describeChoice(used({ kind: "passage", id: "p", difficulty: 1 }), [])
        .line,
    ).toBe("An easy passage");
  });

  it("continues a file that is still here", () => {
    const choice = describeChoice(
      used({ kind: "import", id: "w", offset: 0 }),
      [WALDEN],
    );
    expect(choice.noRepeat).toBeNull();
    expect(choice.line).toBe("Walden, continues at 36%");
  });

  it("cannot repeat a paste", () => {
    const choice = describeChoice(used({ kind: "paste", chars: 5 }), []);
    expect(choice.noRepeat).toMatchObject({
      heading: "Paste a new text",
      primary: "Paste a text",
      rowText: "A pasted text is not kept",
      rowAction: "Paste",
    });
  });

  it("tells a deleted file from one on another computer", () => {
    const gone = { kind: "import", id: "x", offset: 0 } as const;
    expect(describeChoice(used(gone, true), [WALDEN]).noRepeat).toMatchObject({
      heading: "Choose a new text",
      why: "The file from your last session was deleted.",
      primary: "Choose a text",
    });
    expect(describeChoice(used(gone, false), [WALDEN]).noRepeat).toMatchObject({
      heading: "Your file is on another computer",
      why: "Files stay on the computer they were added to.",
      primary: "Choose a text",
    });
    expect(describeChoice(used(gone, false), []).noRepeat).toMatchObject({
      heading: "Your file is on another computer",
      why: "Files stay on the computer they were added to, and this one has none yet.",
      primary: "Add a file",
    });
  });

  it("names a finished book", () => {
    const choice = describeChoice(
      used({ kind: "import", id: "w", offset: 0 }),
      [{ ...WALDEN, offset: 1000 }],
    );
    expect(choice.noRepeat).toMatchObject({
      heading: "You finished Walden",
      primary: "Choose a text",
    });
  });
});

describe("the lead of Home", () => {
  it("sets the number of words or pieces apart from what it counts", () => {
    expect(describeChoice(used(WORDS), []).lead).toEqual({
      big: "25",
      headline: "words from the 1,000 most common",
    });
    const timed = used({ kind: "words", seed: 1, pool: 200, seconds: 60 });
    expect(describeChoice(timed, []).lead).toMatchObject({
      big: "60",
      headline: "seconds, words from the 200 most common",
    });
  });

  it("names a file and says where it continues", () => {
    const file = used({ kind: "import", id: "w", offset: 0 });
    expect(describeChoice(file, [WALDEN]).lead).toEqual({
      title: "Walden",
      body: "Continues at 36%.",
    });
    expect(describeChoice(file, [{ ...WALDEN, offset: 0 }]).lead.body).toBe(
      "From the beginning.",
    );
  });

  it("says why a setup cannot start again", () => {
    expect(describeChoice(used({ kind: "paste", chars: 5 }), []).lead).toEqual({
      title: "Paste a new text",
      body: "A pasted text is not kept, so the last one cannot start again.",
    });
  });
});

describe("code from a folder", () => {
  const SHOP = { id: "f1", name: "shop", path: "C:/shop", found: true };
  const own = (lang?: string, thisDevice = true): Used => ({
    mode: "code",
    source: { kind: "code_folder", id: "f1", typed: "go", lang },
    thisDevice,
  });

  it("repeats with the language that was asked for", () => {
    expect(describeChoice(own("go"), [], [SHOP])).toMatchObject({
      line: "Go from shop",
      noRepeat: null,
    });
    expect(describeChoice(own(), [], [SHOP]).line).toBe("Your code from shop");
  });

  it("claims nothing while the list is not known", () => {
    expect(describeChoice(own(), [])).toMatchObject({
      line: "Code from your folder",
      noRepeat: null,
    });
  });

  it("tells a moved, a removed and a distant folder apart", () => {
    const heading = (used: Used, folders = [SHOP]) =>
      describeChoice(used, [], folders).noRepeat?.heading;
    expect(heading(own(), [{ ...SHOP, found: false }])).toBe(
      "shop was not found",
    );
    expect(heading(own(), [])).toBe("Choose a folder with code");
    expect(heading(own("go", false), [])).toBe(
      "Your code is on another computer",
    );
    expect(describeChoice(own(), [], []).noRepeat?.primary).toBe(
      "Add a folder",
    );
    expect(
      describeChoice(own(), [], [{ ...SHOP, id: "f2" }]).noRepeat?.primary,
    ).toBe("Choose a folder");
  });

  it("says why a folder was not added", () => {
    expect(explainFolderError("this folder has no code to type")).toMatch(
      /^Nothing to type/,
    );
    expect(explainFolderError("disk")).toMatch(/could not be added/);
  });
});

describe("homeChoices", () => {
  it("offers the defaults before the first session", () => {
    const { primary, others } = homeChoices([], []);
    expect(primary.name).toBe("Adaptive");
    expect(primary.line).toBe("The brain picks the session");
    expect(others.map((row) => row.name)).toEqual([
      "Words",
      "Texts",
      "Code",
      "Symbols",
      "Zen",
    ]);
    expect(others[0].line).toBe("25 words from the 1,000 most common");
    expect(others[3].line).toBe("25 pieces with all symbols");
  });

  it("keeps a mode that starts at once when the primary cannot", () => {
    const { primary, others } = homeChoices(
      [used({ kind: "paste", chars: 5 })],
      [],
    );
    expect(primary.noRepeat).not.toBeNull();
    expect(others.every((row) => row.noRepeat === null)).toBe(true);
  });

  it("puts the recently used modes before the unused ones", () => {
    const { primary, others } = homeChoices(
      [used({ kind: "zen" }), used(WORDS)],
      [],
    );
    expect(primary.name).toBe("Zen");
    expect(others.map((row) => row.name)).toEqual([
      "Words",
      "Adaptive",
      "Texts",
      "Code",
      "Symbols",
    ]);
  });

  it("repeats the set and the length of Symbols, but not the focus", () => {
    const symbols = {
      kind: "symbols",
      seed: 9,
      set: "brackets",
      focus: "{",
      seconds: 60,
    } as const;
    const { primary } = homeChoices(
      [{ mode: "symbols", source: symbols, thisDevice: true }],
      [],
    );
    expect(primary.name).toBe("Symbols");
    expect(primary.line).toBe("60 seconds with brackets");
    expect(primary.noRepeat).toBeNull();
  });
});

describe("explainImportError", () => {
  it("picks the row for what the core said", () => {
    expect(explainImportError("this EPUB is protected by DRM").head).toBe(
      "This book is protected by DRM",
    );
    expect(
      explainImportError("the file has no text that can be typed").head,
    ).toBe("Nothing here can be typed yet");
    expect(explainImportError("zip error").head).toBe(
      "This file could not be read",
    );
  });
});
