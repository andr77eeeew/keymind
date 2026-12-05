import { describe, expect, it } from "vitest";
import {
  codeKinds,
  folderLangs,
  langLabel,
  placedPositions,
  snippetLang,
  withTabs,
} from "./code";

/** The text with every placed character shown as `_`. */
function shown(
  text: string,
  indents: "auto" | "typed",
  brackets: boolean,
): string {
  const placed = placedPositions(text, {
    code_indents: indents,
    code_brackets: brackets,
  });
  return Array.from(text, (c, pos) => (placed[pos] ? "_" : c)).join("");
}

describe("languages", () => {
  it("reads the language of a snippet from its id", () => {
    expect(langLabel(snippetLang("typescript/clamp"))).toBe("TypeScript");
    expect(langLabel("cobol")).toBe("cobol");
    expect(langLabel("csharp")).toBe("C#");
  });

  it("offers the common languages of a folder and always the chosen one", () => {
    const counts = ["rust", "css", "html", "sql", "go", "c", "lua", "php"].map(
      (id) => ({ id }),
    );
    const labels = (chosen: string | null) =>
      folderLangs(counts, chosen).map(({ label }) => label);
    const common = ["Any", "Rust", "CSS", "HTML", "SQL", "Go", "C"];
    expect(labels(null)).toEqual(common);
    expect(labels("rust")).toEqual(common);
    expect(labels("php")).toEqual([...common, "PHP"]);
    expect(folderLangs([], null)).toEqual([{ value: null, label: "Any" }]);
  });
});

describe("withTabs", () => {
  it("gives one tab for each level and keeps what does not fill one", () => {
    expect(withTabs("a\n  b\n    c\n   d e", 2)).toBe("a\n\tb\n\t\tc\n\t d e");
  });

  it("leaves spaces inside a line alone", () => {
    expect(withTabs("x    = 1", 4)).toBe("x    = 1");
  });
});

describe("placedPositions", () => {
  it("places indents, but not line ends or spaces inside a line", () => {
    expect(shown("if a:\n    b  c\n\n  d", "auto", false)).toBe(
      "if a:\n____b  c\n\n__d",
    );
    expect(shown("if a:\n    b", "typed", false)).toBe("if a:\n    b");
  });

  it("places the closing bracket of a pair, on any line", () => {
    expect(shown("f(a[0], {\n  b: 1,\n})", "auto", true)).toBe(
      "f(a[0_, {\n__b: 1,\n__",
    );
  });

  it("leaves a bracket without its pair to be typed", () => {
    expect(shown('":)" + (a)', "auto", true)).toBe('":)" + (a_');
    expect(shown("(]", "auto", true)).toBe("(]");
  });
});

describe("codeKinds", () => {
  it("tells indents, line ends and symbols from the rest", () => {
    expect(codeKinds("a +\n \tb")).toEqual([
      "",
      "",
      "sym",
      "nl",
      "ind",
      "ind ind--tab",
      "",
    ]);
  });
});
