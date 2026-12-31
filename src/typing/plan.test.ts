import { invoke } from "@tauri-apps/api/core";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { bookOf, buildPlan, PlanError } from "./plan";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

describe("buildPlan", () => {
  beforeEach(() => {
    vi.mocked(invoke).mockReset();
  });

  it("asks for the words and journals the seed that made them", async () => {
    vi.mocked(invoke).mockResolvedValue("one two");
    const plan = await buildPlan(
      { mode: "words", by: "count", count: 2, pool: 200 },
      7,
    );
    expect(invoke).toHaveBeenCalledWith("generate_words", {
      pool: 200,
      count: 2,
      seed: 7,
    });
    expect(plan).toMatchObject({
      mode: "words",
      text: "one two",
      source: { kind: "words", seed: 7, pool: 200, count: 2 },
    });
    expect(plan.seconds).toBeUndefined();
  });

  it("gives a timed session more words than the limit can use", async () => {
    vi.mocked(invoke).mockResolvedValue("words");
    const plan = await buildPlan(
      { mode: "words", by: "time", seconds: 30, pool: 1000 },
      1,
    );
    expect(vi.mocked(invoke).mock.calls[0][1]).toMatchObject({ count: 800 });
    expect(plan.seconds).toBe(30);
    expect(plan.source).toMatchObject({ seconds: 30 });
  });

  it("uses the cleaned text of a paste and counts its characters", async () => {
    vi.mocked(invoke).mockResolvedValue({ text: "clean", removed: 2 });
    const plan = await buildPlan({ mode: "paste", text: "clфeanф" });
    expect(plan.text).toBe("clean");
    expect(plan.source).toEqual({ kind: "paste", chars: 5 });
  });

  it("refuses a paste with nothing to type", async () => {
    vi.mocked(invoke).mockResolvedValue({ text: "", removed: 3 });
    await expect(buildPlan({ mode: "paste", text: "ффф" })).rejects.toThrow(
      PlanError,
    );
  });

  it("continues an import where it stopped", async () => {
    vi.mocked(invoke).mockResolvedValue("abcdef");
    const plan = await buildPlan({
      mode: "import",
      item: { id: "x", title: "Book", chars: 6, removed: 0, offset: 2 },
    });
    expect(plan.text).toBe("cdef");
    expect(plan.importOffset).toBe(2);
    expect(plan.source).toEqual({ kind: "import", id: "x", offset: 2 });
  });

  it("starts a finished import over", async () => {
    vi.mocked(invoke).mockResolvedValue("abc");
    const plan = await buildPlan({
      mode: "import",
      item: { id: "x", title: "Book", chars: 3, removed: 0, offset: 3 },
    });
    expect(plan.text).toBe("abc");
    expect(plan.importOffset).toBe(0);
  });

  it("takes the adaptive text, its recipe and its focus from the brain", async () => {
    const source = {
      kind: "adaptive",
      seed: 5,
      recipe: {
        v: 1,
        brain: "heuristic",
        letters: "etaoin",
        focus: "e",
        words: 4,
        before: { e: 512.3 },
      },
    };
    vi.mocked(invoke).mockResolvedValue({
      text: "ten eat note tea",
      source,
      choice: { focus: "e" },
      informed: true,
    });
    const plan = await buildPlan({ mode: "adaptive" }, 5);
    expect(invoke).toHaveBeenCalledWith("next_adaptive", {
      seed: 5,
      today: expect.stringMatching(/^\d{4}-\d{2}-\d{2}$/),
      short: false,
    });
    expect(plan).toMatchObject({
      mode: "adaptive",
      text: "ten eat note tea",
      source,
      detail: "Focus on e",
      focus: ["e"],
    });
  });

  it("asks the core for a Symbols session and puts its focus beside the mode", async () => {
    const source = {
      kind: "symbols",
      seed: 5,
      set: "brackets",
      focus: "{",
      seconds: 30,
    };
    vi.mocked(invoke).mockResolvedValue({
      text: "{ a } b(c)",
      source,
      choice: { set: "brackets", focus: "{", reason: "new", symbols: [] },
      informed: true,
    });
    const plan = await buildPlan(
      { mode: "symbols", set: "brackets", by: "time", seconds: 30 },
      5,
    );
    expect(invoke).toHaveBeenCalledWith("next_symbols_session", {
      set: "brackets",
      count: 0,
      seconds: 30,
      seed: 5,
      today: expect.stringMatching(/^\d{4}-\d{2}-\d{2}$/),
    });
    expect(plan).toMatchObject({
      mode: "symbols",
      text: "{ a } b(c)",
      source,
      seconds: 30,
      detail: "30 seconds with brackets",
      focus: ["{"],
    });
    await buildPlan({ mode: "symbols", set: "all", by: "count", count: 25 }, 6);
    expect(vi.mocked(invoke).mock.calls[1][1]).toMatchObject({
      set: "all",
      count: 25,
      seconds: null,
    });
  });

  it("needs no text for Zen", async () => {
    const plan = await buildPlan({ mode: "zen" });
    expect(plan).toMatchObject({
      mode: "zen",
      text: "",
      source: { kind: "zen" },
    });
    expect(invoke).not.toHaveBeenCalled();
  });
});

describe("bookOf", () => {
  it("reads the author and the title of a passage", () => {
    expect(bookOf("Jane Austen, Pride and Prejudice (1813)")).toEqual({
      author: "Jane Austen",
      title: "Pride and Prejudice",
    });
  });

  it("keeps a comma inside a title", () => {
    expect(
      bookOf("Mary Shelley, Frankenstein, or The Prometheus (1818)"),
    ).toEqual({
      author: "Mary Shelley",
      title: "Frankenstein, or The Prometheus",
    });
  });

  it("gives nothing for another form", () => {
    expect(bookOf("Anonymous")).toBeNull();
  });
});

describe("buildPlan for the screens", () => {
  beforeEach(() => {
    vi.mocked(invoke).mockReset();
  });

  it("names the setup in the panel", async () => {
    vi.mocked(invoke).mockResolvedValue("words");
    const counted = await buildPlan({
      mode: "words",
      by: "count",
      count: 25,
      pool: 1000,
    });
    expect(counted.detail).toBe("25 words, top 1,000");
    const timed = await buildPlan({
      mode: "words",
      by: "time",
      seconds: 60,
      pool: 1000,
    });
    expect(timed.detail).toBe("60 seconds, top 1,000");
  });

  it("names a passage and journals the difficulty it asked for", async () => {
    vi.mocked(invoke).mockResolvedValue({
      id: "p1",
      text: "abc",
      source: "Jane Austen, Pride and Prejudice (1813)",
      difficulty: 2,
    });
    const asked = await buildPlan({ mode: "passage", difficulty: 2 });
    expect(asked.detail).toBe("Pride and Prejudice");
    expect(asked.caption).toBe(
      "Jane Austen, Pride and Prejudice (1813). Public domain.",
    );
    expect(asked.source).toEqual({ kind: "passage", id: "p1", difficulty: 2 });

    const any = await buildPlan({ mode: "passage", difficulty: null });
    expect(any.source).toEqual({ kind: "passage", id: "p1" });
  });

  it("knows how long a file is, for the reading progress", async () => {
    vi.mocked(invoke).mockResolvedValue("abcdef");
    const plan = await buildPlan({
      mode: "import",
      item: { id: "x", title: "Book", chars: 6, removed: 0, offset: 2 },
    });
    expect(plan.importChars).toBe(6);
    expect(plan.detail).toBe("Book");
  });
});

describe("buildPlan for code", () => {
  beforeEach(() => {
    vi.mocked(invoke).mockReset();
    vi.mocked(invoke).mockResolvedValue({
      id: "go/abs",
      lang: "go",
      text: "if x {\n    y\n}",
      indent: 4,
    });
  });

  it("asks for a language and journals it with the snippet", async () => {
    const plan = await buildPlan(
      { mode: "code", lang: "go", tabs: false, avoid: "go/level" },
      5,
    );
    expect(invoke).toHaveBeenCalledWith("pick_snippet", {
      lang: "go",
      avoid: "go/level",
      seed: 5,
    });
    expect(plan).toEqual({
      mode: "code",
      text: "if x {\n    y\n}",
      source: { kind: "code", id: "go/abs", lang: "go" },
      detail: "Go, built-in snippet",
      indent: 4,
    });
  });

  it("turns the indents into tabs when the user types them so", async () => {
    const plan = await buildPlan({ mode: "code", lang: null, tabs: true }, 5);
    expect(plan.text).toBe("if x {\n\ty\n}");
    expect(plan.source).toEqual({ kind: "code", id: "go/abs" });
  });
});

describe("buildPlan for the user's own code", () => {
  const folder = { id: "f1", name: "shop", path: "C:/shop", found: true };

  beforeEach(() => {
    vi.mocked(invoke).mockReset();
    vi.mocked(invoke).mockResolvedValue({
      lang: "go",
      text: "if x {\n    y\n}",
      indent: 4,
      file: "src/a.go",
    });
  });

  it("keeps the path out of the journal and shows it under the text", async () => {
    const plan = await buildPlan(
      { mode: "code_folder", folder, lang: "go", tabs: true, avoid: "old" },
      5,
    );
    expect(invoke).toHaveBeenCalledWith("pick_own_snippet", {
      id: "f1",
      lang: "go",
      avoid: "old",
      seed: 5,
    });
    expect(plan).toEqual({
      mode: "code",
      text: "if x {\n\ty\n}",
      source: { kind: "code_folder", id: "f1", typed: "go", lang: "go" },
      detail: "Go, shop",
      file: "src/a.go",
      caption: "Your file, read from its folder.",
      indent: 4,
      ownSnippet: "if x {\n    y\n}",
    });
  });

  it("leaves out the language when any was asked for", async () => {
    const plan = await buildPlan(
      { mode: "code_folder", folder, lang: null, tabs: false },
      5,
    );
    expect(plan.source).toEqual({ kind: "code_folder", id: "f1", typed: "go" });
  });

  it("says what is wrong with the folder", async () => {
    const failure = async (cause: string, lang: string | null = null) => {
      vi.mocked(invoke).mockRejectedValue(cause);
      const setup = { mode: "code_folder", folder, lang, tabs: false } as const;
      return buildPlan(setup, 5).catch((error: Error) => error.message);
    };
    expect(await failure("the folder was not found at C:/shop")).toMatch(
      /^shop was not found/,
    );
    expect(await failure("this folder has no code to type", "go")).toMatch(
      /^shop has no Go code to type/,
    );
    expect(await failure("this folder has no code to type")).toMatch(
      /^shop has no code to type/,
    );
    expect(await failure("disk")).toMatch(/^shop could not be read/);
  });
});
