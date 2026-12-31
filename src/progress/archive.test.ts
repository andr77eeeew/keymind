import { describe, expect, it } from "vitest";
import { importNote, keptNote } from "./archive";

const note = (sessions: number | null, texts: number) =>
  importNote({ sessions, texts, diverged: 0 });

describe("the note about an import", () => {
  it("names only what was added", () => {
    expect(note(1204, 2)).toBe("Added 1,204 sessions and 2 texts.");
    expect(note(1, 0)).toBe("Added 1 session.");
    expect(note(0, 1)).toBe("Added 1 text.");
    expect(note(0, 0)).toBe(
      "This ZIP has no sessions or texts that are not here already.",
    );
  });

  it("does not guess a number when the statistics failed", () => {
    expect(note(null, 0)).toBe(
      "Added the journals, but the statistics could not be worked out.",
    );
    expect(note(null, 3)).toBe(
      "Added the journals and 3 texts, but the statistics could not be worked out.",
    );
  });

  it("says what was kept", () => {
    expect(keptNote(1)).toMatch(/^1 journal file in the ZIP does not/);
    expect(keptNote(2)).toMatch(/^2 journal files in the ZIP do not/);
  });
});
