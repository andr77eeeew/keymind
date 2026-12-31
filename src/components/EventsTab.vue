<script setup lang="ts">
import { computed } from "vue";
import EventLines from "./EventLines.vue";
import ProgressMeter from "./ProgressMeter.vue";
import TierMark from "./TierMark.vue";
import {
  extraXp,
  mainMeter,
  pastLine,
  taskLines,
  weekDates,
} from "../progress/events";
import { TIER_NAMES, earnedOn } from "../progress/words";
import { useAppStore } from "../stores/app";
import { useProgressStore } from "../stores/progress";
import { MODE_NAMES } from "../typing/remembered";

/** What stands under the opening of the Events tab (ADR-0020). */
const app = useAppStore();
const progress = useProgressStore();

const board = computed(() => progress.events?.board ?? null);
const event = computed(() => progress.event);
const past = computed(() =>
  (board.value?.past ?? []).flatMap((week) => pastLine(week) ?? []),
);
const nothing = computed(
  () =>
    board.value !== null &&
    event.value === null &&
    board.value.upcoming.length === 0 &&
    past.value.length === 0,
);
</script>

<template>
  <div v-if="progress.eventsState === 'error'" class="state state--error">
    <p class="state__h">The events could not be read</p>
    <p>
      The statistics could not be read. Your journal is safe, and practice still
      counts.
    </p>
    <div class="state__a">
      <button type="button" class="btn" @click="app.goSettings('data')">
        Open data settings
      </button>
    </div>
  </div>
  <div v-else-if="progress.events?.error" class="state state--error">
    <p class="state__h">The events could not be read</p>
    <p>
      Their content file has an error, so events are off. Practice still counts.
    </p>
    <div class="state__a">
      <button type="button" class="btn" @click="app.goSettings('data')">
        Open data settings
      </button>
    </div>
  </div>
  <div v-else-if="board === null" class="sk" aria-busy="true">
    <span class="visually-hidden">Loading</span><i style="--w: 92%" /><i
      style="--w: 74%"
    /><i style="--w: 84%" /><i style="--w: 60%" /><i style="--w: 78%" />
  </div>
  <div v-else-if="nothing" class="state state--empty">
    <p class="state__h">No events are planned</p>
    <p>
      Events come from local content files, and none are left there. Practice
      earns XP as usual.
    </p>
  </div>
  <template v-else>
    <div v-if="event" class="cv-pair">
      <section>
        <header class="cv-h"><h2 class="cv-label">Tasks</h2></header>
        <EventLines :rows="taskLines(event)" />
      </section>
      <section>
        <header class="cv-h"><h2 class="cv-label">Rewards</h2></header>
        <ul class="lines">
          <li class="line">
            <span class="line__t"
              ><b>{{ extraXp(event) }}</b
              ><small
                >Every {{ MODE_NAMES[event.mode] }} session, until Sunday</small
              ></span
            >
            <span class="line__fig"
              ><em>+{{ event.xp_so_far.toLocaleString("en") }}</em
              ><small>XP so far</small></span
            >
          </li>
        </ul>
        <ul class="ach-grid ach-grid--one">
          <li
            class="ach"
            :class="event.earned !== null ? 'is-earned' : 'is-locked'"
          >
            <TierMark :tier="event.tier" />
            <div>
              <p class="ach__t">{{ event.title }}</p>
              <p class="ach__d">{{ event.text }}</p>
              <div class="ach__m">
                <span
                  class="tag"
                  :class="{ 'tag--accent': event.earned !== null }"
                  >{{ TIER_NAMES[event.tier] }}</span
                >
                <span v-if="event.earned !== null" class="muted">{{
                  earnedOn(event.earned)
                }}</span>
              </div>
              <ProgressMeter
                v-if="event.earned === null"
                :meter="mainMeter(event, 'Main task')"
              />
            </div>
          </li>
        </ul>
      </section>
    </div>
    <div class="cv-pair">
      <section>
        <header class="cv-h"><h2 class="cv-label">Coming up</h2></header>
        <ul v-if="board.upcoming.length > 0" class="lines">
          <li v-for="week in board.upcoming" :key="week.first" class="line">
            <span class="line__t"
              ><b>{{ week.title }}</b
              ><small>{{ weekDates(week) }}</small></span
            >
          </li>
        </ul>
        <p v-else class="cv-muted">No more events are planned.</p>
      </section>
      <section>
        <header class="cv-h"><h2 class="cv-label">Past events</h2></header>
        <EventLines v-if="past.length > 0" :rows="past" />
        <p v-else class="cv-muted">
          An event stays here after its week, with how far you got.
        </p>
      </section>
    </div>
  </template>
</template>
