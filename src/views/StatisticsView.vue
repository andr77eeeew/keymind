<script setup lang="ts">
import { computed, onMounted, ref, useTemplateRef } from "vue";
import AppShell from "../components/AppShell.vue";
import BarList from "../components/BarList.vue";
import FigureSlot from "../components/FigureSlot.vue";
import KeyCaps, { type KeyMark } from "../components/KeyCaps.vue";
import SegControl from "../components/SegControl.vue";
import SessionLines from "../components/SessionLines.vue";
import { useTips } from "../components/tip";
import TrendCard from "../components/TrendCard.vue";
import TrendChart from "../components/TrendChart.vue";
import {
  fingerHeat,
  fingerNote,
  keyHeat,
  percentText,
  slowestTransitions,
  transitionMatrix,
  type Metric,
} from "../stats/heat";
import { KEY_CAPS, type Finger } from "../stats/keyboard";
import {
  fatigueTrend,
  kindBars,
  minuteLabel,
  symbolLines,
} from "../stats/symbols";
import { recordLines, streakRecord } from "../stats/tables";
import {
  hasValues,
  latestDay,
  periodStart,
  shortDate,
  trendOf,
  type Period,
  type TrendField,
} from "../stats/trends";
import { useBrainStore } from "../stores/brain";
import { useProgressStore } from "../stores/progress";
import { useSessionStore } from "../stores/session";
import { useSettingsStore } from "../stores/settings";
import { useStatsStore } from "../stores/stats";

/** Every session is in the journal. The list is for the last few days. */
const RECENT_ROWS = 8;
const MATRIX_LABEL =
  "Transition matrix. The first letter is the row, the second is the column. The table beside it lists the slowest transitions.";

const stats = useStatsStore();
const session = useSessionStore();
const brain = useBrainStore();
const progress = useProgressStore();
const settings = useSettingsStore();
const root = useTemplateRef<HTMLElement>("root");
useTips(root);

const periodOptions = [
  { value: "7", label: "7 days" },
  { value: "30", label: "30 days" },
  { value: "all", label: "All time" },
] as const;
const groupOptions = [
  { value: "keys", label: "Keys" },
  { value: "fingers", label: "Fingers" },
] as const;
const kindOptions = [
  { value: "text", label: "Text" },
  { value: "code", label: "Code & symbols" },
] as const;
const metricOptions = [
  { value: "speed", label: "Speed" },
  { value: "errors", label: "Errors" },
] as const;

const period = computed<Period>({
  get: () => stats.period,
  set: (value) => stats.setPeriod(value),
});
const group = ref<"keys" | "fingers">("keys");
const keyMetric = ref<Metric>("speed");
const matrixMetric = ref<Metric>("speed");
/** Code and symbols are slower by nature, so the trends show them apart from text. */
const trendKind = ref<"text" | "code">("text");

const overview = computed(() => stats.screenData);
/** Recent sessions ignore the period, so this means nothing was ever typed. */
const nothingYet = computed(
  () => stats.screenState === "ready" && overview.value?.recent.length === 0,
);

const keys = computed(() => overview.value?.keys ?? []);
const bigrams = computed(() => overview.value?.bigrams ?? []);
const heat = computed(() => keyHeat(keys.value));
const fingers = computed(() => fingerHeat(keys.value));
const fingerText = computed(() => fingerNote(fingers.value));
const slowestFinger = computed(() =>
  Math.max(0, ...fingers.value.map((row) => row.ms ?? 0)),
);
const matrix = computed(() => transitionMatrix(bigrams.value));
const slowest = computed(() => slowestTransitions(bigrams.value));
/** The transitions the next session works on, outlined in the matrix. */
const focusPairs = computed(
  () =>
    new Set(
      brain.nextState === "ready"
        ? brain.next?.targets.slice(1).map((target) => target.gram)
        : [],
    ),
);
const records = computed(() => {
  const lines = overview.value ? recordLines(overview.value.records) : [];
  const streak = progress.overview?.streak;
  const longest =
    settings.settings.streaks && streak ? streakRecord(streak) : null;
  return longest ? [...lines, longest] : lines;
});
const errorBars = computed(() =>
  overview.value ? kindBars(overview.value.error_kinds, true) : null,
);
const symbolRows = computed(() => symbolLines(overview.value?.symbols ?? []));
const fatigue = computed(() => fatigueTrend(overview.value?.fatigue ?? []));
const hasCode = computed(
  () =>
    trendKind.value === "code" ||
    (overview.value?.days ?? []).some((day) => day.code),
);
const noTrend = computed(() =>
  trendKind.value === "code"
    ? "No Code or Symbols session in this period."
    : "No Words or Texts session in this period.",
);
/** A session can be too short to have a rhythm, and then there was one, only without a figure. */
const noRhythm = computed(() =>
  latest.value
    ? "Every session here was too short to measure a rhythm."
    : noTrend.value,
);
const oneTrend = computed(
  () =>
    `The only day with ${trendKind.value === "code" ? "code or symbols" : "text"} in this period. A line needs two.`,
);
const recent = computed(() =>
  (overview.value?.recent ?? []).slice(0, RECENT_ROWS),
);

const marks = computed<ReadonlyMap<string, KeyMark>>(() => {
  const found = new Map<string, KeyMark>();
  const errors = keyMetric.value === "errors";
  if (group.value === "fingers") {
    const byFinger = new Map<Finger, (typeof fingers.value)[number]>(
      fingers.value.map((row) => [row.finger, row]),
    );
    for (const cap of KEY_CAPS.values()) {
      const row = byFinger.get(cap.finger);
      if (row && !cap.modifier) {
        found.set(cap.code, {
          step: errors ? row.error : row.speed,
          tip: row.tip,
        });
      }
    }
    return found;
  }
  for (const [code, row] of heat.value) {
    let value: string | undefined;
    if (errors && row.errorPercent !== null) {
      value = row.errorPercent.toFixed(1);
    } else if (!errors && row.ms !== null) {
      value = String(Math.round(row.ms));
    }
    found.set(code, {
      step: errors ? row.error : row.speed,
      tip: row.tip,
      value,
    });
  }
  return found;
});

/** The days of the kind the trends show. */
const trendDays = computed(() => {
  const code = trendKind.value === "code";
  return (overview.value?.days ?? []).filter((day) => day.code === code);
});
const latest = computed(() =>
  latestDay(trendDays.value, periodStart(stats.period, stats.today())),
);
const latestTitle = computed(() => {
  const kind = trendKind.value === "code" ? " of code or symbols" : "";
  return latest.value
    ? `${shortDate(latest.value.date)}, your latest day${kind}`
    : "";
});

function trend(field: TrendField) {
  return computed(() => {
    const today = stats.today();
    return trendOf(
      trendDays.value,
      field,
      periodStart(stats.period, today),
      today,
    );
  });
}
const wpmTrend = trend("wpm");
const accuracyTrend = trend("accuracy");
const rhythmTrend = trend("rhythm");

function openRecord(sid: string | null): void {
  if (sid !== null) {
    void stats.openPast(sid, "statistics");
  }
}

onMounted(() => {
  stats.showStatistics();
  brain.showNext();
  progress.showOverview();
});
</script>

<template>
  <AppShell>
    <div ref="root" class="cv">
      <header class="cv-head">
        <div class="cv-lead">
          <h1><span class="cv-display">Statistics</span></h1>
          <div class="cv-body">
            <SegControl
              v-model="period"
              label="Period"
              :options="periodOptions"
            />
          </div>
          <section
            v-if="stats.screenState === 'ready' && latest"
            class="cv-extra"
          >
            <header class="cv-h">
              <h2 class="cv-label">{{ latestTitle }}</h2>
            </header>
            <ul class="tiles">
              <li>
                <b>{{ latest.wpm }}</b
                ><span>WPM</span>
              </li>
              <li>
                <b>{{ latest.accuracy }}</b
                ><span>Accuracy</span>
              </li>
              <li>
                <b>{{ latest.rhythm }}</b
                ><span>Rhythm evenness</span>
              </li>
            </ul>
          </section>
        </div>
        <FigureSlot align="end" />
      </header>

      <div v-if="stats.screenState === 'error'" class="state state--error">
        <p class="state__h">The statistics could not be read</p>
        <p>
          The local database is damaged or out of date. Your journal is safe;
          rebuild from it.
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
      <div
        v-else-if="stats.screenState === 'loading' || overview === null"
        class="sk"
        aria-busy="true"
      >
        <span class="visually-hidden">Loading</span>
        <i style="--w: 92%" />
        <i style="--w: 74%" />
        <i style="--w: 84%" />
        <i style="--w: 66%" />
        <i style="--w: 78%" />
      </div>
      <div v-else-if="nothingYet" class="state state--empty">
        <p class="state__h">No statistics yet</p>
        <p>Finish one session and the heatmap, matrix and trends fill in.</p>
        <div class="state__a">
          <button
            type="button"
            class="btn btn--primary"
            :disabled="session.starting"
            @click="session.startChoice(session.home.primary)"
          >
            Start session
          </button>
        </div>
      </div>

      <template v-else>
        <section class="cv-band">
          <header class="cv-h">
            <h2 class="cv-title">Trends</h2>
            <SegControl
              v-if="hasCode"
              v-model="trendKind"
              label="Trends of"
              :options="kindOptions"
            />
          </header>
          <div class="cv-trio">
            <TrendCard
              title="Speed, WPM"
              name="WPM"
              suffix=""
              :trend="wpmTrend"
              :none="noTrend"
              :one="oneTrend"
            />
            <TrendCard
              title="Accuracy, %"
              name="Accuracy"
              suffix="%"
              :ceiling="100"
              :trend="accuracyTrend"
              :none="noTrend"
              :one="oneTrend"
            />
            <TrendCard
              title="Rhythm evenness, %"
              name="Rhythm evenness"
              suffix="%"
              :ceiling="100"
              :trend="rhythmTrend"
              :none="noRhythm"
              :one="oneTrend"
            />
          </div>
        </section>

        <div class="grid">
          <section class="sec s8">
            <header class="sec__h"><h2>Keyboard</h2></header>
            <div class="sec__tools">
              <span class="row">
                <SegControl
                  v-model="group"
                  label="Group by"
                  :options="groupOptions"
                />
                <SegControl
                  v-model="keyMetric"
                  label="Measure"
                  :options="metricOptions"
                />
              </span>
              <span class="legend">
                <span>Fast, clean</span>
                <span class="legend__ramp">
                  <i v-for="step in 6" :key="step" :data-h="step - 1" />
                </span>
                <span>Slow, many errors</span>
              </span>
            </div>
            <div
              class="heat"
              role="img"
              aria-label="Keyboard heatmap. The tables below list the slowest transitions and the records."
            >
              <KeyCaps variant="heat" :marks="marks" />
            </div>
            <p v-if="heat.size === 0" class="sec__note sec__note--after">
              Nothing was typed in this period.
            </p>
          </section>

          <section class="sec s4">
            <header class="sec__h"><h2>By finger</h2></header>
            <div class="fingers">
              <div v-for="row in fingers" :key="row.finger" :data-tip="row.tip">
                <i
                  class="c-bar"
                  :data-h="row.speed ?? undefined"
                  :style="{
                    '--v': slowestFinger ? (row.ms ?? 0) / slowestFinger : 0,
                  }"
                />
                <b>{{ row.ms === null ? "—" : Math.round(row.ms) }}</b>
                <span>{{ row.short }}</span>
              </div>
            </div>
            <div class="fingers__hands">
              <span>Left hand</span><span>Right hand</span>
            </div>
            <p class="sec__note sec__note--after">{{ fingerText }}</p>
          </section>

          <section class="sec s6">
            <header class="sec__h"><h2>Transitions</h2></header>
            <div class="sec__tools">
              <SegControl
                v-model="matrixMetric"
                label="Measure"
                :options="metricOptions"
              />
              <span class="sec__note"
                >Row is the first key.<template v-if="focusPairs.size > 0">
                  Outlined cells are in focus.</template
                ></span
              >
            </div>
            <div class="mx-wrap">
              <div class="mx" role="img" :aria-label="MATRIX_LABEL">
                <span />
                <span v-for="column in matrix" :key="column.letter">{{
                  column.letter
                }}</span>
                <template v-for="line in matrix" :key="line.letter">
                  <span>{{ line.letter }}</span>
                  <i
                    v-for="cell in line.cells"
                    :key="cell.pair"
                    :class="{ 'is-focus-cell': focusPairs.has(cell.pair) }"
                    :data-h="
                      (matrixMetric === 'speed' ? cell.speed : cell.error) ??
                      undefined
                    "
                    :data-s="
                      (matrixMetric === 'speed' ? cell.speed : cell.error) ===
                      null
                        ? 'x'
                        : undefined
                    "
                    :data-tip="cell.tip"
                  />
                </template>
              </div>
            </div>
          </section>

          <section class="sec s6">
            <header class="sec__h"><h2>Slowest transitions</h2></header>
            <table v-if="slowest.length > 0" class="tbl">
              <thead>
                <tr>
                  <th>Transition</th>
                  <th class="n">Time</th>
                  <th class="n">Errors</th>
                  <th>Last typed</th>
                </tr>
              </thead>
              <tbody>
                <tr v-for="row in slowest" :key="row.gram">
                  <td>
                    <span class="gram">{{ row.gram }}</span>
                  </td>
                  <td class="n">{{ Math.round(row.ms) }} ms</td>
                  <td class="n">{{ percentText(row.errorPercent) }}</td>
                  <td>{{ shortDate(row.lastDate) }}</td>
                </tr>
              </tbody>
            </table>
            <p v-else class="sec__note">
              A transition shows up here after 5 timed presses.
            </p>
          </section>

          <section class="sec s8">
            <header class="sec__h"><h2>Symbols</h2></header>
            <table v-if="symbolRows.length > 0" class="tbl tbl--symbols">
              <thead>
                <tr>
                  <th>Symbol</th>
                  <th class="n">Time</th>
                  <th class="n">Errors</th>
                  <th class="n">Recovery</th>
                  <th class="n">Shift cost</th>
                </tr>
              </thead>
              <tbody>
                <tr
                  v-for="row in symbolRows"
                  :key="row.symbol"
                  :data-tip="row.tip"
                >
                  <td>
                    <span class="code-char">{{ row.symbol }}</span>
                  </td>
                  <td class="n">{{ row.time }}</td>
                  <td class="n">{{ row.errors }}</td>
                  <td class="n">{{ row.recovery }}</td>
                  <td class="n">{{ row.shiftCost }}</td>
                </tr>
              </tbody>
            </table>
            <p
              class="sec__note"
              :class="{ 'sec__note--after': symbolRows.length > 0 }"
            >
              {{
                symbolRows.length > 0
                  ? "Recovery is the time lost in the four presses after a symbol. Shift cost compares a character with the plain one on its key, such as { with [."
                  : "No symbols or digits were typed in this period."
              }}
            </p>
          </section>

          <section class="sec s4">
            <header class="sec__h"><h2>Errors by type</h2></header>
            <BarList v-if="errorBars" :bars="errorBars" />
            <p v-else class="sec__note">No errors in this period.</p>
          </section>

          <section class="sec s12">
            <TrendChart
              v-if="hasValues(fatigue)"
              title="Fatigue: accuracy by minute in session"
              name="Accuracy"
              suffix="%"
              column="Minute"
              :ceiling="100"
              :label="minuteLabel"
              :trend="fatigue"
            />
            <template v-else>
              <p class="chart__t">Fatigue: accuracy by minute in session</p>
              <p class="sec__note">
                A minute shows up once 5 sessions have reached it.
              </p>
            </template>
          </section>
        </div>

        <div class="cv-pair">
          <section>
            <header class="cv-h"><h2 class="cv-title">Records</h2></header>
            <ul v-if="records.length > 0" class="lines">
              <li
                v-for="record in records"
                :key="record.label"
                class="line"
                :class="{ gam: record.sid === null }"
              >
                <span class="line__t">
                  <b>
                    <component
                      :is="record.sid === null ? 'span' : 'a'"
                      :href="record.sid === null ? undefined : '#'"
                      @click.prevent="openRecord(record.sid)"
                      >{{ record.label
                      }}<template v-if="record.symbol"
                        >{{ " "
                        }}<span class="code-char">{{ record.symbol }}</span>
                      </template></component
                    >
                  </b>
                  <small>{{ record.date }}</small>
                </span>
                <span class="line__fig"
                  ><em>{{ record.value }}</em
                  ><small>{{ record.unit }}</small></span
                >
              </li>
            </ul>
            <p v-if="overview.records.best_wpm === null" class="cv-muted">
              Finish a session of 100 correct characters to set the first
              record.
            </p>
            <p v-else-if="hasCode" class="cv-muted">
              Speed and accuracy records count text, not code or symbols.
            </p>
          </section>
          <section>
            <header class="cv-h">
              <h2 class="cv-title">Recent sessions</h2>
            </header>
            <SessionLines :rows="recent" from="statistics" gain />
          </section>
        </div>
      </template>
    </div>
  </AppShell>
</template>
