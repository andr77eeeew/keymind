<script setup lang="ts">
import { onBeforeUnmount, onMounted, useTemplateRef } from "vue";
import { paper } from "../figure/paper";
import type { SlotAlign } from "../figure/scene";

/** The room a layout keeps for the figure of its screen, so the figure is never under text. */
const props = defineProps<{ align: SlotAlign }>();
const slot = useTemplateRef<HTMLElement>("slot");
let added: HTMLElement | null = null;

onMounted(() => {
  added = slot.value;
  if (added) {
    paper.addSlot(added, props.align);
  }
});
onBeforeUnmount(() => {
  if (added) {
    paper.removeSlot(added);
  }
});
</script>

<template>
  <div ref="slot" class="cv-slot" aria-hidden="true" />
</template>
