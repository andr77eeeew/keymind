<script setup lang="ts">
import { questFigure, questNote, type QuestPlace } from "../progress/words";
import type { Quest } from "../typing/api";

defineProps<{ quests: Quest[]; where: QuestPlace }>();
</script>

<template>
  <ul class="lines">
    <li v-for="quest in quests" :key="quest.id" class="line">
      <span class="line__t">
        <b
          ><component
            :is="quest.done ? 'mark' : 'span'"
            :class="{ mark: quest.done }"
            :data-tone="quest.done ? 'ok' : undefined"
            ><template v-if="quest.gram !== null"
              >Bring <span class="gram">{{ quest.gram }}</span> under
              {{ quest.target_ms }} ms</template
            ><template v-else>{{ quest.title }}</template></component
          ></b
        >
        <small>{{ questNote(quest, where) }}</small>
      </span>
      <span class="line__fig"
        ><em>{{ questFigure(quest).value }}</em
        ><small>{{ questFigure(quest).of }}</small></span
      >
    </li>
  </ul>
</template>
