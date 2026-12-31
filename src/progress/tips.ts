import { FINGER_NAMES } from "../stats/keyboard";
import type { Tip } from "../typing/api";

/** The words of a tip (ADR-0025). The core decides which one, and gives its numbers. */

/** A sentence that may have typed characters in it, which are set in the code font. */
export interface TipLine {
  text: string;
  typed?: string;
  rest: string;
}

/** At least 1, so that a small difference is not told as none. */
function ms(value: number): string {
  return `${Math.max(1, Math.round(value))} ms`;
}

export function tipLine(tip: Tip): TipLine {
  switch (tip.kind) {
    case "slow_finger":
      return {
        text: `Your ${FINGER_NAMES[tip.finger].toLowerCase()} finger is ${ms(tip.slower_ms)} slower than your other fingers.`,
        rest: "",
      };
    case "slow_hand": {
      const other = tip.hand === "left" ? "right" : "left";
      return {
        text: `Your ${tip.hand} hand is ${ms(tip.slower_ms)} slower than your ${other}.`,
        rest: "",
      };
    }
    case "same_finger": {
      const text = `Two letters in a row with the same finger take you ${ms(tip.slower_ms)} longer than other pairs.`;
      return tip.pair === null
        ? { text, rest: "" }
        : { text: `${text} The slowest is`, typed: tip.pair, rest: "." };
    }
    case "recovery":
      return {
        text: "After",
        typed: tip.symbol,
        rest: ` you lose ${ms(tip.lost_ms)} over the next four presses.`,
      };
    case "fatigue":
      return {
        text: `Your accuracy falls from ${tip.before.toFixed(1)}% to ${tip.after.toFixed(1)}% after ${tip.minutes} minutes. Take a short break then.`,
        rest: "",
      };
  }
}

/** The data behind it. The days are `rules::tips::TIP_DAYS`. */
export function tipBasis(tip: Tip): string {
  const presses = `${tip.presses.toLocaleString("en")} presses`;
  return tip.kind === "fatigue"
    ? `Based on ${presses} in ${tip.sessions} longer sessions over the last 14 days.`
    : `Based on ${presses} in the last 14 days.`;
}
