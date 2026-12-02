<script setup lang="ts">
const tabs = ["Profile", "Security", "Billing"] as const;
const active = ref<(typeof tabs)[number]>("Profile");
</script>

<template>
  <nav v-for="tab in tabs" :key="tab">
    <a :class="{ 'is-active': tab === active }" @click="active = tab">
      {{ tab }}
    </a>
  </nav>
</template>
