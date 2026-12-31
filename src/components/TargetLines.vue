<script setup lang="ts">
import { computed } from "vue";
import { targetLines } from "../brain/view";
import type { SessionTarget } from "../typing/api";

const props = defineProps<{
  targets: readonly SessionTarget[];
  /** Symbols are set in the code font, where `(` and `[` are easy to tell apart. */
  code?: boolean;
}>();

const lines = computed(() => targetLines(props.targets));
</script>

<template>
  <ul class="lines">
    <li v-for="line in lines" :key="line.gram" class="line">
      <span class="line__t">
        <b
          ><span :class="{ 'code-char': code }">{{ line.gram }}</span></b
        >
        <small>{{ line.note }}</small>
      </span>
      <span class="line__fig"
        ><em>{{ line.change }}</em
        ><small>ms</small></span
      >
    </li>
  </ul>
  <p class="cv-muted">
    Expected is the brain's estimate at the start{{
      code ? "" : ", adjusted for how you type practice text"
    }}.
  </p>
</template>
