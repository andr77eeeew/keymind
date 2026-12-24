<script setup lang="ts">
import { computed } from "vue";
import { sessionLine } from "../stats/tables";
import type { Screen } from "../stores/app";
import { useStatsStore } from "../stores/stats";
import type { SessionRow } from "../typing/api";

const props = defineProps<{
  rows: readonly SessionRow[];
  /** The screen the saved summaries go back to. */
  from: Screen;
  /** Adds what the session did to its focus key. Home leaves it to the statistics. */
  gain?: boolean;
}>();

const stats = useStatsStore();
const lines = computed(() => {
  const now = new Date();
  return props.rows.map((row) => sessionLine(row, now));
});
</script>

<template>
  <ul class="lines lines--close">
    <li v-for="line in lines" :key="line.sid" class="line">
      <span class="line__t"
        ><b>{{ line.mode }}</b
        ><small
          >{{ line.when }}. {{ line.time
          }}<template v-if="line.accuracy.endsWith('%')">
            at {{ line.accuracy }}</template
          ><template v-if="gain && line.gain.gram"
            >. <span class="cv-gram">{{ line.gain.gram }}</span>
            {{ line.gain.text }}</template
          ></small
        ></span
      >
      <a
        class="line__fig"
        href="#"
        :aria-label="`${line.mode}, ${line.when}, ${line.wpm} WPM, open the summary`"
        @click.prevent="stats.openPast(line.sid, from)"
        ><em>{{ line.wpm }}</em
        ><small>WPM</small></a
      >
    </li>
  </ul>
</template>
