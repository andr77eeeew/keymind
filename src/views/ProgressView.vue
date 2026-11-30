<script setup lang="ts">
import { computed, onMounted } from "vue";
import AppShell from "../components/AppShell.vue";
import ProgressMeter from "../components/ProgressMeter.vue";
import QuestList from "../components/QuestList.vue";
import { goalMeters, streakHead } from "../progress/words";
import { useAppStore } from "../stores/app";
import { useProgressStore } from "../stores/progress";
import { useSettingsStore } from "../stores/settings";

const app = useAppStore();
const progress = useProgressStore();
const settings = useSettingsStore();

const overview = computed(() => progress.overview);
const head = computed(() => {
  const shown = overview.value;
  if (shown === null) {
    return "";
  }
  if (settings.settings.streaks) {
    return streakHead(shown.streak, settings.settings.streak_freeze);
  }
  const level = shown.level;
  return `Level ${level.level}, ${level.into.toLocaleString("en")} of ${level.need.toLocaleString("en")} XP`;
});
const board = computed(() => overview.value?.quests ?? null);
const noQuests = computed(
  () =>
    board.value !== null &&
    board.value.daily.length === 0 &&
    board.value.weekly.length === 0 &&
    board.value.personal === null,
);
const goals = computed(() =>
  overview.value ? goalMeters(overview.value.goals) : null,
);

onMounted(() => progress.showOverview());
</script>

<template>
  <AppShell>
    <div class="page-head">
      <h1>Progress</h1>
      <p v-if="head">{{ head }}</p>
    </div>
    <!-- Achievements and Challenges join later in stage 4, Events in stage 5. -->
    <nav class="tabs" aria-label="Progress">
      <a class="tab" href="#" aria-current="page" @click.prevent>Quests</a>
    </nav>

    <div v-if="progress.overviewState === 'error'" class="state state--error">
      <p class="state__h">Quests could not be loaded</p>
      <p>
        The statistics could not be read. Your journal is safe, and practice
        still counts.
      </p>
      <div class="state__a">
        <button type="button" class="btn" @click="app.go('settings')">
          Open data settings
        </button>
      </div>
    </div>
    <div v-else-if="overview === null" class="sk" aria-busy="true">
      <span class="visually-hidden">Loading</span>
      <i style="--w: 92%" />
      <i style="--w: 74%" />
      <i style="--w: 84%" />
      <i style="--w: 66%" />
      <i style="--w: 80%" />
    </div>
    <div v-else class="grid">
      <section v-if="board" class="sec s6">
        <header class="sec__h"><h2>From the brain</h2></header>
        <QuestList
          v-if="board?.personal"
          :quests="[board.personal]"
          where="quests"
        />
        <div v-else class="state state--empty">
          <p class="state__h">No personal quest yet</p>
          <p>Your first adaptive session of the week sets one.</p>
        </div>
      </section>
      <section class="sec s6">
        <header class="sec__h"><h2>Your goals</h2></header>
        <div
          v-if="goals"
          class="stack"
          style="gap: var(--space-sm); padding-block: var(--space-xs)"
        >
          <ProgressMeter :meter="goals.today" />
          <ProgressMeter :meter="goals.week" />
          <div class="row">
            <button
              type="button"
              class="btn btn--sm"
              @click="app.go('settings')"
            >
              Edit goals
            </button>
            <span class="muted" style="font-size: var(--text-xs)"
              >Set your own, or let Suggest pick one from your recent
              days.</span
            >
          </div>
        </div>
      </section>

      <div v-if="overview.quests_error" class="state state--error s12">
        <p class="state__h">Quests could not be loaded</p>
        <p>A rule file has an error. Practice still counts.</p>
      </div>
      <div v-else-if="noQuests" class="state state--empty s12">
        <p class="state__h">No quests right now</p>
        <p>New daily quests appear tomorrow.</p>
      </div>
      <template v-else-if="board">
        <section class="sec s6">
          <header class="sec__h"><h2>Daily</h2></header>
          <QuestList :quests="board.daily" where="quests" />
        </section>
        <section class="sec s6">
          <header class="sec__h"><h2>Weekly</h2></header>
          <QuestList :quests="board.weekly" where="quests" />
        </section>
      </template>
    </div>
  </AppShell>
</template>
