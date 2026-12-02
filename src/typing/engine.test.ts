import { describe, expect, it } from "vitest";
import { DONE, ERROR, FIXED, TypingEngine, UPCOMING } from "./engine";

describe("TypingEngine in keep-going mode", () => {
  it("advances on a correct key", () => {
    const engine = new TypingEngine("ab", "continue");
    expect(engine.type("a")).toEqual({ pos: 0, expected: "a", correct: true });
    expect(engine.stateAt(0)).toBe(DONE);
    expect(engine.cursor).toBe(1);
  });

  it("marks a wrong key and advances, keeping what was typed", () => {
    const engine = new TypingEngine("ab", "continue");
    expect(engine.type("x")).toEqual({ pos: 0, expected: "a", correct: false });
    expect(engine.stateAt(0)).toBe(ERROR);
    expect(engine.wrongCharAt(0)).toBe("x");
    expect(engine.cursor).toBe(1);
  });

  it("finishes at the end and ignores further keys", () => {
    const engine = new TypingEngine("a", "continue");
    expect(engine.finished).toBe(false);
    engine.type("a");
    expect(engine.finished).toBe(true);
    expect(engine.type("a")).toBeNull();
  });

  it("clears on Backspace and remembers the error when retyped", () => {
    const engine = new TypingEngine("ab", "continue");
    engine.type("x");
    expect(engine.backspace()).toBe(0);
    expect(engine.cursor).toBe(0);
    expect(engine.stateAt(0)).toBe(UPCOMING);
    expect(engine.wrongCharAt(0)).toBeUndefined();
    engine.type("a");
    expect(engine.stateAt(0)).toBe(FIXED);
  });

  it("does nothing on Backspace at the start", () => {
    const engine = new TypingEngine("ab", "continue");
    expect(engine.backspace()).toBeNull();
  });

  it("can go wrong again after a correction", () => {
    const engine = new TypingEngine("ab", "continue");
    engine.type("x");
    engine.backspace();
    engine.type("y");
    expect(engine.stateAt(0)).toBe(ERROR);
    expect(engine.wrongCharAt(0)).toBe("y");
  });

  it("does not depend on the length of the text", () => {
    const engine = new TypingEngine("a".repeat(1_000_000), "continue");
    for (let i = 0; i < 1000; i += 1) {
      engine.type("a");
    }
    expect(engine.cursor).toBe(1000);
  });
});

describe("TypingEngine with placed characters", () => {
  /** `_` marks a placed character, shown as a space. */
  function engine(marked: string, onError: "continue" | "stop" = "continue") {
    return new TypingEngine(
      marked.replace(/_/g, " "),
      onError,
      Uint8Array.from(marked, (c) => (c === "_" ? 1 : 0)),
    );
  }

  it("jumps over them after a press, right or wrong", () => {
    const right = engine("a\n__b");
    right.type("a");
    expect(right.type("\n")).toEqual({ pos: 1, expected: "\n", correct: true });
    expect(right.cursor).toBe(4);
    expect(right.stateAt(2)).toBe(DONE);

    const wrong = engine("a\n__b");
    wrong.type("a");
    wrong.type("x");
    expect(wrong.cursor).toBe(4);
    expect(wrong.stateAt(1)).toBe(ERROR);
  });

  it("waits before them in stop mode", () => {
    const e = engine("a\n__b", "stop");
    e.type("a");
    e.type("x");
    expect(e.cursor).toBe(1);
    expect(e.stateAt(2)).toBe(UPCOMING);
  });

  it("jumps back over them with Backspace", () => {
    const e = engine("a\n__b");
    e.type("a");
    e.type("\n");
    expect(e.backspace()).toBe(1);
    expect(e.cursor).toBe(1);
    expect(e.stateAt(2)).toBe(UPCOMING);
  });

  it("starts past them, and ends when only they are left", () => {
    const e = engine("_a_");
    expect(e.cursor).toBe(1);
    expect(e.backspace()).toBeNull();
    e.type("a");
    expect(e.finished).toBe(true);
  });
});

describe("TypingEngine in stop mode", () => {
  it("stays on a wrong key until the right one, then marks it fixed", () => {
    const engine = new TypingEngine("ab", "stop");
    engine.type("x");
    expect(engine.cursor).toBe(0);
    expect(engine.stateAt(0)).toBe(ERROR);
    engine.type("y");
    expect(engine.wrongCharAt(0)).toBe("y");
    expect(engine.type("a")?.correct).toBe(true);
    expect(engine.cursor).toBe(1);
    expect(engine.stateAt(0)).toBe(FIXED);
    expect(engine.wrongCharAt(0)).toBeUndefined();
  });

  it("clears a waiting error with Backspace without moving back", () => {
    const engine = new TypingEngine("ab", "stop");
    engine.type("a");
    engine.type("x");
    expect(engine.backspace()).toBe(1);
    expect(engine.cursor).toBe(1);
    expect(engine.stateAt(1)).toBe(UPCOMING);
    expect(engine.stateAt(0)).toBe(DONE);
    expect(engine.backspace()).toBe(0);
    expect(engine.cursor).toBe(0);
  });
});
