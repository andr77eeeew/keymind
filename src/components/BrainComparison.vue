<script setup lang="ts">
import { computed } from "vue";
import { sideRows, verdict, weekTrends } from "../brain/comparison";
import { useSettingsStore } from "../stores/settings";
import type { BrainReport } from "../typing/api";
import TrendChart from "./TrendChart.vue";

/** ML against the heuristic: the verdict, the figures of both sides and their weeks. */
const props = defineProps<{ report: BrainReport }>();

const settings = useSettingsStore();
const state = computed(() =>
  verdict(
    props.report,
    settings.settings.ml_brain,
    settings.settings.compare_brains,
  ),
);
const rows = computed(() => sideRows(props.report));
const trends = computed(() => weekTrends(props.report));
</script>

<template>
  <div :class="{ 'cv-pair': rows.length > 0 }">
    <section class="sec">
      <header class="sec__h"><h2>ML against the heuristic</h2></header>
      <div class="sec__state">
        <span class="tag tag--strong">{{ state.tag }}</span>
        <p>{{ state.text }}</p>
        <p v-if="state.more" class="cv-muted">{{ state.more }}</p>
      </div>
      <template v-if="rows.length > 0">
        <div class="tbl-scroll">
          <table class="tbl">
            <thead>
              <tr>
                <th>Chosen by</th>
                <th class="n">With a result</th>
                <th class="n">Gain on targets</th>
                <th class="n">Finished</th>
                <th class="n">WPM</th>
              </tr>
            </thead>
            <tbody>
              <tr v-for="row in rows" :key="row.name">
                <td>{{ row.name }}</td>
                <td class="n">{{ row.sessions }}</td>
                <td class="n">{{ row.gain }}</td>
                <td class="n">{{ row.finished }}</td>
                <td class="n">{{ row.wpm }}</td>
              </tr>
            </tbody>
          </table>
        </div>
        <p class="sec__note sec__note--after">
          Gain is how much faster a target got in the seven days after its
          session, beyond what would have happened anyway. Only the gain counts.
          WPM is here for context.
        </p>
      </template>
    </section>
    <div v-if="rows.length > 0">
      <TrendChart
        v-if="trends"
        title="Gain on targets by week, %"
        name="ML"
        suffix="%"
        column="Week of"
        :trend="trends.ml"
        :second="{ name: 'Heuristic', trend: trends.heuristic }"
        :range="trends.range"
      />
      <template v-else>
        <p class="chart__t">Gain on targets by week</p>
        <p class="sec__note">
          The chart starts once two weeks have sessions with a result.
        </p>
      </template>
    </div>
  </div>
</template>
