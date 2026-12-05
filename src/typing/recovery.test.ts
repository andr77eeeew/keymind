import { describe, expect, it } from "vitest";
import shared from "../../src-tauri/testdata/recovery.json";
import { RecoveryMeter, isSymbol } from "./recovery";

interface Example {
  name: string;
  presses: string[];
  base_ms: number | null;
  recovery: Record<
    string,
    { windows: number; ms: number | null; window_errors?: number }
  >;
  slowest: string | null;
}
// JSON gives each example its own literal type, so the list is read as the shape it shares.
const examples = shared as unknown as Example[];

const ESCAPES: Record<string, string> = {
  "<nl>": "\n",
  "<tab>": "\t",
  "<sp>": " ",
};
const unescape = (text: string) => ESCAPES[text] ?? text;

/** Plays presses written as in the core's tests: `"120 a"`, `"120 b a"`, `"120 <bs>"`. */
function run(presses: string[]): RecoveryMeter {
  const meter = new RecoveryMeter();
  for (const press of presses) {
    const [time, typed, asked] = press.split(" ");
    if (typed === "<bs>" || typed === "<pause>" || typed === "<resume>") {
      meter.breakOff();
      continue;
    }
    const expected = unescape(asked ?? typed);
    meter.press(Number(time), expected, unescape(typed) === expected);
  }
  return meter;
}

describe("RecoveryMeter", () => {
  it.each(examples.map((example) => [example.name, example] as const))(
    "%s, as in the core",
    (_name, example) => {
      const meter = run(example.presses);
      expect(meter.baseMs()).toBe(example.base_ms);
      const found = Object.fromEntries(
        [...meter.symbols]
          .filter(([, c]) => c.windows > 0 || c.windowErrors > 0)
          .map(([symbol, c]) => [
            symbol,
            {
              windows: c.windows,
              ms: meter.recoveryMs(symbol),
              window_errors: c.windowErrors,
            },
          ]),
      );
      const expected = Object.fromEntries(
        Object.entries(example.recovery).map(([symbol, e]) => [
          symbol,
          { windows: e.windows, ms: e.ms, window_errors: e.window_errors ?? 0 },
        ]),
      );
      expect(found).toEqual(expected);
      expect(meter.slowest()?.symbol ?? null).toBe(example.slowest);
    },
  );

  it("knows symbols from letters, spaces and line ends", () => {
    for (const symbol of ["{", "7", ",", "~", '"', "\\"]) {
      expect(isSymbol(symbol)).toBe(true);
    }
    for (const other of ["a", "Z", " ", "\n", "\t", "ab", "", "ж"]) {
      expect(isSymbol(other)).toBe(false);
    }
  });

  it("names the symbol that cost the most", () => {
    const meter = new RecoveryMeter();
    let t = 0;
    const type = (text: string, gap: (index: number) => number) => {
      [...text].forEach((ch, index) => {
        t += gap(index);
        meter.press(t, ch, true);
      });
    };
    for (let i = 0; i < 3; i += 1) {
      type("ab{abcde", (index) => (index >= 3 && index <= 6 ? 150 : 100));
      type("ab(abcde", (index) => (index >= 3 && index <= 6 ? 120 : 100));
    }
    const slowest = meter.slowest();
    expect(slowest?.symbol).toBe("{");
    expect(slowest?.ms).toBeCloseTo(200);
    expect(meter.recoveryMs("(")).toBeCloseTo(80);
  });
});
