<script setup lang="ts">
import { computed, onMounted, useTemplateRef } from "vue";
import AppShell from "../components/AppShell.vue";
import ErrorDetails from "../components/ErrorDetails.vue";
import SummaryFigures from "../components/SummaryFigures.vue";
import TargetsTable from "../components/TargetsTable.vue";
import { targetHeading } from "../brain/view";
import { challengeLines, raceLine } from "../progress/challenges";
import { pastSummaryContent } from "../stats/past";
import { useAppStore } from "../stores/app";
import { useSessionStore } from "../stores/session";
import { useStatsStore } from "../stores/stats";

const app = useAppStore();
const session = useSessionStore();
const stats = useStatsStore();
const back = useTemplateRef<HTMLButtonElement>("back");

const content = computed(() => {
  const row = stats.past;
  if (row === null) {
    return null;
  }
  const { source } = row;
  const file =
    source?.kind === "import"
      ? session.imports.find((item) => item.id === source.id)
      : undefined;
  return pastSummaryContent(row, file?.title ?? null, new Date());
});

const targets = computed(() =>
  stats.past?.mode === "adaptive" || stats.past?.mode === "symbols"
    ? stats.past.targets
    : [],
);
const gramHeading = computed(() => targetHeading(targets.value));

const challenge = computed(() => {
  const shown = stats.pastPlay?.challenge;
  return shown ? { title: shown.title, lines: challengeLines(shown) } : null;
});
const race = computed(() => {
  const shown = stats.pastPlay?.race;
  return shown ? raceLine(shown) : null;
});
const ghost = computed(() => stats.pastPlay?.ghost ?? null);

const details = computed(() =>
  stats.past?.mode === "zen" ? null : (stats.past?.details ?? null),
);

const backLabel = computed(() =>
  app.pastFrom === "statistics" ? "Back to statistics" : "Back to home",
);

onMounted(() => back.value?.focus());
</script>

<template>
  <AppShell>
    <div class="page-head page-head--stack">
      <h1 v-if="gramHeading">
        {{ gramHeading.lead }}<span class="gram">{{ gramHeading.gram }}</span
        >{{ gramHeading.tail }}
      </h1>
      <h1 v-else>{{ content?.heading ?? "Session" }}</h1>
      <p v-if="content">{{ content.sub }}</p>
    </div>

    <div v-if="stats.pastFailed" class="state state--error">
      <p class="state__h">This session could not be read</p>
      <p>Your journal is safe. Rebuild the statistics from it.</p>
      <div class="state__a">
        <button
          type="button"
          class="btn"
          :disabled="stats.rebuilding"
          @click="stats.rebuild()"
        >
          Rebuild from the journal
        </button>
      </div>
    </div>
    <div v-else-if="content === null" class="sk" aria-busy="true">
      <span class="visually-hidden">Loading</span>
      <i style="--w: 92%" />
      <i style="--w: 74%" />
      <i style="--w: 84%" />
    </div>
    <template v-else>
      <SummaryFigures :content="content" />
      <section v-if="challenge" class="sec gam">
        <header class="sec__h">
          <h2>{{ challenge.title ?? "Challenge" }}</h2>
        </header>
        <div v-if="challenge.lines" class="row">
          <b>{{ challenge.lines.result }}</b>
        </div>
        <p v-else class="muted">
          Left before the end, so this run has no result.
        </p>
      </section>
      <section v-if="race" class="sec gam">
        <header class="sec__h"><h2>Ghost race</h2></header>
        <p>
          <b>{{ race }}</b>
        </p>
      </section>
      <ErrorDetails v-if="details" :details="details" />
      <section v-if="targets.length > 0" class="sec">
        <header class="sec__h"><h2>Targets</h2></header>
        <TargetsTable :targets="targets" />
      </section>
    </template>

    <p v-if="session.playError" class="state state--error" role="alert">
      {{ session.playError }}
    </p>
    <div class="row">
      <button
        ref="back"
        type="button"
        class="btn btn--primary"
        @click="app.go(app.pastFrom)"
      >
        {{ backLabel }}
      </button>
      <button
        v-if="ghost"
        type="button"
        class="btn gam"
        :disabled="session.starting"
        @click="session.raceGhost(ghost)"
      >
        Race your ghost
      </button>
    </div>
  </AppShell>
</template>
