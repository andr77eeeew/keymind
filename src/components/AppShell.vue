<script setup lang="ts">
import {
  computed,
  onBeforeUnmount,
  onMounted,
  ref,
  useTemplateRef,
  watch,
} from "vue";
import { streakToday } from "../progress/words";
import { figureFor } from "../figure/scenes";
import { newsText } from "../figure/mood";
import PaperFigure from "./PaperFigure.vue";
import StreakFlame from "./StreakFlame.vue";
import { useAppStore, type Screen } from "../stores/app";
import { useProgressStore } from "../stores/progress";
import { GOOD_NEWS_MS, useReactionsStore } from "../stores/reactions";
import { useSessionStore } from "../stores/session";
import { useSettingsStore } from "../stores/settings";
import type { Mode } from "../typing/types";

const app = useAppStore();
const progress = useProgressStore();
const settings = useSettingsStore();
const session = useSessionStore();
const reactions = useReactionsStore();

/** A dash until the level is read, and when it cannot be. */
const levelText = computed(() =>
  progress.levelState === "ready" && progress.level
    ? String(progress.level.level)
    : "—",
);

/** Nothing until the streak is read, and when it cannot be. */
const streak = computed(() => progress.overview?.streak ?? null);

const props = defineProps<{
  /** The mode that is chosen or pointed at, on a screen that offers modes, or the mode of an event. */
  mode?: Mode | null;
  /** The screen shows an error, so its figure does too. */
  error?: boolean;
}>();

// The screen of this shell, not of the app: the app has already moved on while this one leaves.
const { screen } = app;
const figure = computed(() =>
  reactions.shown(
    figureFor(screen, { mode: props.mode, tab: app.progressTab }),
    props.error,
  ),
);

const line = computed(() => reactions.line);

// Good news has its time on a screen, so what ended during a session is still there after it. Bad news
// stays, because a failed file waits in the library for an answer.
let newsTimer: ReturnType<typeof setTimeout> | undefined;
watch(
  () => reactions.news,
  (news) => {
    clearTimeout(newsTimer);
    if (news && !news.bad) {
      newsTimer = setTimeout(reactions.clearNews, GOOD_NEWS_MS);
    }
  },
  { immediate: true },
);

function openLibrary(): void {
  reactions.clearNews();
  session.openLibrary();
}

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
onBeforeUnmount(() => {
  watcher?.disconnect();
  clearTimeout(newsTimer);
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
    <header class="top" :class="{ 'is-filled': filled, 'has-news': line }">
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
      <!-- It is always there, because a screen reader reads only what changes in it. -->
      <p class="top__news" role="status">
        <component
          :is="line.library ? 'a' : 'span'"
          v-if="line"
          class="news"
          :class="{ 'is-bad': line.bad }"
          :href="line.library ? '#' : undefined"
          :title="newsText(line)"
          @click.prevent="line.library && openLibrary()"
          ><span>{{ line.before }}</span
          ><span v-if="line.name" class="news__name">{{ line.name }}</span
          ><span>{{ line.after }}</span></component
        >
      </p>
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
