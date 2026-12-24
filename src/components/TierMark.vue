<script setup lang="ts">
import { useId } from "vue";
import type { Tier } from "../typing/api";

defineProps<{ tier: Tier; hidden?: boolean }>();

/**
 * A tier is counted in petals, one for bronze up to four for platinum, so it never depends on colour
 * (ADR-0022). One or two petals grow from the bottom, three and four from the middle. A hidden
 * achievement shows one dashed petal and a question mark.
 */
const TALL = "M24 45C10 31 14 9 24 3c10 6 14 28 0 42z";
const SHORT = "M24 24C12 19 14 6 24 2c10 4 12 17 0 22z";
const HIDDEN = "M24 45C8 33 11 10 24 3c13 7 16 30 0 42z";
const TURNS: Record<Tier, readonly number[]> = {
  1: [0],
  2: [-32, 32],
  3: [0, 120, 240],
  4: [0, 90, 180, 270],
};

function turn(tier: Tier, angle: number): string {
  // Two tall petals lean apart, so they are a little smaller to stay inside the box.
  return tier === 2
    ? `rotate(${angle} 24 45) translate(2.4 4.5) scale(.9)`
    : `rotate(${angle} 24 24)`;
}

const gradient = useId();
</script>

<template>
  <svg
    class="tier"
    :class="{ 'tier--hidden': hidden }"
    viewBox="0 0 48 48"
    aria-hidden="true"
  >
    <template v-if="hidden">
      <path :d="HIDDEN" />
      <text x="24" y="32" text-anchor="middle">?</text>
    </template>
    <template v-else>
      <linearGradient :id="gradient" x1="0" x2="1" y1=".2" y2=".5">
        <stop class="tier__s1" offset="0" />
        <stop class="tier__s2" offset=".55" />
        <stop class="tier__s3" offset="1" />
      </linearGradient>
      <path
        v-for="angle in TURNS[tier]"
        :key="angle"
        :d="tier < 3 ? TALL : SHORT"
        :transform="turn(tier, angle)"
        :style="{ '--petal': `url(#${gradient})` }"
      />
    </template>
  </svg>
</template>
