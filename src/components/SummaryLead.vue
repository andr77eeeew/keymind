<script setup lang="ts">
import FigureSlot from "./FigureSlot.vue";
import SpanText from "./SpanText.vue";
import type { Opening } from "../typing/opening";

/** The left half of a summary: the result set huge, and what to do next under it. */
defineProps<{
  opening: Opening | null;
  /** The heading while there is no result to show, or when it could not be read. */
  title: string;
}>();
</script>

<template>
  <div class="cv-lead">
    <FigureSlot align="start" />
    <template v-if="opening">
      <p v-if="opening.label" class="cv-label">{{ opening.label }}</p>
      <h1>
        <span v-if="opening.big" class="huge">{{ opening.big }}</span>
        <span v-if="opening.title" class="cv-display">{{ opening.title }}</span>
        <span v-if="opening.headline" class="cv-headline"
          ><SpanText :spans="opening.headline"
        /></span>
      </h1>
      <p class="cv-body"><SpanText :spans="opening.body" /></p>
    </template>
    <h1 v-else>
      <span class="cv-display">{{ title }}</span>
    </h1>
    <div class="cv-actions"><slot /></div>
  </div>
</template>
