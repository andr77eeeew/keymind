<script setup lang="ts">
const props = defineProps<{ items: string[] }>();
const query = ref("");
const found = computed(() =>
  props.items.filter((item) => item.includes(query.value.trim())),
);
</script>

<template>
  <input v-model="query" type="search" aria-label="Search" />
  <ul v-if="found.length > 0">
    <li v-for="item in found" :key="item">{{ item }}</li>
  </ul>
  <p v-else>Nothing matches "{{ query }}"</p>
</template>
