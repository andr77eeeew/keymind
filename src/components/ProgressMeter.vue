<script setup lang="ts">
import type { MeterView } from "../progress/words";

defineProps<{ meter: MeterView }>();
</script>

<template>
  <div class="meter" :class="{ 'is-done': meter.done }">
    <div class="meter__head">
      <span>{{ meter.label }}</span>
      <b>{{ meter.text }}</b>
    </div>
    <div
      class="meter__bar"
      role="progressbar"
      :aria-label="meter.label"
      aria-valuemin="0"
      :aria-valuemax="meter.max"
      :aria-valuenow="meter.value"
    >
      <i :style="{ '--v': meter.max > 0 ? meter.value / meter.max : 0 }" />
    </div>
  </div>
</template>
