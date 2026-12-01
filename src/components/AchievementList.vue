<script setup lang="ts">
import { computed } from "vue";
import ProgressMeter from "./ProgressMeter.vue";
import TierMark from "./TierMark.vue";
import { TIER_NAMES, achievementMeter, earnedOn } from "../progress/words";
import type { Achievement } from "../typing/api";

const props = defineProps<{ items: Achievement[] }>();

/** Only an achievement not yet earned has a meter. */
const rows = computed(() =>
  props.items.map((item) => ({
    item,
    meter: item.earned === null ? achievementMeter(item) : null,
  })),
);
</script>

<template>
  <ul class="ach-grid">
    <li
      v-for="{ item, meter } in rows"
      :key="item.id"
      class="ach"
      :class="item.earned !== null ? 'is-earned' : 'is-locked'"
    >
      <TierMark :tier="item.tier" :hidden="item.title === null" />
      <div v-if="item.title === null">
        <p class="ach__t">Hidden achievement</p>
        <p class="ach__d">Revealed only after you earn it.</p>
        <div class="ach__m">
          <span class="tag">{{ TIER_NAMES[item.tier] }}</span>
        </div>
      </div>
      <div v-else>
        <p class="ach__t">{{ item.title }}</p>
        <p class="ach__d">{{ item.text }}</p>
        <div class="ach__m">
          <span class="tag" :class="{ 'tag--accent': item.earned !== null }">{{
            TIER_NAMES[item.tier]
          }}</span>
          <span v-if="item.earned !== null" class="muted">{{
            earnedOn(item.earned)
          }}</span>
        </div>
        <ProgressMeter v-if="meter" :meter="meter" />
      </div>
    </li>
  </ul>
</template>
