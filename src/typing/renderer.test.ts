import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { placedPositions } from "./code";
import { TypingEngine } from "./engine";
import { chunkEnd, codeChunkEnd, TextRenderer } from "./renderer";

function setup(
  text: string,
  onError: "continue" | "stop" = "continue",
  blind = false,
) {
  const windowEl = document.createElement("div");
  const stream = document.createElement("div");
  windowEl.append(stream);
  document.body.append(windowEl);
  const engine = new TypingEngine(text, onError);
  const renderer = new TextRenderer(windowEl, stream, engine, { blind });
  const glyph = (i: number): HTMLElement =>
    stream.querySelectorAll<HTMLElement>(".c")[i];
  return { engine, renderer, stream, glyph };
}

describe("chunkEnd", () => {
  it("cuts just after a space, so words stay whole", () => {
    const text = `${"a".repeat(600)} ${"b".repeat(600)}`;
    expect(chunkEnd(text, 0)).toBe(601);
  });

  it("returns the end of a short text", () => {
    expect(chunkEnd("short", 0)).toBe(5);
  });

  it("cuts anyway when a text has no spaces", () => {
    expect(chunkEnd("a".repeat(5000), 0)).toBe(2048);
    expect(chunkEnd("a".repeat(5000), 4000)).toBe(5000);
  });
});

describe("codeChunkEnd", () => {
  it("cuts just after a line end", () => {
    const text = `${"a".repeat(2100)}\n${"b".repeat(3000)}`;
    expect(codeChunkEnd(text, 0)).toBe(2101);
    expect(codeChunkEnd("a b\nc", 0)).toBe(5);
  });
});

describe("TextRenderer for code", () => {
  /** Lines are counted from the line ends, which is what a browser does with them. */
  function code(text: string, lines = 10) {
    vi.spyOn(HTMLElement.prototype, "offsetTop", "get").mockImplementation(
      function (this: HTMLElement) {
        let top = 0;
        for (let el = this.previousElementSibling; el;) {
          top += el.textContent === "↵" ? 1 : 0;
          el = el.previousElementSibling;
        }
        return top;
      },
    );
    const real = window.getComputedStyle.bind(window);
    vi.spyOn(window, "getComputedStyle").mockImplementation(
      (el) =>
        new Proxy(real(el), {
          get: (target, name) =>
            name === "getPropertyValue"
              ? () => String(lines)
              : Reflect.get(target, name),
        }),
    );
    const windowEl = document.createElement("div");
    const stream = document.createElement("div");
    windowEl.append(stream);
    const engine = new TypingEngine(
      text,
      "continue",
      placedPositions(text, { code_indents: "auto", code_brackets: false }),
    );
    const renderer = new TextRenderer(windowEl, stream, engine, {
      code: true,
    });
    const glyph = (i: number): HTMLElement =>
      stream.querySelectorAll<HTMLElement>(".c")[i];
    const type = (keys: string): void => {
      for (const key of keys) {
        engine.type(key);
        renderer.moveCursor(engine.cursor);
      }
    };
    return { engine, renderer, stream, glyph, type };
  }
  afterEach(() => {
    vi.restoreAllMocks();
  });

  it("draws a line end as a glyph with the real one after it", () => {
    const { stream, glyph } = code("a:\n  b");
    expect(stream.textContent).toBe("a:↵\n  b");
    expect(stream.querySelectorAll(".w")).toHaveLength(0);
    expect(glyph(1).className).toBe("c sym");
    expect(glyph(2).className).toBe("c nl");
    expect(glyph(3).className).toBe("c ind");
  });

  it("repaints every indent the cursor jumped over, both ways", () => {
    const { engine, renderer, glyph, type } = code("a\n  b");
    type("a\n");
    expect(glyph(1).className).toBe("c done nl");
    expect(glyph(2).className).toBe("c done ind");
    expect(glyph(3).className).toBe("c done ind");
    expect(glyph(4).className).toBe("c cur");

    engine.backspace();
    renderer.moveCursor(engine.cursor);
    expect(glyph(1).className).toBe("c cur nl");
    expect(glyph(2).className).toBe("c ind");
    expect(glyph(4).className).toBe("c");
  });

  it("gives a wrong Enter a sign", () => {
    const { glyph, type } = code("ab\nc");
    type("\n");
    expect(glyph(0).dataset.typed).toBe("↵");
  });

  it("rests the cursor on the fifth line and stops at the last one", () => {
    const text = Array.from({ length: 10 }, () => "a").join("\n");
    const { stream, type } = code(text, 6);
    const shift = () => stream.style.transform;
    type("a\na\na\na\n");
    expect(shift()).toBe("translateY(0px)");
    type("a\n");
    expect(shift()).toBe("translateY(-1px)");
    type("a\na\na\n");
    expect(shift()).toBe("translateY(-4px)");
    type("a\n");
    expect(shift()).toBe("translateY(-4px)");
  });
});

describe("TextRenderer", () => {
  // jsdom has no layout, so every offsetTop is 0. This fakes lines of 60 characters: elements are
  // first measured in text order, which is all the renderer's single measuring pass relies on.
  beforeEach(() => {
    const order = new WeakMap<HTMLElement, number>();
    let next = 0;
    vi.spyOn(HTMLElement.prototype, "offsetTop", "get").mockImplementation(
      function (this: HTMLElement) {
        let id = order.get(this);
        if (id === undefined) {
          id = next;
          next += 1;
          order.set(this, id);
        }
        return Math.floor(id / 60);
      },
    );
  });
  afterEach(() => {
    vi.restoreAllMocks();
  });

  it("renders every character of a short text with the cursor on the first", () => {
    const { stream, glyph } = setup("hi there");
    expect(stream.textContent).toBe("hi there");
    expect(glyph(0).className).toBe("c cur");
    expect(glyph(1).className).toBe("c");
  });

  it("keeps a word in a no-wrap group and a space outside it", () => {
    const { stream } = setup("hi there");
    const words = stream.querySelectorAll(".w");
    expect(words).toHaveLength(2);
    expect(words[0].textContent).toBe("hi");
    expect(stream.children[1].textContent).toBe(" ");
  });

  it("lets a very long word break", () => {
    const { stream } = setup("x".repeat(100));
    expect(stream.querySelectorAll(".w")).toHaveLength(0);
  });

  it("moves the text up by whole lines, keeping the cursor on the second", () => {
    const { engine, renderer, stream } = setup("word ".repeat(100));
    expect(stream.style.transform).toBe("translateY(0px)");
    for (let i = 0; i < 125; i += 1) {
      engine.type(engine.text[engine.cursor]);
      renderer.moveCursor(engine.cursor);
    }
    expect(stream.style.transform).toBe("translateY(-1px)");
  });

  it("hides the line that has just left the window, and shows it again", () => {
    const { engine, renderer, glyph } = setup("abcde ".repeat(100));
    const typeTo = (cursor: number) => {
      while (engine.cursor < cursor) {
        engine.type(engine.text[engine.cursor]);
        renderer.moveCursor(engine.cursor);
      }
    };
    typeTo(119);
    expect(glyph(0).style.visibility).toBe("");
    // The third line: the first one is gone, the second stays.
    typeTo(120);
    expect(glyph(0).style.visibility).toBe("hidden");
    expect(glyph(59).style.visibility).toBe("hidden");
    expect(glyph(60).style.visibility).toBe("");
    // The fourth line: only the nearest line above can reach into the window.
    typeTo(180);
    expect(glyph(0).style.visibility).toBe("");
    expect(glyph(60).style.visibility).toBe("hidden");

    engine.backspace();
    renderer.moveCursor(engine.cursor);
    expect(glyph(60).style.visibility).toBe("");
    expect(glyph(0).style.visibility).toBe("hidden");
  });

  it("paints done, error and fixed from the engine", () => {
    const { engine, renderer, glyph } = setup("abc");
    engine.type("a");
    renderer.moveCursor(engine.cursor);
    expect(glyph(0).className).toBe("c done");
    expect(glyph(1).className).toBe("c cur");

    engine.type("x");
    renderer.moveCursor(engine.cursor);
    expect(glyph(1).className).toBe("c err");
    expect(glyph(1).dataset.typed).toBe("x");

    engine.backspace();
    renderer.moveCursor(engine.cursor);
    expect(glyph(1).className).toBe("c cur");
    expect(glyph(1).dataset.typed).toBeUndefined();
    expect(glyph(2).className).toBe("c");

    engine.type("b");
    renderer.moveCursor(engine.cursor);
    expect(glyph(1).className).toBe("c fixed");
  });

  it("shows no error in Blind mode", () => {
    const { engine, renderer, glyph } = setup("abc", "continue", true);
    engine.type("x");
    renderer.moveCursor(engine.cursor);
    expect(glyph(0).className).toBe("c done");
    expect(glyph(0).dataset.typed).toBeUndefined();
    expect(glyph(1).className).toBe("c cur");
  });

  it("marks the ghost's position and moves the mark", () => {
    const { renderer, glyph } = setup("abc");
    renderer.moveGhost(0);
    expect(glyph(0).className).toBe("c cur ghost");
    renderer.moveGhost(2);
    expect(glyph(0).className).toBe("c cur");
    expect(glyph(2).className).toBe("c ghost");
  });

  it("shows an error waiting at the cursor in stop mode", () => {
    const { engine, renderer, glyph } = setup("abc", "stop");
    engine.type("x");
    renderer.moveCursor(engine.cursor);
    expect(glyph(0).className).toBe("c err");
    engine.backspace();
    renderer.moveCursor(engine.cursor);
    expect(glyph(0).className).toBe("c cur");
  });

  it("keeps the DOM small on a long text, and the cost flat", async () => {
    const word = "word ";
    const { engine, renderer, stream } = setup(word.repeat(200_000));
    const initial = stream.querySelectorAll(".c").length;
    expect(initial).toBeLessThan(2100);

    for (let i = 0; i < 6000; i += 1) {
      engine.type(engine.text[engine.cursor]);
      renderer.moveCursor(engine.cursor);
      if (i % 100 === 0) {
        await new Promise((resolve) => setTimeout(resolve, 0));
      }
    }
    await new Promise((resolve) => setTimeout(resolve, 0));
    expect(stream.querySelectorAll(".c").length).toBeLessThan(2600);
    expect(stream.querySelector(".cur")).not.toBeNull();
    renderer.dispose();
    expect(stream.childElementCount).toBe(0);
  });

  it("brings earlier text back when Backspace goes past the window", async () => {
    const { engine, renderer, stream } = setup("word ".repeat(2000));
    for (let i = 0; i < 3000; i += 1) {
      engine.type(engine.text[engine.cursor]);
      renderer.moveCursor(engine.cursor);
      if (i % 100 === 0) {
        await new Promise((resolve) => setTimeout(resolve, 0));
      }
    }
    await new Promise((resolve) => setTimeout(resolve, 0));
    for (let i = 0; i < 2500; i += 1) {
      engine.backspace();
      renderer.moveCursor(engine.cursor);
    }
    expect(engine.cursor).toBe(500);
    const current = stream.querySelector(".cur");
    expect(current).not.toBeNull();
    expect(current?.textContent).toBe(engine.text[500]);
  });
});

describe("TextRenderer window height", () => {
  afterEach(() => {
    document.body.replaceChildren();
  });

  function withLines(text: string, full: string) {
    const windowEl = document.createElement("div");
    windowEl.style.setProperty("--lines", full);
    const stream = document.createElement("div");
    windowEl.append(stream);
    document.body.append(windowEl);
    // A style sheet sets the full height in the app, and this stands in for it after the reset.
    const real = window.getComputedStyle.bind(window);
    vi.spyOn(window, "getComputedStyle").mockImplementation((el) => {
      const style = real(el);
      return new Proxy(style, {
        get: (target, name) =>
          name === "getPropertyValue"
            ? (property: string) =>
                property === "--lines" &&
                !windowEl.style.getPropertyValue(property)
                  ? full
                  : target.getPropertyValue(property)
            : Reflect.get(target, name),
      });
    });
    new TextRenderer(windowEl, stream, new TypingEngine(text, "continue"));
    return windowEl;
  }

  it("gives a short text a window of its own height", () => {
    // jsdom has no layout, so everything measures as one line.
    const windowEl = withLines("short text", "4");
    expect(windowEl.style.getPropertyValue("--lines")).toBe("1");
    vi.restoreAllMocks();
  });

  it("leaves the full height to a text that is not all in the DOM", () => {
    const windowEl = withLines("word ".repeat(1000), "4");
    expect(windowEl.style.getPropertyValue("--lines")).toBe("");
    vi.restoreAllMocks();
  });
});
