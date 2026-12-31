<script setup lang="ts" generic="T extends string">
import type { Figure } from "../figure/scene";
import FigureSample from "./FigureSample.vue";

/** A choice between figures or paints. Each has a name, so a sample never has to say it alone. */
defineProps<{
  label: string;
  options: readonly {
    value: T;
    label: string;
    figures: readonly Figure[];
  }[];
}>();

const model = defineModel<T>({ required: true });
</script>

<template>
  <div class="samples" role="group" :aria-label="label">
    <button
      v-for="option in options"
      :key="option.value"
      type="button"
      class="sample"
      :aria-pressed="model === option.value"
      @click="model = option.value"
    >
      <FigureSample :figures="option.figures" />
      <span>{{ option.label }}</span>
    </button>
  </div>
</template>
