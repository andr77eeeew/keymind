<script setup lang="ts">
import { computed, onMounted, ref, watch } from "vue";
import AchievementList from "../components/AchievementList.vue";
import AppShell from "../components/AppShell.vue";
import ProgressMeter from "../components/ProgressMeter.vue";
import QuestList from "../components/QuestList.vue";
import SegControl from "../components/SegControl.vue";
import TierMark from "../components/TierMark.vue";
import { ghostRow, resultText } from "../progress/challenges";
import {
  TIER_NAMES,
  achievementGroups,
  goalMeters,
  levelHead,
  streakHead,
} from "../progress/words";
import { useAppStore, type ProgressTab } from "../stores/app";
import { useProgressStore } from "../stores/progress";
import { useSessionStore } from "../stores/session";
import { useSettingsStore } from "../stores/settings";
import type { Tier } from "../typing/api";

const app = useAppStore();
const progress = useProgressStore();
const session = useSessionStore();
const settings = useSettingsStore();

const TABS: readonly { tab: ProgressTab; label: string }[] = [
  { tab: "achievements", label: "Achievements" },
  { tab: "quests", label: "Quests" },
  { tab: "challenges", label: "Challenges" },
];
const TIERS: readonly Tier[] = [1, 2, 3, 4];

const overview = computed(() => progress.overview);
const head = computed(() => {
  const shown = overview.value;
  const level = shown?.level ?? progress.level;
  if (app.progressTab === "challenges") {
    return "Special rules, on purpose";
  }
  if (app.progressTab === "achievements" || !settings.settings.streaks) {
    return level ? levelHead(level) : "";
  }
  return shown ? streakHead(shown.streak, settings.settings.streak_freeze) : "";
});

type Show = "all" | "earned" | "progress";
const show = ref<Show>("all");
const showOptions = [
  { value: "all", label: "All" },
  { value: "earned", label: "Earned" },
  { value: "progress", label: "In progress" },
] as const;
const groups = computed(() => {
  const board = progress.achievements?.board;
  return board ? achievementGroups(board.items) : null;
});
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
  } else {
    progress.showOverview();
  }
}

onMounted(() => read(app.progressTab));
watch(() => app.progressTab, read);
</script>

<template>
  <AppShell>
    <div class="page-head">
      <h1>Progress</h1>
      <p v-if="head">{{ head }}</p>
    </div>
    <!-- Events join in stage 5. -->
    <nav class="tabs" aria-label="Progress">
      <a
        v-for="item in TABS"
        :key="item.tab"
        class="tab"
        href="#"
        :aria-current="app.progressTab === item.tab ? 'page' : undefined"
        @click.prevent="open(item.tab)"
        >{{ item.label }}</a
      >
    </nav>

    <template v-if="app.progressTab === 'achievements'">
      <div class="row ach-bar">
        <div class="tier-key" aria-label="Tiers are counted by rings">
          <span v-for="tier in TIERS" :key="tier"
            ><TierMark :tier="tier" />{{ TIER_NAMES[tier] }}</span
          >
        </div>
        <SegControl v-model="show" label="Show" :options="showOptions" />
      </div>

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
          <button type="button" class="btn" @click="app.go('settings')">
            Open data settings
          </button>
        </div>
      </div>
      <div v-else-if="ruleError" class="state state--error">
        <p class="state__h">Achievements could not be loaded</p>
        <p>A rule file has an error, so nothing was granted or lost.</p>
        <div class="state__a">
          <button type="button" class="btn" @click="app.go('settings')">
            Open data settings
          </button>
        </div>
      </div>
      <div v-else-if="groups === null" class="sk" aria-busy="true">
        <span class="visually-hidden">Loading</span>
        <i style="--w: 92%" />
        <i style="--w: 74%" />
        <i style="--w: 84%" />
        <i style="--w: 66%" />
        <i style="--w: 80%" />
        <i style="--w: 70%" />
      </div>
      <div v-else class="stack stack--secs">
        <section v-if="show !== 'progress'" class="sec">
          <header class="sec__h">
            <h2>Earned, {{ groups.earned.length }} of {{ groups.total }}</h2>
          </header>
          <AchievementList
            v-if="groups.earned.length > 0"
            :items="groups.earned"
          />
          <div v-else class="state state--empty">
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
        </section>
        <section
          v-if="show !== 'earned' && groups.inProgress.length > 0"
          class="sec"
        >
          <header class="sec__h"><h2>In progress</h2></header>
          <AchievementList :items="groups.inProgress" />
        </section>
        <section v-if="show === 'all' && groups.hidden.length > 0" class="sec">
          <header class="sec__h">
            <h2>Hidden</h2>
            <span class="muted" style="font-size: var(--text-sm)"
              >{{ groups.hidden.length }} still hidden</span
            >
          </header>
          <AchievementList :items="groups.hidden" />
        </section>
      </div>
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
          <button type="button" class="btn" @click="app.go('settings')">
            Open data settings
          </button>
        </div>
      </div>
      <div v-else-if="challengeList === null" class="sk" aria-busy="true">
        <span class="visually-hidden">Loading</span>
        <i style="--w: 92%" />
        <i style="--w: 74%" />
        <i style="--w: 84%" />
        <i style="--w: 66%" />
        <i style="--w: 80%" />
        <i style="--w: 70%" />
      </div>
      <div v-else class="stack stack--secs gam">
        <section class="sec">
          <header class="sec__h"><h2>Challenges</h2></header>
          <div v-if="challengeList.error" class="state state--error">
            <p class="state__h">Challenges could not be loaded</p>
            <p>A rule file has an error. Other modes still work.</p>
            <div class="state__a">
              <button type="button" class="btn" @click="app.go('settings')">
                Open data settings
              </button>
            </div>
          </div>
          <div
            v-else-if="(challengeList.board ?? []).length === 0"
            class="state state--empty"
          >
            <p class="state__h">No challenges available</p>
            <p>
              Challenges come from local content files, and none were found.
            </p>
            <div class="state__a">
              <button type="button" class="btn" @click="app.go('settings')">
                Open data settings
              </button>
            </div>
          </div>
          <table v-else class="tbl tbl--rows tbl--challenge">
            <thead>
              <tr>
                <th>Challenge</th>
                <th>Rule</th>
                <th class="n">Your best</th>
                <th class="n"><span class="visually-hidden">Action</span></th>
              </tr>
            </thead>
            <tbody>
              <tr v-for="item in challengeList.board" :key="item.id">
                <td>
                  <b style="font-weight: var(--weight-medium)">{{
                    item.title
                  }}</b>
                </td>
                <td>{{ item.text }}</td>
                <td class="n">{{ resultText(item.unit, item.best) }}</td>
                <td class="n">
                  <button
                    type="button"
                    class="btn btn--sm"
                    :disabled="session.starting || item.kind === null"
                    @click="session.startChallenge(item)"
                  >
                    Start
                  </button>
                </td>
              </tr>
            </tbody>
          </table>
        </section>
        <section class="sec">
          <header class="sec__h"><h2>Ghost</h2></header>
          <div v-if="ghosts.length === 0" class="state state--empty">
            <p class="state__h">No ghost yet</p>
            <p>
              Finish a session of words by count, a passage or an adaptive text,
              and your best run on it waits here.
            </p>
          </div>
          <table v-else class="tbl tbl--rows tbl--challenge">
            <thead>
              <tr>
                <th>Text</th>
                <th>Race your own past run</th>
                <th class="n">Your best</th>
                <th class="n"><span class="visually-hidden">Action</span></th>
              </tr>
            </thead>
            <tbody>
              <tr v-for="row in ghosts" :key="row.sid">
                <td>
                  <b style="font-weight: var(--weight-medium)">{{
                    row.text
                  }}</b>
                </td>
                <td>{{ row.set }}</td>
                <td class="n">{{ row.best }}</td>
                <td class="n">
                  <button
                    type="button"
                    class="btn btn--sm"
                    :disabled="session.starting"
                    @click="session.raceGhost(row.sid)"
                  >
                    Start
                  </button>
                </td>
              </tr>
            </tbody>
          </table>
        </section>
      </div>
    </template>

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
        <button type="button" class="btn" @click="app.go('settings')">
          Open data settings
        </button>
      </div>
    </div>
    <div v-else-if="overview === null" class="sk" aria-busy="true">
      <span class="visually-hidden">Loading</span>
      <i style="--w: 92%" />
      <i style="--w: 74%" />
      <i style="--w: 84%" />
      <i style="--w: 66%" />
      <i style="--w: 80%" />
    </div>
    <div v-else class="grid">
      <section v-if="board" class="sec s6">
        <header class="sec__h"><h2>From the brain</h2></header>
        <QuestList
          v-if="board?.personal"
          :quests="[board.personal]"
          where="quests"
        />
        <div v-else class="state state--empty">
          <p class="state__h">No personal quest yet</p>
          <p>Your first adaptive session of the week sets one.</p>
        </div>
      </section>
      <section class="sec s6">
        <header class="sec__h"><h2>Your goals</h2></header>
        <div
          v-if="goals"
          class="stack"
          style="gap: var(--space-sm); padding-block: var(--space-xs)"
        >
          <ProgressMeter :meter="goals.today" />
          <ProgressMeter :meter="goals.week" />
          <div class="row">
            <button
              type="button"
              class="btn btn--sm"
              @click="app.go('settings')"
            >
              Edit goals
            </button>
            <span class="muted" style="font-size: var(--text-xs)"
              >Set your own, or let Suggest pick one from your recent
              days.</span
            >
          </div>
        </div>
      </section>

      <div v-if="overview.quests_error" class="state state--error s12">
        <p class="state__h">Quests could not be loaded</p>
        <p>A rule file has an error. Practice still counts.</p>
      </div>
      <div v-else-if="noQuests" class="state state--empty s12">
        <p class="state__h">No quests right now</p>
        <p>New daily quests appear tomorrow.</p>
      </div>
      <template v-else-if="board">
        <section class="sec s6">
          <header class="sec__h"><h2>Daily</h2></header>
          <QuestList :quests="board.daily" where="quests" />
        </section>
        <section class="sec s6">
          <header class="sec__h"><h2>Weekly</h2></header>
          <QuestList :quests="board.weekly" where="quests" />
        </section>
      </template>
    </div>
  </AppShell>
</template>
