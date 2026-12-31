import { describe, expect, it } from "vitest";
import { SHAPE_IDS } from "./scene";
import {
  atFifth,
  fifthsDone,
  sampleOf,
  typingFigure,
  typingPlace,
  TYPING_FIGURES,
} from "./typing";

describe("typingFigure", () => {
  it("follows the mode until the user chooses", () => {
    expect(typingFigure("words", "mode", "figure")).toEqual({
      shape: "ribbons",
      paint: "amber",
    });
    expect(typingFigure("zen", "mode", "figure").shape).toBe("glow");
  });

  it("takes a figure with its usual paint, and a paint for any figure", () => {
    expect(typingFigure("words", "dunes", "figure")).toEqual({
      shape: "dunes",
      paint: "blue",
    });
    expect(typingFigure("words", "dunes", "teal").paint).toBe("teal");
    expect(typingFigure("words", "mode", "coral")).toEqual({
      shape: "ribbons",
      paint: "coral",
    });
  });
});

describe("typingFigure in Zen", () => {
  it("is pale, unless it is the glow that Zen has anyway", () => {
    expect(typingFigure("zen", "fan", "figure").density).toBeLessThan(0.5);
    expect(typingFigure("zen", "mode", "teal").density).toBeUndefined();
    expect(typingFigure("words", "fan", "figure").density).toBeUndefined();
  });
});

describe("the choice in Settings", () => {
  it("offers every shape there is", () => {
    expect([...TYPING_FIGURES].sort()).toEqual(
      ["mode", ...Object.keys(SHAPE_IDS)].sort(),
    );
  });

  it("shows several modes for By mode and one figure for a figure", () => {
    expect(sampleOf("mode", "figure").map((f) => f.shape)).toEqual([
      "halo",
      "ribbons",
      "fan",
      "stripes",
    ]);
    expect(sampleOf("mode", "teal").every((f) => f.paint === "teal")).toBe(
      true,
    );
    expect(sampleOf("rings", "figure")).toEqual([
      { shape: "rings", paint: "teal" },
    ]);
  });
});

describe("typingPlace", () => {
  it("puts only the glow of Zen over the middle", () => {
    expect(typingPlace("zen", "glow").x).toBe(0.5);
    expect(typingPlace("zen", "sphere").x).toBeGreaterThan(0.9);
    expect(typingPlace("words", "glow").x).toBeGreaterThan(0.9);
  });
});

describe("fifthsDone", () => {
  it("counts whole fifths of the text", () => {
    expect(
      [0, 0.19, 0.2, 0.6, 0.99, 1].map((p) => fifthsDone(p, false)),
    ).toEqual([0, 0, 1, 3, 4, 5]);
  });

  it("counts the time that has gone, not the time that is left", () => {
    expect([1, 0.8, 0.5, 0].map((p) => fifthsDone(p, true))).toEqual([
      0, 1, 2, 5,
    ]);
  });
});

describe("atFifth", () => {
  const halo = { shape: "halo", paint: "lilac" } as const;

  it("adds paint and turns the light, up to the whole figure", () => {
    const steps = [0, 1, 2, 3, 4, 5].map((n) => atFifth(halo, n, false));
    const densities = steps.map((step) => step.density ?? 0);
    expect(densities).toEqual([...densities].sort((a, b) => a - b));
    expect(densities[5]).toBeCloseTo(1);
    expect(new Set(steps.map((step) => step.turn)).size).toBe(6);
  });

  it("adds a sheet to a fan", () => {
    const fan = { shape: "fan", paint: "blue" } as const;
    expect(atFifth(fan, 0, false).sheets).toEqual({ total: 6, landed: 1 });
    expect(atFifth(fan, 5, false).sheets).toEqual({ total: 6, landed: 6 });
  });

  it("fades on a pause", () => {
    expect(atFifth(halo, 5, true).density).toBeCloseTo(0.4);
  });
});
