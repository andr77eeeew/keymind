import { describe, expect, it } from "vitest";
import {
  frameIsDue,
  hexToRgb,
  sceneInCorner,
  sceneInSlot,
  SHAPE_IDS,
  type FigureShape,
} from "./scene";

describe("sceneInCorner", () => {
  const place = { x: 0.95, y: -60, size: 220 };
  const size = (width: number) =>
    sceneInCorner("sphere", place, width).shape[3];

  it("shrinks with a narrow window, down to 60%, and never grows", () => {
    expect(size(1920)).toBeCloseTo(220 * 0.68);
    expect(size(880)).toBeCloseTo(176 * 0.68);
    expect(size(500)).toBeCloseTo(132 * 0.68);
  });

  it("stands at its share of the width", () => {
    const { shape } = sceneInCorner("sphere", place, 1000);
    expect(shape.slice(0, 3)).toEqual([SHAPE_IDS.sphere, 950, -60]);
  });

  it.each(["ribbons", "stripes", "dunes", "curtains"] as const)(
    "gives %s walls, or it would run over the text",
    (shape) => {
      const { room } = sceneInCorner(shape, place, 1100);
      expect(room[1] + room[3]).toBeLessThan(80);
      expect(room[0] - room[2]).toBeGreaterThan(1100 / 2);
    },
  );
});

describe("sceneInCorner over a text", () => {
  const place = { x: 0.94, y: -20, size: 382 };

  it.each(Object.keys(SHAPE_IDS) as FigureShape[])(
    "ends the paint of %s where the text begins",
    (shape) => {
      const { room } = sceneInCorner(shape, place, 720, 90);
      expect(room[1] + room[3]).toBeLessThanOrEqual(90);
      const free = sceneInCorner(shape, place, 720);
      expect(room[1] - room[3]).toBeCloseTo(free.room[1] - free.room[3]);
    },
  );
});

describe("sceneInSlot", () => {
  // The page is scrolled by 100, so the paper starts above the window.
  const paper = { left: 0, top: -100, width: 1000, height: 700 };

  it("fits a body in the slot and leans to the side it is told", () => {
    const slot = { left: 50, top: 0, width: 400, height: 200 };
    const [, x, y, size] = sceneInSlot("sphere", slot, paper, "start").shape;
    expect([x, y]).toEqual([150, 200]);
    expect(size).toBeCloseTo(136);
    expect(sceneInSlot("sphere", slot, paper, "end").shape[1]).toBe(350);
  });

  it("stands at the bottom of a slot taller than the largest body", () => {
    const slot = { left: 0, top: 0, width: 500, height: 600 };
    const [, , y, size] = sceneInSlot("sphere", slot, paper, "start").shape;
    expect(size).toBeCloseTo(460 * 0.68);
    expect(y).toBeCloseTo(600 - 230 + 100);
  });

  it("spreads a shape without an outline over the whole slot", () => {
    const slot = { left: 100, top: 0, width: 600, height: 300 };
    const { shape, room, edge } = sceneInSlot("dunes", slot, paper, "end");
    expect(shape.slice(1, 3)).toEqual([400, 250]);
    expect(room).toEqual([400, 250, 300, 150]);
    expect(edge).toBeCloseTo(72);
  });

  it.each(Object.keys(SHAPE_IDS) as FigureShape[])(
    "keeps the room of %s inside its slot",
    (shape) => {
      const slot = { left: 40, top: 20, width: 300, height: 170 };
      const { room, edge } = sceneInSlot(shape, slot, paper, "end");
      expect(room).toEqual([190, 205, 150, 85]);
      expect(edge).toBeGreaterThan(0);
      expect(edge).toBeLessThan(85);
    },
  );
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
