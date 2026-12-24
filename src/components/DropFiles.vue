<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from "vue";
import { useAppStore } from "../stores/app";
import { useSessionStore } from "../stores/session";

const app = useAppStore();
const session = useSessionStore();

/** `dragover` repeats many times a second. Without one for this long the files have gone. */
const GONE_MS = 1000;

/** Files hang over the window. */
const over = ref(false);
let gone: ReturnType<typeof setTimeout> | undefined;

/** The header says how an import goes, so a screen without one takes no files. */
const takes = computed(
  () => !["typing", "onboarding", "test-result"].includes(app.screen),
);

/** Text dragged into a field is not our business. */
function hasFiles(event: DragEvent): boolean {
  return event.dataTransfer?.types.includes("Files") ?? false;
}

function onOver(event: DragEvent): void {
  if (!hasFiles(event) || !event.dataTransfer) {
    return;
  }
  // Without this the window would open the file in place of the app, on every screen.
  event.preventDefault();
  event.dataTransfer.dropEffect = takes.value ? "copy" : "none";
  over.value = takes.value;
  // A drag that is cancelled does not always say so.
  clearTimeout(gone);
  gone = setTimeout(() => (over.value = false), GONE_MS);
}

function onLeave(event: DragEvent): void {
  // It also fires between two elements. Nothing is next only when the files leave the window.
  if (event.relatedTarget === null) {
    over.value = false;
  }
}

function onDrop(event: DragEvent): void {
  over.value = false;
  if (!hasFiles(event)) {
    return;
  }
  event.preventDefault();
  if (takes.value) {
    void session.addImports([...(event.dataTransfer?.files ?? [])]);
  }
}

onMounted(() => {
  window.addEventListener("dragover", onOver);
  window.addEventListener("dragleave", onLeave);
  window.addEventListener("drop", onDrop);
});
onBeforeUnmount(() => {
  clearTimeout(gone);
  window.removeEventListener("dragover", onOver);
  window.removeEventListener("dragleave", onLeave);
  window.removeEventListener("drop", onDrop);
});
</script>

<template>
  <div v-if="over" class="drop">
    <p class="drop__t">Drop to add to your library</p>
    <p>TXT or EPUB, up to 128 MB</p>
  </div>
</template>
