<script setup lang="ts">
import { computed } from "vue";
import BarList from "./BarList.vue";
import { detailLines, kindBars } from "../stats/symbols";
import type { SessionDetails } from "../typing/api";

const props = defineProps<{ details: SessionDetails }>();

const bars = computed(() => kindBars(props.details, false));
const lines = computed(() => detailLines(props.details));
</script>

<template>
  <section class="sec">
    <header class="sec__h"><h2>Errors</h2></header>
    <BarList v-if="bars" :bars="bars" />
    <p v-else class="muted">No errors in this session.</p>
    <table v-if="lines.length > 0" class="tbl">
      <tbody>
        <tr v-for="line in lines" :key="line.label">
          <td>
            <!-- The space is written out: the template drops the one between the two. -->
            {{ line.symbol ? `${line.label} ` : line.label
            }}<span v-if="line.symbol" class="code-char">{{
              line.symbol
            }}</span>
          </td>
          <td class="n">{{ line.value }}</td>
        </tr>
      </tbody>
    </table>
  </section>
</template>
