<template>
  <span class="badge" :style="{ '--hue': hue }"><slot /></span>
</template>

<style scoped>
.badge {
  padding: 0.25em 0.75em;
  color: hsl(var(--hue) 80% 25%);
  background: hsl(var(--hue) 90% 92%);
}
.badge:hover::after {
  content: "*";
}
</style>
