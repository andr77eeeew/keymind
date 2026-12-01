<script setup lang="ts">
import { computed } from "vue";
import type { Tier } from "../typing/api";

const props = defineProps<{ tier: Tier; hidden?: boolean }>();

/**
 * A tier is counted in rings, one for bronze up to four for platinum, drawn as uneven contour lines
 * like the relief. A hidden achievement shows one dashed ring and a question mark.
 */
const paths = computed(() => {
  const rings = props.hidden ? 1 : props.tier;
  const shapes: string[] = [];
  for (let ring = 0; ring < rings; ring += 1) {
    const radius = 21 - ring * 5;
    let path = "";
    for (let step = 0; step <= 24; step += 1) {
      const angle = (step / 24) * Math.PI * 2;
      const r =
        radius +
        Math.sin(angle * 3 + ring * 1.7) * 1.1 +
        Math.cos(angle * 2 + ring) * 0.8;
      const x = (24 + r * Math.cos(angle)).toFixed(1);
      const y = (24 + r * Math.sin(angle)).toFixed(1);
      path += `${step === 0 ? "M" : "L"}${x} ${y}`;
    }
    shapes.push(`${path}Z`);
  }
  return shapes;
});
</script>

<template>
  <svg
    class="tier"
    :class="{ 'tier--hidden': hidden }"
    viewBox="0 0 48 48"
    aria-hidden="true"
  >
    <path v-for="(d, index) in paths" :key="index" :d="d" />
    <text v-if="hidden" x="24" y="30" text-anchor="middle">?</text>
  </svg>
</template>
