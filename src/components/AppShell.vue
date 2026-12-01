<script setup lang="ts">
import { computed, onMounted } from "vue";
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

/** A dash until the streak is read, and when it cannot be. */
const streakText = computed(() =>
  progress.overview ? String(progress.overview.streak.days) : "—",
);

onMounted(() => {
  progress.showLevel();
  progress.showOverview();
});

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
  return (
    app.screen === screen || (screen === "home" && app.screen === "summary")
  );
}
</script>

<template>
  <div class="shell">
    <header class="top">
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
          ><span>Streak</span> <b>{{ streakText }}</b></a
        >
      </div>
    </header>
    <main class="content">
      <slot />
    </main>
  </div>
</template>
