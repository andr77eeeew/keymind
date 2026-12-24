<script setup lang="ts">
import { computed } from "vue";
import { hasValues, onlyValue, shortDate, type Trend } from "../stats/trends";
import TrendChart from "./TrendChart.vue";

/** One trend of the statistics: a line, its only value while there is one, or why there is none. */
const props = defineProps<{
  title: string;
  /** What a value is called in the table and the tooltip, such as "WPM". */
  name: string;
  /** Written right after a number, such as "%". */
  suffix: string;
  trend: Trend;
  ceiling?: number;
  /** Said when no day of the period has a value. */
  none: string;
  /** Said when only one day has. */
  one: string;
}>();

const only = computed(() => onlyValue(props.trend));
</script>

<template>
  <figure v-if="only" class="chart">
    <figcaption class="chart__t">{{ title }}</figcaption>
    <div class="chart__one">
      <p class="figure">
        <b>{{ Math.round(only.value) }}{{ suffix }}</b
        ><span>{{ name }} on {{ shortDate(only.date) }}</span>
      </p>
      <p class="sec__note">{{ one }}</p>
    </div>
  </figure>
  <TrendChart
    v-else-if="hasValues(trend)"
    :title="title"
    :name="name"
    :suffix="suffix"
    :ceiling="ceiling"
    :trend="trend"
  />
  <div v-else>
    <p class="chart__t">{{ title }}</p>
    <p class="sec__note">{{ none }}</p>
  </div>
</template>
