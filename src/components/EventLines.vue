<script setup lang="ts">
import type { EventLine } from "../progress/events";

defineProps<{ rows: readonly EventLine[] }>();
</script>

<template>
  <ul class="lines">
    <li v-for="row in rows" :key="row.key" class="line">
      <span class="line__t">
        <b
          ><component
            :is="row.done ? 'mark' : 'span'"
            :class="{ mark: row.done }"
            :data-tone="row.done ? 'ok' : undefined"
            >{{ row.title }}</component
          ></b
        >
        <small>{{ row.note }}</small>
      </span>
      <span class="line__fig"
        ><em>{{ row.value }}</em
        ><small>{{ row.of }}</small></span
      >
    </li>
  </ul>
</template>
