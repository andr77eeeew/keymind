import { createPinia, setActivePinia } from "pinia";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { newsText } from "../figure/mood";
import type { Figure } from "../figure/scene";
import {
  FAILED_FIGURE_MS,
  FIGURE_AT_LEAST_MS,
  QUIET_REBUILD_MS,
  useReactionsStore,
} from "./reactions";
import { useSettingsStore } from "./settings";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/window", () => ({ getCurrentWindow: vi.fn() }));

const OWN: Figure = { shape: "sphere", paint: "amber" };

describe("the reactions", () => {
  beforeEach(() => {
    setActivePinia(createPinia());
    vi.useFakeTimers();
  });
  afterEach(() => vi.useRealTimers());

  const said = () => {
    const { line } = useReactionsStore();
    return line && newsText(line);
  };
  const shape = () => useReactionsStore().shown(OWN, false)?.shape;

  it("show an import that was over at once long enough to see", () => {
    const store = useReactionsStore();
    store.importGoesOn(["Walden.txt"], 0);
    expect(said()).toBe("Importing Walden");
    vi.advanceTimersByTime(50);
    store.importEnded(["Walden.txt"], []);
    expect(said()).toBe("Walden added");
    expect(shape()).toBe("fan");
    vi.advanceTimersByTime(FIGURE_AT_LEAST_MS);
    expect(shape()).toBe("sphere");
  });

  it("keep the words of a failed import after its figure", () => {
    const store = useReactionsStore();
    store.importGoesOn(["a.txt"], 0);
    store.importEnded(["a.txt"], ["a.txt"]);
    expect(store.shown(OWN, false)?.paint).toBe("coral");
    vi.advanceTimersByTime(FAILED_FIGURE_MS);
    expect(shape()).toBe("sphere");
    expect(said()).toBe("a was not added");
  });

  it("do not let the end of one import cut off the next", () => {
    const store = useReactionsStore();
    store.importGoesOn(["a.txt"], 0);
    store.importEnded(["a.txt"], []);
    store.importGoesOn(["b.txt"], 0);
    vi.advanceTimersByTime(FIGURE_AT_LEAST_MS * 2);
    expect(shape()).toBe("fan");
  });

  it("show a rebuild of the core only when it takes a while", () => {
    const store = useReactionsStore();
    store.rebuildBegan(false);
    vi.advanceTimersByTime(QUIET_REBUILD_MS / 2);
    store.rebuildEnded(true);
    vi.advanceTimersByTime(QUIET_REBUILD_MS);
    expect(store.line).toBeNull();

    // It reports its progress all the time, which must not put the line off.
    for (let i = 0; i < 4; i += 1) {
      store.rebuildBegan(false);
      vi.advanceTimersByTime(QUIET_REBUILD_MS / 3);
    }
    expect(said()).toBe("Rebuilding statistics");
    expect(shape()).toBe("rings");
  });

  it("show a rebuild over the rest of a failed import", () => {
    const store = useReactionsStore();
    store.importGoesOn(["a.txt"], 0);
    store.importEnded(["a.txt"], ["a.txt"]);
    store.rebuildBegan(true);
    expect(shape()).toBe("rings");
  });

  it("end the rings after a rebuild, whatever the projector says next", () => {
    const store = useReactionsStore();
    store.rebuildBegan(true);
    store.rebuildEnded(true);
    store.rebuildEnded(true);
    expect(said()).toBe("Statistics are up to date");
    expect(shape()).toBe("rings");
    vi.advanceTimersByTime(FIGURE_AT_LEAST_MS);
    expect(shape()).toBe("sphere");
  });

  it("leave the figure alone when they are off, and still say it in words", () => {
    const store = useReactionsStore();
    useSettingsStore().settings.reactions = false;
    store.importGoesOn(["a.txt"], 0);
    expect(store.shown(OWN, true)).toBe(OWN);
    expect(said()).toBe("Importing a");
  });

  it("show only an error where no header can say the rest", () => {
    const store = useReactionsStore();
    store.importGoesOn(["a.txt"], 0);
    expect(store.shown(OWN, false, false)).toBe(OWN);
    expect(store.shown(OWN, true, false)?.paint).toBe("coral");
  });
});
