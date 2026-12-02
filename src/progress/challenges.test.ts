import { describe, expect, it } from "vitest";
import type { GhostItem, Race, SessionChallenge } from "../typing/api";
import {
  amountText,
  beats,
  challengeLines,
  ghostRow,
  raceLine,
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

  const challenge = (
    result: SessionChallenge["result"],
    before: SessionChallenge["best_before"],
  ): SessionChallenge => ({
    id: "speed-ladder",
    title: "Speed ladder",
    kind: "speed_ladder",
    unit: "wpm",
    result,
    best_before: before,
  });

  it("marks a new best and otherwise names the old one", () => {
    expect(
      challengeLines(challenge({ value: 45, passed: null }, null)),
    ).toEqual({ result: "45 WPM", best: "New best", newBest: true });
    expect(
      challengeLines(
        challenge({ value: 40, passed: null }, { value: 50, passed: null }),
      ),
    ).toEqual({ result: "40 WPM", best: "Your best: 50 WPM", newBest: false });
    expect(challengeLines(challenge(null, null))).toBeNull();
  });
});

describe("ghost races", () => {
  const race = (won: boolean | null, margin_ms: number): Race => ({
    ghost: "g",
    ghost_ms: 30_000,
    duration_ms: 30_000,
    won,
    margin_ms,
  });

  it("words the margin either way", () => {
    expect(raceLine(race(true, 1800))).toBe("You beat your ghost by 1.8 s");
    expect(raceLine(race(false, 420))).toBe("Your ghost was 0.4 s faster");
    expect(raceLine(race(false, 0))).toBe("A tie with your ghost");
    expect(raceLine(race(null, 0))).toBeNull();
  });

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
      best: "71 WPM",
    });
  });
});
