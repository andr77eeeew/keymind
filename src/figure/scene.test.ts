import { describe, expect, it } from "vitest";
import { frameIsDue, hexToRgb, placeFigure, type Figure } from "./scene";

const FIGURE: Figure = {
  shape: "sphere",
  paint: "amber",
  x: 0.95,
  y: -60,
  size: 220,
};

describe("placeFigure", () => {
  it("puts the middle of the paper at zero, with y upwards", () => {
    const middle = { ...FIGURE, x: 0.5, y: 400 };
    expect(placeFigure(middle, 1100, 800)).toEqual([0, 0, 0, 0.2]);
    const [, x, y] = placeFigure(FIGURE, 1100, 800);
    expect(x).toBeCloseTo(0.45);
    expect(y).toBeCloseTo(460 / 1100);
  });

  it("shrinks with a narrow window, down to 60%, and never grows", () => {
    const pixels = (width: number) =>
      placeFigure(FIGURE, width, 800)[3] * width;
    expect(pixels(1920)).toBeCloseTo(220);
    expect(pixels(880)).toBeCloseTo(176);
    expect(pixels(500)).toBeCloseTo(132);
  });
});

describe("hexToRgb", () => {
  it("reads a token and falls back on anything else", () => {
    expect(hexToRgb(" #ff0080 ", [0, 0, 0])).toEqual([1, 0, 128 / 255]);
    expect(hexToRgb("", [0.1, 0.2, 0.3])).toEqual([0.1, 0.2, 0.3]);
    expect(hexToRgb("rgb(1, 2, 3)", [0, 0, 0])).toEqual([0, 0, 0]);
  });
});

describe("frameIsDue", () => {
  /** Frames drawn in a second on a screen that offers `hz` of them. */
  function drawn(hz: number, calm: boolean): number {
    let last = 0;
    let count = 0;
    for (let i = 1; i <= hz; i += 1) {
      const now = (i * 1000) / hz;
      if (frameIsDue(now - last, calm)) {
        last = now;
        count += 1;
      }
    }
    return count;
  }

  it("rests at 30 frames a second or less and never passes 72", () => {
    expect(drawn(60, true)).toBe(30);
    expect(drawn(60, false)).toBe(60);
    expect(drawn(144, true)).toBeLessThanOrEqual(36);
    expect(drawn(144, false)).toBeLessThanOrEqual(72);
  });
});
