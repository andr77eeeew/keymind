<script setup lang="ts">
import { onMounted, ref, useTemplateRef, watch } from "vue";
import FigureSlot from "../components/FigureSlot.vue";
import OnboardingSteps from "../components/OnboardingSteps.vue";
import PaperFigure from "../components/PaperFigure.vue";
import type { Figure } from "../figure/scene";
import { useAppStore } from "../stores/app";
import { useSessionStore } from "../stores/session";
import { useSettingsStore } from "../stores/settings";
import type { Theme } from "../typing/types";

/** What comes next is amber, as on Home. */
const FIGURE: Figure = {
  shape: "sphere",
  paint: "amber",
  x: 0.92,
  y: -30,
  size: 240,
};

const app = useAppStore();
const store = useSettingsStore();
const session = useSessionStore();

const choice = ref<Theme>(store.settings.theme);
const saving = ref(false);
const failed = ref(false);
const pick = useTemplateRef<HTMLFieldSetElement>("pick");

const cards: { value: Theme; name: string }[] = [
  { value: "light", name: "Light" },
  { value: "dark", name: "Dark" },
  { value: "system", name: "System" },
];

watch(choice, (theme) => store.tryTheme(theme));

onMounted(() => {
  // On the selected card, so Enter accepts it and the arrow keys move between the cards.
  pick.value?.querySelector<HTMLInputElement>("input:checked")?.focus();
});

function next(): void {
  if (app.testStep) {
    void session.startTest();
  } else {
    app.onboarding = false;
    app.go("home");
  }
}

async function proceed(): Promise<void> {
  // A look is no reason to stop anyone, so a second Continue goes on after a failed save.
  if (failed.value) {
    next();
    return;
  }
  saving.value = true;
  const saved = await store.chooseTheme(choice.value);
  saving.value = false;
  if (saved) {
    next();
  } else {
    failed.value = true;
  }
}
</script>

<template>
  <div class="ob">
    <PaperFigure :figure="FIGURE" />
    <header class="top">
      <span class="wordmark">Keymind</span>
      <OnboardingSteps v-if="app.testStep" current="theme" />
    </header>
    <main class="ob__body ob__body--narrow">
      <form class="ob__form" @submit.prevent="proceed">
        <header class="cv-head">
          <div class="cv-lead">
            <h1><span class="cv-display">How should Keymind look?</span></h1>
            <p class="cv-body">You can change this at any time in Settings.</p>
          </div>
          <FigureSlot align="end" />
        </header>
        <fieldset ref="pick" class="pick pick--theme">
          <legend class="visually-hidden">Theme</legend>
          <label v-for="card in cards" :key="card.value">
            <input
              v-model="choice"
              type="radio"
              name="theme"
              :value="card.value"
            />
            <!-- Each picture carries its own theme, so it stays true whatever the page shows. -->
            <i
              v-if="card.value === 'system'"
              class="themepic themepic--split"
              aria-hidden="true"
            >
              <i
                v-for="half in ['light', 'dark']"
                :key="half"
                :data-theme="half"
              >
                <i class="themepic__t">
                  <i class="c done">the qu</i><i class="c cur">i</i
                  ><i class="c">et path up</i>
                </i>
              </i>
            </i>
            <i
              v-else
              class="themepic"
              :data-theme="card.value"
              aria-hidden="true"
            >
              <i class="themepic__t">
                <i class="c done">the qu</i><i class="c cur">i</i
                ><i class="c">et path up</i>
              </i>
            </i>
            <b>{{ card.name }}</b>
            <span v-if="card.value === 'light'">Dark text on a light page</span>
            <span v-else-if="card.value === 'dark'"
              >Light text on a dark page</span
            >
            <span v-else
              >Like Windows, now {{ store.systemDark ? "dark" : "light" }}</span
            >
          </label>
        </fieldset>
        <div v-if="failed" class="state state--error" role="status">
          <p class="state__h">Your choice could not be saved</p>
          <p>Keymind keeps it for now and asks again at the next launch.</p>
        </div>
        <div class="ob__foot">
          <button
            type="submit"
            class="btn btn--primary btn--big"
            :disabled="saving || session.starting"
          >
            {{ app.testStep ? "Continue to the test" : "Continue" }}
          </button>
        </div>
      </form>
    </main>
  </div>
</template>
