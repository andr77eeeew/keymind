/**
 * The live recovery figure of a code session (ADR-0017). The projector counts the same thing in
 * `src-tauri/src/stats/symbols.rs`; both pass the shared examples in
 * `src-tauri/testdata/recovery.json`, so the figure during typing and the one in the summary agree.
 *
 * A press costs a few comparisons and one map lookup. The slowest symbol is looked for only when
 * the live timer asks.
 */

/** Presses after a symbol that make up its recovery window. */
export const WINDOW = 4;
/** Windows a session needs before a symbol is named. */
export const SESSION_MIN_WINDOWS = 3;
/** A longer gap is a break, as in the core. */
const GAP_LIMIT_MS = 2000;

/** Any printable ASCII character that is not a letter or a space: brackets, operators, digits. */
export function isSymbol(character: string): boolean {
  if (character.length !== 1) {
    return false;
  }
  const code = character.charCodeAt(0);
  const graphic = code > 0x20 && code < 0x7f;
  const letter = (code | 0x20) >= 0x61 && (code | 0x20) <= 0x7a;
  return graphic && !letter;
}

/** The pause after a line end or a tab is spent reading the next line. */
function isLineBreak(character: string): boolean {
  return character === "\n" || character === "\t";
}

export interface SymbolRecovery {
  windows: number;
  gaps: number;
  gapSumUs: number;
  windowErrors: number;
}

export interface Slowest {
  symbol: string;
  ms: number;
}

export class RecoveryMeter {
  readonly symbols = new Map<string, SymbolRecovery>();
  private baseSamples = 0;
  private baseSumUs = 0;
  private previous: { t: number; correct: boolean; lineBreak: boolean } | null =
    null;
  private window: { symbol: string; left: number; timed: boolean } | null =
    null;

  /** One judged press: `t` is the journal time, `expected` the character the text asked for. */
  press(t: number, expected: string, correct: boolean): void {
    const symbol = isSymbol(expected);
    const lineBreak = isLineBreak(expected);
    let intervalUs: number | null = null;
    let broken = true;
    const before = this.previous;
    if (before !== null) {
      const gap = t - before.t;
      broken = !(gap >= 0 && gap <= GAP_LIMIT_MS);
      if (
        correct &&
        before.correct &&
        !broken &&
        !before.lineBreak &&
        !lineBreak
      ) {
        intervalUs = Math.round(gap * 1000);
      }
    }

    if (symbol || lineBreak || broken) {
      this.window = null;
    }
    const window = this.window;
    if (window !== null) {
      const counters = this.counters(window.symbol);
      if (!correct) {
        counters.windowErrors += 1;
      }
      if (intervalUs !== null) {
        counters.gaps += 1;
        counters.gapSumUs += intervalUs;
        if (!window.timed) {
          window.timed = true;
          counters.windows += 1;
        }
      }
      window.left -= 1;
      if (window.left === 0) {
        this.window = null;
      }
    } else if (!symbol && intervalUs !== null) {
      this.baseSamples += 1;
      this.baseSumUs += intervalUs;
    }
    if (symbol && correct) {
      this.counters(expected);
      this.window = { symbol: expected, left: WINDOW, timed: false };
    }
    this.previous = { t, correct, lineBreak };
  }

  /** A Backspace or a pause: the next gap is not typing rhythm, and an open window ends. */
  breakOff(): void {
    this.previous = null;
    this.window = null;
  }

  /** The mean gap of ordinary typing, `null` before there is any. */
  baseMs(): number | null {
    return this.baseSamples > 0
      ? this.baseSumUs / this.baseSamples / 1000
      : null;
  }

  /** The time lost after a symbol: how much slower its windows are than the base, times a window. */
  recoveryMs(symbol: string): number | null {
    const base = this.baseMs();
    const counters = this.symbols.get(symbol);
    if (base === null || counters === undefined || counters.gaps === 0) {
      return null;
    }
    return WINDOW * (counters.gapSumUs / counters.gaps / 1000 - base);
  }

  /** The symbol that cost the most so far, among those with enough windows. */
  slowest(): Slowest | null {
    let found: Slowest | null = null;
    // In code-point order, so a tie goes the way it does in the core.
    const ordered = [...this.symbols.keys()].sort();
    for (const symbol of ordered) {
      if (
        (this.symbols.get(symbol) as SymbolRecovery).windows <
        SESSION_MIN_WINDOWS
      ) {
        continue;
      }
      const ms = this.recoveryMs(symbol);
      if (ms !== null && (found === null || ms >= found.ms)) {
        found = { symbol, ms };
      }
    }
    return found;
  }

  private counters(symbol: string): SymbolRecovery {
    let counters = this.symbols.get(symbol);
    if (counters === undefined) {
      counters = { windows: 0, gaps: 0, gapSumUs: 0, windowErrors: 0 };
      this.symbols.set(symbol, counters);
    }
    return counters;
  }
}
