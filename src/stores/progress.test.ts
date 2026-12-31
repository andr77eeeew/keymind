import { invoke } from "@tauri-apps/api/core";
import { createPinia, setActivePinia } from "pinia";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { nextTick } from "vue";
import { useAppStore } from "./app";
import { useSettingsStore } from "./settings";
import { BAND_LINGER_MS, useProgressStore } from "./progress";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));

const LEVEL = { level: 3, total: 1300, into: 100, need: 900 };

const DETAILS = {
  substitutions: 2,
  omissions: 1,
  transpositions: 0,
  shift_errors: 1,
  recovery: null,
};

/** Answers the core the way the projector would: its status and the session row as it stands. */
function core(state: { status: string; reason: string | null }) {
  vi.mocked(invoke).mockImplementation(async (command: string) => {
    if (command === "stats_status") {
      return { state: state.status };
    }
    if (command === "progress_level") {
      return LEVEL;
    }
    if (command === "progress_overview") {
      return overviewWith(LEVEL);
    }
    if (command === "achievements") {
      return { board: { items: [] }, error: null };
    }
    if (command === "weekly_events") {
      return {
        board: { current: { id: "symbol-week" }, upcoming: [], past: [] },
        error: null,
      };
    }
    if (command === "session_play") {
      return { challenge: null, race: null, ghost: null };
    }
    if (command === "challenges") {
      return { board: [], ghosts: [], error: null };
    }
    if (command === "stats_session") {
      return { details: DETAILS };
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
        achievements: [],
        earned: [],
      };
    }
    throw new Error(`unexpected ${command}`);
  });
}

function overviewWith(level: typeof LEVEL) {
  return {
    level,
    streak: { days: 4, longest: 9, freezes: 0, today: true },
    goals: {
      today_minutes: 6,
      goal_minutes: 15,
      week_sessions: 2,
      goal_sessions: 5,
      suggested_minutes: null,
    },
    quests: { daily: [], weekly: [], personal: null },
    quests_error: null,
  };
}

function calls(command: string): number {
  return vi.mocked(invoke).mock.calls.filter(([name]) => name === command)
    .length;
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

  it("reads the streak again when the window comes back on another day", async () => {
    vi.useFakeTimers({ now: new Date(2026, 11, 1, 23, 50), toFake: ["Date"] });
    core({ status: "idle", reason: null });
    const progress = useProgressStore();
    progress.windowUsed();
    progress.showOverview();
    await settle();
    expect(calls("progress_overview")).toBe(1);

    progress.windowUsed();
    await settle();
    expect(calls("progress_overview")).toBe(1);

    vi.setSystemTime(new Date(2026, 11, 2, 8, 0));
    progress.windowUsed();
    await settle();
    expect(calls("progress_overview")).toBe(2);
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

  it("reads the challenge and race of an ended session with its XP", async () => {
    core({ status: "idle", reason: "completed" });
    const progress = useProgressStore();

    progress.followEnded("s1");
    await settle();
    expect(progress.endedPlay).toEqual({
      challenge: null,
      race: null,
      ghost: null,
    });
    expect(calls("session_play")).toBe(1);
    expect(progress.endedDetails).toEqual(DETAILS);
  });

  it("reads the Challenges tab when it opens and after a failure", async () => {
    core({ status: "idle", reason: null });
    const progress = useProgressStore();

    progress.showChallenges();
    await settle();
    expect(progress.challengesState).toBe("ready");
    expect(progress.challengeList?.board).toEqual([]);
    progress.statusChanged({ state: "failed", message: "disk" });
    expect(progress.challengesState).toBe("error");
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

  it("says in the band that today counts, and reads nothing during typing", () => {
    vi.useFakeTimers();
    core({ status: "idle", reason: null });
    useAppStore().go("typing");
    const progress = useProgressStore();

    progress.dayCounted(23);
    expect(progress.band.map((item) => item.lines.title)).toEqual(["Day 23"]);
    expect(invoke).not.toHaveBeenCalled();
  });

  it("lights the flame at once when today counts on another screen", async () => {
    core({ status: "idle", reason: null });
    const progress = useProgressStore();
    progress.showOverview();
    await settle();

    progress.dayCounted(23);
    await settle();
    expect(progress.band).toHaveLength(0);
    expect(calls("progress_overview")).toBe(2);
  });

  it("reads the level when a reward arrives outside a session", async () => {
    core({ status: "idle", reason: null });
    const progress = useProgressStore();

    progress.rewardArrived(LEVEL_UP);
    await settle();
    expect(progress.band).toHaveLength(0);
    expect(progress.level).toEqual(LEVEL);
  });

  it("reads the overview once, with the level, and again after a pass", async () => {
    core({ status: "idle", reason: null });
    const progress = useProgressStore();

    progress.showOverview();
    await settle();
    expect(progress.overviewState).toBe("ready");
    expect(progress.overview?.streak.days).toBe(4);
    expect(progress.level).toEqual(LEVEL);
    progress.showOverview();
    await settle();
    expect(calls("progress_overview")).toBe(1);

    progress.statusChanged({ state: "idle" });
    await settle();
    expect(calls("progress_overview")).toBe(2);
  });

  it("reads the overview once a rebuild that held the first read ends", async () => {
    const state = { status: "rebuilding", reason: null };
    core(state);
    const progress = useProgressStore();

    progress.showOverview();
    await settle();
    expect(progress.overviewState).toBe("loading");
    expect(calls("progress_overview")).toBe(0);

    state.status = "idle";
    progress.statusChanged({ state: "idle" });
    await settle();
    expect(progress.overviewState).toBe("ready");
  });

  it("shows an error when the statistics failed, and reads again when asked", async () => {
    const state = { status: "failed", reason: null };
    core(state);
    const progress = useProgressStore();

    progress.showOverview();
    await settle();
    expect(progress.overviewState).toBe("error");
    expect(calls("progress_overview")).toBe(0);

    state.status = "idle";
    progress.showOverview();
    await settle();
    expect(progress.overviewState).toBe("ready");
  });

  it("counts again when a goal changes", async () => {
    core({ status: "idle", reason: null });
    const progress = useProgressStore();
    const settings = useSettingsStore();
    progress.showOverview();
    await settle();

    settings.settings = { ...settings.settings, goal_minutes: 30 };
    await nextTick();
    await settle();
    expect(calls("progress_overview")).toBe(2);
  });

  it("reads the achievements again after a pass only while their tab is open", async () => {
    core({ status: "idle", reason: null });
    const progress = useProgressStore();
    const app = useAppStore();
    app.goProgress("achievements");

    progress.showAchievements();
    await settle();
    expect(progress.achievementsState).toBe("ready");
    progress.statusChanged({ state: "idle" });
    await settle();
    expect(calls("achievements")).toBe(2);

    app.go("home");
    progress.statusChanged({ state: "idle" });
    progress.rewardArrived({
      ts: "t",
      id: "achievement-first-steps",
      kind: "achievement",
    });
    await settle();
    expect(calls("achievements")).toBe(2);

    // Opening the tab again reads what the passes changed.
    app.goProgress("achievements");
    progress.showAchievements();
    await settle();
    expect(calls("achievements")).toBe(3);
  });

  it("counts the achievements again when streaks are turned off", async () => {
    core({ status: "idle", reason: null });
    const progress = useProgressStore();
    const settings = useSettingsStore();
    useAppStore().goProgress("achievements");
    progress.showAchievements();
    await settle();

    settings.settings = { ...settings.settings, streaks: false };
    await nextTick();
    await settle();
    expect(calls("achievements")).toBe(2);
  });

  describe("weekly events", () => {
    it("reads them for a screen and again after a pass", async () => {
      core({ status: "idle", reason: null });
      const progress = useProgressStore();
      progress.statusChanged({ state: "idle" });
      await settle();
      expect(calls("weekly_events")).toBe(0);

      progress.showEvents();
      await settle();
      expect(progress.event?.id).toBe("symbol-week");
      progress.showEvents();
      await settle();
      expect(calls("weekly_events")).toBe(1);

      progress.statusChanged({ state: "idle" });
      await settle();
      expect(calls("weekly_events")).toBe(2);
    });

    it("reads nothing during a session", async () => {
      core({ status: "idle", reason: null });
      const progress = useProgressStore();
      progress.showEvents();
      await settle();
      useAppStore().screen = "typing";
      progress.rewardArrived(LEVEL_UP);
      await settle();
      expect(calls("weekly_events")).toBe(1);

      useAppStore().screen = "home";
      progress.showEvents();
      await settle();
      expect(calls("weekly_events")).toBe(2);
      progress.clearBand();
    });

    it("has no event while events or the gamification are off", async () => {
      core({ status: "idle", reason: null });
      const progress = useProgressStore();
      const settings = useSettingsStore();
      progress.showEvents();
      await settle();
      settings.settings = { ...settings.settings, events: false };
      expect(progress.event).toBeNull();
      progress.statusChanged({ state: "idle" });
      progress.showEvents();
      await settle();
      expect(calls("weekly_events")).toBe(1);

      settings.settings = {
        ...settings.settings,
        events: true,
        gamification: false,
      };
      expect(progress.event).toBeNull();
      expect(progress.eventsOn).toBe(false);
    });

    it("reads them again on another day, when the week may be over", async () => {
      vi.useFakeTimers({ now: new Date(2027, 0, 10, 23, 50) });
      core({ status: "idle", reason: null });
      const progress = useProgressStore();
      progress.showEvents();
      await settle();
      vi.setSystemTime(new Date(2027, 0, 11, 8, 0));
      progress.windowUsed();
      await settle();
      expect(calls("weekly_events")).toBe(2);
    });

    it("shows no old event when the statistics fail", async () => {
      core({ status: "idle", reason: null });
      const progress = useProgressStore();
      progress.showEvents();
      await settle();
      progress.statusChanged({ state: "failed", message: "broken" });
      expect(progress.eventsState).toBe("error");
      expect(progress.event).toBeNull();
    });
  });
});
