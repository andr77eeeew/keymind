<script setup lang="ts">
const value = defineModel<number>({ default: 50 });
const { min = 0, max = 100 } = defineProps<{
  min?: number;
  max?: number;
}>();
const share = computed(() => (value.value - min) / (max - min));
</script>

<template>
  <input v-model.number="value" type="range" :min="min" :max="max" />
  <meter :value="share">{{ Math.round(share * 100) }}%</meter>
</template>
