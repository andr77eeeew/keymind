import { describe, expect, it } from "vitest";
import type { BrainReport } from "../typing/api";
import { sideRows, verdict, weekTrends } from "./comparison";

const NONE = { sessions: 0, mean: 0, error: 0 };

/** 42 sessions with a result against 41, too close to call after the first look. */
function report(
  over: Partial<BrainReport> = {},
  compared: Partial<NonNullable<BrainReport["comparison"]>> = {},
): BrainReport {
  return {
    check: {
      passed: true,
      days: 40,
      needed_days: 21,
      student_ms: 44,
      trees_ms: 41,
    },
    comparison: {
      ml: { sessions: 42, mean: 0.021, error: 0.0062 },
      heuristic: { sessions: 41, mean: 0.016, error: 0.005 },
      looks: 1,
      winner: null,
      needed: 0.0257,
      ...compared,
    },
    weeks: [],
    waiting: 0,
    sides: {
      ml: { ended: 50, finished: 48, wpm: 55.4 },
      heuristic: { ended: 50, finished: 50, wpm: 56 },
    },
    look_every: 30,
    looks: 10,
    experiments: [],
    ...over,
  };
}

describe("verdict", () => {
  it("shows a close result as close", () => {
    expect(verdict(report(), true, true)).toEqual({
      tag: "Not conclusive yet",
      text: "Too close to call. The next verdict comes at 60 sessions each.",
      more: "ML is 0.5% ahead so far, and a verdict takes 2.6%.",
    });
    const behind = report({}, { ml: { ...NONE, mean: 0.01 } });
    expect(verdict(behind, true, true).more).toContain(
      "The heuristic is 0.6% ahead",
    );
    const level = report({}, { ml: { ...NONE, mean: 0.0158 } });
    expect(verdict(level, true, true).more).toBe(
      "The two are level so far, and a verdict takes 2.6%.",
    );
  });

  it("waits for the first look, and says what the sessions wait for", () => {
    const early = (waiting: number) =>
      verdict(
        report({ waiting }, { looks: 0, needed: null, ml: NONE }),
        true,
        true,
      );
    expect(early(0).tag).toBe("Too early to say");
    expect(early(0).text).toContain("30 sessions with a result");
    expect(early(0).more).toBeNull();
    expect(early(1).more).toBe("1 session waits for the seven days after it.");
    expect(early(6).more).toBe(
      "6 sessions wait for the seven days after them.",
    );
  });

  it("names the winner, whoever it is", () => {
    const won = (winner: "ml" | "heuristic") =>
      verdict(report({}, { winner }), true, true);
    expect(won("ml").tag).toBe("ML is ahead");
    expect(won("heuristic").tag).toBe("The heuristic is ahead");
    expect(won("ml").text).toContain("four sessions in five");
  });

  it("does not wait forever for a difference", () => {
    const last = verdict(report({}, { looks: 10 }), true, true);
    expect(last.tag).toBe("No clear difference");
  });

  it("says who picks when nothing is compared", () => {
    const tag = (over: Partial<BrainReport>, ml = true, compare = true) =>
      verdict(report(over), ml, compare).tag;
    expect(tag({}, false)).toBe("ML is off");
    expect(tag({}, true, false)).toBe("Not comparing");
    expect(tag({ check: null, comparison: null })).toBe("Learning");
    // The switch explains more than the training that it makes pointless.
    expect(tag({ check: null, comparison: null }, false)).toBe("ML is off");

    const stopped = (winner: "ml" | "heuristic" | null) =>
      verdict(report({}, { winner }), true, false).text;
    expect(stopped("heuristic")).toContain("The heuristic picks every session");
    expect(stopped(null)).toContain("ML picks every session");
  });

  it("explains what ML waits for", () => {
    const check = { passed: false, days: 9, needed_days: 21 };
    const none = { student_ms: null, trees_ms: null };
    const early = verdict(report({ check: { ...check, ...none } }), true, true);
    expect(early.tag).toBe("Still on the heuristic");
    expect(early.more).toBe("9 of 21 days so far.");

    const failed = { ...check, days: 30, student_ms: 44.04, trees_ms: 43.9 };
    expect(verdict(report({ check: failed }), true, true).more).toBe(
      "On your last 14 days it was typically 43.9 ms off, and the averages 44.0 ms.",
    );
  });
});

describe("side rows", () => {
  it("show both sides, with the doubt beside the gain", () => {
    expect(sideRows(report())).toEqual([
      {
        name: "ML",
        sessions: "42 of 50",
        gain: "2.1% ± 0.6",
        finished: "96%",
        wpm: "55",
      },
      {
        name: "Heuristic",
        sessions: "41 of 50",
        gain: "1.6% ± 0.5",
        finished: "100%",
        wpm: "56",
      },
    ]);
  });

  it("show a loss as a loss, and nothing where nothing is known", () => {
    const early = report(
      {
        sides: {
          ml: { ended: 3, finished: 1, wpm: 50 },
          heuristic: { ended: 0, finished: 0, wpm: null },
        },
      },
      { ml: { sessions: 1, mean: -0.0312, error: 0 }, heuristic: NONE },
    );
    const [ml, heuristic] = sideRows(early);
    expect(ml).toMatchObject({ sessions: "1 of 3", gain: "−3.1%" });
    expect(heuristic).toEqual({
      name: "Heuristic",
      sessions: "0 of 0",
      gain: "—",
      finished: "—",
      wpm: "—",
    });
    const nothing = { ended: 0, finished: 0, wpm: null };
    expect(
      sideRows(report({ sides: { ml: nothing, heuristic: nothing } })),
    ).toEqual([]);
    // While the brain still learns, the sessions are known and their results are not.
    const learning = report({ check: null, comparison: null });
    expect(sideRows(learning)[0]).toMatchObject({
      sessions: "0 of 50",
      gain: "—",
    });
  });
});

describe("weekly chart", () => {
  const week = (
    start: string,
    ml: number | null,
    heuristic: number | null,
  ) => ({
    start,
    ml,
    heuristic,
  });

  it("is in percent, with no gain always in sight", () => {
    const trends = weekTrends(
      report({
        weeks: [
          week("2027-01-04", 0.02, null),
          week("2027-01-11", null, null),
          week("2027-01-18", 0.034, -0.012),
        ],
      }),
    );
    expect(trends?.ml.dates).toHaveLength(3);
    expect(trends?.ml.values).toEqual([2, null, expect.closeTo(3.4)]);
    expect(trends?.heuristic.values).toEqual([
      null,
      null,
      expect.closeTo(-1.2),
    ]);
    expect(trends?.range).toEqual({ min: -2, max: 4 });
  });

  it("needs two points for a line", () => {
    expect(weekTrends(report())).toBeNull();
    const apart = [
      week("2027-01-04", 0.02, null),
      week("2027-01-11", null, 0.01),
    ];
    expect(weekTrends(report({ weeks: apart }))).toBeNull();
  });
});
