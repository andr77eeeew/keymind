import { defineStore } from "pinia";
import { computed, ref, shallowRef, watch } from "vue";
import {
  achievements as readAchievementList,
  challenges as readChallengeList,
  progressLevel,
  progressOverview,
  sessionPlay,
  sessionTip,
  sessionXp,
  statsSession,
  statsStatus,
  weeklyEvents,
  type Achievements,
  type Challenges,
  type SessionDetails,
  type SessionPlay,
  type Level,
  type Progress,
  type Reward,
  type SessionXp,
  type StatsStatus,
  type Tip,
  type WeeklyEvents,
} from "../typing/api";
import { bandLines, dayLines, type BandLines } from "../progress/words";
import { useAppStore } from "./app";
import { useSettingsStore } from "./settings";
import type { ReadState } from "./stats";

/** A reward waiting in the band of the typing screen. */
export interface BandItem {
  key: number;
  lines: BandLines;
}

/**
 * A reward leaves when its animation ends. This is a little longer than `--dur-reward`, and takes
 * it away when no animation ends, as in a hidden window.
 */
export const BAND_LINGER_MS = 3200;

/**
 * The level for the top bar, the XP of the session on the summary, rewards as they arrive, and the
 * streak, goals and quests of Home, the summary and the Progress screen, the achievements, and the
 * weekly events.
 */
export const useProgressStore = defineStore("progress", () => {
  const app = useAppStore();
  const settings = useSettingsStore();

  const level = shallowRef<Level | null>(null);
  const levelState = ref<ReadState>("loading");
  let levelStale = true;
  let levelToken = 0;

  const endedSid = ref<string | null>(null);
  const endedXp = shallowRef<SessionXp | null>(null);
  /** The challenge result and the race of the ended session, read with its XP. */
  const endedPlay = shallowRef<SessionPlay | null>(null);
  /** The kinds of errors and the slowest recovery, read with the XP from the same pass. */
  const endedDetails = shallowRef<SessionDetails | null>(null);
  /** One tip from the last two weeks, which now count this session too. */
  const endedTip = shallowRef<Tip | null>(null);
  const endedState = ref<ReadState>("loading");
  let endedToken = 0;

  const overview = shallowRef<Progress | null>(null);
  const overviewState = ref<ReadState>("loading");
  let overviewStale = true;
  let overviewToken = 0;
  /** A screen has asked for the overview, so a pass reads it again, even before the first read. */
  let overviewWanted = false;
  /** The day the overview was read on. The streak and the daily goal are only true for that day. */
  let overviewDay = "";

  const achievements = shallowRef<Achievements | null>(null);
  const achievementsState = ref<ReadState>("loading");
  let achievementsStale = true;
  let achievementsToken = 0;
  /**
   * The list counts every session, so a pass reads it again only while the tab is open. Elsewhere
   * it is marked stale and read when the tab opens.
   */
  const achievementsShown = () =>
    app.screen === "progress" && app.progressTab === "achievements";

  const challengeList = shallowRef<Challenges | null>(null);
  const challengesState = ref<ReadState>("loading");
  let challengesStale = true;
  let challengesToken = 0;
  const challengesShown = () =>
    app.screen === "progress" && app.progressTab === "challenges";

  const events = shallowRef<WeeklyEvents | null>(null);
  const eventsState = ref<ReadState>("loading");
  let eventsStale = true;
  let eventsToken = 0;
  let eventsWanted = false;
  /** An event belongs to a week, so what was read holds for the day it was read on. */
  let eventsDay = "";
  const eventsOn = computed(
    () => settings.settings.gamification && settings.settings.events,
  );
  /** The event of this week, for every screen that mentions it. Nothing while events are off. */
  const event = computed(() =>
    eventsOn.value && eventsState.value !== "error"
      ? (events.value?.board?.current ?? null)
      : null,
  );

  /** Ids of the rewards since the last session began, and "day" when today began to count in it. */
  const arrived = ref<string[]>([]);

  /** Rewards for the typing screen, oldest first. Each leaves on its own after its animation. */
  const band = ref<BandItem[]>([]);
  let bandKey = 0;
  const lingering = new Map<number, ReturnType<typeof setTimeout>>();

  async function readLevel(): Promise<void> {
    levelToken += 1;
    const token = levelToken;
    levelStale = false;
    try {
      const status = await statsStatus();
      if (token !== levelToken) {
        return;
      }
      if (status.state === "failed") {
        levelState.value = "error";
        return;
      }
      if (status.state === "rebuilding") {
        // XP is summed again from nothing, so Idle reads it once it is whole.
        levelStale = true;
        if (level.value === null) {
          levelState.value = "loading";
        }
        return;
      }
      const found = await progressLevel();
      if (token === levelToken) {
        level.value = found;
        levelState.value = "ready";
      }
    } catch {
      if (token === levelToken) {
        levelState.value = "error";
      }
    }
  }

  async function readOverview(): Promise<void> {
    overviewToken += 1;
    const token = overviewToken;
    overviewStale = false;
    overviewDay = new Date().toDateString();
    try {
      const status = await statsStatus();
      if (token !== overviewToken) {
        return;
      }
      if (status.state === "failed") {
        overviewState.value = "error";
        return;
      }
      if (status.state === "rebuilding") {
        overviewStale = true;
        if (overview.value === null) {
          overviewState.value = "loading";
        }
        return;
      }
      const found = await progressOverview();
      if (token === overviewToken) {
        overview.value = found;
        overviewState.value = "ready";
        level.value = found.level;
        levelState.value = "ready";
      }
    } catch {
      if (token === overviewToken) {
        overviewState.value = "error";
      }
    }
  }

  /** Every session counts, so the read waits for a rebuild to finish, like the overview. */
  async function readAchievements(): Promise<void> {
    achievementsToken += 1;
    const token = achievementsToken;
    achievementsStale = false;
    try {
      const status = await statsStatus();
      if (token !== achievementsToken) {
        return;
      }
      if (status.state === "failed") {
        achievementsState.value = "error";
        return;
      }
      if (status.state === "rebuilding") {
        achievementsStale = true;
        if (achievements.value === null) {
          achievementsState.value = "loading";
        }
        return;
      }
      const found = await readAchievementList();
      if (token === achievementsToken) {
        achievements.value = found;
        achievementsState.value = "ready";
      }
    } catch {
      if (token === achievementsToken) {
        achievementsState.value = "error";
      }
    }
  }

  /** The Achievements tab opened. */
  async function readChallenges(): Promise<void> {
    challengesToken += 1;
    const token = challengesToken;
    challengesStale = false;
    try {
      const status = await statsStatus();
      if (token !== challengesToken) {
        return;
      }
      if (status.state === "failed") {
        challengesState.value = "error";
        return;
      }
      if (status.state === "rebuilding") {
        challengesStale = true;
        if (challengeList.value === null) {
          challengesState.value = "loading";
        }
        return;
      }
      const found = await readChallengeList();
      if (token === challengesToken) {
        challengeList.value = found;
        challengesState.value = "ready";
      }
    } catch {
      if (token === challengesToken) {
        challengesState.value = "error";
      }
    }
  }

  /** Counts every session since the oldest event it lists, so it waits for a rebuild too. */
  async function readEvents(): Promise<void> {
    eventsToken += 1;
    const token = eventsToken;
    eventsStale = false;
    eventsDay = new Date().toDateString();
    try {
      const status = await statsStatus();
      if (token !== eventsToken) {
        return;
      }
      if (status.state === "failed") {
        eventsState.value = "error";
        return;
      }
      if (status.state === "rebuilding") {
        eventsStale = true;
        if (events.value === null) {
          eventsState.value = "loading";
        }
        return;
      }
      const found = await weeklyEvents();
      if (token === eventsToken) {
        events.value = found;
        eventsState.value = "ready";
      }
    } catch {
      if (token === eventsToken) {
        eventsState.value = "error";
      }
    }
  }

  /** Something the events count has changed. A screen that showed them has them read again. */
  function eventsChanged(): void {
    eventsStale = true;
    if (eventsWanted && eventsOn.value && app.screen !== "typing") {
      void readEvents();
    }
  }

  /** A screen that mentions the event opened. */
  function showEvents(): void {
    if (!eventsOn.value) {
      return;
    }
    eventsWanted = true;
    if (
      eventsStale ||
      eventsState.value === "error" ||
      eventsDay !== new Date().toDateString()
    ) {
      void readEvents();
    }
  }

  /** The Challenges tab opened. */
  function showChallenges(): void {
    if (challengesStale || challengesState.value === "error") {
      void readChallenges();
    }
  }

  function showAchievements(): void {
    if (achievementsStale || achievementsState.value === "error") {
      void readAchievements();
    }
  }

  /** A screen with the streak, goals or quests opened. */
  function showOverview(): void {
    overviewWanted = true;
    if (overviewStale || overviewState.value === "error") {
      void readOverview();
    }
  }

  /**
   * The window came back into use. If it stayed open overnight, yesterday's flame would still say
   * that today counts.
   */
  function windowUsed(): void {
    if (eventsDay !== "" && eventsDay !== new Date().toDateString()) {
      eventsChanged();
    }
    if (overviewDay === "" || overviewDay === new Date().toDateString()) {
      return;
    }
    overviewStale = true;
    if (overviewWanted && app.screen !== "typing") {
      void readOverview();
    }
  }

  // Streak achievements count only while streaks are on, and with the freeze policy.
  watch(
    () => [settings.settings.streaks, settings.settings.streak_freeze],
    () => {
      achievementsStale = true;
      if (achievementsShown()) {
        void readAchievements();
      }
    },
  );

  // The goals and the freeze change what is counted. The next screen that shows them reads again.
  watch(
    () => [
      settings.settings.streak_freeze,
      settings.settings.goal_minutes,
      settings.settings.goal_sessions,
    ],
    () => {
      overviewStale = true;
      if (overviewWanted && app.screen !== "typing") {
        void readOverview();
      }
    },
  );

  /** A screen that shows the level opened. */
  function showLevel(): void {
    if (levelStale || levelState.value === "error") {
      void readLevel();
    }
  }

  /** XP can still grow until the session row has an end, so only that row is final. */
  async function readEnded(): Promise<void> {
    const sid = endedSid.value;
    if (sid === null) {
      return;
    }
    endedToken += 1;
    const token = endedToken;
    try {
      const status = await statsStatus();
      if (token !== endedToken) {
        return;
      }
      if (status.state === "failed") {
        endedState.value = "error";
        return;
      }
      if (status.state !== "idle") {
        return;
      }
      const [found, play, row, tip] = await Promise.all([
        sessionXp(sid),
        sessionPlay(sid),
        statsSession(sid),
        // The summary is whole without a tip, so a failed read only leaves it out.
        sessionTip().catch(() => null),
      ]);
      if (token === endedToken && found !== null && found.reason !== null) {
        endedXp.value = found;
        endedPlay.value = play;
        endedDetails.value = row?.details ?? null;
        endedTip.value = tip;
        endedState.value = "ready";
      }
    } catch {
      if (token === endedToken) {
        endedState.value = "error";
      }
    }
  }

  /** The summary of a saved session opened. */
  function followEnded(sid: string): void {
    endedSid.value = sid;
    endedXp.value = null;
    endedPlay.value = null;
    endedDetails.value = null;
    endedTip.value = null;
    endedState.value = "loading";
    levelStale = true;
    overviewStale = true;
    achievementsStale = true;
    eventsStale = true;
    void readEnded();
  }

  /** The typing screen gets no status at all, so this never runs during a session. */
  function statusChanged(status: StatsStatus): void {
    if (status.state === "idle") {
      levelStale = true;
      void readLevel();
      overviewStale = true;
      if (overviewWanted) {
        void readOverview();
      }
      achievementsStale = true;
      if (achievementsShown()) {
        void readAchievements();
      }
      eventsChanged();
      challengesStale = true;
      if (challengesShown()) {
        void readChallenges();
      }
      if (endedSid.value !== null && endedState.value !== "ready") {
        void readEnded();
      }
    } else if (status.state === "failed") {
      levelToken += 1;
      levelStale = true;
      levelState.value = "error";
      overviewToken += 1;
      overviewStale = true;
      overviewState.value = "error";
      achievementsToken += 1;
      achievementsStale = true;
      achievementsState.value = "error";
      challengesToken += 1;
      challengesStale = true;
      challengesState.value = "error";
      eventsToken += 1;
      eventsStale = true;
      eventsState.value = "error";
      if (endedState.value === "loading") {
        endedToken += 1;
        endedState.value = "error";
      }
    } else if (status.state === "rebuilding") {
      levelStale = true;
      overviewStale = true;
      achievementsStale = true;
      challengesStale = true;
      eventsStale = true;
    }
  }

  /** A reward from the rules engine. During a session it goes to the band, elsewhere to the level. */
  function rewardArrived(reward: Reward): void {
    levelStale = true;
    overviewStale = true;
    achievementsStale = true;
    arrived.value = [...arrived.value, reward.id];
    eventsChanged();
    if (app.screen === "typing") {
      const lines = bandLines(reward);
      if (lines !== null) {
        showInBand(lines);
      }
    } else {
      void readLevel();
      if (overviewWanted) {
        void readOverview();
      }
      if (achievementsShown()) {
        void readAchievements();
      }
    }
  }

  /**
   * Today has just started to count for the streak. The core says so once a day. The flame in the
   * header is read again when the typing screen closes, and at once on any other screen.
   */
  function dayCounted(days: number): void {
    arrived.value = [...arrived.value, "day"];
    overviewStale = true;
    if (app.screen === "typing") {
      showInBand(dayLines(days));
    } else if (overviewWanted) {
      void readOverview();
    }
  }

  function showInBand(lines: BandLines): void {
    bandKey += 1;
    const key = bandKey;
    band.value.push({ key, lines });
    lingering.set(
      key,
      setTimeout(() => dismiss(key), BAND_LINGER_MS),
    );
  }

  function dismiss(key: number): void {
    clearTimeout(lingering.get(key));
    lingering.delete(key);
    band.value = band.value.filter((item) => item.key !== key);
  }

  /** A session begins, with nothing earned yet. */
  function sessionBegan(): void {
    clearBand();
    arrived.value = [];
  }

  function clearBand(): void {
    for (const timer of lingering.values()) {
      clearTimeout(timer);
    }
    lingering.clear();
    band.value = [];
  }

  return {
    level,
    levelState,
    endedSid,
    endedXp,
    endedPlay,
    endedDetails,
    endedTip,
    endedState,
    challengeList,
    challengesState,
    showChallenges,
    overview,
    overviewState,
    achievements,
    achievementsState,
    arrived,
    band,
    sessionBegan,
    showLevel,
    showOverview,
    windowUsed,
    showAchievements,
    events,
    eventsState,
    eventsOn,
    event,
    showEvents,
    followEnded,
    statusChanged,
    rewardArrived,
    dayCounted,
    dismiss,
    clearBand,
  };
});
