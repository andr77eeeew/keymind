import { describe, expect, it } from "vitest";
import type { GhostItem } from "../typing/api";
import {
  amountText,
  beats,
  ghostRow,
  resultFigure,
  resultText,
  textLabel,
} from "./challenges";

describe("challenge results", () => {
  it("words each unit", () => {
    expect(amountText("chars", 312)).toBe("312 characters");
    expect(amountText("chars", 1)).toBe("1 character");
    expect(amountText("chars", 1200)).toBe("1,200 characters");
    expect(amountText("percent", 96.54)).toBe("96.5%");
    expect(amountText("percent", 100)).toBe("100%");
    expect(amountText("wpm", 62.4)).toBe("62 WPM");
  });

  it("says when a No errors run did not pass", () => {
    expect(resultText("chars", { value: 87, passed: false })).toBe(
      "Not passed, 87 characters",
    );
    expect(resultText("chars", { value: 312, passed: true })).toBe(
      "312 characters",
    );
    expect(resultText("wpm", null)).toBe("—");
  });

  it("splits a best run into a figure and what it counts", () => {
    expect(resultFigure("chars", { value: 1312, passed: true })).toEqual({
      value: "1,312",
      of: "characters",
    });
    expect(resultFigure("chars", { value: 87, passed: false })).toEqual({
      value: "87",
      of: "characters, not passed",
    });
    expect(resultFigure("percent", { value: 94.2, passed: null })).toEqual({
      value: "94.2%",
      of: "accuracy",
    });
    expect(resultFigure("wpm", { value: 45, passed: null })).toEqual({
      value: "45",
      of: "WPM",
    });
    expect(resultFigure("wpm", null)).toBeNull();
  });

  it("ranks a passed run above a longer failed one, like the core", () => {
    const failed = { value: 400, passed: false };
    const passed = { value: 300, passed: true };
    expect(beats(passed, failed)).toBe(true);
    expect(beats(failed, passed)).toBe(false);
    expect(beats(passed, passed)).toBe(false);
    expect(
      beats({ value: 50, passed: null }, { value: 45, passed: null }),
    ).toBe(true);
  });
});

describe("ghost races", () => {
  it("names the text a ghost ran on", () => {
    expect(
      textLabel(
        { kind: "passage", id: "p1" },
        "Henry David Thoreau, Walden (1854)",
      ),
    ).toBe("Walden");
    expect(textLabel({ kind: "passage", id: "p1" }, null)).toBe(
      "A passage no longer in the app",
    );
    expect(
      textLabel({ kind: "words", seed: 1, pool: 1000, count: 25 }, null),
    ).toBe("25 words, top 1,000");
  });

  it("builds a row of the Ghost table", () => {
    const item: GhostItem = {
      sid: "s1",
      device: "d",
      ts: "2026-10-29T10:00:00+02:00",
      date: "2026-10-29",
      mode: "words",
      source: { kind: "words", seed: 1, pool: 200, count: 50 },
      duration_ms: 40_000,
      wpm: 70.6,
      accuracy: 97,
      runs: 3,
      last_ts: "2026-11-01T10:00:00+02:00",
      passage_source: null,
    };
    expect(ghostRow(item, new Date("2026-12-01T12:00:00"))).toEqual({
      sid: "s1",
      text: "50 words, top 200",
      set: "Ghost set on Oct 29.",
      best: { value: "71", of: "WPM" },
    });
  });
});
