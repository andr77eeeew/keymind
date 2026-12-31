import { getCurrentWindow } from "@tauri-apps/api/window";
import { defineStore } from "pinia";
import { ref } from "vue";
import { getSettings, setSetting } from "../typing/api";
import type { Settings, Theme } from "../typing/types";

/** Used until the core answers, and if it never does. Mirrors `Settings::default`. */
const DEFAULTS: Settings = {
  on_error: "continue",
  backspace: "allowed",
  theme: "system",
  paper_figure: "live",
  reactions: true,
  typing_figure: "mode",
  typing_colour: "figure",
  live_figures: true,
  theme_chosen: false,
  letters: "gradual",
  ml_brain: true,
  compare_brains: true,
  test_done: false,
  gamification: true,
  reward_animations: true,
  events: true,
  streaks: true,
  streak_freeze: true,
  goal_minutes: 15,
  goal_sessions: 5,
  code_indents: "auto",
  code_indent_with: "spaces",
  code_brackets: false,
  code_symbols: true,
  tray: true,
  autostart: true,
  reminders: true,
  reminder_when: "fixed",
  reminder_time: "12:00",
  quiet_hours: true,
  quiet_from: "22:00",
  quiet_to: "08:00",
  tips: true,
};

export const useSettingsStore = defineStore("settings", () => {
  const settings = ref<Settings>({ ...DEFAULTS });
  const error = ref<string | null>(null);
  /** A theme tried on the first-launch step, shown before it is saved. */
  const preview = ref<Theme | null>(null);
  /** What Windows is set to now, for the System card. */
  const systemDark = ref(false);
  let systemScheme: MediaQueryList | null = null;

  function watchSystem(): void {
    if (systemScheme || typeof window.matchMedia !== "function") {
      return;
    }
    // Windows can change its scheme while the app runs, so this stays for the life of the app. For
    // a fixed theme it just repaints the same value.
    systemScheme = window.matchMedia("(prefers-color-scheme: dark)");
    systemScheme.addEventListener("change", paint);
  }

  /** The tokens only know light and dark, so "system" is resolved here to one of them. */
  function paint(): void {
    watchSystem();
    systemDark.value = systemScheme?.matches ?? false;
    const theme = preview.value ?? settings.value.theme;
    const dark = theme === "dark" || (theme === "system" && systemDark.value);
    const root = document.documentElement;
    root.dataset.theme = dark ? "dark" : "light";
    root.dataset.figures = settings.value.live_figures ? "on" : "off";
    root.dataset.symbols = settings.value.code_symbols ? "on" : "off";
    // The clean mode hides everything marked `gam`, as in the mockups.
    root.dataset.gam = settings.value.gamification ? "on" : "off";
    root.dataset.rewardMotion = settings.value.reward_animations ? "on" : "off";
  }

  /**
   * The title bar belongs to Windows, so it is told the theme. Only the saved one: a fixed theme also
   * changes what the page sees as the scheme of Windows, and the System card has to show the real one.
   */
  let windowTheme: Theme = "system";
  async function paintWindow(theme: Theme): Promise<void> {
    if (theme === windowTheme) {
      return;
    }
    windowTheme = theme;
    try {
      await getCurrentWindow().setTheme(theme === "system" ? null : theme);
    } catch {
      // Outside Tauri there is no window, and a title bar in the other theme is no reason to stop.
    }
  }

  function accept(next: Settings): void {
    settings.value = next;
    error.value = null;
    paint();
    void paintWindow(next.theme);
  }

  async function load(): Promise<void> {
    try {
      accept(await getSettings());
    } catch (cause) {
      // The app stays usable on the defaults.
      error.value = String(cause);
      paint();
    }
  }

  /**
   * Each answer carries every setting. Two quick changes can be answered out of order, so only the
   * answer to the latest change is taken: the core applied the earlier one before it.
   */
  let latestChange = 0;

  async function change<K extends keyof Settings>(
    key: K,
    value: Settings[K],
  ): Promise<void> {
    latestChange += 1;
    const token = latestChange;
    try {
      const next = await setSetting(key, value);
      if (token === latestChange) {
        accept(next);
      }
    } catch (cause) {
      error.value = String(cause);
    }
  }

  function tryTheme(theme: Theme): void {
    preview.value = theme;
    paint();
  }

  /**
   * Saves the first-launch choice. If that fails, the theme stays for this launch through the
   * preview, and the missing flag brings the step back next time.
   */
  async function chooseTheme(theme: Theme): Promise<boolean> {
    tryTheme(theme);
    try {
      await setSetting("theme", theme);
      const next = await setSetting("theme_chosen", true);
      preview.value = null;
      accept(next);
      return true;
    } catch (cause) {
      error.value = String(cause);
      return false;
    }
  }

  /** The tray or another computer changed a setting. It is newer than any answer still on its way. */
  function follow(next: Settings): void {
    latestChange += 1;
    accept(next);
  }

  return {
    settings,
    error,
    systemDark,
    paint,
    load,
    change,
    follow,
    tryTheme,
    chooseTheme,
  };
});
