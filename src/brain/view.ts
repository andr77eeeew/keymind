// What the brain's numbers say, in words, for the summary, Home and the Brain screen. Pure, so the
// wording is tested without a screen.
import type { BrainTarget, BrainView, SessionTarget } from "../typing/api";
import type { ReadState } from "../stores/stats";
import type { Bar } from "../stats/symbols";
import { localDate, shortDate } from "../stats/trends";
import type { Lead } from "../typing/remembered";

const DASH = "—";
const MINUS = "−";
/** Below this a mean time in one session says little. The same as "too few samples" elsewhere. */
export const ENOUGH_SAMPLES = 5;

function ms(value: number): string {
  return `${Math.round(value)} ms`;
}

function percent(value: number): string {
  return `${value.toFixed(1)}%`;
}

/** "−24", "+12" or "0". */
function signed(change: number): string {
  if (change < 0) {
    return `${MINUS}${-change}`;
  }
  return change > 0 ? `+${change}` : "0";
}

/** The mean time of a target in this session, when there were enough samples. */
function measured(target: SessionTarget): number | null {
  return target.samples >= ENOUGH_SAMPLES ? target.ms : null;
}

/** The change against what was expected, in whole milliseconds, or `null` when one side is missing. */
export function targetChange(target: SessionTarget): number | null {
  const after = measured(target);
  if (after === null || target.expected_ms === null) {
    return null;
  }
  // Rounding each side first keeps the change equal to what the two columns show.
  return Math.round(after) - Math.round(target.expected_ms);
}

/** A target as a row of a summary: its times, and the change as the figure at the end. */
export interface TargetLine {
  gram: string;
  note: string;
  /** "−24", "+4", "0" or a dash. */
  change: string;
}

export function targetLines(targets: readonly SessionTarget[]): TargetLine[] {
  return targets.map((target) => {
    const after = measured(target);
    const change = targetChange(target);
    const times =
      after === null
        ? "Too few samples to say"
        : target.expected_ms === null
          ? `${ms(after)} now, not measured before`
          : `${ms(target.expected_ms)} expected, ${ms(after)} now`;
    const errors =
      target.presses === 0
        ? ""
        : `. ${percent((100 * target.errors) / target.presses)} errors`;
    return {
      gram: target.gram,
      note: times + errors,
      change: change === null ? DASH : signed(change),
    };
  });
}

/** The Target gain column: the focus key and its change. */
export interface TargetGain {
  gram: string | null;
  text: string;
}

export function targetGain(
  mode: string,
  targets: readonly SessionTarget[],
): TargetGain {
  if (mode !== "adaptive" && mode !== "symbols") {
    return { gram: null, text: DASH };
  }
  const focus = targets[0];
  const change = focus === undefined ? null : targetChange(focus);
  if (focus === undefined || change === null) {
    return { gram: null, text: "None" };
  }
  return { gram: focus.gram, text: `${signed(change)} ms` };
}

/**
 * What each number of the learned model is about, by its name in the recipe. Whether a high or a low
 * one spoke for the target is learned too, so the words must not say which.
 */
const TARGET_NUMBERS: Record<string, string> = {
  slow: "its speed",
  surprise: "its speed against the forecast",
  errors: "its errors",
  common: "how common it is in English",
  rested: "the time since it was last in focus",
  unsure: "how much is known about it",
};
const RECIPE_NUMBERS: Record<string, string> = {
  pair: "a letter or a transition",
  focus: "the share of words with it",
  review: "the share of review",
};

/** What spoke for the choice of the learned model, most first. */
function spokeFor(view: BrainView, names: Record<string, string>) {
  return Object.entries(view.why)
    .filter(([name, part]) => part > 0 && name in names)
    .sort(([, a], [, b]) => b - a)
    .map(([name, part]) => ({ label: names[name], part }));
}

export interface Drivers {
  /** Shares of everything that spoke for the choice. Empty when nothing did. */
  bars: Bar[];
  /** What spoke against it, in words, or `null`. */
  against: string | null;
}

/** What drove the pick of the learned model, against the average choice it had. */
export function drivers(view: BrainView): Drivers {
  const names = { ...TARGET_NUMBERS, ...RECIPE_NUMBERS };
  const found = spokeFor(view, names);
  const sum = found.reduce((total, { part }) => total + part, 0);
  const against = Object.entries(view.why)
    .filter(([name, part]) => part < 0 && name in names)
    .sort(([, a], [, b]) => a - b)
    .map(([name]) => names[name]);
  return {
    bars: found.map(({ label, part }) => ({
      label: label[0].toUpperCase() + label.slice(1),
      v: part / sum,
      text: `${Math.round((100 * part) / sum)}%`,
    })),
    against: against.length > 0 ? `Against it: ${against.join(", ")}.` : null,
  };
}

/** "Chosen by ML, A/B session". */
export function chosenBy(view: BrainView): string {
  const who = view.brain === "ml" ? "Chosen by ML" : "Chosen by the heuristic";
  return view.compare ? `${who}, A/B session` : who;
}

export function isPair(view: BrainView): boolean {
  return [...view.focus].length > 1;
}

/** Why the focus was chosen, with the number the choice rests on. */
export function whyLine(view: BrainView): string {
  const focus = view.targets[0];
  const key = view.focus;
  if (focus === undefined) {
    return `The brain starts with ${key}.`;
  }
  const { estimate } = focus;
  if (view.brain === "ml") {
    const [most] = spokeFor(view, TARGET_NUMBERS);
    return most === undefined
      ? `${key} takes about ${ms(estimate.ms)}. ML tries it to learn whether it helps.`
      : `${key} takes about ${ms(estimate.ms)}. What spoke most for it: ${most.label}.`;
  }
  const bar = view.bar;
  switch (view.reason) {
    case "new":
      return view.letters.new.includes(key)
        ? `${key} has just opened, so it needs its first samples.`
        : `${key} has too few recent samples to judge, so it comes first.`;
    case "slow":
      return estimate.ms > bar.ms
        ? `${key} takes about ${ms(estimate.ms)}, and the bar is ${ms(bar.ms)}.`
        : `${key} takes about ${ms(estimate.ms)} but may take up to ${ms(estimate.ms_upper)}. The bar is ${ms(bar.ms)}.`;
    case "errors":
      return estimate.error > bar.errors
        ? `${key} is wrong ${percent(100 * estimate.error)} of the time, and the bar is ${Math.round(100 * bar.errors)}%.`
        : `${key} is wrong about ${percent(100 * estimate.error)} of the time but may be up to ${percent(100 * estimate.error_upper)}. The bar is ${Math.round(100 * bar.errors)}%.`;
  }
}

/** The model does not go for the weakest key, but for what past sessions say is worth the time. */
function mlHeadline(view: BrainView): string {
  return isPair(view)
    ? "a transition worth training now"
    : "a key worth training now";
}

/** What the Brain screen says about the key in focus, after the key itself. */
export function brainHeadline(view: BrainView): string {
  if (!view.known) {
    return "the most frequent letter";
  }
  if (view.brain === "ml") {
    return mlHeadline(view);
  }
  if (view.reason !== "new") {
    return "the weakest open key";
  }
  return view.letters.new.includes(view.focus)
    ? "the newest letter"
    : "a key to measure again";
}

/** What Home says about the key in focus, after the key itself. */
function focusHeadline(view: BrainView): string {
  if (view.brain === "ml") {
    return mlHeadline(view);
  }
  if (view.reason !== "new") {
    return "your weakest key right now";
  }
  return view.letters.new.includes(view.focus)
    ? "your newest key"
    : "a key to measure again";
}

/** The lead of Home when the next session is adaptive. `view` counts only when it was read. */
export function nextLead(state: ReadState, view: BrainView | null): Lead {
  if (state === "ready" && view !== null) {
    const minutes = Math.round(view.minutes);
    return {
      big: view.focus,
      headline: focusHeadline(view),
      body: whyLine(view),
      marked: `About ${minutes} ${minutes === 1 ? "minute" : "minutes"}`,
      after: `, mostly words with ${view.focus}.`,
    };
  }
  return {
    title: "Adaptive words",
    body:
      state === "error"
        ? "Your statistics could not be read, so the brain starts from the most frequent letters."
        : "The brain is still reading your statistics.",
  };
}

export interface RecipeLine {
  label: string;
  value: string;
}

function share(value: number): string {
  return `${Math.round(value * 100)}%`;
}

export function recipeLines(view: BrainView): RecipeLine[] {
  return [
    { label: `Words with ${view.focus}`, value: share(view.shares.focus) },
    {
      label: view.review.length > 0 ? "Review" : "Review, nothing is due",
      value: share(view.shares.review),
    },
    { label: "Any open letters", value: share(view.shares.general) },
    { label: "About this long", value: `${Math.round(view.minutes)} min` },
  ];
}

export type LetterState = "bar" | "samples" | "slow" | "errors";

export interface LetterRow {
  gram: string;
  /** Its time and errors, or why there are none. */
  figures: string;
  state: LetterState;
  stateText: string;
}

const STATE_TEXT: Record<LetterState, string> = {
  bar: "Within the bar",
  samples: "Needs samples",
  slow: "Too slow",
  errors: "Too many errors",
};

function letterState(target: BrainTarget, view: BrainView): LetterState {
  const { estimate } = target;
  if (target.meets_bar) {
    return "bar";
  }
  if (estimate.samples < view.bar.samples) {
    return "samples";
  }
  return estimate.ms > view.bar.ms ? "slow" : "errors";
}

/** Each open letter against the bar. A letter with too few samples shows no figures: it was never
 *  typed, or so long ago that the model has forgotten most of it. */
export function letterRows(view: BrainView): LetterRow[] {
  return view.open_keys.map((target) => {
    const state = letterState(target, view);
    const { estimate } = target;
    let figures = `${ms(estimate.ms)}, ${percent(100 * estimate.error)}`;
    if (state === "samples") {
      figures =
        estimate.total_samples === 0 ? "Not typed yet" : "Little recent data";
    }
    return {
      gram: target.gram,
      figures,
      state,
      stateText: STATE_TEXT[state],
    };
  });
}

export interface LettersLine {
  text: string;
  /** The letter that opens next, or `null` when every one is open. */
  next: string | null;
}

/** The line over the letters: how many keep within the bar, and what opens next. */
export function lettersLine(view: BrainView): LettersLine {
  const open = view.open_keys.length;
  const within = view.open_keys.filter((target) => target.meets_bar).length;
  const bar = `${ms(view.bar.ms)} and ${Math.round(100 * view.bar.errors)}% errors`;
  return {
    text: `${within} of ${open} keep within the bar of ${bar}.`,
    next: view.letters.next,
  };
}

/**
 * Why a learned key or transition is due, such as "Few recent presses, the last on Nov 2". The date
 * alone would puzzle: a rare transition can be due on the day it was typed (ADR-0010).
 */
export function whyDue(date: string | null, today: string): string {
  if (date === null) {
    return "Not typed yet";
  }
  if (date === today) {
    return "Few recent presses, the last today";
  }
  const yesterday = new Date(`${today}T12:00:00`);
  yesterday.setDate(yesterday.getDate() - 1);
  return date === localDate(yesterday)
    ? "Few recent presses, the last yesterday"
    : `Few recent presses, the last on ${shortDate(date)}`;
}
