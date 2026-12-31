import { describe, expect, it } from "vitest";
import { figureFor } from "./scenes";

const name = (...args: Parameters<typeof figureFor>) => {
  const figure = figureFor(...args);
  return figure && `${figure.shape} ${figure.paint}`;
};

describe("figureFor", () => {
  it("gives every screen its figure", () => {
    expect(name("home")).toBe("sphere amber");
    expect(name("brain")).toBe("halo lilac");
    expect(name("statistics")).toBe("dunes blue");
    expect(name("summary")).toBe("rings teal");
    expect(name("past")).toBe("rings teal");
    expect(name("test-result")).toBe("rings teal");
  });

  it("leaves Settings bare", () => {
    expect(name("settings")).toBeNull();
  });

  it("shows the mode that is chosen or pointed at", () => {
    expect(name("home", { mode: null })).toBe("sphere amber");
    expect(name("home", { mode: "words" })).toBe("ribbons amber");
    expect(name("setup", { mode: "adaptive" })).toBe("halo lilac");
    expect(name("setup", { mode: "texts" })).toBe("fan blue");
    expect(name("setup", { mode: "code" })).toBe("stripes coral");
    expect(name("setup", { mode: "symbols" })).toBe("petals lilac");
    expect(name("setup", { mode: "zen" })).toBe("glow amber");
    // Only a screen that offers modes follows one.
    expect(name("statistics", { mode: "words" })).toBe("dunes blue");
  });

  it("changes with the tab of Progress", () => {
    expect(name("progress", { tab: "achievements" })).toBe("petals lilac");
    expect(name("progress", { tab: "quests" })).toBe("sphere coral");
    expect(name("progress", { tab: "challenges" })).toBe("stripes coral");
  });

  it("gives the Events tab the figure of the mode of its event", () => {
    expect(name("progress", { tab: "events" })).toBe("sphere lilac");
    expect(name("progress", { tab: "events", mode: "symbols" })).toBe(
      "petals lilac",
    );
    expect(name("progress", { tab: "events", mode: "code" })).toBe(
      "stripes coral",
    );
    expect(name("progress", { tab: "quests", mode: "code" })).toBe(
      "sphere coral",
    );
  });
});
