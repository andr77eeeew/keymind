<script setup lang="ts">
import { getCurrentWindow } from "@tauri-apps/api/window";
import { defineAsyncComponent, onBeforeUnmount, onMounted, watch } from "vue";
import DropFiles from "./components/DropFiles.vue";
import { paper } from "./figure/paper";
import { atFifth, FIFTHS, typingFigure, typingPlace } from "./figure/typing";
import { useAppStore } from "./stores/app";
import { useBrainStore } from "./stores/brain";
import { useProgressStore } from "./stores/progress";
import { useSessionStore } from "./stores/session";
import { useSettingsStore } from "./stores/settings";
import { useStatsStore } from "./stores/stats";
import { useTestStore } from "./stores/test";
import { finishActiveSession } from "./typing/active";
import {
  onDayCounted,
  onLaunchAction,
  onReward,
  onSettingsChanged,
  onBrainLearned,
  onStatsStatus,
  takeLaunchAction,
  type StatsStatus,
} from "./typing/api";
import BrainView from "./views/BrainView.vue";
import HomeView from "./views/HomeView.vue";
import OnboardingView from "./views/OnboardingView.vue";
import PastSummaryView from "./views/PastSummaryView.vue";
import ProgressView from "./views/ProgressView.vue";
import SettingsView from "./views/SettingsView.vue";
import SetupView from "./views/SetupView.vue";
import SummaryView from "./views/SummaryView.vue";
import TestResultView from "./views/TestResultView.vue";
import TypingView from "./views/TypingView.vue";

// The charts are the only heavy part of the UI, so the start and the typing screen never load them.
const StatisticsView = defineAsyncComponent(
  () => import("./views/StatisticsView.vue"),
);

const app = useAppStore();
const session = useSessionStore();
const stats = useStatsStore();
const brain = useBrainStore();
const test = useTestStore();
const progress = useProgressStore();
const settings = useSettingsStore();

let stopListening: (() => void) | null = null;
let stopStatus: (() => void) | null = null;
let stopBrain: (() => void) | null = null;
let stopRewards: (() => void) | null = null;
let stopDays: (() => void) | null = null;
let stopLaunch: (() => void) | null = null;
let stopSettings: (() => void) | null = null;
/**
 * The projector may pass during a session, so that a reward reaches the band. Its status waits
 * here until the typing screen closes, because nothing may make the stores read during typing.
 */
let held: StatsStatus | null = null;

function deliver(status: StatsStatus): void {
  session.statusChanged(status);
  stats.statusChanged(status);
  brain.statusChanged(status);
  test.statusChanged(status);
  progress.statusChanged(status);
}

/** Does what the tray asked for. The core gives each request once. */
async function followTray(): Promise<void> {
  try {
    if ((await takeLaunchAction()) === "short_session") {
      await session.startShort();
    }
  } catch {
    // Outside Tauri there is no tray.
  }
}

watch(
  () => app.screen,
  (screen) => {
    // A new screen opens at its top. This runs before it renders, so a screen may still scroll to
    // one of its sections when it mounts.
    window.scrollTo(0, 0);
    if (screen !== "typing" && held !== null) {
      const status = held;
      held = null;
      deliver(status);
    }
  },
);

onMounted(async () => {
  window.addEventListener("focus", progress.windowUsed);
  void app.loadInfo();

  // Listening comes first, so a rebuild that ends during the first read is not missed.
  try {
    stopStatus = await onStatsStatus((status) => {
      if (app.screen === "typing") {
        held = status;
      } else {
        deliver(status);
      }
    });
    stopBrain = await onBrainLearned(brain.learned);
    stopRewards = await onReward((reward) => progress.rewardArrived(reward));
    stopDays = await onDayCounted((days) => progress.dayCounted(days));
    stopLaunch = await onLaunchAction(() => void followTray());
    stopSettings = await onSettingsChanged((next) => settings.follow(next));
  } catch {
    // Outside Tauri there are no events.
  }
  void session.loadHome();
  void followTray();

  if (import.meta.env.VITE_LATENCY_PROBE) {
    const bench = window as unknown as Record<string, unknown>;
    // One reward right after another, which is more than the rules engine ever gives.
    let rewards: ReturnType<typeof setInterval> | undefined;
    let given = 0;
    bench.__keymindRewards = (everyMs: number | null): number => {
      clearInterval(rewards);
      if (everyMs !== null) {
        given = 0;
        rewards = setInterval(() => {
          given += 1;
          const ts = new Date().toISOString();
          progress.rewardArrived(
            given % 3 === 0
              ? { ts, id: `level-${given}`, kind: "level" }
              : given % 3 === 1
                ? { ts, id: "bench", kind: "achievement", title: "Bench" }
                : { ts, id: "bench", kind: "quest", title: "Bench", xp: 20 },
          );
        }, everyMs);
      }
      return given;
    };
    // The steps of the typing figure one after another, which a text gives only five times.
    let steps: ReturnType<typeof setInterval> | undefined;
    let drawn = 0;
    bench.__keymindSteps = (everyMs: number | null): number => {
      clearInterval(steps);
      if (everyMs !== null) {
        drawn = 0;
        const figure = typingFigure("texts", "mode", "figure");
        const place = typingPlace("texts", figure.shape);
        steps = setInterval(() => {
          drawn += 1;
          paper.step(
            atFifth({ ...figure, place }, drawn % (FIFTHS + 1), false),
          );
        }, everyMs);
      }
      return drawn;
    };
    bench.__keymindStart = async (
      text: string,
      mode?: "zen" | "adaptive" | "code" | "ghost" | "ladder",
      ghostStepMs = 0,
    ): Promise<string> => {
      // The core picks these texts, so the bench types whatever it got.
      if (mode === "adaptive" || mode === "code") {
        session.mode = mode;
        await session.start();
        return session.plan?.text ?? "";
      }
      session.begin(
        mode === "zen"
          ? {
              mode,
              text: "",
              source: { kind: "zen" },
              detail: "",
            }
          : {
              mode: "texts",
              text,
              source: { kind: "paste", chars: text.length },
              detail: "Latency bench",
              ...(mode === "ghost" && {
                ghost: {
                  sid: "bench",
                  ts: "",
                  wpm: 0,
                  duration_ms: text.length * ghostStepMs,
                  trace: Array.from(text, (_, i) => ({
                    t: i * ghostStepMs,
                    cursor: i + 1,
                  })),
                },
              }),
              ...(mode === "ladder" && {
                challengeTitle: "Speed ladder",
                challenge: {
                  id: "speed-ladder",
                  kind: "speed_ladder" as const,
                  pool: 1000,
                  start: 30,
                  step: 5,
                  every: 30,
                  window: 10,
                },
              }),
            },
      );
      return text;
    };
  }

  // The window closes on its own once this returns, and Tauri destroys it.
  try {
    stopListening = await getCurrentWindow().onCloseRequested(() =>
      finishActiveSession(),
    );
  } catch {
    // Outside Tauri there is no window to watch.
  }
});

onBeforeUnmount(() => {
  window.removeEventListener("focus", progress.windowUsed);
  stopListening?.();
  stopStatus?.();
  stopBrain?.();
  stopRewards?.();
  stopDays?.();
  stopLaunch?.();
  stopSettings?.();
});
</script>

<template>
  <OnboardingView v-if="app.screen === 'onboarding'" />
  <TypingView v-else-if="app.screen === 'typing'" />
  <SummaryView v-else-if="app.screen === 'summary'" />
  <StatisticsView v-else-if="app.screen === 'statistics'" />
  <PastSummaryView v-else-if="app.screen === 'past'" />
  <SettingsView v-else-if="app.screen === 'settings'" />
  <ProgressView v-else-if="app.screen === 'progress'" />
  <BrainView v-else-if="app.screen === 'brain'" />
  <TestResultView v-else-if="app.screen === 'test-result'" />
  <SetupView v-else-if="app.screen === 'setup'" />
  <HomeView v-else />
  <DropFiles />
</template>
