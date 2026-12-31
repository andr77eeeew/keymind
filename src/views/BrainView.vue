<script setup lang="ts">
import { computed, onMounted, useTemplateRef } from "vue";
import AppShell from "../components/AppShell.vue";
import BarList from "../components/BarList.vue";
import BrainComparison from "../components/BrainComparison.vue";
import ExperimentList from "../components/ExperimentList.vue";
import FigureSlot from "../components/FigureSlot.vue";
import {
  brainHeadline,
  chosenBy,
  drivers,
  isPair,
  lastTyped,
  letterRows,
  lettersLine,
  recipeLines,
  whyLine,
  type LetterState,
} from "../brain/view";
import { localDate } from "../stats/trends";
import { useAppStore } from "../stores/app";
import { useBrainStore } from "../stores/brain";
import { useSessionStore } from "../stores/session";
import { useStatsStore } from "../stores/stats";

/** The marker of a letter. The words under it say the same, so colour is never alone. */
const TONES: Record<LetterState, string | null> = {
  bar: "ok",
  slow: "amber",
  errors: "coral",
  samples: null,
};

const app = useAppStore();
const brain = useBrainStore();
const session = useSessionStore();
const stats = useStatsStore();
const primary = useTemplateRef<HTMLButtonElement>("primary");

const view = computed(() => (brain.nextState === "ready" ? brain.next : null));
/** After a transition comes its second key, which needs no list. */
const pairs = computed(() =>
  view.value === null || isPair(view.value) ? [] : view.value.targets.slice(1),
);
const drove = computed(() =>
  view.value?.brain === "ml" ? drivers(view.value) : null,
);
const recipe = computed(() => (view.value ? recipeLines(view.value) : []));
const letters = computed(() => (view.value ? letterRows(view.value) : []));
const opens = computed(() => (view.value ? lettersLine(view.value) : null));
const today = localDate(new Date());

function startAdaptive(): void {
  session.mode = "adaptive";
  void session.start();
}

function takeTest(): void {
  if (!session.starting) {
    void session.startTest();
  }
}

onMounted(() => {
  // Enter starts, as on Home. While the brain is still reading there is no button to focus.
  primary.value?.focus();
  brain.showNext();
  brain.showReport();
});
</script>

<template>
  <AppShell :error="brain.nextState === 'error'">
    <div v-if="view === null" class="cv">
      <header class="cv-head">
        <div class="cv-lead">
          <h1><span class="cv-display">Brain</span></h1>
        </div>
        <FigureSlot align="end" />
      </header>
      <div v-if="brain.nextState === 'error'" class="state state--error">
        <p class="state__h">The brain could not read your statistics</p>
        <p>
          Adaptive still starts from the most frequent letters, and your journal
          is safe. Rebuild the statistics from it.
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
      </div>
      <div v-else class="sk" aria-busy="true">
        <span class="visually-hidden">Loading</span>
        <i style="--w: 92%" />
        <i style="--w: 74%" />
        <i style="--w: 84%" />
        <i style="--w: 60%" />
      </div>
    </div>

    <div v-else class="cv">
      <div class="cv-hero">
        <div class="cv-lead">
          <FigureSlot align="end" />
          <p class="cv-label">
            In focus
            <mark class="mark" data-tone="lilac">{{ chosenBy(view) }}</mark>
          </p>
          <h1>
            <span class="huge">{{ view.focus }}</span>
            <span class="cv-headline">{{ brainHeadline(view) }}</span>
          </h1>
          <p v-if="view.known" class="cv-body">
            {{ whyLine(view) }}
            <template v-if="pairs.length > 0">
              Transitions into it:
              <template v-for="(pair, index) in pairs" :key="pair.gram"
                ><b class="cv-gram">{{ pair.gram }}</b
                >{{ index < pairs.length - 1 ? ", " : "." }}</template
              >
            </template>
          </p>
          <p v-else class="cv-body">
            Nothing is typed yet, so the brain starts here. Your first session
            gives it data.
          </p>
          <div class="cv-actions">
            <button
              ref="primary"
              type="button"
              class="btn btn--primary btn--big"
              :disabled="session.starting"
              @click="startAdaptive"
            >
              Start session
            </button>
            <a class="link" href="#" @click.prevent="takeTest"
              >Take the starting test</a
            >
          </div>
        </div>

        <div class="cv-side">
          <section>
            <header class="cv-h">
              <h2 class="cv-label">Recipe for the next session</h2>
            </header>
            <ul class="tiles">
              <li v-for="line in recipe" :key="line.label">
                <b>{{ line.value }}</b
                ><span>{{ line.label }}</span>
              </li>
            </ul>
          </section>

          <section>
            <header class="cv-h">
              <h2 class="cv-label">Open letters</h2>
              <a class="link" href="#" @click.prevent="app.go('settings')"
                >Letter settings</a
              >
            </header>
            <p v-if="opens" class="cv-muted cv-muted--lead">
              {{ opens.text }}
              <template v-if="opens.next"
                ><b class="gram">{{ opens.next }}</b> opens once all of them
                do.</template
              >
              <template v-else>Every letter is open.</template>
            </p>
            <ul class="tiles tiles--letters">
              <li v-for="row in letters" :key="row.gram">
                <b
                  ><mark
                    v-if="TONES[row.state]"
                    class="mark"
                    :data-tone="TONES[row.state]"
                    >{{ row.gram }}</mark
                  ><template v-else>{{ row.gram }}</template></b
                ><span>{{ row.figures }}</span
                ><span>{{ row.stateText }}</span>
              </li>
            </ul>
          </section>
        </div>
      </div>

      <div class="cv-band cv-pair">
        <section>
          <header class="cv-h">
            <h2 class="cv-label">Due for review</h2>
          </header>
          <div v-if="view.review.length === 0" class="state state--empty">
            <p class="state__h">Nothing is due</p>
            <p>
              A key or transition comes back here once you have learned it and
              not typed it for a while.
            </p>
          </div>
          <ul v-else class="lines">
            <li v-for="item in view.review" :key="item.gram" class="line">
              <span class="line__t"
                ><b>{{ item.gram }}</b
                ><small>{{ lastTyped(item.last_date, today) }}</small></span
              >
            </li>
          </ul>
        </section>
        <section>
          <header class="cv-h">
            <h2 class="cv-label">What drove the pick</h2>
          </header>
          <template v-if="drove">
            <BarList v-if="drove.bars.length > 0" :bars="drove.bars" />
            <p v-else>
              Nothing spoke for it yet. ML tries it to learn whether it helps.
            </p>
            <p class="sec__note sec__note--after">
              <template v-if="drove.against">{{ drove.against }} </template
              >Everything is weighed by what past sessions did, with some room
              for chance, so that ML keeps learning.
            </p>
          </template>
          <p v-else>
            One simple rule: the open letter furthest from the bar in time or
            errors, and the more frequent one on a tie. Past sessions have no
            say in it.
          </p>
        </section>
      </div>

      <div v-if="brain.report" class="grid">
        <BrainComparison :report="brain.report" />
        <ExperimentList :experiments="brain.report.experiments" />
      </div>
      <p v-else-if="brain.reportState === 'error'" class="cv-muted">
        The comparison of ML with the heuristic could not be read. Your sessions
        and the next one are not affected.
      </p>
    </div>
  </AppShell>
</template>
