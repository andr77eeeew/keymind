<script setup lang="ts">
import { computed, onMounted, ref, watch } from "vue";
import AppShell from "../components/AppShell.vue";
import ArchiveSettings from "../components/ArchiveSettings.vue";
import FigurePicker from "../components/FigurePicker.vue";
import SegControl from "../components/SegControl.vue";
import SyncSettings from "../components/SyncSettings.vue";
import { sampleOf, TYPING_COLOURS, TYPING_FIGURES } from "../figure/typing";
import { useAppStore } from "../stores/app";
import { useProgressStore } from "../stores/progress";
import { useSettingsStore } from "../stores/settings";
import { useStatsStore } from "../stores/stats";
import { followsHabit, quietNote, whenNote } from "../progress/reminders";
import {
  autostartState,
  reminderState,
  type AutostartState,
  type ReminderState,
} from "../typing/api";
import type { Settings } from "../typing/types";

const app = useAppStore();
const store = useSettingsStore();
const stats = useStatsStore();
const progress = useProgressStore();

function bound<K extends keyof Settings>(key: K) {
  return computed<Settings[K]>({
    get: () => store.settings[key],
    set: (value) => void store.change(key, value),
  });
}

const backspace = bound("backspace");
const onError = bound("on_error");
const theme = bound("theme");
const paperFigure = bound("paper_figure");
const reactions = bound("reactions");
const tray = bound("tray");
const typingFigure = bound("typing_figure");
const typingColour = bound("typing_colour");
const liveFigures = bound("live_figures");
const letters = bound("letters");
const mlBrain = bound("ml_brain");
const compareBrains = bound("compare_brains");
const codeIndents = bound("code_indents");
const codeIndentWith = bound("code_indent_with");
const codeBrackets = bound("code_brackets");
const codeSymbols = bound("code_symbols");
const gamification = bound("gamification");
const rewardAnimations = bound("reward_animations");
const tips = bound("tips");
const events = bound("events");
const streaks = bound("streaks");
const streakFreeze = bound("streak_freeze");

const named = (value: string) => value[0].toUpperCase() + value.slice(1);
/** Each sample shows what the screen will look like with that choice and the other one as it is. */
const typingFigures = computed(() =>
  TYPING_FIGURES.map((value) => ({
    value,
    label: value === "mode" ? "By mode" : named(value),
    figures: sampleOf(value, typingColour.value),
  })),
);
const typingColours = computed(() =>
  TYPING_COLOURS.map((value) => ({
    value,
    label: value === "figure" ? "By figure" : named(value),
    figures: sampleOf(typingFigure.value, value),
  })),
);

/** The same ranges as `settings::GOAL_MINUTES` and `GOAL_SESSIONS`. */
const GOAL_LIMITS = {
  goal_minutes: [1, 600],
  goal_sessions: [1, 100],
} as const;
type GoalKey = keyof typeof GOAL_LIMITS;

/** What is typed in each goal field. It is saved on change, and only when it is in range. */
const typed = ref<Record<GoalKey, string>>({
  goal_minutes: String(store.settings.goal_minutes),
  goal_sessions: String(store.settings.goal_sessions),
});
const invalid = ref<Record<GoalKey, boolean>>({
  goal_minutes: false,
  goal_sessions: false,
});
watch(
  () => [store.settings.goal_minutes, store.settings.goal_sessions],
  ([minutes, sessions]) => {
    typed.value = {
      goal_minutes: String(minutes),
      goal_sessions: String(sessions),
    };
  },
);

function saveGoal(key: GoalKey): void {
  const [low, high] = GOAL_LIMITS[key];
  const value = Number(typed.value[key]);
  const valid = Number.isInteger(value) && value >= low && value <= high;
  invalid.value = { ...invalid.value, [key]: !valid };
  if (valid && value !== store.settings[key]) {
    void store.change(key, value);
  }
}

const suggested = computed(
  () => progress.overview?.goals.suggested_minutes ?? null,
);

function suggest(): void {
  if (suggested.value !== null) {
    invalid.value = { ...invalid.value, goal_minutes: false };
    void store.change("goal_minutes", suggested.value);
  }
}

/** What Windows will really do, which the setting alone cannot tell. */
const autostartNow = ref<AutostartState | null>(null);

async function readAutostart(): Promise<void> {
  try {
    autostartNow.value = await autostartState();
  } catch {
    autostartNow.value = null;
  }
}

const autostart = computed<boolean>({
  get: () => store.settings.autostart,
  set: (value) => void store.change("autostart", value).then(readAutostart),
});

const autostartNote = computed(() => {
  if (autostartNow.value === "blocked") {
    return "Windows has it turned off, in the Task Manager under Startup apps. Turn this off and on again to allow it.";
  }
  if (autostartNow.value === "unavailable") {
    return "This is a test copy of Keymind, so Windows does not start it.";
  }
  return tray.value
    ? "Keymind waits in the tray and opens no window."
    : "Without the tray, Keymind opens its window.";
});

const reminders = bound("reminders");
const reminderWhen = bound("reminder_when");
const quietHours = bound("quiet_hours");

/** When the reminder really comes. The notes stay general while the statistics cannot be read. */
const reminderNow = ref<ReminderState | null>(null);

async function readReminder(): Promise<void> {
  try {
    reminderNow.value = await reminderState();
  } catch {
    reminderNow.value = null;
  }
}

watch(
  () => [
    store.settings.reminder_when,
    store.settings.reminder_time,
    store.settings.quiet_hours,
    store.settings.quiet_from,
    store.settings.quiet_to,
  ],
  () => void readReminder(),
);

const habit = computed(() => followsHabit(store.settings, reminderNow.value));

/** A field that is left half empty goes back to the saved time. */
function saveTime(
  key: "reminder_time" | "quiet_from" | "quiet_to",
  event: Event,
): void {
  const field = event.target as HTMLInputElement;
  if (field.value === "") {
    field.value = store.settings[key];
  } else {
    void store.change(key, field.value);
  }
}

/** Damage is reported instead of hidden. The other skipped lines are normal. */
const damaged = computed(() => stats.homeData?.skipped.bad_lines ?? 0);

const SECTIONS = [
  { id: "typing", label: "Typing" },
  { id: "code", label: "Code" },
  { id: "progress", label: "Progress" },
  { id: "reminders", label: "Reminders" },
  { id: "look", label: "App" },
  { id: "sync", label: "Sync" },
  { id: "data", label: "Data" },
] as const;

/** Scrolls to a section and moves the focus there, so that Tab goes on from it. */
function show(id: string): void {
  const section = document.getElementById(id);
  section?.scrollIntoView();
  section?.focus({ preventScroll: true });
}

onMounted(() => {
  stats.showHome();
  progress.showOverview();
  void readAutostart();
  void readReminder();
  if (app.settingsPart !== null) {
    show(app.settingsPart);
    app.settingsPart = null;
  }
});

const backspaceOptions = [
  { value: "allowed", label: "Allowed" },
  { value: "blocked", label: "Blocked in Adaptive" },
] as const;
const lettersOptions = [
  { value: "gradual", label: "By frequency" },
  { value: "all", label: "All at once" },
] as const;
const indentsOptions = [
  { value: "auto", label: "Automatic" },
  { value: "typed", label: "Type them" },
] as const;
const indentWithOptions = [
  { value: "spaces", label: "Spaces" },
  { value: "tabs", label: "Tabs" },
] as const;
const onErrorOptions = [
  { value: "continue", label: "Keep going" },
  { value: "stop", label: "Stop until correct" },
] as const;
const whenOptions = [
  { value: "fixed", label: "Fixed time" },
  { value: "smart", label: "Smart" },
] as const;
const themeOptions = [
  { value: "light", label: "Light" },
  { value: "dark", label: "Dark" },
  { value: "system", label: "System" },
] as const;
const figureOptions = [
  { value: "live", label: "Live" },
  { value: "still", label: "Power saving" },
] as const;
</script>

<template>
  <AppShell>
    <div class="cv">
      <header class="cv-head">
        <div class="cv-lead">
          <h1><span class="cv-display">Settings</span></h1>
          <p class="cv-body">
            Everything can be turned off. Two things start off: auto-closing
            brackets, and sync until you pick a place.
          </p>
        </div>
      </header>
      <div class="set-layout">
        <nav class="set-nav" aria-label="Settings sections">
          <a
            v-for="item in SECTIONS"
            :key="item.id"
            :href="`#${item.id}`"
            @click.prevent="show(item.id)"
            >{{ item.label }}</a
          >
        </nav>
        <div class="set-body">
          <section id="typing" class="sec" tabindex="-1">
            <header class="sec__h"><h2>Typing</h2></header>
            <div class="setting">
              <div>
                <p class="setting__t">Backspace</p>
                <p class="setting__d">
                  When blocked, a correction does nothing in Adaptive. The other
                  modes always allow it. The original error is always counted.
                </p>
              </div>
              <div class="setting__c">
                <SegControl
                  v-model="backspace"
                  label="Backspace"
                  :options="backspaceOptions"
                />
              </div>
            </div>
            <div class="setting">
              <div>
                <p class="setting__t">On error</p>
                <p class="setting__d">
                  Keep typing, or wait for the right key.
                </p>
              </div>
              <div class="setting__c">
                <SegControl
                  v-model="onError"
                  label="On error"
                  :options="onErrorOptions"
                />
              </div>
            </div>
            <div class="setting">
              <div>
                <p class="setting__t">Letters</p>
                <p class="setting__d">
                  Adaptive starts with six common letters and opens the next one
                  when all of them are learned. Any letter you already type well
                  opens at once.
                </p>
              </div>
              <div class="setting__c">
                <SegControl
                  v-model="letters"
                  label="Letters"
                  :options="lettersOptions"
                />
              </div>
            </div>
            <div class="setting">
              <div>
                <p class="setting__t">ML brain</p>
                <p class="setting__d">
                  A learned model picks adaptive sessions while it forecasts
                  your typing better than simple rules do. Off leaves every
                  session to the rules.
                </p>
              </div>
              <div class="setting__c">
                <label class="switch">
                  <input v-model="mlBrain" type="checkbox" role="switch" />
                  <span class="switch__t" />
                  <span class="switch__state">{{
                    mlBrain ? "On" : "Off"
                  }}</span>
                  <span class="visually-hidden">ML brain</span>
                </label>
              </div>
            </div>
            <div class="setting setting--dep">
              <div>
                <p class="setting__t">Compare with the heuristic</p>
                <p class="setting__d">
                  ML and the simple rules take turns, so you can see which of
                  them helps you more. Off leaves the sessions to the one that
                  is ahead, or to ML while neither is.
                </p>
              </div>
              <div class="setting__c">
                <label class="switch">
                  <input
                    v-model="compareBrains"
                    type="checkbox"
                    role="switch"
                    :disabled="!mlBrain"
                  />
                  <span class="switch__t" />
                  <span class="switch__state">{{
                    compareBrains ? "On" : "Off"
                  }}</span>
                  <span class="visually-hidden"
                    >Compare with the heuristic</span
                  >
                </label>
              </div>
            </div>
            <div class="setting">
              <div>
                <p class="setting__t">Live figures</p>
                <p class="setting__d">
                  WPM, accuracy and elapsed time while you type. A time limit
                  always shows, and the summary keeps every figure.
                </p>
              </div>
              <div class="setting__c">
                <label class="switch">
                  <input v-model="liveFigures" type="checkbox" role="switch" />
                  <span class="switch__t" />
                  <span class="switch__state">{{
                    liveFigures ? "On" : "Off"
                  }}</span>
                  <span class="visually-hidden">Live figures</span>
                </label>
              </div>
            </div>
          </section>
          <section id="code" class="sec" tabindex="-1">
            <header class="sec__h"><h2>Code</h2></header>
            <div class="setting">
              <div>
                <p class="setting__t">Indents</p>
                <p class="setting__d">
                  Automatic moves you past the indent after Enter.
                </p>
              </div>
              <div class="setting__c">
                <SegControl
                  v-model="codeIndents"
                  label="Indents"
                  :options="indentsOptions"
                />
              </div>
            </div>
            <div class="setting setting--dep">
              <div>
                <p class="setting__t">Indent with</p>
                <p class="setting__d">
                  For indents you type. One Tab is one level.
                </p>
              </div>
              <div class="setting__c">
                <SegControl
                  v-model="codeIndentWith"
                  label="Indent with"
                  :options="indentWithOptions"
                  :disabled="codeIndents === 'auto'"
                />
              </div>
            </div>
            <div class="setting">
              <div>
                <p class="setting__t">Auto-close brackets</p>
                <p class="setting__d">
                  Typing { also places }, and the cursor jumps over it. You get
                  no practice on closing brackets then.
                </p>
              </div>
              <div class="setting__c">
                <label class="switch">
                  <input v-model="codeBrackets" type="checkbox" role="switch" />
                  <span class="switch__t" />
                  <span class="switch__state">{{
                    codeBrackets ? "On" : "Off"
                  }}</span>
                  <span class="visually-hidden">Auto-close brackets</span>
                </label>
              </div>
            </div>
            <div class="setting">
              <div>
                <p class="setting__t">Show special symbols</p>
                <p class="setting__d">
                  Line ends, indent dots and darker symbols.
                </p>
              </div>
              <div class="setting__c">
                <label class="switch">
                  <input v-model="codeSymbols" type="checkbox" role="switch" />
                  <span class="switch__t" />
                  <span class="switch__state">{{
                    codeSymbols ? "On" : "Off"
                  }}</span>
                  <span class="visually-hidden">Show special symbols</span>
                </label>
              </div>
            </div>
          </section>
          <section id="progress" class="sec" tabindex="-1">
            <header class="sec__h"><h2>Progress</h2></header>
            <div class="setting">
              <div>
                <p class="setting__t">Gamification</p>
                <p class="setting__d">
                  Off is clean mode: no XP, levels, streaks, quests, events or
                  achievements anywhere. Turned back on, it grants what you
                  earned meanwhile.
                </p>
              </div>
              <div class="setting__c">
                <label class="switch">
                  <input v-model="gamification" type="checkbox" role="switch" />
                  <span class="switch__t" />
                  <span class="switch__state">{{
                    gamification ? "On" : "Off"
                  }}</span>
                  <span class="visually-hidden">Gamification</span>
                </label>
              </div>
            </div>
            <div class="setting setting--dep">
              <div>
                <p class="setting__t">Events</p>
                <p class="setting__d">
                  A theme for one week, with two tasks and double XP in one
                  mode. Off hides the tab and stops the extra XP. What you
                  earned stays.
                </p>
              </div>
              <div class="setting__c">
                <label class="switch">
                  <input
                    v-model="events"
                    type="checkbox"
                    role="switch"
                    :disabled="!gamification"
                  />
                  <span class="switch__t" />
                  <span class="switch__state">{{ events ? "On" : "Off" }}</span>
                  <span class="visually-hidden">Events</span>
                </label>
              </div>
            </div>
            <div class="setting setting--dep">
              <div>
                <p class="setting__t">Streaks</p>
                <p class="setting__d">
                  A day counts at five minutes of practice. Off hides the
                  streak.
                </p>
              </div>
              <div class="setting__c">
                <label class="switch">
                  <input
                    v-model="streaks"
                    type="checkbox"
                    role="switch"
                    :disabled="!gamification"
                  />
                  <span class="switch__t" />
                  <span class="switch__state">{{
                    streaks ? "On" : "Off"
                  }}</span>
                  <span class="visually-hidden">Streaks</span>
                </label>
              </div>
            </div>
            <div class="setting setting--dep">
              <div>
                <p class="setting__t">Streak freeze</p>
                <p class="setting__d">
                  A freeze saves a missed day. You earn one every 7 days and
                  keep up to two.
                </p>
              </div>
              <div class="setting__c">
                <label class="switch">
                  <input
                    v-model="streakFreeze"
                    type="checkbox"
                    role="switch"
                    :disabled="!gamification || !streaks"
                  />
                  <span class="switch__t" />
                  <span class="switch__state">{{
                    streakFreeze ? "On" : "Off"
                  }}</span>
                  <span class="visually-hidden">Streak freeze</span>
                </label>
              </div>
            </div>
            <div id="goals" tabindex="-1">
              <div class="setting setting--dep">
                <div>
                  <label class="setting__t" for="goal-minutes"
                    >Daily goal, minutes</label
                  >
                  <p class="setting__d">
                    <template v-if="suggested !== null"
                      >Suggest sets {{ suggested }} minutes, the middle of your
                      recent days.</template
                    >
                    <template v-else
                      >Suggest needs three days of practice to go on.</template
                    >
                  </p>
                  <p
                    v-if="invalid.goal_minutes"
                    id="goal-minutes-e"
                    class="field__error"
                    role="alert"
                  >
                    Use a whole number from 1 to 600.
                  </p>
                </div>
                <div class="setting__c">
                  <input
                    id="goal-minutes"
                    v-model="typed.goal_minutes"
                    class="input input--num"
                    type="number"
                    inputmode="numeric"
                    min="1"
                    max="600"
                    :disabled="!gamification"
                    :aria-invalid="invalid.goal_minutes"
                    :aria-describedby="
                      invalid.goal_minutes ? 'goal-minutes-e' : undefined
                    "
                    @change="saveGoal('goal_minutes')"
                  />
                  <button
                    type="button"
                    class="btn btn--sm"
                    :disabled="!gamification || suggested === null"
                    @click="suggest()"
                  >
                    Suggest
                  </button>
                </div>
              </div>
              <div class="setting setting--dep">
                <div>
                  <label class="setting__t" for="goal-sessions"
                    >Weekly goal, sessions</label
                  >
                  <p class="setting__d">
                    Sessions of at least ten seconds of practice, Monday to
                    Sunday.
                  </p>
                  <p
                    v-if="invalid.goal_sessions"
                    id="goal-sessions-e"
                    class="field__error"
                    role="alert"
                  >
                    Use a whole number from 1 to 100.
                  </p>
                </div>
                <div class="setting__c">
                  <input
                    id="goal-sessions"
                    v-model="typed.goal_sessions"
                    class="input input--num"
                    type="number"
                    inputmode="numeric"
                    min="1"
                    max="100"
                    :disabled="!gamification"
                    :aria-invalid="invalid.goal_sessions"
                    :aria-describedby="
                      invalid.goal_sessions ? 'goal-sessions-e' : undefined
                    "
                    @change="saveGoal('goal_sessions')"
                  />
                </div>
              </div>
            </div>
            <div class="setting setting--dep">
              <div>
                <p class="setting__t">Reward animations</p>
                <p class="setting__d">
                  A new level settles into the summary. The typing screen shows
                  rewards at the bottom edge and never moves.
                </p>
              </div>
              <div class="setting__c">
                <label class="switch">
                  <input
                    v-model="rewardAnimations"
                    type="checkbox"
                    role="switch"
                    :disabled="!gamification"
                  />
                  <span class="switch__t" />
                  <span class="switch__state">{{
                    rewardAnimations ? "On" : "Off"
                  }}</span>
                  <span class="visually-hidden">Reward animations</span>
                </label>
              </div>
            </div>
            <div id="tips" class="setting" tabindex="-1">
              <div>
                <p class="setting__t">Tips</p>
                <p class="setting__d">
                  One after a session, when your last two weeks have something
                  to say. Each tip shows the data behind it.
                </p>
              </div>
              <div class="setting__c">
                <label class="switch">
                  <input v-model="tips" type="checkbox" role="switch" />
                  <span class="switch__t" />
                  <span class="switch__state">{{ tips ? "On" : "Off" }}</span>
                  <span class="visually-hidden">Tips</span>
                </label>
              </div>
            </div>
          </section>
          <section id="reminders" class="sec" tabindex="-1">
            <header class="sec__h"><h2>Reminders</h2></header>
            <div class="setting">
              <div>
                <p class="setting__t">Reminders</p>
                <p class="setting__d">
                  A Windows notification once a day, unless the daily goal is
                  met.
                  {{
                    tray
                      ? "Works while the window is closed."
                      : "Without the tray, only while Keymind is open."
                  }}
                </p>
              </div>
              <div class="setting__c">
                <label class="switch">
                  <input v-model="reminders" type="checkbox" role="switch" />
                  <span class="switch__t" />
                  <span class="switch__state">{{
                    reminders ? "On" : "Off"
                  }}</span>
                  <span class="visually-hidden">Reminders</span>
                </label>
              </div>
            </div>
            <div class="setting setting--dep">
              <div>
                <p class="setting__t">When</p>
                <p class="setting__d">
                  {{ whenNote(store.settings, reminderNow) }}
                </p>
              </div>
              <div class="setting__c">
                <SegControl
                  v-model="reminderWhen"
                  label="When"
                  :options="whenOptions"
                  :disabled="!reminders"
                />
              </div>
            </div>
            <div class="setting setting--dep">
              <div>
                <label class="setting__t" for="reminder-time">Time</label>
              </div>
              <div class="setting__c">
                <input
                  id="reminder-time"
                  class="input input--time"
                  type="time"
                  :value="store.settings.reminder_time"
                  :disabled="!reminders || habit"
                  @change="saveTime('reminder_time', $event)"
                />
              </div>
            </div>
            <div class="setting setting--dep">
              <div>
                <p class="setting__t">Quiet hours</p>
                <p class="setting__d">
                  {{ quietNote(store.settings, reminderNow) }}
                </p>
              </div>
              <div class="setting__c">
                <label class="switch">
                  <input
                    v-model="quietHours"
                    type="checkbox"
                    role="switch"
                    :disabled="!reminders"
                  />
                  <span class="switch__t" />
                  <span class="switch__state">{{
                    quietHours ? "On" : "Off"
                  }}</span>
                  <span class="visually-hidden">Quiet hours</span>
                </label>
                <input
                  class="input input--time"
                  type="time"
                  aria-label="Quiet hours from"
                  :value="store.settings.quiet_from"
                  :disabled="!reminders || !quietHours"
                  @change="saveTime('quiet_from', $event)"
                />
                <span class="muted">to</span>
                <input
                  class="input input--time"
                  type="time"
                  aria-label="Quiet hours until"
                  :value="store.settings.quiet_to"
                  :disabled="!reminders || !quietHours"
                  @change="saveTime('quiet_to', $event)"
                />
              </div>
            </div>
          </section>
          <section id="look" class="sec" tabindex="-1">
            <header class="sec__h"><h2>App</h2></header>
            <div class="setting">
              <div>
                <p class="setting__t">Start with Windows</p>
                <p class="setting__d">{{ autostartNote }}</p>
              </div>
              <div class="setting__c">
                <label class="switch">
                  <input v-model="autostart" type="checkbox" role="switch" />
                  <span class="switch__t" />
                  <span class="visually-hidden">Start with Windows</span>
                  <span class="switch__state">{{
                    autostart ? "On" : "Off"
                  }}</span>
                </label>
              </div>
            </div>
            <div class="setting">
              <div>
                <p class="setting__t">Keep in the tray</p>
                <p class="setting__d">
                  Closing the window keeps Keymind running. Quit is in the menu
                  of the tray icon.
                </p>
              </div>
              <div class="setting__c">
                <label class="switch">
                  <input v-model="tray" type="checkbox" role="switch" />
                  <span class="switch__t" />
                  <span class="visually-hidden">Keep in the tray</span>
                  <span class="switch__state">{{ tray ? "On" : "Off" }}</span>
                </label>
              </div>
            </div>
            <div class="setting">
              <div>
                <p class="setting__t">Theme</p>
                <p class="setting__d">
                  System follows the Windows setting, also while Keymind is
                  open.
                </p>
              </div>
              <div class="setting__c">
                <SegControl
                  v-model="theme"
                  label="Theme"
                  :options="themeOptions"
                />
              </div>
            </div>
            <div class="setting">
              <div>
                <p class="setting__t">Figure on the paper</p>
                <p class="setting__d">
                  Live moves slowly and leans to the pointer. Power saving draws
                  it once. It never moves while you type.
                </p>
              </div>
              <div class="setting__c">
                <SegControl
                  v-model="paperFigure"
                  label="Figure on the paper"
                  :options="figureOptions"
                />
              </div>
            </div>
            <div class="setting">
              <div>
                <p class="setting__t">Reactions</p>
                <p class="setting__d">
                  The figure shows an import, a rebuild or an error, ripples for
                  a reward, and gains paint with each fifth of a text you type.
                  The words that say so stay either way.
                </p>
              </div>
              <div class="setting__c">
                <label class="switch">
                  <input v-model="reactions" type="checkbox" role="switch" />
                  <span class="switch__t" />
                  <span class="visually-hidden">Reactions</span>
                  <span class="switch__state">{{
                    reactions ? "On" : "Off"
                  }}</span>
                </label>
              </div>
            </div>
            <div class="setting setting--samples">
              <div>
                <p class="setting__t">Typing figure</p>
                <p class="setting__d">
                  The figure behind the text you type. By mode, each mode has
                  its own.
                </p>
              </div>
              <FigurePicker
                v-model="typingFigure"
                label="Typing figure"
                :options="typingFigures"
              />
            </div>
            <div class="setting setting--samples">
              <div>
                <p class="setting__t">Typing colour</p>
                <p class="setting__d">
                  By figure, each figure keeps its usual colour.
                </p>
              </div>
              <FigurePicker
                v-model="typingColour"
                label="Typing colour"
                :options="typingColours"
              />
            </div>
          </section>
          <SyncSettings />
          <section id="data" class="sec" tabindex="-1">
            <header class="sec__h"><h2>Data</h2></header>
            <ArchiveSettings />
            <div class="setting">
              <div>
                <p class="setting__t">Statistics</p>
                <p class="setting__d">
                  Worked out from your journal. Rebuilding reads the journal
                  again and does not change it.
                </p>
                <p v-if="damaged > 0" class="setting__d">
                  {{ damaged.toLocaleString("en") }}
                  {{ damaged === 1 ? "line" : "lines" }} of the journal could
                  not be read and {{ damaged === 1 ? "was" : "were" }} left out.
                </p>
                <p v-if="stats.rebuilding" class="setting__d" role="status">
                  Rebuilding. You can keep typing.
                </p>
                <p v-else-if="stats.rebuilt" class="setting__d" role="status">
                  The statistics were rebuilt.
                </p>
                <p v-if="stats.rebuildError" class="field__error" role="alert">
                  The statistics could not be rebuilt: {{ stats.rebuildError }}
                </p>
              </div>
              <div class="setting__c">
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
            <div class="setting">
              <div>
                <p class="setting__t">Telemetry</p>
                <p class="setting__d">
                  None. Your data only leaves this computer through the sync you
                  choose.
                </p>
              </div>
            </div>
          </section>
          <p v-if="store.error" class="field__error" role="alert">
            This setting could not be saved: {{ store.error }}
          </p>
        </div>
      </div>
    </div>
  </AppShell>
</template>
