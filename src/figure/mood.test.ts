import { describe, expect, it } from "vitest";
import {
  figureNow,
  imported,
  importing,
  newsText,
  sheetsFor,
  sheetsLeft,
  type Happening,
} from "./mood";
import type { Figure } from "./scene";

const OWN: Figure = { shape: "halo", paint: "lilac" };
const NOTHING: Happening = {
  error: false,
  reading: null,
  notAdded: false,
  rebuilding: false,
};
const reading = { total: 4, landed: 2 };

describe("figureNow", () => {
  it("keeps the figure of the screen while nothing happens", () => {
    expect(figureNow(OWN, NOTHING)).toBe(OWN);
  });

  it("puts an error before an import, and an import before a rebuild", () => {
    const all = { error: true, reading, notAdded: false, rebuilding: true };
    expect(figureNow(OWN, all)).toEqual({ shape: "halo", paint: "coral" });
    expect(figureNow(OWN, { ...all, error: false })).toEqual({
      shape: "fan",
      paint: "blue",
      sheets: reading,
    });
    expect(
      figureNow(OWN, { ...all, error: false, reading: null }),
    ).toMatchObject({ shape: "rings", spreading: true });
  });

  it("paints the fan coral when files were left out", () => {
    expect(figureNow(OWN, { ...NOTHING, reading, notAdded: true })?.paint).toBe(
      "coral",
    );
  });

  it("leaves bare paper bare", () => {
    expect(figureNow(null, { ...NOTHING, error: true, reading })).toBeNull();
  });
});

describe("the sheets of an import", () => {
  it("are a whole fan for one file", () => {
    expect(sheetsFor(1, 0)).toEqual({ total: 4, landed: 4 });
  });

  it("are one for each file, and the one being read hangs", () => {
    expect(sheetsFor(3, 0)).toEqual({ total: 3, landed: 0.5 });
    expect(sheetsFor(3, 2)).toEqual({ total: 3, landed: 2.5 });
    expect(sheetsFor(3, 3)).toEqual({ total: 3, landed: 3 });
  });

  it("stay readable for many files", () => {
    expect(sheetsFor(40, 40)).toEqual({ total: 8, landed: 8 });
    expect(sheetsFor(40, 20).landed).toBeCloseTo(4.1);
  });

  it("keep what got in, and at least one to paint", () => {
    expect(sheetsLeft(3, 1)).toEqual({ total: 3, landed: 2 });
    expect(sheetsLeft(1, 1)).toEqual({ total: 4, landed: 1 });
  });
});

describe("the words of an import", () => {
  it("name the file, and count when there are several", () => {
    expect(newsText(importing(["Walden.epub"], 0))).toBe("Importing Walden");
    expect(newsText(importing(["a.txt", "b.TXT"], 1))).toBe(
      "Importing b, 2 of 2",
    );
  });

  it("say how it ended", () => {
    const text = (names: string[], failed: string[]) =>
      newsText(imported(names, failed));
    expect(text(["Walden.epub"], [])).toBe("Walden added");
    expect(text(["a.txt", "b.txt"], [])).toBe("2 files added");
    expect(text(["a.txt", "b.txt"], ["b.txt"])).toBe("b was not added");
    expect(text(["a", "b", "c"], ["a", "b"])).toBe(
      "2 of 3 files were not added",
    );
    expect(imported(["a.txt"], ["a.txt"]).bad).toBe(true);
  });
});
