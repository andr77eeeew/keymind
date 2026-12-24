import { invoke } from "@tauri-apps/api/core";
import { defineStore } from "pinia";
import { ref } from "vue";

/** Mirrors `commands::AppInfo` in the Rust core. */
export interface AppInfo {
  name: string;
  version: string;
}

/** A handful of screens with no deep links, so a router would add nothing yet. */
export type Screen =
  | "onboarding"
  | "home"
  | "setup"
  | "typing"
  | "summary"
  | "statistics"
  | "past"
  | "brain"
  | "test-result"
  | "progress"
  | "settings";

/** The tabs of the Progress screen. Events join in stage 5. */
export type ProgressTab = "achievements" | "quests" | "challenges";

/** The sections of Settings that other screens link to. */
export type SettingsPart = "goals" | "data";

export const useAppStore = defineStore("app", () => {
  const info = ref<AppInfo | null>(null);
  const error = ref<string | null>(null);
  const screen = ref<Screen>("home");
  /** Where a saved summary goes back to, which is also what the menu marks while it is open. */
  const pastFrom = ref<Screen>("home");
  /**
   * The first launch, from the theme to the first session. The steps show only while it lasts, and
   * the test belongs to it when `testStep` is set.
   */
  const onboarding = ref(false);
  const testStep = ref(false);
  const progressTab = ref<ProgressTab>("achievements");
  /** Where Settings opens when a link named one of its sections. The screen clears it. */
  const settingsPart = ref<SettingsPart | null>(null);

  async function loadInfo(): Promise<void> {
    try {
      info.value = await invoke<AppInfo>("app_info");
      error.value = null;
    } catch (cause) {
      info.value = null;
      error.value = String(cause);
    }
  }

  function go(next: Screen): void {
    screen.value = next;
  }

  /** The Progress screen at one of its tabs. */
  function goProgress(tab: ProgressTab): void {
    progressTab.value = tab;
    screen.value = "progress";
  }

  /** Settings, scrolled to one of its sections. */
  function goSettings(part: SettingsPart): void {
    settingsPart.value = part;
    screen.value = "settings";
  }

  return {
    info,
    error,
    screen,
    pastFrom,
    onboarding,
    testStep,
    progressTab,
    settingsPart,
    loadInfo,
    go,
    goProgress,
    goSettings,
  };
});
