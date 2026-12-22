import { describe, expect, it } from "vitest";
import {
  frameIsDue,
  hexToRgb,
  placeInCorner,
  placeInSlot,
  toShape,
  type Figure,
} from "./scene";

const FIGURE: Figure = {
  shape: "sphere",
  paint: "amber",
  x: 0.95,
  y: -60,
  size: 220,
};

describe("toShape", () => {
  it("puts the middle of the paper at zero, with y upwards", () => {
    const middle = { x: 0.5, y: 400, size: 220 };
    expect(toShape("sphere", middle, 1100, 800)).toEqual([0, 0, 0, 0.2]);
    const [, x, y] = toShape("sphere", FIGURE, 1100, 800);
    expect(x).toBeCloseTo(0.45);
    expect(y).toBeCloseTo(460 / 1100);
  });
});

describe("placeInCorner", () => {
  it("shrinks with a narrow window, down to 60%, and never grows", () => {
    expect(placeInCorner(FIGURE, 1920).size).toBeCloseTo(220);
    expect(placeInCorner(FIGURE, 880).size).toBeCloseTo(176);
    expect(placeInCorner(FIGURE, 500).size).toBeCloseTo(132);
  });
});

describe("placeInSlot", () => {
  // The page is scrolled by 100, so the paper starts above the window.
  const paper = { left: 0, top: -100, width: 1000, height: 700 };

  it("fits the slot and leans to the side it is told", () => {
    const slot = { left: 50, top: 0, width: 400, height: 200 };
    const start = placeInSlot(slot, paper, "start");
    expect(start.x).toBeCloseTo(0.15);
    expect(start.y).toBeCloseTo(200);
    expect(start.size).toBeCloseTo(176);
    expect(placeInSlot(slot, paper, "end").x).toBeCloseTo(0.35);
  });

  it("stands at the bottom of a slot taller than the largest figure", () => {
    const slot = { left: 0, top: 0, width: 500, height: 600 };
    const { y, size } = placeInSlot(slot, paper, "start");
    expect(size).toBeCloseTo(380 * 0.88);
    expect(y).toBeCloseTo(600 - 190 + 100);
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
