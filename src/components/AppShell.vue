<script setup lang="ts">
import { computed, onMounted } from "vue";
import { useAppStore, type Screen } from "../stores/app";
import { useProgressStore } from "../stores/progress";

const app = useAppStore();
const progress = useProgressStore();

/** A dash until the level is read, and when it cannot be. */
const levelText = computed(() =>
  progress.levelState === "ready" && progress.level
    ? String(progress.level.level)
    : "—",
);

onMounted(() => progress.showLevel());

// A later stage adds Progress here, as the mockups show.
const items: { screen: Screen; label: string }[] = [
  { screen: "home", label: "Home" },
  { screen: "statistics", label: "Statistics" },
  { screen: "brain", label: "Brain" },
  { screen: "settings", label: "Settings" },
];

function isCurrent(screen: Screen): boolean {
  if (app.screen === "past") {
    return screen === app.pastFrom;
  }
  return (
    app.screen === screen || (screen === "home" && app.screen === "summary")
  );
}
</script>

<template>
  <div class="shell">
    <header class="top">
      <a
        class="wordmark"
        href="#"
        aria-label="Keymind home"
        @click.prevent="app.go('home')"
        >Keymind</a
      >
      <nav class="nav" aria-label="Main">
        <a
          v-for="item in items"
          :key="item.screen"
          class="nav__item"
          href="#"
          :aria-current="isCurrent(item.screen) ? 'page' : undefined"
          @click.prevent="app.go(item.screen)"
          >{{ item.label }}</a
        >
      </nav>
      <!-- Part 2 links this to Progress, which does not exist yet. -->
      <div class="top__right gam">
        <span
          class="top__stat"
          :title="
            progress.levelState === 'error'
              ? 'The level could not be read'
              : undefined
          "
          ><span>Level</span> <b>{{ levelText }}</b></span
        >
      </div>
    </header>
    <main class="content">
      <slot />
    </main>
  </div>
</template>
