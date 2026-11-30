import { invoke } from "@tauri-apps/api/core";
import { createPinia, setActivePinia } from "pinia";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { useAppStore } from "./app";
import { BAND_LINGER_MS, useProgressStore } from "./progress";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));

const LEVEL = { level: 3, total: 1300, into: 100, need: 900 };

/** Answers the core the way the projector would: its status and the session row as it stands. */
function core(state: { status: string; reason: string | null }) {
  vi.mocked(invoke).mockImplementation(async (command: string) => {
    if (command === "stats_status") {
      return { state: state.status };
    }
    if (command === "progress_level") {
      return LEVEL;
    }
    if (command === "session_xp") {
      return {
        mode: "words",
        reason: state.reason,
        practice_ms: 60_000,
        accuracy: 100,
        base: 10,
        bonus: 0,
        xp: 10,
        new_level: null,
      };
    }
    throw new Error(`unexpected ${command}`);
  });
}

async function settle(): Promise<void> {
  for (let i = 0; i < 5; i += 1) {
    await Promise.resolve();
  }
}

const LEVEL_UP = { ts: "t", id: "level-3", kind: "level" } as const;

describe("progress store", () => {
  beforeEach(() => {
    setActivePinia(createPinia());
    vi.mocked(invoke).mockReset();
  });
  afterEach(() => {
    vi.useRealTimers();
  });

  it("reads the level once and again after the projector passes", async () => {
    core({ status: "idle", reason: null });
    const progress = useProgressStore();

    progress.showLevel();
    await settle();
    expect(progress.level).toEqual(LEVEL);
    progress.showLevel();
    await settle();
    expect(invoke).toHaveBeenCalledTimes(2);

    progress.statusChanged({ state: "idle" });
    await settle();
    expect(invoke).toHaveBeenCalledTimes(4);
  });

  it("waits out a rebuild before it reads the level", async () => {
    const state = { status: "rebuilding", reason: null };
    core(state);
    const progress = useProgressStore();

    progress.showLevel();
    await settle();
    expect(progress.levelState).toBe("loading");

    state.status = "idle";
    progress.statusChanged({ state: "idle" });
    await settle();
    expect(progress.levelState).toBe("ready");
  });

  it("takes the XP of a session only once it has ended", async () => {
    const state = { status: "idle", reason: null as string | null };
    core(state);
    const progress = useProgressStore();

    progress.followEnded("s1");
    await settle();
    expect(progress.endedState).toBe("loading");
    expect(progress.endedXp).toBeNull();

    state.reason = "completed";
    progress.statusChanged({ state: "idle" });
    await settle();
    expect(progress.endedState).toBe("ready");
    expect(progress.endedXp?.xp).toBe(10);
  });

  it("reports a failed projector instead of loading forever", async () => {
    core({ status: "idle", reason: null });
    const progress = useProgressStore();

    progress.followEnded("s1");
    await settle();
    progress.statusChanged({ state: "failed", message: "disk" });
    expect(progress.endedState).toBe("error");
    expect(progress.levelState).toBe("error");
  });

  it("puts a reward in the band during a session and lets it go", () => {
    vi.useFakeTimers();
    core({ status: "idle", reason: null });
    useAppStore().go("typing");
    const progress = useProgressStore();

    progress.rewardArrived(LEVEL_UP);
    progress.rewardArrived({ ts: "t", id: "x", kind: "unknown" });
    expect(progress.band).toHaveLength(1);
    expect(progress.band[0].lines.title).toBe("Level 3");
    // Nothing is read during typing.
    expect(invoke).not.toHaveBeenCalled();

    vi.advanceTimersByTime(BAND_LINGER_MS);
    expect(progress.band).toHaveLength(0);
  });

  it("lets a reward go when its animation ends, and forgets the band", () => {
    vi.useFakeTimers();
    core({ status: "idle", reason: null });
    useAppStore().go("typing");
    const progress = useProgressStore();

    progress.rewardArrived(LEVEL_UP);
    progress.rewardArrived(LEVEL_UP);
    progress.dismiss(progress.band[0].key);
    expect(progress.band).toHaveLength(1);
    progress.clearBand();
    expect(progress.band).toHaveLength(0);
    expect(vi.getTimerCount()).toBe(0);
  });

  it("reads the level when a reward arrives outside a session", async () => {
    core({ status: "idle", reason: null });
    const progress = useProgressStore();

    progress.rewardArrived(LEVEL_UP);
    await settle();
    expect(progress.band).toHaveLength(0);
    expect(progress.level).toEqual(LEVEL);
  });
});
