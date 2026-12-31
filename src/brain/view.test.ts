import { describe, expect, it } from "vitest";
import type {
  BrainTarget,
  BrainView,
  Estimate,
  SessionTarget,
} from "../typing/api";
import {
  brainHeadline,
  chosenBy,
  drivers,
  whyDue,
  letterRows,
  lettersLine,
  nextLead,
  recipeLines,
  targetGain,
  targetLines,
  whyLine,
} from "./view";

function target(
  gram: string,
  expected: number | null,
  ms: number | null,
  samples = 20,
  presses = 25,
  errors = 1,
): SessionTarget {
  return {
    gram,
    // Practice text is slower, so the bare estimate must show up nowhere.
    before_ms: expected === null ? null : expected - 30,
    expected_ms: expected,
    presses,
    samples,
    ms,
    errors,
  };
}

function estimate(over: Partial<Estimate> = {}): Estimate {
  return {
    ms: 300,
    ms_upper: 320,
    error: 0.02,
    error_upper: 0.03,
    confidence: 0.9,
    samples: 40,
    total_samples: 40,
    mastered: true,
    ...over,
  };
}

function brainTarget(
  gram: string,
  over: Partial<Estimate> = {},
  meets = false,
): BrainTarget {
  return {
    gram,
    estimate: estimate(over),
    last_date: "2026-11-05",
    meets_bar: meets,
  };
}

function view(over: Partial<BrainView> = {}): BrainView {
  const focus = brainTarget("e", { ms: 412, ms_upper: 450 });
  return {
    brain: "heuristic",
    compare: false,
    letters: { open: ["e", "t"], next: "a", new: [] },
    focus: "e",
    reason: "slow",
    targets: [focus],
    review: [],
    why: {},
    open_keys: [focus, brainTarget("t", {}, true)],
    chars_per_minute: 200,
    shares: { focus: 0.6, review: 0, general: 0.4 },
    minutes: 3,
    bar: { ms: 342.857, errors: 0.05, samples: 5 },
    informed: true,
    known: true,
    ...over,
  };
}

describe("target lines", () => {
  it("show what was expected, this session, the errors and the change", () => {
    expect(targetLines([target("e", 412.4, 388.2)])).toEqual([
      {
        gram: "e",
        note: "412 ms expected, 388 ms now. 4.0% errors",
        change: "−24",
      },
    ]);
    expect(targetLines([target("he", 376, 380)])[0].change).toBe("+4");
    expect(targetLines([target("e", 400.2, 399.8)])[0].change).toBe("0");
  });

  it("leave out a time from too few samples and a value the brain did not know", () => {
    expect(
      targetLines([
        target("e", 400, 350, 4),
        target("te", null, 300),
        target("ae", 380, null, 0, 0, 0),
      ]).map(({ note, change }) => [note, change]),
    ).toEqual([
      ["Too few samples to say. 4.0% errors", "—"],
      ["300 ms now, not measured before. 4.0% errors", "—"],
      ["Too few samples to say", "—"],
    ]);
  });
});

describe("target gain", () => {
  it("is the focus key's change, None without one, and a dash in other modes", () => {
    expect(targetGain("adaptive", [target("e", 412, 388)])).toEqual({
      gram: "e",
      text: "−24 ms",
    });
    expect(targetGain("adaptive", [target("e", null, 388)])).toEqual({
      gram: null,
      text: "None",
    });
    expect(targetGain("adaptive", [])).toEqual({ gram: null, text: "None" });
    expect(targetGain("words", [])).toEqual({ gram: null, text: "—" });
    expect(targetGain("symbols", [target("{", 500, 410)])).toEqual({
      gram: "{",
      text: "−90 ms",
    });
  });
});

describe("why this session", () => {
  it("names the figure the choice rests on", () => {
    expect(whyLine(view())).toBe(
      "e takes about 412 ms, and the bar is 343 ms.",
    );
    const unsure = view({
      targets: [brainTarget("e", { ms: 330, ms_upper: 380 })],
    });
    expect(whyLine(unsure)).toBe(
      "e takes about 330 ms but may take up to 380 ms. The bar is 343 ms.",
    );
    const errors = view({
      reason: "errors",
      targets: [brainTarget("e", { error: 0.072 })],
    });
    expect(whyLine(errors)).toBe(
      "e is wrong 7.2% of the time, and the bar is 5%.",
    );
  });

  it("explains a new letter", () => {
    const fresh = view({
      reason: "new",
      letters: { open: ["e", "s"], next: null, new: ["s"] },
      focus: "s",
      targets: [brainTarget("s", { samples: 0 })],
    });
    expect(whyLine(fresh)).toBe(
      "s has just opened, so it needs its first samples.",
    );
    expect(whyLine({ ...fresh, letters: { ...fresh.letters, new: [] } })).toBe(
      "s has too few recent samples to judge, so it comes first.",
    );
  });
});

describe("the Brain screen", () => {
  it("lists the recipe with its shares and length", () => {
    expect(recipeLines(view())).toEqual([
      { label: "Words with e", value: "60%" },
      { label: "Review, nothing is due", value: "0%" },
      { label: "Any open letters", value: "40%" },
      { label: "About this long", value: "3 min" },
    ]);
  });

  it("puts each open letter against the bar", () => {
    const rows = letterRows(
      view({
        open_keys: [
          brainTarget("e", { ms: 412 }),
          brainTarget("t", {}, true),
          brainTarget("a", { samples: 2 }),
          brainTarget("n", { samples: 0, total_samples: 0 }),
          brainTarget("o", { error: 0.08 }),
        ],
      }),
    );
    expect(rows.map((row) => row.state)).toEqual([
      "slow",
      "bar",
      "samples",
      "samples",
      "errors",
    ]);
    expect(rows.map((row) => row.figures)).toEqual([
      "412 ms, 2.0%",
      "300 ms, 2.0%",
      "Little recent data",
      "Not typed yet",
      "300 ms, 8.0%",
    ]);
  });

  it("says how many letters keep within the bar and what opens next", () => {
    expect(lettersLine(view())).toEqual({
      text: "1 of 2 keep within the bar of 343 ms and 5% errors.",
      next: "a",
    });
  });

  it("says why something is due, also on the day it was typed", () => {
    const today = "2026-11-06";
    expect(whyDue("2026-11-06", today)).toBe(
      "Few recent presses, the last today",
    );
    expect(whyDue("2026-11-05", today)).toBe(
      "Few recent presses, the last yesterday",
    );
    expect(whyDue("2026-10-31", today)).toBe(
      "Few recent presses, the last on Oct 31",
    );
    expect(whyDue(null, today)).toBe("Not typed yet");
  });

  it("names the key in focus by why it was picked", () => {
    expect(brainHeadline(view())).toBe("the weakest open key");
    expect(brainHeadline(view({ known: false, reason: "new" }))).toBe(
      "the most frequent letter",
    );
    expect(brainHeadline(view({ reason: "new" }))).toBe(
      "a key to measure again",
    );
    const opened = { open: ["e"], next: null, new: ["e"] };
    expect(brainHeadline(view({ reason: "new", letters: opened }))).toBe(
      "the newest letter",
    );
  });
});

describe("the learned model", () => {
  const th = view({
    brain: "ml",
    compare: true,
    focus: "th",
    targets: [brainTarget("th", { ms: 240 }), brainTarget("h")],
    why: { focus: 0.05, rested: 0.004, slow: 0.012, common: -0.02 },
  });

  it("says who chose the session and whether it is compared", () => {
    expect(chosenBy(view())).toBe("Chosen by the heuristic");
    expect(chosenBy(view({ compare: true }))).toBe(
      "Chosen by the heuristic, A/B session",
    );
    expect(chosenBy(th)).toBe("Chosen by ML, A/B session");
    expect(chosenBy({ ...th, compare: false })).toBe("Chosen by ML");
  });

  it("names what spoke most for the target, and never calls it the weakest", () => {
    expect(brainHeadline(th)).toBe("a transition worth training now");
    expect(brainHeadline({ ...th, focus: "t" })).toBe(
      "a key worth training now",
    );
    expect(whyLine(th)).toBe(
      "th takes about 240 ms. What spoke most for it: its speed.",
    );
    expect(whyLine({ ...th, why: { focus: 0.05, slow: -0.01 } })).toBe(
      "th takes about 240 ms. ML tries it to learn whether it helps.",
    );
    expect(nextLead("ready", th)).toMatchObject({
      big: "th",
      headline: "a transition worth training now",
      after: ", mostly words with th.",
    });
  });

  it("shares out what spoke for the pick, and names what spoke against it", () => {
    const picked = drivers({
      ...th,
      why: { slow: 0.012, focus: 0.006, rested: 0.002, common: -0.02, x: 1 },
    });
    expect(picked.bars).toEqual([
      { label: "Its speed", v: expect.closeTo(0.6), text: "60%" },
      {
        label: "The share of words with it",
        v: expect.closeTo(0.3),
        text: "30%",
      },
      {
        label: "The time since it was last in focus",
        v: expect.closeTo(0.1),
        text: "10%",
      },
    ]);
    expect(picked.against).toBe("Against it: how common it is in English.");
    expect(drivers({ ...th, why: {} })).toEqual({ bars: [], against: null });
  });
});

describe("nextLead", () => {
  it("opens with the key in focus and why", () => {
    expect(nextLead("ready", view({ minutes: 3 }))).toEqual({
      big: "e",
      headline: "your weakest key right now",
      body: "e takes about 412 ms, and the bar is 343 ms.",
      marked: "About 3 minutes",
      after: ", mostly words with e.",
    });
  });

  it("does not call a key without samples weak", () => {
    const fresh = view({
      reason: "new",
      letters: { open: ["e", "s"], next: null, new: ["s"] },
      focus: "s",
    });
    expect(nextLead("ready", fresh).headline).toBe("your newest key");
    expect(
      nextLead("ready", {
        ...fresh,
        letters: { ...fresh.letters, new: [] },
      }).headline,
    ).toBe("a key to measure again");
  });

  it("names no key while the statistics are not read", () => {
    expect(nextLead("loading", null)).toEqual({
      title: "Adaptive words",
      body: "The brain is still reading your statistics.",
    });
    expect(nextLead("error", view()).big).toBeUndefined();
  });
});
