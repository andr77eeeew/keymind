<script setup lang="ts">
import { computed, onMounted, ref, useTemplateRef } from "vue";
import FigureSlot from "../components/FigureSlot.vue";
import OnboardingSteps from "../components/OnboardingSteps.vue";
import PaperFigure from "../components/PaperFigure.vue";
import SegControl from "../components/SegControl.vue";
import SprayKeys from "../components/SprayKeys.vue";
import { figureFor } from "../figure/scenes";
import { METRICS, type Metric } from "../stats/heat";
import { anyKeyMeasured } from "../stats/spray";
import { testFigures } from "../stats/test";
import { useAppStore } from "../stores/app";
import { useReactionsStore } from "../stores/reactions";
import { useSessionStore } from "../stores/session";
import { useStatsStore } from "../stores/stats";
import { useTestStore } from "../stores/test";

const app = useAppStore();
const session = useSessionStore();
const stats = useStatsStore();
const test = useTestStore();
const reactions = useReactionsStore();
const paperFigure = computed(() =>
  reactions.shown(figureFor("test-result"), test.state === "error", false),
);
const startButton = useTemplateRef<HTMLButtonElement>("start");

const measured = computed(() => anyKeyMeasured(test.keys));
const keyMetric = ref<Metric>("speed");
const figures = computed(() =>
  test.state === "ready" && test.row ? testFigures(test.row) : [],
);

function retake(): void {
  if (!session.starting) {
    void session.startTest();
  }
}

function startAdaptive(): void {
  app.onboarding = false;
  session.mode = "adaptive";
  void session.start();
}

function home(): void {
  app.onboarding = false;
  app.go("home");
}

// Enter starts, as on Home. The button is there in every state.
onMounted(() => startButton.value?.focus());
</script>

<template>
  <div class="ob">
    <PaperFigure v-if="paperFigure" :figure="paperFigure" />
    <header class="top">
      <span class="wordmark">Keymind</span>
      <OnboardingSteps v-if="app.onboarding" current="keys" />
    </header>
    <main class="ob__body">
      <header class="cv-head">
        <div class="cv-lead">
          <h1><span class="cv-display">This is where you start</span></h1>
          <p class="cv-body">
            Paint marks the keys that slow you down or go wrong. Training starts
            with them.
          </p>
          <div v-if="figures.length > 0" class="cv-extra">
            <ul class="tiles">
              <li v-for="figure in figures" :key="figure.label">
                <b>{{ figure.value }}</b>
                <span>{{ figure.label }}</span>
              </li>
            </ul>
          </div>
        </div>
        <FigureSlot align="end" />
      </header>

      <div v-if="test.state === 'error'" class="state state--error">
        <template v-if="test.unsaved">
          <p class="state__h">The end of the test was not saved</p>
          <p>
            The keys typed before it are in your journal, but the result needs
            the whole minute. Take the test again.
          </p>
        </template>
        <template v-else>
          <p class="state__h">The statistics could not be read</p>
          <p>
            Your journal is safe and the test is in it. Rebuild the statistics
            from it and the result comes back.
          </p>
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
        </template>
      </div>
      <div v-else-if="test.state === 'loading'" class="sk" aria-busy="true">
        <span class="visually-hidden">Measuring your keys</span>
        <i style="--w: 100%; height: 190px" />
      </div>
      <template v-else>
        <div v-if="!measured" class="state state--empty">
          <p class="state__h">Too little was typed to measure your keys</p>
          <p>
            Each key needs a few presses to measure. Take the test again, or
            start training: every session measures them again.
          </p>
        </div>
        <section v-else>
          <header class="cv-h">
            <h2 class="cv-title">Your keys</h2>
            <SegControl
              v-model="keyMetric"
              label="Measure"
              :options="METRICS"
            />
          </header>
          <SprayKeys :keys="test.keys" :metric="keyMetric" />
        </section>
      </template>

      <div class="ob__foot">
        <div class="row">
          <a class="link" href="#" @click.prevent="retake">Retake the test</a>
          <a v-if="!app.onboarding" class="link" href="#" @click.prevent="home"
            >Back to home</a
          >
        </div>
        <button
          ref="start"
          type="button"
          class="btn btn--primary btn--big"
          :disabled="session.starting"
          @click="startAdaptive"
        >
          {{ app.onboarding ? "Start your first session" : "Start a session" }}
        </button>
      </div>
    </main>
  </div>
</template>
