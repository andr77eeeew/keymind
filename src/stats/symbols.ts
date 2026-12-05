import type {
  ErrorKinds,
  MinuteRow,
  SessionDetails,
  SymbolRow,
} from "../typing/api";
import type { Trend } from "./trends";

/** A minute is drawn once this many sessions reached it, or one session would make the curve. */
export const FATIGUE_MIN_SESSIONS = 5;
/** Below this many timed samples, a symbol's time is noise. */
const SYMBOL_MIN_SAMPLES = 5;
/** The table lists the most typed symbols, which are the ones worth practising. */
export const SYMBOL_ROWS = 12;

export interface Bar {
  label: string;
  /** From 0 to 1, the length of the bar. */
  v: number;
  text: string;
}

const KIND_LABELS: [keyof ErrorKinds, string][] = [
  ["substitutions", "Substitution"],
  ["omissions", "Omission"],
  ["transpositions", "Transposition"],
];

/**
 * The kinds of errors as bars, each the share of all of them. `percent` writes the share, as the
 * statistics do; a summary writes the count. `null` when there was no error at all.
 */
export function kindBars(kinds: ErrorKinds, percent: boolean): Bar[] | null {
  const total = kinds.substitutions + kinds.omissions + kinds.transpositions;
  if (total === 0) {
    return null;
  }
  return KIND_LABELS.map(([key, label]) => {
    const share = kinds[key] / total;
    return {
      label,
      v: share,
      text: percent ? `${Math.round(share * 100)}%` : String(kinds[key]),
    };
  });
}

/** Milliseconds lost, never below zero: a symbol that cost nothing did not save time either. */
export function lostText(ms: number): string {
  return `${Math.max(0, Math.round(ms))} ms`;
}

export interface DetailLine {
  label: string;
  /** The symbol, set in the code font after the label. */
  symbol?: string;
  value: string;
}

/** What a summary says under its bars: Shift errors and the slowest recovery. */
export function detailLines(details: SessionDetails): DetailLine[] {
  const lines: DetailLine[] = [];
  if (details.recovery) {
    lines.push({
      label: "Slowest recovery after",
      symbol: details.recovery.symbol,
      value: lostText(details.recovery.ms),
    });
  }
  if (details.shift_errors > 0) {
    lines.push({
      label: "Shift errors",
      value: String(details.shift_errors),
    });
  }
  return lines;
}

export interface SymbolLine {
  symbol: string;
  time: string;
  errors: string;
  recovery: string;
  shiftCost: string;
  tip: string;
}

function signed(ms: number): string {
  const rounded = Math.round(ms);
  return rounded > 0 ? `+${rounded} ms` : `${rounded} ms`;
}

/** The most typed symbols of the period, as the table writes them. */
export function symbolLines(rows: readonly SymbolRow[]): SymbolLine[] {
  return rows.slice(0, SYMBOL_ROWS).map((row) => {
    const timed = row.samples >= SYMBOL_MIN_SAMPLES && row.mean_ms !== null;
    const errorShare = row.presses > 0 ? (row.errors / row.presses) * 100 : 0;
    const shift =
      row.shift_errors > 0 ? `, ${row.shift_errors} with the wrong Shift` : "";
    return {
      symbol: row.symbol,
      time: timed ? `${Math.round(row.mean_ms as number)} ms` : "—",
      errors: `${errorShare.toFixed(1)}%`,
      recovery: row.recovery_ms === null ? "—" : lostText(row.recovery_ms),
      shiftCost: row.shift_cost_ms === null ? "—" : signed(row.shift_cost_ms),
      tip: `${row.symbol}: ${row.presses} presses, ${row.errors} errors${shift}`,
    };
  });
}

/**
 * Accuracy by minute of practice as a trend, minute 1 first. Minutes that too few sessions reached
 * are left empty, which also ends the curve where the data thins out.
 */
export function fatigueTrend(rows: readonly MinuteRow[]): Trend {
  const shown = rows.filter((row) => row.sessions >= FATIGUE_MIN_SESSIONS);
  const last = shown.length > 0 ? shown[shown.length - 1].minute : 0;
  const byMinute = new Map(shown.map((row) => [row.minute, row.accuracy]));
  const dates: string[] = [];
  for (let minute = 1; minute <= last; minute += 1) {
    dates.push(String(minute));
  }
  return {
    dates,
    values: dates.map((minute) => byMinute.get(Number(minute)) ?? null),
  };
}

export function minuteLabel(minute: string): string {
  return `min ${minute}`;
}
