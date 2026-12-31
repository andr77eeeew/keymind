<script setup lang="ts">
import { computed, onMounted, ref, useTemplateRef } from "vue";
import AppShell from "../components/AppShell.vue";
import FigureSlot from "../components/FigureSlot.vue";
import ProgressMeter from "../components/ProgressMeter.vue";
import QuestLines from "../components/QuestLines.vue";
import SegControl from "../components/SegControl.vue";
import SessionLines from "../components/SessionLines.vue";
import SprayKeys from "../components/SprayKeys.vue";
import StreakFlame from "../components/StreakFlame.vue";
import { useModePreview } from "../components/modePreview";
import { isPair, nextLead } from "../brain/view";
import { extraXp, homeEvent, mainMeter } from "../progress/events";
import { goalMeters, streakLine } from "../progress/words";
import { METRICS, type Metric } from "../stats/heat";
import { FEW_SESSIONS } from "../stats/spray";
import { useAppStore } from "../stores/app";
import { useBrainStore } from "../stores/brain";
import { useProgressStore } from "../stores/progress";
import { useSessionStore } from "../stores/session";
import { useSettingsStore } from "../stores/settings";
import { useStatsStore } from "../stores/stats";
import type { Choice, Lead } from "../typing/remembered";

/** What fits beside the start with every other mode. Statistics has the longer list. */
const RECENT_ROWS = 2;
/** The Quests tab has the rest. */
const HOME_QUESTS = 3;

const app = useAppStore();
const session = useSessionStore();
const stats = useStatsStore();
const brain = useBrainStore();
const progress = useProgressStore();
const settings = useSettingsStore();
const { pointed, point } = useModePreview();
const primaryButton = useTemplateRef<HTMLButtonElement>("primary");

const primary = computed(() => session.home.primary);
const stuck = computed(() => primary.value.noRepeat);

/** The brain picks the next session, so Home says what it works on and why. */
const adaptive = computed(
  () => !stuck.value && primary.value.used.mode === "adaptive",
);
const focus = computed(
  () =>
    adaptive.value &&
    !session.firstSession &&
    brain.nextState === "ready" &&
    brain.next !== null,
);

const lead = computed<Lead>(() => {
  if (!adaptive.value) {
    return primary.value.lead;
  }
  return session.firstSession
    ? {
        title: "Adaptive words",
        body: "It measures each of your keys as you type. A short test can do it first.",
      }
    : nextLead(brain.nextState, brain.next);
});

const label = computed(() => {
  if (stuck.value) {
    return primary.value.name;
  }
  if (!adaptive.value) {
    return "Start where you left off";
  }
  if (session.firstSession) {
    return "Your first session";
  }
  return focus.value ? "Your next session works on" : "Your next session";
});

const whyLabel = computed(() => {
  if (!focus.value || brain.next === null) {
    return "Open the brain";
  }
  return isPair(brain.next) ? "Why this transition" : "Why this key";
});

const failed = computed(
  () => session.setupsState === "error" || session.libraryState === "error",
);
const loading = computed(
  () => session.setupsState === "loading" || session.libraryState === "loading",
);

const overview = computed(() => stats.homeData);
const statsLoading = computed(
  () => stats.homeState === "loading" || overview.value === null,
);
const noSessions = computed(() => overview.value?.recent.length === 0);
const sessionCount = computed(() =>
  (overview.value?.days ?? []).reduce((sum, day) => sum + day.sessions, 0),
);
/** The numbers still move a lot, so the paint is thinner and the note says it. */
const few = computed(() => sessionCount.value < FEW_SESSIONS);
const fewNote = computed(() => {
  const count = sessionCount.value;
  return few.value
    ? `Drawn from ${count} ${count === 1 ? "session" : "sessions"}, so it will shift as you type more.`
    : undefined;
});
const hasKeys = computed(
  () => stats.homeState !== "error" && !statsLoading.value && !noSessions.value,
);
const keyMetric = ref<Metric>("speed");
const recent = computed(() =>
  (overview.value?.recent ?? []).slice(0, RECENT_ROWS),
);

const shown = computed(() => progress.overview);
const level = computed(() => shown.value?.level ?? null);
const levelMeter = computed(() =>
  level.value
    ? {
        label: `XP to level ${level.value.level + 1}`,
        value: level.value.into,
        max: level.value.need,
        text: `${level.value.into.toLocaleString("en")} of ${level.value.need.toLocaleString("en")}`,
        done: false,
      }
    : null,
);
const goals = computed(() =>
  shown.value ? goalMeters(shown.value.goals) : null,
);
/** The personal quest first, then the unfinished ones. */
const homeQuests = computed(() => {
  const board = shown.value?.quests;
  if (!board) {
    return [];
  }
  const rest = [...board.daily, ...board.weekly].sort(
    (a, b) => Number(a.done) - Number(b.done),
  );
  return [...(board.personal ? [board.personal] : []), ...rest].slice(
    0,
    HOME_QUESTS,
  );
});

/** The event of this week, or the next one. It waits for its data in silence: quests stand beside it. */
const weekEvent = computed(() => progress.event);
const eventBand = computed(() =>
  progress.eventsOn && progress.eventsState !== "error"
    ? homeEvent(progress.events?.board ?? null)
    : null,
);
const eventBroken = computed(
  () =>
    progress.eventsOn &&
    progress.eventsState !== "error" &&
    Boolean(progress.events?.error),
);

function rowText(row: Choice): string {
  if (row.noRepeat) {
    return row.noRepeat.rowText;
  }
  return row.used.mode === weekEvent.value?.mode
    ? `${row.line}. ${extraXp(weekEvent.value)} this week`
    : row.line;
}

/** Adaptive and Zen have nothing to change, and a row that cannot repeat opens its setup itself. */
function changeable(row: Choice): boolean {
  return !row.noRepeat && !["adaptive", "zen"].includes(row.used.mode);
}

function takeTest(): void {
  if (!session.starting) {
    void session.startTest();
  }
}

onMounted(() => {
  progress.showOverview();
  progress.showEvents();
  // Enter starts. The button is the same element in every state, so the focus survives the data.
  primaryButton.value?.focus();
  void session.refreshImports();
  void session.refreshFolders();
  stats.showHome();
  brain.showNext();
});
</script>

<template>
  <AppShell
    :mode="pointed"
    :error="session.testFailed || failed || stats.homeState === 'error'"
  >
    <div class="cv">
      <div class="cv-hero">
        <div class="cv-lead">
          <FigureSlot align="end" />
          <p class="cv-label">{{ label }}</p>
          <h1>
            <span v-if="lead.big" class="huge">{{ lead.big }}</span>
            <span
              v-if="lead.title"
              class="cv-display clamp-2"
              :title="lead.title"
              >{{ lead.title }}</span
            >
            <span v-if="lead.headline" class="cv-headline">{{
              lead.headline
            }}</span>
          </h1>
          <p v-if="lead.body" class="cv-body">
            {{ lead.body
            }}<template v-if="lead.marked"
              >{{ " " }}<mark class="mark">{{ lead.marked }}</mark
              >{{ lead.after }}</template
            >
          </p>
          <div class="cv-actions">
            <button
              ref="primary"
              type="button"
              class="btn btn--primary btn--big"
              :disabled="session.starting"
              @click="session.startChoice(primary)"
            >
              {{ stuck ? stuck.primary : "Start session" }}
            </button>
            <a
              v-if="adaptive && session.firstSession"
              class="link"
              href="#"
              @click.prevent="takeTest"
              >Take the starting test</a
            >
            <a
              v-else-if="adaptive"
              class="link"
              href="#"
              @click.prevent="app.go('brain')"
              >{{ whyLabel }}</a
            >
            <a
              v-else-if="!stuck && primary.used.mode !== 'zen'"
              class="link"
              href="#"
              @click.prevent="session.openSetup(primary.used)"
              >Change setup</a
            >
          </div>
          <p class="cv-muted">
            {{ stuck ? "Enter opens it." : "Enter starts it."
            }}<template
              v-if="weekEvent && !stuck && primary.used.mode === weekEvent.mode"
            >
              {{ extraXp(weekEvent) }} until Sunday.</template
            >
          </p>
        </div>

        <div class="cv-side">
          <div v-if="session.testFailed" class="state state--error">
            <p class="state__h">The starting test could not be prepared</p>
            <p>
              Nothing was started. Try again, or begin with a session: every one
              measures your keys.
            </p>
          </div>
          <div v-if="failed" class="state state--error">
            <p class="state__h">Your last setup could not be read</p>
            <p>
              The default setup is in place. Your journal is safe, and nothing
              else changes.
            </p>
          </div>

          <section>
            <header class="cv-h">
              <h2 class="cv-label">Other sessions</h2>
              <a
                class="link"
                href="#"
                @click.prevent="session.openSetup(primary.used)"
                >All modes</a
              >
            </header>
            <div v-if="loading" class="sk" aria-busy="true">
              <span class="visually-hidden">Loading</span>
              <i style="--w: 92%" />
              <i style="--w: 74%" />
              <i style="--w: 84%" />
            </div>
            <ul v-else class="lines lines--close">
              <li
                v-for="row in session.home.others"
                :key="row.used.mode"
                class="line"
                @pointerenter="point(row.used.mode)"
                @pointerleave="point(null)"
                @focusin="point(row.used.mode)"
                @focusout="point(null)"
              >
                <span class="line__t">
                  <b>{{ row.name }}</b>
                  <small class="clamp-2" :title="rowText(row)">{{
                    rowText(row)
                  }}</small>
                </span>
                <span class="line__a">
                  <a
                    v-if="changeable(row)"
                    class="link"
                    href="#"
                    :aria-label="`Change the ${row.name} setup`"
                    @click.prevent="session.openSetup(row.used)"
                    >Change</a
                  >
                  <button
                    type="button"
                    class="line__go"
                    :disabled="session.starting"
                    :aria-label="
                      row.noRepeat
                        ? `${row.noRepeat.rowAction} for ${row.name}`
                        : `Start ${row.name}`
                    "
                    @click="session.startChoice(row)"
                  >
                    {{ row.noRepeat ? row.noRepeat.rowAction : "Start" }}
                  </button>
                </span>
              </li>
            </ul>
          </section>

          <section>
            <header class="cv-h">
              <h2 class="cv-label">Recent sessions</h2>
              <a class="link" href="#" @click.prevent="app.go('statistics')"
                >Statistics</a
              >
            </header>
            <div v-if="stats.homeState === 'error'" class="state state--error">
              <p class="state__h">Sessions could not be loaded</p>
              <p>Your journal is safe. Rebuild the statistics from it.</p>
              <div class="state__a">
                <button
                  type="button"
                  class="btn"
                  :disabled="stats.rebuilding"
                  @click="stats.rebuild()"
                >
                  Rebuild from the journal
                </button>
              </div>
            </div>
            <div v-else-if="statsLoading" class="sk" aria-busy="true">
              <span class="visually-hidden">Loading</span>
              <i style="--w: 92%" />
              <i style="--w: 74%" />
              <i style="--w: 84%" />
            </div>
            <div v-else-if="noSessions" class="state state--empty">
              <p class="state__h">No sessions yet</p>
              <p>Your first session shows up here.</p>
            </div>
            <SessionLines v-else :rows="recent" from="home" />
          </section>
        </div>
      </div>

      <section class="cv-band">
        <header class="cv-h">
          <h2 class="cv-title">Your keys</h2>
          <SegControl
            v-if="hasKeys"
            v-model="keyMetric"
            label="Measure"
            :options="METRICS"
          />
        </header>
        <div v-if="stats.homeState === 'error'" class="state state--error">
          <p class="state__h">The statistics could not be read</p>
          <p>
            Your journal is safe. Rebuild the statistics from it and your keys
            come back.
          </p>
        </div>
        <div v-else-if="statsLoading" class="sk" aria-busy="true">
          <span class="visually-hidden">Loading</span>
          <i style="--w: 100%; height: 190px" />
        </div>
        <div v-else-if="noSessions" class="state state--empty">
          <p class="state__h">No keys measured yet</p>
          <p>A one-minute test measures the first ones.</p>
          <div class="state__a">
            <button
              type="button"
              class="btn"
              :disabled="session.starting"
              @click="session.startTest()"
            >
              Take the starting test
            </button>
          </div>
        </div>
        <SprayKeys
          v-else
          :keys="overview?.keys ?? []"
          :metric="keyMetric"
          :few="few"
          :note="fewNote"
        />
      </section>

      <div v-if="progress.overviewState === 'error'" class="cv-band gam">
        <div class="state state--error">
          <p class="state__h">Progress could not be read</p>
          <p>Your journal is safe, and practice still counts.</p>
        </div>
      </div>
      <div v-else-if="shown === null" class="cv-band gam" aria-busy="true">
        <div class="sk">
          <span class="visually-hidden">Loading</span>
          <i style="--w: 92%" />
          <i style="--w: 74%" />
          <i style="--w: 84%" />
        </div>
      </div>
      <template v-else>
        <section
          class="cv-band cv-trio gam"
          aria-label="Level, streak and goals"
        >
          <div>
            <header class="cv-h">
              <h2 class="cv-label">Level</h2>
              <a
                class="link"
                href="#"
                @click.prevent="app.goProgress('achievements')"
                >Achievements</a
              >
            </header>
            <p class="cv-num">{{ level?.level }}</p>
            <ProgressMeter v-if="levelMeter" :meter="levelMeter" />
          </div>
          <div v-if="settings.settings.streaks">
            <header class="cv-h"><h2 class="cv-label">Streak</h2></header>
            <p class="cv-num">
              <StreakFlame :lit="shown.streak.today" />{{
                shown.streak.days.toLocaleString("en")
              }}<small>{{ shown.streak.days === 1 ? "day" : "days" }}</small>
            </p>
            <p class="cv-muted">
              {{ streakLine(shown.streak, settings.settings.streak_freeze) }}
            </p>
          </div>
          <div v-if="goals">
            <header class="cv-h">
              <h2 class="cv-label">Goals</h2>
              <a class="link" href="#" @click.prevent="app.goSettings('goals')"
                >Edit</a
              >
            </header>
            <div class="stack">
              <ProgressMeter :meter="goals.today" />
              <ProgressMeter :meter="goals.week" />
            </div>
          </div>
        </section>

        <div
          class="cv-band gam"
          :class="{ 'cv-pair': eventBand || eventBroken }"
        >
          <section>
            <header class="cv-h">
              <h2 class="cv-title">Quests</h2>
              <a class="link" href="#" @click.prevent="app.goProgress('quests')"
                >All quests</a
              >
            </header>
            <div v-if="shown.quests_error" class="state state--error">
              <p class="state__h">Quests could not be loaded</p>
              <p>A rule file has an error. Practice still counts.</p>
            </div>
            <div v-else-if="homeQuests.length === 0" class="state state--empty">
              <p class="state__h">No quests right now</p>
              <p>New daily quests appear tomorrow.</p>
            </div>
            <QuestLines v-else :quests="homeQuests" where="home" />
          </section>
          <section v-if="eventBroken">
            <header class="cv-h"><h2 class="cv-title">Event</h2></header>
            <div class="state state--error">
              <p class="state__h">The event could not be read</p>
              <p>Its content file has an error. Practice still counts.</p>
            </div>
          </section>
          <section v-else-if="eventBand">
            <header class="cv-h">
              <h2 class="cv-title">{{ eventBand.title }}</h2>
              <a
                class="link"
                href="#"
                @click.prevent="app.goProgress('events')"
                >{{ weekEvent ? "Open event" : "All events" }}</a
              >
            </header>
            <div class="stack">
              <p class="cv-body">{{ eventBand.text }}</p>
              <ProgressMeter v-if="weekEvent" :meter="mainMeter(weekEvent)" />
            </div>
          </section>
        </div>
      </template>
    </div>
  </AppShell>
</template>
