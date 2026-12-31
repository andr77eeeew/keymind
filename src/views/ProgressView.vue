<script setup lang="ts">
import { computed, onMounted, ref, watch } from "vue";
import AchievementList from "../components/AchievementList.vue";
import AppShell from "../components/AppShell.vue";
import EventsTab from "../components/EventsTab.vue";
import FigureSlot from "../components/FigureSlot.vue";
import ProgressMeter from "../components/ProgressMeter.vue";
import QuestLines from "../components/QuestLines.vue";
import SegControl from "../components/SegControl.vue";
import StreakFlame from "../components/StreakFlame.vue";
import TierMark from "../components/TierMark.vue";
import { ghostRow, resultFigure } from "../progress/challenges";
import { eventLead } from "../progress/events";
import {
  TIER_NAMES,
  achievementGroups,
  goalMeters,
  levelHead,
  streakDays,
  streakLine,
  streakMeter,
} from "../progress/words";
import { useAppStore, type ProgressTab } from "../stores/app";
import { useProgressStore } from "../stores/progress";
import { useSessionStore } from "../stores/session";
import { useSettingsStore } from "../stores/settings";
import type { Tier } from "../typing/api";
import { MODE_NAMES } from "../typing/remembered";

const app = useAppStore();
const progress = useProgressStore();
const session = useSessionStore();
const settings = useSettingsStore();

const ALL_TABS: readonly { tab: ProgressTab; label: string }[] = [
  { tab: "achievements", label: "Achievements" },
  { tab: "quests", label: "Quests" },
  { tab: "events", label: "Events" },
  { tab: "challenges", label: "Challenges" },
];
const tabs = computed(() =>
  ALL_TABS.filter(({ tab }) => tab !== "events" || progress.eventsOn),
);
const TIERS: readonly Tier[] = [1, 2, 3, 4];

const overview = computed(() => progress.overview);
const levelLabel = computed(() => {
  const level = overview.value?.level ?? progress.level;
  return level ? levelHead(level) : "";
});
/** The big idea of the Quests tab. Without streaks the tab opens with its name. */
const streak = computed(() =>
  settings.settings.streaks && progress.overviewState !== "error"
    ? (overview.value?.streak ?? null)
    : null,
);
const untilToday = computed(() =>
  streak.value && overview.value
    ? streakMeter(streak.value, overview.value.goals)
    : null,
);

type Show = "all" | "earned" | "progress";
const show = ref<Show>("all");
const showOptions = [
  { value: "all", label: "All" },
  { value: "earned", label: "Earned" },
  { value: "progress", label: "In progress" },
] as const;
/** The open tab could not be read, or a challenge on it could not start. */
const broken = computed(() => {
  switch (app.progressTab) {
    case "achievements":
      return progress.achievementsState === "error" || ruleError.value !== null;
    case "challenges":
      return (
        progress.challengesState === "error" ||
        Boolean(progress.challengeList?.error) ||
        session.playError !== null
      );
    case "events":
      return (
        progress.eventsState === "error" || Boolean(progress.events?.error)
      );
    default:
      return (
        progress.overviewState === "error" ||
        Boolean(overview.value?.quests_error)
      );
  }
});
const groups = computed(() => {
  const board = progress.achievements?.board;
  return board ? achievementGroups(board.items) : null;
});
/** Every achievement earned, those of events too. */
const earnedCount = computed(() =>
  progress.achievementsState === "error"
    ? 0
    : (groups.value?.earned.length ?? 0),
);
/** The opening counts those that are always there to earn, so "14 of 40" never passes 40. */
const fromEvents = computed(() => groups.value?.fromEvents ?? 0);
const weekEvent = computed(() => progress.event);
const eventsLead = computed(() =>
  eventLead(
    progress.eventsState === "error" ? null : (progress.events?.board ?? null),
  ),
);
const ruleError = computed(() => progress.achievements?.error ?? null);
const board = computed(() => overview.value?.quests ?? null);
const noQuests = computed(
  () =>
    board.value !== null &&
    board.value.daily.length === 0 &&
    board.value.weekly.length === 0 &&
    board.value.personal === null,
);
const goals = computed(() =>
  overview.value ? goalMeters(overview.value.goals) : null,
);

const challengeList = computed(() => progress.challengeList);
const challengeRows = computed(() =>
  (challengeList.value?.board ?? []).map((item) => ({
    item,
    best: resultFigure(item.unit, item.best),
  })),
);
const ghosts = computed(() =>
  (challengeList.value?.ghosts ?? []).map((item) => ghostRow(item)),
);

function open(tab: ProgressTab): void {
  app.progressTab = tab;
}

function read(tab: ProgressTab): void {
  progress.showLevel();
  if (tab === "achievements") {
    progress.showAchievements();
  } else if (tab === "challenges") {
    progress.showChallenges();
  } else if (tab === "events") {
    progress.showEvents();
  } else {
    progress.showOverview();
  }
}

onMounted(() => {
  // Events may have been turned off since the tab was open.
  if (app.progressTab === "events" && !progress.eventsOn) {
    app.progressTab = "achievements";
  }
  read(app.progressTab);
});
watch(
  () => app.progressTab,
  (tab) => {
    // Like a new screen, a tab opens at its top.
    window.scrollTo(0, 0);
    read(tab);
  },
);
</script>

<template>
  <AppShell :error="broken" :mode="weekEvent?.mode">
    <div class="cv">
      <div class="cv-open">
        <nav class="tabs" aria-label="Progress">
          <a
            v-for="item in tabs"
            :key="item.tab"
            class="tab"
            href="#"
            :aria-current="app.progressTab === item.tab ? 'page' : undefined"
            @click.prevent="open(item.tab)"
            >{{ item.label }}</a
          >
        </nav>
        <header class="cv-head">
          <div v-if="app.progressTab === 'achievements'" class="cv-lead">
            <p v-if="levelLabel" class="cv-label">{{ levelLabel }}</p>
            <h1 v-if="earnedCount > 0 && groups">
              <span class="huge">{{ groups.count }}</span>
              <span class="cv-headline"
                >of {{ groups.total }} achievements earned</span
              >
            </h1>
            <h1 v-else><span class="cv-display">Achievements</span></h1>
            <p v-if="earnedCount > 0 && fromEvents > 0" class="cv-body">
              And {{ fromEvents }} more from
              {{ fromEvents === 1 ? "an event" : "events" }}.
            </p>
          </div>
          <div v-else-if="app.progressTab === 'events'" class="cv-lead">
            <p class="cv-label">{{ eventsLead.label }}</p>
            <h1>
              <span class="cv-display">{{ eventsLead.title }}</span>
            </h1>
            <p v-if="eventsLead.body" class="cv-body">{{ eventsLead.body }}</p>
            <div v-if="weekEvent" class="cv-actions">
              <button
                type="button"
                class="btn btn--primary btn--big"
                :disabled="session.starting"
                @click="session.startEvent(weekEvent)"
              >
                Start a {{ MODE_NAMES[weekEvent.mode] }} session
              </button>
            </div>
          </div>
          <div v-else-if="app.progressTab === 'challenges'" class="cv-lead">
            <h1><span class="cv-display">Challenges</span></h1>
            <p class="cv-headline">Special rules, on purpose</p>
          </div>
          <div v-else-if="streak" class="cv-lead">
            <p class="cv-label">Streak</p>
            <h1>
              <span class="huge"
                >{{ streak.days.toLocaleString("en")
                }}<StreakFlame :lit="streak.today"
              /></span>
              <span class="cv-headline">{{ streakDays(streak) }}</span>
            </h1>
            <p class="cv-body">
              {{ streakLine(streak, settings.settings.streak_freeze) }}
            </p>
            <div v-if="untilToday" class="cv-extra streak-left">
              <ProgressMeter :meter="untilToday" />
            </div>
          </div>
          <div v-else class="cv-lead">
            <p v-if="levelLabel" class="cv-label">{{ levelLabel }}</p>
            <h1><span class="cv-display">Quests</span></h1>
          </div>
          <FigureSlot align="end" />
        </header>
      </div>

      <template v-if="app.progressTab === 'achievements'">
        <div
          v-if="progress.achievementsState === 'error'"
          class="state state--error"
        >
          <p class="state__h">Achievements could not be loaded</p>
          <p>
            The statistics could not be read. Your journal is safe, and nothing
            was granted or lost.
          </p>
          <div class="state__a">
            <button type="button" class="btn" @click="app.goSettings('data')">
              Open data settings
            </button>
          </div>
        </div>
        <div v-else-if="ruleError" class="state state--error">
          <p class="state__h">Achievements could not be loaded</p>
          <p>A rule file has an error, so nothing was granted or lost.</p>
          <div class="state__a">
            <button type="button" class="btn" @click="app.goSettings('data')">
              Open data settings
            </button>
          </div>
        </div>
        <div v-else-if="groups === null" class="sk" aria-busy="true">
          <span class="visually-hidden">Loading</span><i style="--w: 92%" /><i
            style="--w: 74%"
          /><i style="--w: 84%" /><i style="--w: 66%" /><i style="--w: 80%" /><i
            style="--w: 70%"
          />
        </div>
        <template v-else>
          <!-- With nothing earned there is nothing to filter, and the start takes the place. -->
          <div v-if="earnedCount === 0" class="state state--empty">
            <p class="state__h">No achievements yet</p>
            <p>Your first one comes with your first session.</p>
            <div class="state__a">
              <button
                type="button"
                class="btn btn--primary"
                :disabled="session.starting"
                @click="session.startChoice(session.home.primary)"
              >
                Start session
              </button>
            </div>
          </div>
          <div v-else class="row ach-bar">
            <div
              class="tier-key"
              role="group"
              aria-label="Tiers are counted by petals"
            >
              <span v-for="tier in TIERS" :key="tier"
                ><TierMark :tier="tier" />{{ TIER_NAMES[tier] }}</span
              >
            </div>
            <SegControl v-model="show" label="Show" :options="showOptions" />
          </div>
          <section v-if="earnedCount > 0 && show !== 'progress'" class="sec">
            <header class="sec__h"><h2>Earned</h2></header>
            <AchievementList :items="groups.earned" />
          </section>
          <section
            v-if="
              (earnedCount === 0 || show !== 'earned') &&
              groups.inProgress.length > 0
            "
            class="sec"
          >
            <header class="sec__h"><h2>In progress</h2></header>
            <AchievementList :items="groups.inProgress" />
          </section>
          <section
            v-if="
              (earnedCount === 0 || show === 'all') && groups.hidden.length > 0
            "
            class="sec"
          >
            <header class="sec__h">
              <h2>Hidden</h2>
              <span class="cv-muted"
                >{{ groups.hidden.length }} still hidden</span
              >
            </header>
            <AchievementList :items="groups.hidden" />
          </section>
        </template>
      </template>

      <template v-else-if="app.progressTab === 'challenges'">
        <p v-if="session.playError" class="state state--error" role="alert">
          {{ session.playError }}
        </p>
        <div
          v-if="progress.challengesState === 'error'"
          class="state state--error"
        >
          <p class="state__h">Challenges could not be loaded</p>
          <p>
            The statistics could not be read. Your journal is safe, and other
            modes still work.
          </p>
          <div class="state__a">
            <button type="button" class="btn" @click="app.goSettings('data')">
              Open data settings
            </button>
          </div>
        </div>
        <div v-else-if="challengeList === null" class="sk" aria-busy="true">
          <span class="visually-hidden">Loading</span><i style="--w: 92%" /><i
            style="--w: 74%"
          /><i style="--w: 84%" /><i style="--w: 66%" /><i style="--w: 80%" /><i
            style="--w: 70%"
          />
        </div>
        <div v-else class="cv-pair">
          <section>
            <header class="cv-h">
              <h2 class="cv-label">Pick one</h2>
              <span
                v-if="challengeRows.some((row) => row.best)"
                class="cv-muted"
                >The figure is your best.</span
              >
            </header>
            <div v-if="challengeList.error" class="state state--error">
              <p class="state__h">Challenges could not be loaded</p>
              <p>A rule file has an error. Other modes still work.</p>
              <div class="state__a">
                <button
                  type="button"
                  class="btn"
                  @click="app.goSettings('data')"
                >
                  Open data settings
                </button>
              </div>
            </div>
            <div
              v-else-if="challengeRows.length === 0"
              class="state state--empty"
            >
              <p class="state__h">No challenges available</p>
              <p>
                Challenges come from local content files, and none were found.
              </p>
              <div class="state__a">
                <button
                  type="button"
                  class="btn"
                  @click="app.goSettings('data')"
                >
                  Open data settings
                </button>
              </div>
            </div>
            <ul v-else class="lines">
              <li
                v-for="{ item, best } in challengeRows"
                :key="item.id"
                class="line"
              >
                <span class="line__t"
                  ><b>{{ item.title }}</b
                  ><small>{{ item.text }}</small></span
                >
                <span class="line__a">
                  <span v-if="best" class="line__fig"
                    ><em>{{ best.value }}</em
                    ><small>{{ best.of }}</small></span
                  >
                  <button
                    type="button"
                    class="line__go"
                    :disabled="session.starting || item.kind === null"
                    :aria-label="`Start ${item.title}`"
                    @click="session.startChallenge(item)"
                  >
                    Start
                  </button>
                </span>
              </li>
            </ul>
          </section>
          <section>
            <header class="cv-h">
              <h2 class="cv-label">Race your ghost</h2>
              <span v-if="ghosts.length > 0" class="cv-muted"
                >The figure is your best run.</span
              >
            </header>
            <div v-if="ghosts.length === 0" class="state state--empty">
              <p class="state__h">No ghost yet</p>
              <p>
                Finish a session of words by count, a passage or an adaptive
                text, and your best run on it waits here.
              </p>
            </div>
            <ul v-else class="lines">
              <li v-for="row in ghosts" :key="row.sid" class="line">
                <span class="line__t"
                  ><b>{{ row.text }}</b
                  ><small>{{ row.set }}</small></span
                >
                <span class="line__a">
                  <span class="line__fig"
                    ><em>{{ row.best.value }}</em
                    ><small>{{ row.best.of }}</small></span
                  >
                  <button
                    type="button"
                    class="line__go"
                    :disabled="session.starting"
                    :aria-label="`Race your ghost on ${row.text}`"
                    @click="session.raceGhost(row.sid)"
                  >
                    Start
                  </button>
                </span>
              </li>
            </ul>
          </section>
        </div>
      </template>

      <EventsTab v-else-if="app.progressTab === 'events'" />

      <div
        v-else-if="progress.overviewState === 'error'"
        class="state state--error"
      >
        <p class="state__h">Quests could not be loaded</p>
        <p>
          The statistics could not be read. Your journal is safe, and practice
          still counts.
        </p>
        <div class="state__a">
          <button type="button" class="btn" @click="app.goSettings('data')">
            Open data settings
          </button>
        </div>
      </div>
      <div v-else-if="overview === null" class="sk" aria-busy="true">
        <span class="visually-hidden">Loading</span><i style="--w: 92%" /><i
          style="--w: 74%"
        /><i style="--w: 84%" /><i style="--w: 66%" /><i style="--w: 80%" /><i
          style="--w: 70%"
        />
      </div>
      <template v-else>
        <div class="cv-pair">
          <section v-if="board">
            <header class="cv-h">
              <h2 class="cv-label">From the brain</h2>
            </header>
            <template v-if="board.personal">
              <QuestLines :quests="[board.personal]" where="quests" />
              <p class="cv-muted">
                Your focus key this week, trained in your adaptive sessions.
              </p>
            </template>
            <div v-else class="state state--empty">
              <p class="state__h">No personal quest yet</p>
              <p>Your first adaptive session of the week sets one.</p>
            </div>
          </section>
          <section>
            <header class="cv-h">
              <h2 class="cv-label">Your goals</h2>
              <button
                type="button"
                class="btn btn--sm"
                @click="app.goSettings('goals')"
              >
                Edit goals
              </button>
            </header>
            <div v-if="goals" class="stack goals">
              <ProgressMeter :meter="goals.today" />
              <ProgressMeter :meter="goals.week" />
              <p class="cv-muted">
                Set your own, or let Suggest pick one from your recent days.
              </p>
            </div>
          </section>
        </div>
        <div v-if="overview.quests_error" class="state state--error">
          <p class="state__h">Quests could not be loaded</p>
          <p>A rule file has an error. Practice still counts.</p>
          <div class="state__a">
            <button type="button" class="btn" @click="app.goSettings('data')">
              Open data settings
            </button>
          </div>
        </div>
        <div v-else-if="noQuests" class="state state--empty">
          <p class="state__h">No quests right now</p>
          <p>New daily quests appear tomorrow.</p>
        </div>
        <div v-else-if="board" class="cv-pair">
          <section v-if="board.daily.length > 0">
            <header class="cv-h"><h2 class="cv-label">Daily</h2></header>
            <QuestLines :quests="board.daily" where="quests" />
          </section>
          <section v-if="board.weekly.length > 0">
            <header class="cv-h"><h2 class="cv-label">Weekly</h2></header>
            <QuestLines :quests="board.weekly" where="quests" />
          </section>
        </div>
      </template>
    </div>
  </AppShell>
</template>
