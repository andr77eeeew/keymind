import { describe, expect, it } from "vitest";
import shared from "../../src-tauri/testdata/symbol_sets.json";
import { setLabel, SYMBOL_SETS, symbolsLine } from "./symbols";

describe("symbol sets", () => {
  it("are the sets the core builds texts from", () => {
    expect(
      Object.fromEntries(SYMBOL_SETS.map((set) => [set.id, set.symbols])),
    ).toEqual(shared);
  });

  it("name a session by its length and its set", () => {
    expect(symbolsLine("brackets", 25)).toBe("25 pieces with brackets");
    expect(symbolsLine("shift", undefined, 60)).toBe(
      "60 seconds with Shift symbols",
    );
    expect(symbolsLine("all", 10)).toBe("10 pieces with all symbols");
  });

  it("read a set from a newer version as symbols in general", () => {
    const later = "arrows" as never;
    expect(setLabel(later)).toBe("Symbols");
    expect(symbolsLine(later, 10)).toBe("10 pieces with symbols");
  });
});
