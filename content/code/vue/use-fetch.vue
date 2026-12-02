<script setup lang="ts">
const { id } = defineProps<{ id: number }>();
const { data, error, pending } = useFetch(() => `/api/posts/${id}`);
</script>

<template>
  <p v-if="pending">Loading...</p>
  <p v-else-if="error">{{ error.message ?? "Unknown error" }}</p>
  <article v-else>
    <h2>{{ data?.title }}</h2>
    <p v-for="(line, i) in data?.lines" :key="i">{{ line }}</p>
  </article>
</template>
