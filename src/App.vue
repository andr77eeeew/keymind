<script setup lang="ts">
import { getCurrentWindow } from "@tauri-apps/api/window";
import { defineAsyncComponent, onBeforeUnmount, onMounted, watch } from "vue";
import { useAppStore } from "./stores/app";
import { useBrainStore } from "./stores/brain";
import { useProgressStore } from "./stores/progress";
import { useSessionStore } from "./stores/session";
import { useStatsStore } from "./stores/stats";
import { useTestStore } from "./stores/test";
import { finishActiveSession } from "./typing/active";
import { onReward, onStatsStatus, type StatsStatus } from "./typing/api";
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

let stopListening: (() => void) | null = null;
let stopStatus: (() => void) | null = null;
let stopRewards: (() => void) | null = null;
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

watch(
  () => app.screen,
  (screen) => {
    if (screen !== "typing" && held !== null) {
      const status = held;
      held = null;
      deliver(status);
    }
  },
);

onMounted(async () => {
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
    stopRewards = await onReward((reward) => progress.rewardArrived(reward));
  } catch {
    // Outside Tauri there are no events.
  }
  void session.loadHome();

  if (import.meta.env.VITE_LATENCY_PROBE) {
    (window as unknown as Record<string, unknown>).__keymindStart = async (
      text: string,
      mode?: "zen" | "adaptive",
    ): Promise<string> => {
      // The brain picks the adaptive text, so the bench types whatever it chose.
      if (mode === "adaptive") {
        session.mode = "adaptive";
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
  stopListening?.();
  stopStatus?.();
  stopRewards?.();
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
</template>
