<script setup lang="ts">
import { onBeforeUnmount, onMounted, useTemplateRef, watch } from "vue";
import { paper } from "../figure/paper";
import type { Figure } from "../figure/scene";

/** A small still picture of a figure, or of several that a choice stands for. */
const props = defineProps<{ figures: readonly Figure[] }>();
const canvas = useTemplateRef<HTMLCanvasElement>("canvas");

function draw(): void {
  if (canvas.value) {
    paper.sample(canvas.value, props.figures);
  }
}

onMounted(draw);
watch(() => props.figures, draw);
onBeforeUnmount(() => {
  if (canvas.value) {
    paper.removePicture(canvas.value);
  }
});
</script>

<template>
  <canvas ref="canvas" class="sample__paint" aria-hidden="true" />
</template>
