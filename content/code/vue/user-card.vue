<script setup lang="ts">
defineProps<{ user: { name: string; email?: string } }>();
const emit = defineEmits<{ remove: [name: string] }>();
</script>

<template>
  <article class="card">
    <h3>{{ user.name }}</h3>
    <a v-if="user.email" :href="`mailto:${user.email}`">Write</a>
    <button @click="emit('remove', user.name)">Remove</button>
  </article>
</template>
