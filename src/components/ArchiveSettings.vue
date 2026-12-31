<script setup lang="ts">
import { nextTick, ref } from "vue";
import { importNote, keptNote } from "../progress/archive";
import { exportArchive, importArchive, type Imported } from "../typing/api";

/** The core asks for the file, so a click may also end with nothing chosen. */
const working = ref<"export" | "import" | null>(null);
const saved = ref<string | null>(null);
const added = ref<Imported | null>(null);
const exportError = ref<string | null>(null);
const importError = ref<string | null>(null);

/** The button was off meanwhile, which took the focus away. */
async function done(event: MouseEvent): Promise<void> {
  working.value = null;
  await nextTick();
  if (document.activeElement === document.body) {
    (event.target as HTMLElement).focus();
  }
}

async function save(event: MouseEvent): Promise<void> {
  working.value = "export";
  saved.value = null;
  exportError.value = null;
  try {
    saved.value = await exportArchive();
  } catch (cause) {
    exportError.value = String(cause);
  }
  await done(event);
}

async function add(event: MouseEvent): Promise<void> {
  working.value = "import";
  added.value = null;
  importError.value = null;
  try {
    added.value = await importArchive();
  } catch (cause) {
    importError.value = String(cause);
  }
  await done(event);
}
</script>

<template>
  <div class="setting">
    <div>
      <p class="setting__t">Export everything</p>
      <p class="setting__d">
        One ZIP with your journals, the settings in them and your imported
        texts. It holds everything you typed and is not encrypted, so keep it
        where only you can open it.
      </p>
      <p v-if="working === 'export'" class="setting__d" role="status">
        Exporting.
      </p>
      <template v-else-if="saved">
        <p class="setting__d" role="status">Saved.</p>
        <p class="setting__d sync-path">{{ saved }}</p>
      </template>
      <p v-if="exportError" class="field__error" role="alert">
        {{ exportError }}
      </p>
    </div>
    <div class="setting__c">
      <button
        type="button"
        class="btn"
        :disabled="working !== null"
        @click="save"
      >
        Export ZIP
      </button>
    </div>
  </div>
  <div class="setting">
    <div>
      <p class="setting__t">Import</p>
      <p class="setting__d">
        Adds the journals and texts of a ZIP from Keymind to the ones here.
        Nothing is overwritten.
      </p>
      <p v-if="working === 'import'" class="setting__d" role="status">
        Importing. You can keep typing.
      </p>
      <template v-else-if="added">
        <p class="setting__d" role="status">{{ importNote(added) }}</p>
        <p v-if="added.diverged > 0" class="setting__d">
          {{ keptNote(added.diverged) }}
        </p>
      </template>
      <p v-if="importError" class="field__error" role="alert">
        {{ importError }}
      </p>
    </div>
    <div class="setting__c">
      <button
        type="button"
        class="btn"
        :disabled="working !== null"
        @click="add"
      >
        Import ZIP
      </button>
    </div>
  </div>
</template>
