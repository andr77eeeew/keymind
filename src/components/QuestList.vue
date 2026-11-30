<script setup lang="ts">
import ProgressMeter from "./ProgressMeter.vue";
import { questMeter, questTag } from "../progress/words";
import type { Quest } from "../typing/api";

defineProps<{
  quests: Quest[];
  /** Home tags a quest by its kind, the Quests tab by when it ends. */
  where: "home" | "quests";
}>();
</script>

<template>
  <ul class="rows">
    <li v-for="quest in quests" :key="quest.id" class="quest">
      <span v-if="quest.gram !== null" class="quest__t"
        >Bring <span class="gram">{{ quest.gram }}</span> under
        {{ quest.target_ms }} ms</span
      >
      <span v-else class="quest__t">{{ quest.title }}</span>
      <span class="tag" :class="{ 'tag--accent': quest.period === 'personal' }">
        {{ questTag(quest, where) }}
      </span>
      <span
        v-if="where === 'quests' && quest.period === 'personal'"
        class="quest__d"
        >Your focus key this week. Trained in your adaptive sessions.</span
      >
      <ProgressMeter :meter="questMeter(quest)" />
    </li>
  </ul>
</template>
