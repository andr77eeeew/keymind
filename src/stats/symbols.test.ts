import { describe, expect, it } from "vitest";
import type { MinuteRow, SymbolRow } from "../typing/api";
import {
  FATIGUE_MIN_SESSIONS,
  SYMBOL_ROWS,
  detailLines,
  fatigueTrend,
  kindBars,
  lostText,
  symbolLines,
} from "./symbols";

function symbol(more: Partial<SymbolRow> = {}): SymbolRow {
  return {
    symbol: "{",
    presses: 40,
    samples: 30,
    mean_ms: 241.6,
    errors: 2,
    shift_errors: 1,
    windows: 20,
    recovery_ms: 312.4,
    shift_cost_ms: 48.2,
    ...more,
  };
}

describe("kindBars", () => {
  const kinds = { substitutions: 13, omissions: 5, transpositions: 2 };

  it("writes counts on a summary and shares on the statistics", () => {
    expect(kindBars(kinds, false)?.map((bar) => bar.text)).toEqual([
      "13",
      "5",
      "2",
    ]);
    expect(kindBars(kinds, true)?.map((bar) => bar.text)).toEqual([
      "65%",
      "25%",
      "10%",
    ]);
    expect(kindBars(kinds, true)?.[0].v).toBeCloseTo(0.65);
  });

  it("has no bars without an error", () => {
    expect(
      kindBars({ substitutions: 0, omissions: 0, transpositions: 0 }, true),
    ).toBeNull();
  });
});

describe("detailLines", () => {
  it("names the slowest symbol and the Shift errors", () => {
    expect(
      detailLines({
        substitutions: 1,
        omissions: 0,
        transpositions: 0,
        shift_errors: 2,
        recovery: { symbol: "{", ms: 409.6, windows: 4 },
      }),
    ).toEqual([
      { label: "Slowest recovery after", symbol: "{", value: "410 ms" },
      { label: "Shift errors", value: "2" },
    ]);
  });

  it("leaves out what did not happen", () => {
    expect(
      detailLines({
        substitutions: 0,
        omissions: 0,
        transpositions: 0,
        shift_errors: 0,
        recovery: null,
      }),
    ).toEqual([]);
  });

  it("never claims time was gained", () => {
    expect(lostText(-35)).toBe("0 ms");
  });
});

describe("symbolLines", () => {
  it("writes a row of the table", () => {
    expect(symbolLines([symbol()])).toEqual([
      {
        symbol: "{",
        time: "242 ms",
        errors: "5.0%",
        recovery: "312 ms",
        shiftCost: "+48 ms",
        tip: "{: 40 presses, 2 errors, 1 with the wrong Shift",
      },
    ]);
  });

  it("dashes what is not known yet", () => {
    const [line] = symbolLines([
      symbol({
        samples: 4,
        recovery_ms: null,
        shift_cost_ms: null,
        shift_errors: 0,
      }),
    ]);
    expect([line.time, line.recovery, line.shiftCost]).toEqual(["—", "—", "—"]);
    expect(line.tip).toBe("{: 40 presses, 2 errors");
  });

  it("keeps the most typed symbols", () => {
    const rows = Array.from({ length: SYMBOL_ROWS + 3 }, (_, i) =>
      symbol({ symbol: String(i) }),
    );
    expect(symbolLines(rows)).toHaveLength(SYMBOL_ROWS);
  });
});

describe("fatigueTrend", () => {
  const minute = (n: number, sessions: number, accuracy = 97): MinuteRow => ({
    minute: n,
    sessions,
    accuracy,
  });

  it("draws only the minutes that enough sessions reached", () => {
    const trend = fatigueTrend([
      minute(1, 9, 98),
      minute(2, FATIGUE_MIN_SESSIONS, 96),
      minute(3, FATIGUE_MIN_SESSIONS - 1, 80),
    ]);
    expect(trend).toEqual({ dates: ["1", "2"], values: [98, 96] });
  });

  it("is empty when no minute has enough", () => {
    expect(fatigueTrend([minute(1, 2)])).toEqual({ dates: [], values: [] });
  });
});
