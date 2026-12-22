<script setup lang="ts">
import type { Figure } from "../typing/summary";

defineProps<{ figures: readonly Figure[]; note: string }>();
</script>

<template>
  <section>
    <header class="cv-h"><h2 class="cv-label">This session</h2></header>
    <ul class="tiles">
      <li v-for="figure in figures" :key="figure.label">
        <b>{{ figure.value }}</b>
        <span>{{ figure.label }}</span>
      </li>
    </ul>
    <!-- How far a file has been read, when the session read one. -->
    <slot />
    <p class="cv-muted">{{ note }}</p>
  </section>
</template>
