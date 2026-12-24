<script setup lang="ts">
import { computed, onMounted, useTemplateRef } from "vue";
import AppShell from "../components/AppShell.vue";
import ErrorDetails from "../components/ErrorDetails.vue";
import SummaryFigures from "../components/SummaryFigures.vue";
import SummaryLead from "../components/SummaryLead.vue";
import TargetLines from "../components/TargetLines.vue";
import { pastSummaryContent } from "../stats/past";
import { useAppStore } from "../stores/app";
import { useSessionStore } from "../stores/session";
import { useSettingsStore } from "../stores/settings";
import { useStatsStore } from "../stores/stats";
import { summaryOpening } from "../typing/opening";

const app = useAppStore();
const session = useSessionStore();
const settings = useSettingsStore();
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
/** The clean mode shows no challenges and no races, so their sessions open with the speed. */
const play = computed(() =>
  settings.settings.gamification ? stats.pastPlay : null,
);
const opening = computed(() =>
  content.value === null || stats.pastFailed
    ? null
    : summaryOpening({
        content: content.value,
        targets: targets.value,
        challenge: play.value?.challenge ?? null,
        race: play.value?.race ?? null,
        past: true,
      }),
);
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
  <AppShell :error="stats.pastFailed || session.playError !== null">
    <div class="cv">
      <div class="cv-hero">
        <SummaryLead :opening="opening" title="Session">
          <button
            ref="back"
            type="button"
            class="btn btn--primary btn--big"
            @click="app.go(app.pastFrom)"
          >
            {{ backLabel }}
          </button>
          <button
            v-if="ghost"
            type="button"
            class="btn btn--big gam"
            :disabled="session.starting"
            @click="session.raceGhost(ghost)"
          >
            Race your ghost
          </button>
        </SummaryLead>

        <div class="cv-side">
          <p v-if="session.playError" class="state state--error" role="alert">
            {{ session.playError }}
          </p>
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
          <div
            v-else-if="opening === null || content === null"
            class="sk"
            aria-busy="true"
          >
            <span class="visually-hidden">Loading</span>
            <i style="--w: 92%" />
            <i style="--w: 74%" />
            <i style="--w: 84%" />
          </div>
          <SummaryFigures
            v-else
            :figures="opening.figures"
            :note="content.note"
          />
        </div>
      </div>

      <div
        v-if="opening !== null && (details || targets.length > 0)"
        class="cv-band cv-pair"
      >
        <ErrorDetails v-if="details" :details="details" />
        <section v-if="targets.length > 0">
          <header class="cv-h"><h2 class="cv-label">Targets</h2></header>
          <TargetLines
            :targets="targets"
            :code="content?.symbol !== undefined"
          />
        </section>
      </div>
    </div>
  </AppShell>
</template>
