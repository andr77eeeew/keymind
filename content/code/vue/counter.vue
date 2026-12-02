<script setup lang="ts">
import { ref } from "vue";

const count = ref(0);
</script>

<template>
  <button type="button" :disabled="count >= 10" @click="count += 1">
    Clicked {{ count }} {{ count === 1 ? "time" : "times" }}
  </button>
</template>
