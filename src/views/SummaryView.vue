<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, useTemplateRef } from "vue";
import AppShell from "../components/AppShell.vue";
import ErrorDetails from "../components/ErrorDetails.vue";
import ProgressMeter from "../components/ProgressMeter.vue";
import SummaryFigures from "../components/SummaryFigures.vue";
import TierMark from "../components/TierMark.vue";
import TargetsTable from "../components/TargetsTable.vue";
import { targetHeading } from "../brain/view";
import { challengeLines, raceLine } from "../progress/challenges";
import { TIER_NAMES, goalMeters, questMeter, xpRows } from "../progress/words";
import { useAppStore } from "../stores/app";
import { useBrainStore } from "../stores/brain";
import { useProgressStore } from "../stores/progress";
import { useSessionStore } from "../stores/session";
import { challengeAgain } from "../typing/plan";
import { readingProgress, summaryContent } from "../typing/summary";

/** The press that ended a session may still be held, and must not start the next one. */
const FOCUS_DELAY_MS = 400;
/**
 * A timed session ends in the middle of a word, so the next few presses are still typing. For
 * this long Space and Enter do nothing, even on a button that Tab reached.
 */
const TIMED_GUARD_MS = 1000;

const app = useAppStore();
const session = useSessionStore();
const brain = useBrainStore();
const progress = useProgressStore();
const primary = useTemplateRef<HTMLButtonElement>("primary");

const content = computed(() => {
  const ended = session.endedSession;
  return ended && session.summary
    ? summaryContent(ended.plan, session.summary, ended.cursor)
    : null;
});

const reading = computed(() => {
  const ended = session.endedSession;
  return ended ? readingProgress(ended.plan, ended.cursor) : null;
});

const again = computed(() =>
  session.endedSession ? challengeAgain(session.endedSession.plan) : null,
);

const nextLabel = computed(() => {
  if (again.value) {
    return "Try again";
  }
  if (reading.value === null) {
    return "Next session";
  }
  return reading.value.finished ? "Start again" : "Continue reading";
});

const unsaved = computed(() => session.endedSession?.saved === false);

/** Adaptive and Symbols sessions show what they did to their targets. */
const hasTargets = computed(() => {
  const kind = session.endedSession?.plan.source.kind;
  return (kind === "adaptive" || kind === "symbols") && !unsaved.value;
});
const gramHeading = computed(() =>
  hasTargets.value && brain.endedTargets
    ? targetHeading(brain.endedTargets)
    : null,
);

/** An unsaved session has no XP yet, and the store still holds the one before it. */
const xp = computed(() =>
  unsaved.value || progress.endedXp === null ? null : progress.endedXp,
);
const rows = computed(() => (xp.value ? xpRows(xp.value) : []));

/** Zen judges no press, so it has no errors to sort. */
const details = computed(() =>
  xp.value === null || session.endedSession?.plan.mode === "zen"
    ? null
    : progress.endedDetails,
);

/** The challenge and the race of this session, read with its XP. */
const play = computed(() => (xp.value === null ? null : progress.endedPlay));
const challenge = computed(() => {
  const shown = play.value?.challenge;
  return shown ? { title: shown.title, lines: challengeLines(shown) } : null;
});
const race = computed(() => {
  const shown = play.value?.race;
  return shown ? { won: shown.won, line: raceLine(shown) } : null;
});

function next(): void {
  if (again.value) {
    void session.startChallenge(again.value);
  } else {
    void session.start();
  }
}

/** Shown once the session's XP is in, so the goals already count this session. */
const goals = computed(() => {
  const shown = progress.overview;
  if (xp.value === null || shown === null) {
    return null;
  }
  const meters = [goalMeters(shown.goals).today, goalMeters(shown.goals).week];
  const personal = shown.quests?.personal;
  if (personal) {
    meters.push({
      ...questMeter(personal),
      label: `Quest: bring ${personal.gram ?? ""} under ${personal.target_ms ?? ""} ms`,
    });
  }
  return meters;
});

const timed = session.endedSession?.plan.seconds !== undefined;
const guardMs = timed ? TIMED_GUARD_MS : FOCUS_DELAY_MS;
const guardUntil = performance.now() + guardMs;

function swallowEarlyKeys(event: KeyboardEvent): void {
  if (
    (event.code === "Space" || event.key === "Enter") &&
    event.timeStamp < guardUntil
  ) {
    event.preventDefault();
    event.stopPropagation();
  }
}

const focusTimer = setTimeout(() => primary.value?.focus(), guardMs);
onMounted(() => {
  // Keeps the keys away from whatever had the focus before.
  (document.activeElement as HTMLElement | null)?.blur?.();
  window.addEventListener("keydown", swallowEarlyKeys, true);
});
onBeforeUnmount(() => {
  clearTimeout(focusTimer);
  window.removeEventListener("keydown", swallowEarlyKeys, true);
});
</script>

<template>
  <AppShell>
    <div v-if="xp?.new_level" class="levelup gam" role="status">
      <b>Level {{ xp.new_level }}</b>
      <button
        type="button"
        class="btn btn--sm"
        @click="app.goProgress('achievements')"
      >
        See what opened
      </button>
    </div>
    <div class="page-head page-head--stack">
      <h1 v-if="gramHeading && content && !session.summaryFailed">
        {{ gramHeading.lead }}<span class="gram">{{ gramHeading.gram }}</span
        >{{ gramHeading.tail }}
      </h1>
      <h1 v-else>
        {{
          session.summaryFailed
            ? unsaved
              ? "The session could not be saved yet"
              : "Session ended"
            : (content?.heading ?? "Session ended")
        }}
      </h1>
      <p v-if="content">{{ content.sub }}</p>
    </div>

    <div v-if="session.summaryFailed" class="state state--error">
      <template v-if="unsaved">
        <p class="state__h">Your typing has not reached the disk yet</p>
        <p>
          Keymind keeps trying while it runs, so leave it open until the disk
          responds.
        </p>
      </template>
      <template v-else>
        <p class="state__h">The summary could not be read</p>
        <p>
          Your typing is safe in the journal. Later sessions are not affected.
        </p>
      </template>
    </div>
    <div v-else-if="content === null" class="sk" aria-busy="true">
      <span class="visually-hidden">Loading</span>
      <i style="--w: 92%" />
      <i style="--w: 74%" />
      <i style="--w: 84%" />
    </div>
    <template v-else>
      <SummaryFigures :content="content" />
      <section v-if="!unsaved" class="sec gam">
        <header class="sec__h"><h2>XP</h2></header>
        <div v-if="progress.endedState === 'error'" class="state state--error">
          <p class="state__h">The XP could not be read</p>
          <p>
            Your typing is saved, so nothing is lost. The XP counts once the
            statistics can be read.
          </p>
        </div>
        <div v-else-if="xp === null" class="sk" aria-busy="true">
          <span class="visually-hidden">Loading</span>
          <i style="--w: 84%" />
          <i style="--w: 62%" />
        </div>
        <table v-else class="tbl">
          <tbody>
            <tr v-for="row in rows" :key="row.label">
              <td>
                <b v-if="row.total">{{ row.label }}</b
                ><template v-else>{{ row.label }}</template>
              </td>
              <td class="n">
                <b v-if="row.total">{{ row.value }}</b
                ><template v-else>{{ row.value }}</template>
              </td>
            </tr>
          </tbody>
        </table>
      </section>
      <ErrorDetails v-if="details" :details="details" />
      <section v-if="challenge" class="sec gam">
        <header class="sec__h">
          <h2>{{ challenge.title ?? "Challenge" }}</h2>
          <a class="link" href="#" @click.prevent="app.goProgress('challenges')"
            >All challenges</a
          >
        </header>
        <div v-if="challenge.lines" class="row">
          <b>{{ challenge.lines.result }}</b>
          <span
            :class="challenge.lines.newBest ? 'tag tag--accent' : 'muted'"
            >{{ challenge.lines.best }}</span
          >
        </div>
        <p v-else class="muted">
          Left before the end, so this run has no result.
        </p>
      </section>
      <section v-if="race" class="sec gam">
        <header class="sec__h"><h2>Ghost race</h2></header>
        <p v-if="race.line">
          <b>{{ race.line }}</b>
        </p>
        <p v-else class="muted">
          Left before the end, so the race has no result.
        </p>
      </section>
      <section v-if="goals" class="sec gam">
        <header class="sec__h"><h2>Goals</h2></header>
        <div class="stack" style="gap: var(--space-sm)">
          <ProgressMeter
            v-for="meter in goals"
            :key="meter.label"
            :meter="meter"
          />
        </div>
      </section>
      <section v-if="xp && xp.earned.length > 0" class="sec gam">
        <header class="sec__h">
          <h2>Achievements</h2>
          <a
            class="link"
            href="#"
            @click.prevent="app.goProgress('achievements')"
            >All achievements</a
          >
        </header>
        <ul class="ach-grid">
          <li v-for="item in xp.earned" :key="item.id" class="ach is-earned">
            <TierMark :tier="item.tier" />
            <div>
              <p class="ach__t">{{ item.title }}</p>
              <div class="ach__m">
                <span class="tag tag--accent">{{ TIER_NAMES[item.tier] }}</span>
              </div>
            </div>
          </li>
        </ul>
      </section>
      <section v-if="hasTargets" class="sec">
        <header class="sec__h"><h2>Targets</h2></header>
        <div v-if="brain.endedState === 'error'" class="state state--error">
          <p class="state__h">The targets could not be read</p>
          <p>
            Your typing is saved. They show up in this session's saved summary
            once the statistics can be read.
          </p>
        </div>
        <div
          v-else-if="brain.endedTargets === null"
          class="sk"
          aria-busy="true"
        >
          <span class="visually-hidden">Loading</span>
          <i style="--w: 92%" />
          <i style="--w: 74%" />
        </div>
        <div
          v-else-if="brain.endedTargets.length === 0"
          class="state state--empty"
        >
          <p class="state__h">No targets in this session</p>
          <p>Sessions from before targets were recorded have none.</p>
        </div>
        <TargetsTable v-else :targets="brain.endedTargets" />
      </section>
      <div v-if="reading" class="result__extra">
        <div class="meter">
          <div class="meter__head">
            <span>Read so far</span>
            <b>{{ reading.text }}</b>
          </div>
          <div
            class="meter__bar"
            role="progressbar"
            aria-label="Read so far"
            aria-valuemin="0"
            aria-valuemax="100"
            :aria-valuenow="reading.value"
          >
            <i :style="{ '--v': reading.value / 100 }" />
          </div>
        </div>
      </div>
    </template>

    <p v-if="session.playError" class="state state--error" role="alert">
      {{ session.playError }}
    </p>
    <div class="row">
      <button
        ref="primary"
        type="button"
        class="btn btn--primary"
        :disabled="session.starting"
        @click="next"
      >
        {{ nextLabel }}
      </button>
      <button
        v-if="play?.ghost && !again"
        type="button"
        class="btn gam"
        :disabled="session.starting"
        @click="session.raceGhost(play.ghost)"
      >
        Race your ghost
      </button>
      <button type="button" class="btn" @click="app.go('setup')">
        Change setup
      </button>
      <button type="button" class="btn btn--quiet" @click="app.go('home')">
        Back to home
      </button>
    </div>
  </AppShell>
</template>
