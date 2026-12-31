<script setup lang="ts">
import {
  computed,
  nextTick,
  onBeforeUnmount,
  onMounted,
  useTemplateRef,
  watch,
} from "vue";
import AppShell from "../components/AppShell.vue";
import ErrorDetails from "../components/ErrorDetails.vue";
import ProgressMeter from "../components/ProgressMeter.vue";
import StreakFlame from "../components/StreakFlame.vue";
import SummaryFigures from "../components/SummaryFigures.vue";
import SummaryLead from "../components/SummaryLead.vue";
import TargetLines from "../components/TargetLines.vue";
import TierMark from "../components/TierMark.vue";
import {
  TIER_NAMES,
  goalMeters,
  questGoal,
  streakKept,
  xpRows,
} from "../progress/words";
import { mainMeter } from "../progress/events";
import { tipBasis, tipLine } from "../progress/tips";
import { useAppStore } from "../stores/app";
import { useBrainStore } from "../stores/brain";
import { useProgressStore } from "../stores/progress";
import { useReactionsStore } from "../stores/reactions";
import { useSessionStore } from "../stores/session";
import { useSettingsStore } from "../stores/settings";
import { summaryOpening } from "../typing/opening";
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
const settings = useSettingsStore();
const reactions = useReactionsStore();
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
const targets = computed(() =>
  hasTargets.value ? (brain.endedTargets ?? []) : [],
);

/** An unsaved session has no XP yet, and the store still holds the one before it. */
const xp = computed(() =>
  unsaved.value || progress.endedXp === null ? null : progress.endedXp,
);
const rows = computed(() => (xp.value ? xpRows(xp.value) : []));

/** Zen judges no press, so it has no errors to sort. */
const isZen = computed(() => session.endedSession?.plan.mode === "zen");
const details = computed(() =>
  xp.value === null || isZen.value ? null : progress.endedDetails,
);

/** The clean mode shows no challenges and no races, so their sessions open with the speed. */
const plays = computed(() => settings.settings.gamification);
/** The challenge and the race of this session, read with its XP. */
const play = computed(() => (xp.value === null ? null : progress.endedPlay));

/** The figures are here at once. What the session changed comes a moment later, from the projector. */
const waiting = computed(() => {
  const ended = session.endedSession;
  if (!ended || unsaved.value) {
    return false;
  }
  const counts = plays.value && (ended.plan.challenge || ended.plan.ghost);
  return (
    (hasTargets.value &&
      brain.endedTargets === null &&
      brain.endedState !== "error") ||
    (Boolean(counts) && xp.value === null && progress.endedState !== "error")
  );
});

const opening = computed(() =>
  content.value === null || session.summaryFailed
    ? null
    : summaryOpening({
        content: content.value,
        targets: targets.value,
        challenge: plays.value ? (play.value?.challenge ?? null) : null,
        race: plays.value ? (play.value?.race ?? null) : null,
        waiting: waiting.value,
      }),
);
const plainTitle = computed(() =>
  session.summaryFailed && unsaved.value
    ? "The session could not be saved yet"
    : "Session ended",
);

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
  const quest = shown.quests?.personal
    ? questGoal(shown.quests.personal)
    : null;
  if (quest) {
    meters.push(quest);
  }
  if (progress.event) {
    meters.push(mainMeter(progress.event));
  }
  return {
    meters,
    quest,
    streak: settings.settings.streaks
      ? { lit: shown.streak.today, ...streakKept(shown.streak, shown.goals) }
      : null,
  };
});

/** Comes with the XP, from the same pass. An unsaved session has neither. */
const tip = computed(() =>
  xp.value === null || progress.endedTip === null
    ? null
    : {
        line: tipLine(progress.endedTip),
        basis: tipBasis(progress.endedTip),
      },
);

/** What this session earned, by the mark on its row. */
const rewards = computed(() => {
  const earned: string[] = [];
  const quest = progress.overview?.quests?.personal;
  if (xp.value?.new_level) {
    earned.push("level");
  }
  if (xp.value?.earned.length) {
    earned.push("achievements");
  }
  if (goals.value && quest?.done && progress.arrived.includes(quest.id)) {
    earned.push("quest");
  }
  if (goals.value?.streak && progress.arrived.includes("day")) {
    earned.push("day");
  }
  return earned;
});
// The rows come one after another, as the statistics are read. Each sends its ripple once.
watch(
  rewards,
  async (now, before = []) => {
    if (!settings.settings.reward_animations) {
      return;
    }
    await nextTick();
    for (const reward of now.filter((id) => !before.includes(id))) {
      const row = document.querySelector(`[data-reward="${reward}"]`);
      if (row) {
        reactions.ripple(row);
      }
    }
  },
  { immediate: true },
);

const broken = computed(
  () =>
    session.summaryFailed ||
    session.playError !== null ||
    progress.endedState === "error",
);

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
  <AppShell :error="broken">
    <div class="cv">
      <div class="cv-hero">
        <SummaryLead :opening="opening" :title="plainTitle">
          <button
            ref="primary"
            type="button"
            class="btn btn--primary btn--big"
            :disabled="session.starting"
            @click="next"
          >
            {{ nextLabel }}
          </button>
          <button
            v-if="play?.ghost && !again"
            type="button"
            class="btn btn--big gam"
            :disabled="session.starting"
            @click="session.raceGhost(play.ghost)"
          >
            Race your ghost
          </button>
          <a
            v-if="again"
            class="link gam"
            href="#"
            @click.prevent="app.goProgress('challenges')"
            >All challenges</a
          >
          <a
            v-else-if="play?.ghost"
            class="link"
            href="#"
            @click.prevent="app.go('setup')"
            >Change setup</a
          >
          <button
            v-else
            type="button"
            class="btn btn--big"
            @click="app.go('setup')"
          >
            Change setup
          </button>
          <a class="link" href="#" @click.prevent="app.go('home')"
            >Back to home</a
          >
        </SummaryLead>

        <div class="cv-side">
          <p v-if="session.playError" class="state state--error" role="alert">
            {{ session.playError }}
          </p>
          <div
            v-if="xp?.new_level"
            class="levelup gam"
            role="status"
            data-reward="level"
          >
            <div class="lines">
              <div class="line">
                <span class="line__t">
                  <b
                    ><mark class="mark">Level {{ xp.new_level }}</mark></b
                  >
                  <small>Reached in this session</small>
                </span>
                <a
                  class="link"
                  href="#"
                  @click.prevent="app.goProgress('achievements')"
                  >See what opened</a
                >
              </div>
            </div>
          </div>

          <div v-if="session.summaryFailed" class="state state--error">
            <template v-if="unsaved">
              <p class="state__h">Your typing has not reached the disk yet</p>
              <p>
                Keymind keeps trying while it runs, so leave it open until the
                disk responds.
              </p>
            </template>
            <template v-else>
              <p class="state__h">The summary could not be read</p>
              <p>
                Your typing is safe in the journal. Later sessions are not
                affected.
              </p>
            </template>
          </div>
          <div
            v-else-if="opening === null || content === null"
            class="sk"
            aria-busy="true"
          >
            <span class="visually-hidden">Loading</span>
            <i style="--w: 92%" />
            <i style="--w: 74%" />
            <i style="--w: 84%" />
          </div>
          <template v-else>
            <SummaryFigures :figures="opening.figures" :note="content.note">
              <div v-if="reading" class="cv-extra">
                <ProgressMeter
                  :meter="{
                    label: 'Read so far',
                    value: reading.value,
                    max: 100,
                    text: reading.text,
                    done: reading.finished,
                  }"
                />
              </div>
            </SummaryFigures>
            <section v-if="hasTargets">
              <header class="cv-h"><h2 class="cv-label">Targets</h2></header>
              <div
                v-if="brain.endedState === 'error'"
                class="state state--error"
              >
                <p class="state__h">The targets could not be read</p>
                <p>
                  Your typing is saved. They show up in this session's saved
                  summary once the statistics can be read.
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
              <div v-else-if="targets.length === 0" class="state state--empty">
                <p class="state__h">No targets in this session</p>
                <p>Sessions from before targets were recorded have none.</p>
              </div>
              <TargetLines
                v-else
                :targets="targets"
                :code="content.symbol !== undefined"
              />
            </section>
            <section v-if="xp && xp.earned.length > 0" class="gam">
              <header class="cv-h">
                <h2 class="cv-label">Achievements</h2>
                <a
                  class="link"
                  href="#"
                  @click.prevent="app.goProgress('achievements')"
                  >All achievements</a
                >
              </header>
              <ul class="ach-grid" data-reward="achievements">
                <li
                  v-for="item in xp.earned"
                  :key="item.id"
                  class="ach is-earned"
                >
                  <TierMark :tier="item.tier" />
                  <div>
                    <p class="ach__t">{{ item.title }}</p>
                    <div class="ach__m">
                      <span class="tag tag--accent">{{
                        TIER_NAMES[item.tier]
                      }}</span>
                    </div>
                  </div>
                </li>
              </ul>
            </section>
          </template>
        </div>
      </div>

      <!-- An unsaved session has nothing to count yet. Without XP and errors, Zen in the clean mode has
           no band at all. -->
      <div
        v-if="opening !== null && !unsaved"
        class="cv-band cv-trio"
        :class="{ gam: isZen }"
      >
        <section class="gam">
          <header class="cv-h"><h2 class="cv-label">XP</h2></header>
          <p v-if="xp !== null && rows.length === 0" class="cv-muted">
            Too short for XP. It starts at ten seconds of practice.
          </p>
          <div v-else-if="xp !== null">
            <p class="cv-num">
              {{ xp.xp.toLocaleString("en") }}<small>XP</small>
            </p>
            <table class="tbl">
              <tbody>
                <tr v-for="row in rows" :key="row.label">
                  <td>{{ row.label }}</td>
                  <td class="n">{{ row.value }}</td>
                </tr>
              </tbody>
            </table>
          </div>
          <div
            v-else-if="progress.endedState === 'error'"
            class="state state--error"
          >
            <p class="state__h">The XP could not be read</p>
            <p>
              Your typing is saved, so nothing is lost. The XP counts once the
              statistics can be read.
            </p>
          </div>
          <div v-else class="sk" aria-busy="true">
            <span class="visually-hidden">Loading</span>
            <i style="--w: 84%" />
            <i style="--w: 62%" />
          </div>
        </section>
        <ErrorDetails v-if="details" :details="details" />
        <section v-if="goals" class="gam">
          <header class="cv-h"><h2 class="cv-label">Goals</h2></header>
          <div class="stack">
            <ProgressMeter
              v-for="meter in goals.meters"
              :key="meter.label"
              :meter="meter"
              :data-reward="meter === goals.quest ? 'quest' : undefined"
            />
            <p v-if="goals.streak" class="streak-row" data-reward="day">
              <StreakFlame :lit="goals.streak.lit" />
              <span
                ><b>{{ goals.streak.head }}</b> {{ goals.streak.text }}</span
              >
            </p>
          </div>
        </section>
      </div>

      <section v-if="tip" class="cv-band">
        <header class="cv-h">
          <h2 class="cv-title">Tip</h2>
          <a class="link" href="#" @click.prevent="app.goSettings('tips')"
            >Tips settings</a
          >
        </header>
        <p>
          {{ tip.line.text
          }}<template v-if="tip.line.typed"
            ><!-- The space is written out: the template drops it. -->
            {{ " "
            }}<span class="code-char">{{ tip.line.typed }}</span></template
          >{{ tip.line.rest }}
        </p>
        <p class="cv-muted">{{ tip.basis }}</p>
      </section>
    </div>
  </AppShell>
</template>
