<script setup lang="ts">
import type { Bar } from "../stats/symbols";

defineProps<{ bars: Bar[] }>();
</script>

<template>
  <div class="bars">
    <div v-for="bar in bars" :key="bar.label">
      <span>{{ bar.label }}</span>
      <i class="bar-h" :style="{ '--v': bar.v.toFixed(3) }" />
      <b>{{ bar.text }}</b>
    </div>
  </div>
</template>
