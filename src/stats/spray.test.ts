import { describe, expect, it } from "vitest";
import type { KeyRow } from "../typing/api";
import { keyHeat } from "./heat";
import {
  anyKeyMeasured,
  keyMarks,
  MAX_SPOTS,
  sprayNote,
  sprayText,
  spotsUnder,
} from "./spray";

function key(code: string, meanMs: number, more = {}): KeyRow {
  return {
    layout: "en-qwerty",
    code,
    presses: 100,
    samples: 100,
    mean_ms: meanMs,
    errors: 0,
    ...more,
  };
}

const EVEN = ["KeyA", "KeyS", "KeyD", "KeyF", "KeyJ"].map((code) =>
  key(code, 100),
);
const board = { left: 100, top: 50, width: 900, height: 300 };
const cap = (left: number, width = 60) => ({
  left,
  top: 60,
  width,
  height: 50,
});

describe("spotsUnder", () => {
  it("paints only the keys that stand out, the weakest first", () => {
    const spots = spotsUnder(
      [2, 3, 4, 5].map((step) => ({ box: cap(100 + step * 65), step })),
      board,
      false,
    );
    expect(spots.map((spot) => spot.density)).toEqual([1, 0.7, 0.4]);
    expect(spots[0]).toMatchObject({ x: 355, y: 35 });
  });

  it("paints thinner while there are few sessions", () => {
    const [spot] = spotsUnder([{ box: cap(100), step: 5 }], board, true);
    expect(spot.density).toBeCloseTo(0.6);
  });

  it("does not paint a wide key from end to end", () => {
    const [spot] = spotsUnder([{ box: cap(100, 400), step: 5 }], board, false);
    expect(spot.radius).toBeCloseTo(56);
  });

  it("keeps as many spots as the shader draws", () => {
    const keys = Array.from({ length: 40 }, (_, i) => ({
      box: cap(100 + i * 10),
      step: 3 + (i % 3),
    }));
    const spots = spotsUnder(keys, board, false);
    expect(spots).toHaveLength(MAX_SPOTS);
    expect(spots.filter((spot) => spot.density === 1)).toHaveLength(13);
  });
});

describe("keyMarks", () => {
  it("has the number of the chosen measure, and none for too few presses", () => {
    const heat = keyHeat([
      ...EVEN,
      key("KeyE", 151.4, { errors: 7 }),
      key("KeyQ", 900, { samples: 4, presses: 4 }),
    ]);
    expect(keyMarks(heat, "speed").get("KeyE")).toEqual({
      step: 5,
      value: "151",
      tip: "E: 151 ms, 7.0% errors",
    });
    expect(keyMarks(heat, "errors").get("KeyE")).toMatchObject({
      step: 5,
      value: "7.0",
    });
    expect(keyMarks(heat, "speed").get("KeyQ")).toMatchObject({
      step: null,
      value: undefined,
    });
  });
});

describe("sprayNote", () => {
  it("explains the paint and names the usual time", () => {
    expect(sprayNote([...EVEN, key("KeyE", 150)], "speed")).toBe(
      "Denser paint is slower. The number is the time in ms, and your usual key takes 100 ms.",
    );
    expect(
      sprayNote([...EVEN, key("KeyE", 100, { errors: 7 })], "errors"),
    ).toMatch(/^Denser paint has more errors\./);
  });

  it("says why there is no paint", () => {
    expect(sprayNote(EVEN, "speed")).toMatch(/usual 100 ms, so there is no/);
    expect(sprayNote(EVEN, "errors")).toMatch(/^No key has many errors/);
    expect(sprayNote([key("KeyA", 100, { samples: 1 })], "speed")).toBe(
      "No key has 5 presses to measure yet.",
    );
  });
});

describe("sprayText", () => {
  it("lists the five weakest keys in words", () => {
    expect(sprayText([...EVEN, key("KeyE", 150)], "speed")).toMatch(
      /^Slowest keys: E 150 ms, A 100 ms, (. 100 ms, ){2}. 100 ms\.$/,
    );
    expect(sprayText([], "errors")).toBe("");
  });
});

describe("anyKeyMeasured", () => {
  it("needs five presses of one key", () => {
    expect(anyKeyMeasured([key("KeyA", 200, { samples: 4 })])).toBe(false);
    expect(anyKeyMeasured([key("KeyA", 200, { samples: 5 })])).toBe(true);
    expect(anyKeyMeasured([])).toBe(false);
  });
});
