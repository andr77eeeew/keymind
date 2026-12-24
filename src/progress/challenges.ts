// What challenges and ghost races say, in words, for the Challenges tab and the summaries
// (ADR-0014). Pure, so the wording is tested without a screen.
import { bookOf } from "../typing/plan";
import { poolText } from "../typing/remembered";
import type { ChallengeUnit, GhostItem, RunResult } from "../typing/api";
import type { TextSource } from "../typing/types";
import { earnedOn } from "./words";

/** "312 characters", "96.5%" or "62 WPM". */
export function amountText(unit: ChallengeUnit | null, value: number): string {
  switch (unit) {
    case "chars": {
      const count = Math.round(value);
      return `${count.toLocaleString("en")} ${count === 1 ? "character" : "characters"}`;
    }
    case "percent":
      return value === 100 ? "100%" : `${value.toFixed(1)}%`;
    case "wpm":
      return `${Math.round(value)} WPM`;
    default:
      return String(Math.round(value));
  }
}

/** A result as a line: a failed No errors run says so. */
export function resultText(
  unit: ChallengeUnit | null,
  result: RunResult | null,
): string {
  if (result === null) {
    return "—";
  }
  const amount = amountText(unit, result.value);
  return result.passed === false ? `Not passed, ${amount}` : amount;
}

/** A number at the end of a row, over what it counts. */
export interface RowFigure {
  value: string;
  of: string;
}

/** The best run of a challenge: "312" over "characters", or `null` before the first run. */
export function resultFigure(
  unit: ChallengeUnit | null,
  result: RunResult | null,
): RowFigure | null {
  if (result === null) {
    return null;
  }
  if (unit === "percent") {
    return { value: amountText(unit, result.value), of: "accuracy" };
  }
  const [value, of = ""] = amountText(unit, result.value).split(" ");
  return { value, of: result.passed === false ? `${of}, not passed` : of };
}

/**
 * True when `result` is better than `other`. The same order as `RunResult::beats` in the core: a
 * passed run beats a failed one, and otherwise the higher value wins.
 */
export function beats(result: RunResult, other: RunResult): boolean {
  const rank = (r: RunResult) => (r.passed === false ? 0 : 1);
  if (rank(result) !== rank(other)) {
    return rank(result) > rank(other);
  }
  return result.value > other.value;
}

/** The text a ghost ran on: a book title, "25 words, top 1,000" or "Adaptive, focus e". */
export function textLabel(
  source: TextSource,
  passageSource: string | null,
): string {
  switch (source.kind) {
    case "passage":
      return passageSource
        ? (bookOf(passageSource)?.title ?? passageSource)
        : "A passage no longer in the app";
    case "words":
      return `${source.count ?? 0} words, top ${poolText(source.pool)}`;
    case "adaptive":
      return `Adaptive, focus ${source.recipe.focus}`;
    default:
      return "Text";
  }
}

export interface GhostRow {
  sid: string;
  text: string;
  /** "Ghost set on Oct 29." */
  set: string;
  best: RowFigure;
}

/** A row of the ghosts on the Challenges tab. */
export function ghostRow(item: GhostItem, now: Date = new Date()): GhostRow {
  return {
    sid: item.sid,
    text: textLabel(item.source, item.passage_source),
    set: `Ghost set on ${earnedOn(item.ts, now)}.`,
    best: { value: String(Math.round(item.wpm)), of: "WPM" },
  };
}
