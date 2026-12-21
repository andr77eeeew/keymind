<script setup lang="ts">
/**
 * Whether today is safe in the streak: a full flame once it counts, an outline until then. The shape
 * says it, not the colour alone, and the words beside it say the same.
 */
defineProps<{ lit: boolean }>();
</script>

<template>
  <svg
    class="flame"
    :class="{ 'is-lit': lit }"
    viewBox="0 0 16 16"
    aria-hidden="true"
  >
    <path
      d="M8.6 1.1c.4 2.9 4.6 4.5 4.6 8.7a5.2 5.2 0 0 1-10.4 0c0-2.1 1-3.5 2.2-4.5.1 1.2.6 1.9 1.4 2.2-.3-2.5.4-4.8 2.2-6.4z"
    />
    <path
      v-if="lit"
      class="flame__core"
      d="M8.2 8.4c.3 1.2 1.9 1.9 1.9 3.5a2.1 2.1 0 0 1-4.2 0c0-1.4 1.6-2 2.3-3.5z"
    />
  </svg>
</template>
