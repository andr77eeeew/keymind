import { defineStore } from "pinia";
import { ref, shallowRef } from "vue";
import {
  progressLevel,
  sessionXp,
  statsStatus,
  type Level,
  type Reward,
  type SessionXp,
  type StatsStatus,
} from "../typing/api";
import { bandLines, type BandLines } from "../progress/words";
import { useAppStore } from "./app";
import type { ReadState } from "./stats";

/** A reward waiting in the band of the typing screen. */
export interface BandItem {
  key: number;
  reward: Reward;
  lines: BandLines;
}

/**
 * A reward leaves when its animation ends. This is a little longer than `--dur-reward`, and takes
 * it away when no animation ends, as in a hidden window.
 */
export const BAND_LINGER_MS = 3200;

/** The level for the top bar, the XP of the session on the summary, and rewards as they arrive. */
export const useProgressStore = defineStore("progress", () => {
  const app = useAppStore();

  const level = shallowRef<Level | null>(null);
  const levelState = ref<ReadState>("loading");
  let levelStale = true;
  let levelToken = 0;

  const endedSid = ref<string | null>(null);
  const endedXp = shallowRef<SessionXp | null>(null);
  const endedState = ref<ReadState>("loading");
  let endedToken = 0;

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
      const found = await sessionXp(sid);
      if (token === endedToken && found !== null && found.reason !== null) {
        endedXp.value = found;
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
    endedState.value = "loading";
    levelStale = true;
    void readEnded();
  }

  /** The typing screen gets no status at all, so this never runs during a session. */
  function statusChanged(status: StatsStatus): void {
    if (status.state === "idle") {
      levelStale = true;
      void readLevel();
      if (endedSid.value !== null && endedState.value !== "ready") {
        void readEnded();
      }
    } else if (status.state === "failed") {
      levelToken += 1;
      levelStale = true;
      levelState.value = "error";
      if (endedState.value === "loading") {
        endedToken += 1;
        endedState.value = "error";
      }
    } else if (status.state === "rebuilding") {
      levelStale = true;
    }
  }

  /** A reward from the rules engine. During a session it goes to the band, elsewhere to the level. */
  function rewardArrived(reward: Reward): void {
    levelStale = true;
    if (app.screen === "typing") {
      const lines = bandLines(reward);
      if (lines === null) {
        return;
      }
      bandKey += 1;
      const key = bandKey;
      band.value.push({ key, reward, lines });
      lingering.set(
        key,
        setTimeout(() => dismiss(key), BAND_LINGER_MS),
      );
    } else {
      void readLevel();
    }
  }

  function dismiss(key: number): void {
    clearTimeout(lingering.get(key));
    lingering.delete(key);
    band.value = band.value.filter((item) => item.key !== key);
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
    endedState,
    band,
    showLevel,
    followEnded,
    statusChanged,
    rewardArrived,
    dismiss,
    clearBand,
  };
});
