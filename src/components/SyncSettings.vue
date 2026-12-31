<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from "vue";
import { divergedNote, syncNote } from "../progress/sync";
import {
  chooseSyncFolder,
  onSyncState,
  setSync,
  syncNow,
  syncState,
  type SyncState,
} from "../typing/api";
import SegControl from "./SegControl.vue";

/** Sync belongs to this computer, so it is no setting and has no store. Only this section shows it. */
const state = ref<SyncState | null>(null);
const failed = ref<string | null>(null);
const choosing = ref(false);
/** "5 minutes ago" grows older while the screen is open. */
const now = ref(new Date());

let stop: (() => void) | undefined;
let clock: ReturnType<typeof setInterval> | undefined;
let gone = false;

function follow(next: SyncState): void {
  state.value = next;
  now.value = new Date();
}

async function ask(
  request: () => Promise<SyncState | null | void>,
): Promise<void> {
  failed.value = null;
  try {
    const next = await request();
    if (next) {
      follow(next);
    }
  } catch (cause) {
    failed.value = String(cause);
  }
}

async function choose(): Promise<void> {
  choosing.value = true;
  await ask(chooseSyncFolder);
  choosing.value = false;
}

const target = computed<"off" | "folder">({
  get: () => (state.value?.on ? "folder" : "off"),
  set: (value) => {
    if (choosing.value || value === target.value) {
      return;
    }
    if (value === "folder" && !state.value?.folder) {
      void choose();
    } else {
      void ask(() => setSync(value === "folder"));
    }
  },
});

const targets = [
  { value: "off", label: "Off" },
  { value: "folder", label: "Folder" },
] as const;

const note = computed(() =>
  state.value ? syncNote(state.value, now.value) : "",
);

onMounted(async () => {
  // Listening comes first, so a sync that ends during the first read is not missed.
  try {
    const off = await onSyncState(follow);
    if (gone) {
      off();
      return;
    }
    stop = off;
  } catch {
    // Outside Tauri there are no events.
  }
  await ask(syncState);
  clock = setInterval(() => (now.value = new Date()), 30_000);
  if (gone) {
    clearInterval(clock);
  }
});

onUnmounted(() => {
  gone = true;
  stop?.();
  clearInterval(clock);
});
</script>

<template>
  <section id="sync" class="sec" tabindex="-1">
    <header class="sec__h"><h2>Sync</h2></header>
    <div class="setting">
      <div>
        <p class="setting__t">Sync journals</p>
        <p class="setting__d">
          Brings your practice from all your computers together. Settings
          follow, except the tray, starting with Windows and power saving. The
          statistics are worked out on each computer.
        </p>
        <p class="setting__d">
          The journals hold everything you type here, also pasted texts, Zen and
          your own code. They are not encrypted, so pick a folder that only you
          can open.
        </p>
      </div>
      <div class="setting__c">
        <SegControl
          v-model="target"
          label="Sync journals"
          :options="targets"
          :disabled="state === null || choosing"
        />
      </div>
    </div>
    <div class="setting setting--dep">
      <div>
        <p class="setting__t">Folder</p>
        <p v-if="state?.folder" class="setting__d sync-path">
          {{ state.folder }}
        </p>
        <p v-else class="setting__d">
          A folder of OneDrive, Google Drive for desktop or Dropbox.
        </p>
      </div>
      <div class="setting__c">
        <button type="button" class="btn" :disabled="choosing" @click="choose">
          {{ state?.folder ? "Choose another folder" : "Choose a folder" }}
        </button>
      </div>
    </div>
    <div v-if="state?.on" class="setting setting--dep">
      <div>
        <p class="setting__t">Last sync</p>
        <p class="setting__d" role="status">{{ note }}</p>
        <p v-if="state.diverged > 0" class="setting__d">
          {{ divergedNote(state.diverged) }}
        </p>
        <p v-if="state.error" class="field__error" role="alert">
          {{ state.error }}
        </p>
      </div>
      <div class="setting__c">
        <button
          type="button"
          class="btn"
          :disabled="state.running"
          @click="ask(syncNow)"
        >
          Sync now
        </button>
      </div>
    </div>
    <p v-if="failed" class="field__error" role="alert">{{ failed }}</p>
  </section>
</template>
