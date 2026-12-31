<script setup lang="ts">
import {
  computed,
  onBeforeUnmount,
  onMounted,
  useTemplateRef,
  watch,
} from "vue";
import { paper } from "../figure/paper";
import { keyHeat, type Metric } from "../stats/heat";
import { keyMarks, sprayNote, sprayText, spotsUnder } from "../stats/spray";
import type { KeyRow } from "../typing/api";
import KeyCaps from "./KeyCaps.vue";

/** The keyboard with paint under the weak keys (ADR-0022). The number on each key says the same. */
const props = defineProps<{
  keys: readonly KeyRow[];
  metric: Metric;
  /** Drawn from few sessions, so the paint is thinner. */
  few?: boolean;
  note?: string;
}>();

const board = useTemplateRef<HTMLElement>("board");
const canvas = useTemplateRef<HTMLCanvasElement>("canvas");
const marks = computed(() => keyMarks(keyHeat(props.keys), props.metric));

/** The layout decides where the keys are, so the paint is placed by what the browser drew. */
function paint(): void {
  if (!board.value || !canvas.value) {
    return;
  }
  const keys = [
    ...board.value.querySelectorAll<HTMLElement>(".key[data-h]"),
  ].map((key) => ({
    box: key.getBoundingClientRect(),
    step: Number(key.dataset.h),
  }));
  const box = board.value.getBoundingClientRect();
  paper.spray(canvas.value, spotsUnder(keys, box, props.few));
}

let sizes: ResizeObserver | null = null;
onMounted(() => {
  // It also reports the first size, so this is the first drawing too.
  sizes = new ResizeObserver(paint);
  if (board.value) {
    sizes.observe(board.value);
  }
});
watch([marks, () => props.few], paint, { flush: "post" });
onBeforeUnmount(() => {
  sizes?.disconnect();
  if (canvas.value) {
    paper.removePicture(canvas.value);
  }
});
</script>

<template>
  <div>
    <p class="cv-muted">{{ sprayNote(keys, metric) }} {{ note }}</p>
    <p class="visually-hidden">{{ sprayText(keys, metric) }}</p>
    <div ref="board" class="spray">
      <canvas ref="canvas" class="spray__paint" aria-hidden="true" />
      <KeyCaps variant="spray" :marks="marks" />
    </div>
  </div>
</template>
