import { describe, expect, it } from "vitest";
import type { SessionRow } from "../typing/api";
import { testFigures } from "./test";

describe("the starting test figures", () => {
  it("are WPM, accuracy and rhythm evenness", () => {
    const row = {
      sid: "t1",
      reason: "completed",
      duration_ms: 60000,
      chars: 200,
      correct: 190,
      backspaces: 3,
      cpm: 200,
      wpm: 40.4,
      accuracy: 93.2,
      rhythm: 61.4,
      ts: "2026-11-06T10:00:00+02:00",
      mode: "test",
      source: null,
      targets: [],
      details: null,
    } satisfies SessionRow;
    expect(testFigures(row)).toEqual([
      { value: "40", label: "WPM" },
      { value: "93.2%", label: "Accuracy" },
      { value: "61%", label: "Rhythm evenness" },
    ]);
  });
});
