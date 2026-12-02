<script setup lang="ts">
const size = reactive({ width: innerWidth, height: innerHeight });
const update = () => {
  Object.assign(size, { width: innerWidth, height: innerHeight });
};

onMounted(() => window.addEventListener("resize", update));
onUnmounted(() => window.removeEventListener("resize", update));
</script>

<template>
  <output>{{ size.width }} x {{ size.height }}</output>
</template>
