<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, useTemplateRef } from "vue";
import { streakToday } from "../progress/words";
import type { Figure } from "../figure/scene";
import PaperFigure from "./PaperFigure.vue";
import StreakFlame from "./StreakFlame.vue";
import { useAppStore, type Screen } from "../stores/app";
import { useProgressStore } from "../stores/progress";
import { useSettingsStore } from "../stores/settings";

const app = useAppStore();
const progress = useProgressStore();
const settings = useSettingsStore();

/** A dash until the level is read, and when it cannot be. */
const levelText = computed(() =>
  progress.levelState === "ready" && progress.level
    ? String(progress.level.level)
    : "—",
);

/** Nothing until the streak is read, and when it cannot be. */
const streak = computed(() => progress.overview?.streak ?? null);

/**
 * Each section has its paint: amber for what comes next, teal for what was just done, blue for the
 * history, lilac for the brain and the progress. Settings is all controls, so its paper is bare.
 */
const CORNER = { shape: "sphere", x: 0.95, y: -60, size: 220 } as const;
const FIGURES: Partial<Record<Screen, Figure>> = {
  home: { ...CORNER, paint: "amber" },
  setup: { ...CORNER, paint: "amber" },
  summary: { ...CORNER, paint: "teal" },
  past: { ...CORNER, paint: "teal" },
  statistics: { ...CORNER, paint: "blue" },
  brain: { ...CORNER, shape: "halo", paint: "lilac" },
  progress: { ...CORNER, paint: "lilac" },
};
// The screen of this shell, not of the app: the app has already moved on while this one leaves.
const figure = FIGURES[app.screen];

/** The menu bar fills with paper once the mark at the top of the page has scrolled away. */
const topMark = useTemplateRef<HTMLElement>("topMark");
const filled = ref(false);
let watcher: IntersectionObserver | null = null;

const content = useTemplateRef<HTMLElement>("content");

onMounted(() => {
  progress.showLevel();
  progress.showOverview();
  if (topMark.value) {
    watcher = new IntersectionObserver((entries) => {
      filled.value = !entries[entries.length - 1].isIntersecting;
    });
    watcher.observe(topMark.value);
  }
  // The link that opened this screen left with the last one, and Tab would start over from the top of
  // the window. A screen with a button to press focuses it after this.
  if (document.activeElement === document.body) {
    content.value?.focus({ preventScroll: true });
  }
});
onBeforeUnmount(() => watcher?.disconnect());

/** Progress is all gamification, so the clean mode hides it with the rest. */
const items: { screen: Screen; label: string; gam?: boolean }[] = [
  { screen: "home", label: "Home" },
  { screen: "statistics", label: "Statistics" },
  { screen: "brain", label: "Brain" },
  { screen: "progress", label: "Progress", gam: true },
  { screen: "settings", label: "Settings" },
];

function isCurrent(screen: Screen): boolean {
  if (app.screen === "past") {
    return screen === app.pastFrom;
  }
  if (app.screen === "summary" || app.screen === "setup") {
    return screen === "home";
  }
  return app.screen === screen;
}
</script>

<template>
  <div class="shell">
    <PaperFigure v-if="figure" :figure="figure" />
    <div ref="topMark" class="top-mark" aria-hidden="true" />
    <header class="top" :class="{ 'is-filled': filled }">
      <a
        class="wordmark"
        href="#"
        aria-label="Keymind home"
        @click.prevent="app.go('home')"
        >Keymind</a
      >
      <nav class="nav" aria-label="Main">
        <a
          v-for="item in items"
          :key="item.screen"
          class="nav__item"
          :class="{ gam: item.gam }"
          href="#"
          :aria-current="isCurrent(item.screen) ? 'page' : undefined"
          @click.prevent="app.go(item.screen)"
          >{{ item.label }}</a
        >
      </nav>
      <div class="top__right gam">
        <a
          class="top__stat"
          href="#"
          :title="
            progress.levelState === 'error'
              ? 'The level could not be read'
              : undefined
          "
          @click.prevent="app.goProgress('achievements')"
          ><span>Level</span> <b>{{ levelText }}</b></a
        >
        <a
          v-if="settings.settings.streaks"
          class="top__stat"
          href="#"
          :title="
            progress.overviewState === 'error'
              ? 'The streak could not be read'
              : undefined
          "
          @click.prevent="app.goProgress('quests')"
          ><span>Streak</span>
          <span v-if="streak" class="streak" :title="streakToday(streak)"
            ><StreakFlame :lit="streak.today" /><b>{{ streak.days }}</b
            ><span class="visually-hidden">
              {{ " " }}{{ streak.days === 1 ? "day" : "days" }}.
              {{ streakToday(streak) }}</span
            ></span
          >
          <b v-else>—</b></a
        >
      </div>
    </header>
    <main ref="content" class="content" tabindex="-1">
      <slot />
    </main>
  </div>
</template>
