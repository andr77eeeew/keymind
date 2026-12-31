import { describe, expect, it } from "vitest";
import type { Race, SessionChallenge, SessionTarget } from "./api";
import { summaryOpening, type Opening, type Outcome } from "./opening";
import type { SummaryContent } from "./summary";

const CONTENT: SummaryContent = {
  heading: "Session complete",
  sub: "Words, 25 words from the 1,000 most common",
  figures: [
    { value: "58", label: "WPM" },
    { value: "97.2%", label: "Accuracy" },
    { value: "00:27", label: "Time" },
  ],
  note: "",
};

function open(over: Partial<Outcome>): Opening {
  return summaryOpening({
    content: CONTENT,
    targets: [],
    challenge: null,
    race: null,
    ...over,
  });
}

function text(spans: { text: string }[] | undefined): string {
  return (spans ?? []).map((span) => span.text).join("");
}

function target(
  gram: string,
  expected_ms: number | null,
  ms: number | null,
  samples = 20,
): SessionTarget {
  return {
    gram,
    before_ms: expected_ms,
    expected_ms,
    presses: 25,
    samples,
    ms,
    errors: 1,
  };
}

describe("a plain summary", () => {
  it("opens with the speed and does not repeat it", () => {
    const shown = open({});
    expect([shown.label, shown.big, text(shown.headline)]).toEqual([
      "Session complete",
      "58",
      "WPM",
    ]);
    expect(text(shown.body)).toBe(CONTENT.sub);
    expect(shown.figures.map((figure) => figure.label)).toEqual([
      "Accuracy",
      "Time",
    ]);
  });

  it("holds the result back while it is counted", () => {
    const shown = open({ waiting: true, targets: [target("e", 412, 388)] });
    expect(shown.big).toBeUndefined();
    expect(shown.title).toBe("Session complete");
    expect(shown.figures).toHaveLength(3);
  });
});

describe("the focus", () => {
  it("opens the summary when it got faster", () => {
    const shown = open({
      targets: [
        target("e", 412, 388),
        target("he", 376, 380),
        target("re", 398, 371),
        target("de", 380, 300, 2),
      ],
    });
    expect(shown.big).toBe("24");
    expect(shown.headline).toEqual([
      { text: "ms faster on " },
      { text: "e", as: "gram" },
    ]);
    expect(text(shown.body)).toBe(
      `${CONTENT.sub}. re sped up too, by 27 ms. he was 4 ms slower this time.`,
    );
    expect(shown.figures).toHaveLength(3);
  });

  it("leaves the opening to the speed when it did not", () => {
    for (const targets of [
      [target("e", 400, 412)],
      [target("e", 400.2, 399.8)],
      [target("e", null, 300)],
      [target("e", 400, 300, 2)],
    ]) {
      expect(open({ targets }).big).toBe("58");
    }
  });

  it("sets a symbol in the code font, in the sub too", () => {
    const content = {
      ...CONTENT,
      sub: "Symbols, brackets, focus on (. Today, 12:04.",
      symbol: "(",
    };
    const shown = open({ content, targets: [target("(", 312, 288)] });
    expect(shown.headline?.[1]).toEqual({ text: "(", as: "code" });
    expect(shown.body).toEqual([
      { text: "Symbols, brackets, focus on " },
      { text: "(", as: "code" },
      { text: ". Today, 12:04." },
    ]);
  });
});

describe("a challenge", () => {
  const run = (over: Partial<SessionChallenge>): SessionChallenge => ({
    id: "sudden-death",
    title: "Sudden death",
    kind: "sudden_death",
    unit: "chars",
    result: { value: 512, passed: null },
    best_before: null,
    ...over,
  });

  it("opens with its result and marks a new best", () => {
    const shown = open({ challenge: run({}) });
    expect([shown.label, shown.big, text(shown.headline)]).toEqual([
      "Sudden death",
      "512",
      "characters",
    ]);
    expect(text(shown.body)).toBe("The first error ended the run. New best");
    expect(shown.body[2].as).toBe("mark");
  });

  it("names the best it did not beat", () => {
    const shown = open({
      challenge: run({
        result: { value: 212, passed: null },
        best_before: { value: 512, passed: null },
      }),
    });
    expect(text(shown.body)).toBe(
      "The first error ended the run. Your best: 512 characters.",
    );
  });

  it("says when No errors did not pass", () => {
    const shown = open({
      challenge: run({
        title: "No errors",
        kind: "no_errors",
        result: { value: 87, passed: false },
        best_before: { value: 312, passed: true },
      }),
    });
    expect([shown.title, text(shown.headline), text(shown.body)]).toEqual([
      "Not passed",
      "87 characters before the first error",
      "Your best: 312 characters.",
    ]);
  });

  it("does not repeat the accuracy of a Blind run", () => {
    const shown = open({
      challenge: run({
        kind: "blind",
        unit: "percent",
        result: { value: 97.23, passed: null },
      }),
    });
    expect(shown.big).toBe("97.2%");
    expect(shown.figures.map((figure) => figure.label)).toEqual([
      "WPM",
      "Time",
    ]);
  });

  it("keeps the speed of a ladder run apart from the step it held", () => {
    const shown = open({
      challenge: run({
        kind: "speed_ladder",
        unit: "wpm",
        result: { value: 45, passed: null },
      }),
    });
    expect([shown.big, text(shown.headline)]).toEqual(["45", "WPM held"]);
    expect(shown.figures[0].label).toBe("WPM");
  });

  it("has no result when it was left early", () => {
    const shown = open({ challenge: run({ result: null }) });
    expect(shown.title).toBe("Session ended early");
    expect(text(shown.body)).toBe(
      "Left before the end, so this run has no result.",
    );
  });

  it("shows the date of a saved run instead of the best", () => {
    const content = { ...CONTENT, sub: `${CONTENT.sub}. Nov 3, 12:30.` };
    expect(text(open({ content, challenge: run({}), past: true }).body)).toBe(
      "The first error ended the run. Nov 3, 12:30.",
    );
  });
});

describe("a race", () => {
  const race = (won: boolean | null, margin_ms: number): Race => ({
    ghost: "g",
    ghost_ms: 30_000,
    duration_ms: 30_000,
    won,
    margin_ms,
  });

  it("opens with the margin either way", () => {
    const won = open({ race: race(true, 1800) });
    expect([won.label, won.big, text(won.headline)]).toEqual([
      "You beat your ghost",
      "1.8",
      "seconds faster than your ghost",
    ]);
    const lost = open({ race: race(false, 2420) });
    expect([lost.label, lost.big, text(lost.headline)]).toEqual([
      "Your ghost was faster",
      "2.4",
      "seconds behind your ghost",
    ]);
  });

  it("never shows a margin of 0.0 seconds", () => {
    expect(open({ race: race(true, 20) }).title).toBe("You beat your ghost");
    expect(open({ race: race(false, 0) }).title).toBe("A tie with your ghost");
  });

  it("has no result when it was left early", () => {
    const shown = open({ race: race(null, 0) });
    expect(shown.title).toBe("Session ended early");
    expect(text(shown.body)).toContain("so the race has no result.");
  });
});
