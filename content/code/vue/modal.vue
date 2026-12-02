<script setup lang="ts">
const open = defineModel<boolean>({ required: true });
</script>

<template>
  <Teleport to="body">
    <div v-if="open" class="backdrop" @click.self="open = false">
      <section role="dialog" aria-modal="true">
        <slot>Nothing here yet</slot>
        <button type="button" @click="open = false">Close</button>
      </section>
    </div>
  </Teleport>
</template>
