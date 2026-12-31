import { describe, expect, it } from "vitest";
import shared from "../../src-tauri/testdata/fingers.json";
import { KEY_CAPS } from "../stats/keyboard";
import type { Tip } from "../typing/api";
import { tipBasis, tipLine } from "./tips";

const said = (tip: Tip) => {
  const { text, typed, rest } = tipLine(tip);
  return (typed === undefined ? text : `${text} ${typed}`) + rest;
};

describe("tips", () => {
  it("name the finger or the hand and how much slower it is", () => {
    expect(
      said({ kind: "slow_finger", finger: "lr", slower_ms: 22.4, presses: 1 }),
    ).toBe("Your left ring finger is 22 ms slower than your other fingers.");
    expect(
      said({ kind: "slow_hand", hand: "right", slower_ms: 31, presses: 1 }),
    ).toBe("Your right hand is 31 ms slower than your left.");
  });

  it("name the slowest pair only when there is one", () => {
    const tip = { kind: "same_finger", slower_ms: 80, presses: 1 } as const;
    expect(said({ ...tip, pair: "ed" })).toContain("The slowest is ed.");
    expect(said({ ...tip, pair: null })).not.toContain("slowest");
  });

  it("set the symbol apart from the sentence", () => {
    const tip: Tip = {
      kind: "recovery",
      symbol: ".",
      lost_ms: 410,
      presses: 64,
    };
    expect(tipLine(tip).typed).toBe(".");
    expect(said(tip)).toBe(
      "After . you lose 410 ms over the next four presses.",
    );
  });

  it("offer a break and say what the tip is based on", () => {
    const tip: Tip = {
      kind: "fatigue",
      minutes: 8,
      before: 96.14,
      after: 93,
      sessions: 6,
      presses: 14200,
    };
    expect(said(tip)).toBe(
      "Your accuracy falls from 96.1% to 93.0% after 8 minutes. Take a short break then.",
    );
    expect(tipBasis(tip)).toBe(
      "Based on 14,200 presses in 6 longer sessions over the last 14 days.",
    );
    expect(
      tipBasis({
        kind: "slow_hand",
        hand: "left",
        slower_ms: 20,
        presses: 412,
      }),
    ).toBe("Based on 412 presses in the last 14 days.");
  });

  it("count each letter for the finger that the keyboard draws", () => {
    for (const [finger, letters] of Object.entries(shared)) {
      for (const letter of letters) {
        expect(KEY_CAPS.get(`Key${letter.toUpperCase()}`)?.finger).toBe(finger);
      }
    }
  });
});
