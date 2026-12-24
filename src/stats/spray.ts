import type { KeyRow } from "../typing/api";
import type { KeyHeat, Metric } from "./heat";
import { keyHeat, layoutKeys, medianOf, MIN_SAMPLES } from "./heat";

/** Below this many sessions the paint is thinner and the note says it will still change (ADR-0008). */
export const FEW_SESSIONS = 10;
const FEW_SESSIONS_SCALE = 0.6;

/** The shader draws this many spots, so the weakest keys come first. */
export const MAX_SPOTS = 24;

/** Weaker is denser. Below step 3 a key is close to your usual pace and gets no paint. */
const DENSITY: readonly number[] = [0, 0, 0, 0.4, 0.7, 1];

/** Paint under one key, in CSS pixels from the top left corner of the keyboard. */
export interface Spot {
  x: number;
  y: number;
  radius: number;
  /** From 0 to 1. */
  density: number;
}

type Box = Pick<DOMRect, "left" | "top" | "width" | "height">;

/** A wide key is not painted from end to end, or the space bar would say more than its number does. */
const WIDEST_SPOT = 1.4;
const SPOT_SIZE = 0.8;

/** `keys` are the boxes of the keys on the screen, each with its step of the heat scale. */
export function spotsUnder(
  keys: readonly { box: Box; step: number }[],
  board: Box,
  few: boolean,
): Spot[] {
  return keys
    .map(({ box, step }) => ({
      x: box.left - board.left + box.width / 2,
      y: box.top - board.top + box.height / 2,
      radius:
        Math.max(box.height, Math.min(box.width, box.height * WIDEST_SPOT)) *
        SPOT_SIZE,
      density: (DENSITY[step] ?? 0) * (few ? FEW_SESSIONS_SCALE : 1),
    }))
    .filter((spot) => spot.density > 0)
    .sort((a, b) => b.density - a.density)
    .slice(0, MAX_SPOTS);
}

export interface Mark {
  step: number | null;
  value?: string;
  tip: string;
}

const stepOf = (row: KeyHeat, metric: Metric) =>
  metric === "speed" ? row.speed : row.error;

function valueOf(row: KeyHeat, metric: Metric): number | null {
  return metric === "speed" ? row.ms : row.errorPercent;
}

function valueText(row: KeyHeat, metric: Metric): string | undefined {
  const value = valueOf(row, metric);
  if (value === null) {
    return undefined;
  }
  return metric === "speed" ? String(Math.round(value)) : value.toFixed(1);
}

/** The step and the number of each key, for one measure. */
export function keyMarks(
  heat: ReadonlyMap<string, KeyHeat>,
  metric: Metric,
): Map<string, Mark> {
  return new Map(
    [...heat].map(([code, row]) => [
      code,
      {
        step: stepOf(row, metric),
        value: valueText(row, metric),
        tip: row.tip,
      },
    ]),
  );
}

/** What the paint and the numbers mean, or why there is no paint. */
export function sprayNote(keys: readonly KeyRow[], metric: Metric): string {
  const heat = [...keyHeat(keys).values()];
  if (!heat.some((row) => valueOf(row, metric) !== null)) {
    return `No key has ${MIN_SAMPLES} presses to measure yet.`;
  }
  const painted = heat.some((row) => DENSITY[stepOf(row, metric) ?? 0] > 0);
  if (metric === "errors") {
    return painted
      ? "Denser paint has more errors. The number is the share of wrong presses, in %."
      : "No key has many errors, so there is no paint. The number is the share of wrong presses, in %.";
  }
  const usual = Math.round(
    medianOf(
      heat.map((row) => row.ms).filter((ms): ms is number => ms !== null),
    ) ?? 0,
  );
  return painted
    ? `Denser paint is slower. The number is the time in ms, and your usual key takes ${usual} ms.`
    : `No key is much slower than the usual ${usual} ms, so there is no paint. The number is the time in ms.`;
}

const LISTED = 5;

/** The keyboard in words, for a screen reader: the paint and the caps are hidden from it. */
export function sprayText(keys: readonly KeyRow[], metric: Metric): string {
  const weakest = [...keyHeat(keys).values()]
    .filter((row) => valueOf(row, metric) !== null)
    .sort((a, b) => (valueOf(b, metric) ?? 0) - (valueOf(a, metric) ?? 0))
    .slice(0, LISTED)
    .map(
      (row) =>
        `${row.cap.name} ${valueText(row, metric)}${metric === "speed" ? " ms" : "%"}`,
    );
  const name = metric === "speed" ? "Slowest keys" : "Keys with most errors";
  return weakest.length > 0 ? `${name}: ${weakest.join(", ")}.` : "";
}

/** Whether there is anything to draw at all. */
export function anyKeyMeasured(keys: readonly KeyRow[]): boolean {
  return layoutKeys(keys).some((row) => row.samples >= MIN_SAMPLES);
}
