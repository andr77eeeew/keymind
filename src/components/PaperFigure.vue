<script setup lang="ts">
import {
  computed,
  onBeforeUnmount,
  onMounted,
  useTemplateRef,
  watch,
} from "vue";
import { paper } from "../figure/paper";
import type { Figure } from "../figure/scene";
import { useSettingsStore } from "../stores/settings";

const props = defineProps<{
  figure: Figure;
  /** Never moves, whatever the setting says. For the typing screen (ADR-0004). */
  still?: boolean;
}>();

const settings = useSettingsStore();
const host = useTemplateRef<HTMLElement>("host");
const live = computed(
  () => !props.still && settings.settings.paper_figure === "live",
);

onMounted(() => {
  if (host.value) {
    paper.attach(host.value, props.figure, live.value);
  }
});
watch([() => props.figure, live], () => paper.update(props.figure, live.value));
onBeforeUnmount(() => {
  if (host.value) {
    paper.detach(host.value);
  }
});
</script>

<template>
  <div ref="host" class="paper" aria-hidden="true" />
</template>
