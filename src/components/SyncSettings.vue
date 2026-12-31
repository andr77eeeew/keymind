<script setup lang="ts">
import { computed, nextTick, onMounted, onUnmounted, ref } from "vue";
import { divergedNote, syncNote } from "../progress/sync";
import {
  chooseSyncFolder,
  connectSyncRepository,
  onSyncState,
  setSync,
  syncNow,
  syncState,
  type SyncState,
  type SyncWith,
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

/** Git was picked, and has no repository yet. */
const picking = ref(false);
const address = ref("");
const field = ref<HTMLInputElement | null>(null);

const target = computed<"off" | SyncWith>({
  get: () =>
    picking.value ? "git" : state.value?.on ? state.value.with : "off",
  set: (value) => {
    if (value !== target.value) {
      void pick(value);
    }
  },
});

/** Turns a place on at once when it was used before, and asks for it otherwise. */
async function pick(value: "off" | SyncWith): Promise<void> {
  picking.value = false;
  if (value === "off") {
    await ask(() => setSync(null));
  } else if (value === "folder") {
    await (state.value?.folder ? ask(() => setSync("folder")) : choose());
  } else if (state.value?.repository) {
    await ask(() => setSync("git"));
  } else {
    // Sync goes on as it was until a repository is connected.
    failed.value = null;
    picking.value = true;
    await nextTick();
    field.value?.focus();
  }
}

/** Another address, or the same one again to sign in. */
async function connect(to: string): Promise<void> {
  await ask(() => connectSyncRepository(to));
  if (failed.value === null) {
    picking.value = false;
    address.value = "";
  } else {
    // The field was off while Git worked, which took the focus away.
    await nextTick();
    field.value?.focus();
  }
}

const targets = [
  { value: "off", label: "Off" },
  { value: "folder", label: "Folder" },
  { value: "git", label: "Git" },
] as const;

const busy = computed(
  () => state.value === null || choosing.value || state.value.connecting,
);
/** The status is about the place in use, so it hides while another one is being picked. */
const inUse = computed(() => state.value?.on && !picking.value);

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
          your own code. They are not encrypted, so pick a place that only you
          can open.
        </p>
      </div>
      <div class="setting__c">
        <SegControl
          v-model="target"
          label="Sync journals"
          :options="targets"
          :disabled="busy"
        />
      </div>
    </div>
    <div v-if="target === 'git'" class="setting setting--dep setting--address">
      <div>
        <p class="setting__t">Git repository</p>
        <p v-if="state?.repository" class="setting__d sync-path">
          {{ state.repository }}
        </p>
        <p class="setting__d">
          An empty private repository, for example on GitHub. Keymind uses the
          Git on this computer, which asks you to sign in and keeps the password
          to itself.
        </p>
      </div>
      <form class="setting__c" @submit.prevent="connect(address)">
        <label class="visually-hidden" for="sync-address">
          Address of the repository
        </label>
        <input
          id="sync-address"
          ref="field"
          v-model="address"
          class="input"
          type="text"
          autocomplete="off"
          spellcheck="false"
          placeholder="https://github.com/you/journals.git"
          :disabled="busy"
        />
        <button
          type="submit"
          class="btn"
          :disabled="busy || address.trim() === ''"
        >
          {{ state?.repository ? "Connect another" : "Connect" }}
        </button>
      </form>
      <p v-if="state?.connecting" class="setting__d" role="status">
        Connecting. A window to sign in may open.
      </p>
    </div>
    <div v-else class="setting setting--dep">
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
        <button type="button" class="btn" :disabled="busy" @click="choose">
          {{ state?.folder ? "Choose another folder" : "Choose a folder" }}
        </button>
      </div>
    </div>
    <div v-if="inUse && state" class="setting setting--dep">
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
          v-if="state.sign_in && state.repository"
          type="button"
          class="btn"
          :disabled="busy"
          @click="connect(state.repository)"
        >
          Sign in
        </button>
        <button
          type="button"
          class="btn"
          :disabled="state.running || state.connecting"
          @click="ask(syncNow)"
        >
          Sync now
        </button>
      </div>
    </div>
    <p v-if="failed" class="field__error" role="alert">{{ failed }}</p>
  </section>
</template>
