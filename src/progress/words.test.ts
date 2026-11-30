import { describe, expect, it } from "vitest";
import type { SessionXp } from "../typing/api";
import { bandLines, levelOfId, xpRows } from "./words";

function xp(fields: Partial<SessionXp>): SessionXp {
  return {
    mode: "adaptive",
    reason: "completed",
    practice_ms: 186_000,
    accuracy: 97,
    base: 31,
    bonus: 12,
    xp: 42,
    new_level: null,
    ...fields,
  };
}

describe("xpRows", () => {
  it("reads like the summary mockup for an adaptive session", () => {
    expect(xpRows(xp({ practice_ms: 180_000, base: 30, xp: 41 }))).toEqual([
      { label: "3 min of practice", value: "30" },
      { label: "Accuracy 97%", value: "× 0.97" },
      { label: "Gain on the focus key", value: "+12" },
      { label: "Earned", value: "41 XP", total: true },
    ]);
  });

  it("shows a part of a minute with one decimal", () => {
    expect(xpRows(xp({}))[0]).toEqual({
      label: "3.1 min of practice",
      value: "31",
    });
  });

  it("has no focus row outside the adaptive mode", () => {
    const labels = xpRows(xp({ mode: "words", bonus: 0 })).map(
      (row) => row.label,
    );
    expect(labels).not.toContain("Gain on the focus key");
  });

  it("gives Zen its fixed factor instead of accuracy", () => {
    expect(xpRows(xp({ mode: "zen", accuracy: null, bonus: 0 }))[1]).toEqual({
      label: "Zen, nothing to check",
      value: "× 0.5",
    });
  });

  it("says why a short session earned nothing", () => {
    expect(
      xpRows(xp({ practice_ms: 9_000, base: 0, bonus: 0, xp: 0 })),
    ).toEqual([
      { label: "Under 10 s of practice", value: "0" },
      { label: "Earned", value: "0 XP", total: true },
    ]);
  });
});

describe("bandLines", () => {
  it("puts a level on the right, in the accent", () => {
    expect(bandLines({ ts: "t", id: "level-15", kind: "level" })).toMatchObject(
      { title: "Level 15", side: "right", level: true },
    );
  });

  it("skips what this version does not know", () => {
    expect(bandLines({ ts: "t", id: "x", kind: "unknown" })).toBeNull();
    expect(bandLines({ ts: "t", id: "level-x", kind: "level" })).toBeNull();
  });

  it("reads the level from its id", () => {
    expect(levelOfId("level-2")).toBe(2);
    expect(levelOfId("quest-level-2")).toBeNull();
  });
});
