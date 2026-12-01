// What challenges and ghost races say, in words, for the Challenges tab and the summaries
// (ADR-0014). Pure, so the wording is tested without a screen.
import { bookOf } from "../typing/plan";
import { poolText } from "../typing/remembered";
import type {
  ChallengeUnit,
  GhostItem,
  Race,
  RunResult,
  SessionChallenge,
} from "../typing/api";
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

/** A result as a cell or a line: a failed No errors run says so. */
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

export interface ChallengeLines {
  /** The result, such as "Not passed, 87 characters". */
  result: string;
  /** "New best", "Your best: 312 characters", or empty for a first run that did not count. */
  best: string;
  /** True for a run that beat every earlier one. */
  newBest: boolean;
}

/** The challenge part of a summary, or `null` for a run left with Esc. */
export function challengeLines(
  challenge: SessionChallenge,
): ChallengeLines | null {
  const { result, best_before: before, unit } = challenge;
  if (result === null) {
    return null;
  }
  const newBest = before === null || beats(result, before);
  return {
    result: resultText(unit, result),
    best: newBest ? "New best" : `Your best: ${resultText(unit, before)}`,
    newBest,
  };
}

function seconds(ms: number): string {
  return `${(ms / 1000).toFixed(1)} s`;
}

/** "You beat your ghost by 1.8 s", or `null` for a race left with Esc. */
export function raceLine(race: Race): string | null {
  if (race.won === null) {
    return null;
  }
  if (race.won) {
    return `You beat your ghost by ${seconds(race.margin_ms)}`;
  }
  if (race.margin_ms < 50) {
    return "A tie with your ghost";
  }
  return `Your ghost was ${seconds(race.margin_ms)} faster`;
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
  best: string;
}

/** A row of the Ghost table on the Challenges tab. */
export function ghostRow(item: GhostItem, now: Date = new Date()): GhostRow {
  return {
    sid: item.sid,
    text: textLabel(item.source, item.passage_source),
    set: `Ghost set on ${earnedOn(item.ts, now)}.`,
    best: `${Math.round(item.wpm)} WPM`,
  };
}
