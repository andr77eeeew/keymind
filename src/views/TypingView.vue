<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref } from "vue";
import PaperFigure from "../components/PaperFigure.vue";
import StreakFlame from "../components/StreakFlame.vue";
import { paper } from "../figure/paper";
import {
  atFifth,
  FIFTHS,
  fifthsDone,
  typingFigure,
  typingPlace,
} from "../figure/typing";
import { useAppStore } from "../stores/app";
import { useProgressStore } from "../stores/progress";
import { useSessionStore } from "../stores/session";
import { useSettingsStore } from "../stores/settings";
import { setActiveSession } from "../typing/active";
import { appendEvents, saveImportOffset } from "../typing/api";
import { MESSAGES, type MessageKind } from "../typing/messages";
import { TextRenderer } from "../typing/renderer";
import {
  TypingSession,
  type LiveStats,
  type PauseReason,
} from "../typing/session";
import { clockText } from "../typing/summary";
import type { SessionPlan } from "../typing/types";
import { ZenRenderer } from "../typing/zenRenderer";

/** A key meant for the text may arrive just after the pause, and must not press Resume. */
const RESUME_FOCUS_DELAY_MS = 400;
const ENDING_SECONDS = 10;

const PAUSE_TEXT: Record<PauseReason, string> = {
  esc: "The session clock is stopped. Nothing is lost.",
  blur: "Another window took the focus, so the clock stopped. Nothing is lost.",
};

const app = useAppStore();
const store = useSessionStore();
const settings = useSettingsStore();
const progress = useProgressStore();
// Rewards from before this session are old news.
progress.sessionBegan();

// `store.plan` is cleared when the session ends, while this view is still on its way out.
const plan = store.plan as SessionPlan;
const isZen = plan.mode === "zen";
const isCode = plan.mode === "code";
const isSymbols = plan.mode === "symbols";
/** Code and Symbols show the time lost after a symbol (ADR-0017). */
const showsRecovery = isCode || isSymbols;
const isTimed = plan.seconds !== undefined;
/** Nothing moves on its own here, whatever the setting says (ADR-0004). */
const chosen = typingFigure(
  plan.mode,
  settings.settings.typing_figure,
  settings.settings.typing_colour,
);
const figure = { ...chosen, place: typingPlace(plan.mode, chosen.shape) };
/** The figure follows the text in steps of one frame (ADR-0022). Zen has no end to go to. */
const hasSteps = !isZen && settings.settings.reactions;
/** A constant: a new object on each render would take the figure back to its start. */
const opening = hasSteps ? atFifth(figure, 0, false) : figure;
let fifths = 0;
let faded = false;

const MODE_NAMES: Record<SessionPlan["mode"], string> = {
  adaptive: "Adaptive",
  words: "Words",
  texts: "Text",
  code: "Code",
  symbols: "Symbols",
  zen: "Zen",
  test: "Starting test",
};
const challenge = plan.challenge;
// A challenge is named by its own title: its rule matters more than its text (ADR-0014).
const modeName = challenge
  ? (plan.challengeTitle ?? "Challenge")
  : MODE_NAMES[plan.mode];
const isTest = plan.mode === "test";
const isBlind = challenge?.kind === "blind";
const isLadder = challenge?.kind === "speed_ladder";
let title = `${modeName} session`;
if (isTest) {
  title = "Starting test";
} else if (isTimed) {
  title = `Timed ${modeName.toLowerCase()} session`;
} else if (challenge) {
  title = `${modeName} challenge`;
}
const tags = isZen
  ? []
  : [
      challenge ? "Challenge" : null,
      plan.ghost ? "Racing your ghost" : null,
      // Only Adaptive blocks corrections.
      settings.settings.backspace === "blocked" && plan.mode === "adaptive"
        ? "Backspace off"
        : null,
      isCode && settings.settings.code_brackets ? "Auto-close brackets" : null,
      // A challenge has its own rule for errors.
      settings.settings.on_error === "stop" && !challenge
        ? "Stops on errors"
        : null,
    ].filter((tag) => tag !== null);
/** How the indents of this snippet are typed, or nothing outside code. */
function indentText(): string | null {
  if (!isCode) {
    return null;
  }
  const { code_indents, code_indent_with } = settings.settings;
  const spaces = `${plan.indent ?? 4} spaces`;
  if (code_indents === "auto") {
    return `Auto-indent, ${spaces}`;
  }
  return code_indent_with === "tabs"
    ? "Type indents, Tab"
    : `Type indents, ${spaces}`;
}
const indents = indentText();
const runLabel = isTimed
  ? "Time left"
  : plan.mode === "words"
    ? "Progress through the words"
    : "Progress through the text";

const windowEl = ref<HTMLElement>();
const streamEl = ref<HTMLElement>();
const timeEl = ref<HTMLElement>();
const wpmEl = ref<HTMLElement>();
const accuracyEl = ref<HTMLElement>();
const targetEl = ref<HTMLElement>();
const recoveryEl = ref<HTMLElement>();
const recoverySymbolEl = ref<HTMLElement>();
const runEl = ref<HTMLElement>();
const barEl = ref<HTMLElement>();
const noticeEl = ref<HTMLElement>();
const dialogEl = ref<HTMLDialogElement>();
const resumeEl = ref<HTMLButtonElement>();
const pauseText = ref(PAUSE_TEXT.esc);

let session: TypingSession | null = null;
let restarting = false;
let closed = false;
let resumeFocus: ReturnType<typeof setTimeout> | null = null;
let ending = false;
let skipped = false;

/** Off the path of a key press: only the live timer, a pause and the end of a session call it. */
function stepFigure(nextFifths: number, nextFaded: boolean): void {
  if (hasSteps && (nextFifths !== fifths || nextFaded !== faded)) {
    fifths = nextFifths;
    faded = nextFaded;
    paper.step(atFifth(figure, fifths, faded));
  }
}

// The figures and the message are written directly: they change during typing, and Vue stays off
// that path, as ADR-0004 explains.
function showLive(stats: LiveStats): void {
  // Backspace over the border of a fifth does not take the paint away again.
  stepFigure(Math.max(fifths, fifthsDone(stats.progress, isTimed)), faded);
  if (timeEl.value) {
    // A countdown rounds up, so it reaches 00:00 only when the time is really over.
    timeEl.value.textContent = clockText(
      (isTimed ? Math.ceil(stats.seconds) : Math.floor(stats.seconds)) * 1000,
    );
    const nowEnding = isTimed && stats.seconds <= ENDING_SECONDS;
    if (nowEnding !== ending) {
      ending = nowEnding;
      timeEl.value.classList.toggle("is-ending", nowEnding);
    }
  }
  if (wpmEl.value) {
    wpmEl.value.textContent =
      stats.wpm > 0 ? String(Math.round(stats.wpm)) : "—";
  }
  if (accuracyEl.value) {
    accuracyEl.value.textContent =
      stats.accuracy === null ? "—" : `${Math.round(stats.accuracy)}%`;
  }
  if (recoveryEl.value && recoverySymbolEl.value) {
    // A symbol that cost nothing reads 0 ms rather than a gain.
    const slowest = stats.recovery ?? null;
    recoveryEl.value.textContent =
      slowest === null ? "—" : `${Math.max(0, Math.round(slowest.ms))} ms`;
    recoverySymbolEl.value.textContent =
      slowest === null ? "symbols" : slowest.symbol;
  }
  if (targetEl.value && stats.target !== undefined) {
    targetEl.value.textContent = String(stats.target);
  }
  if (barEl.value && runEl.value) {
    barEl.value.style.setProperty("--v", stats.progress.toFixed(4));
    runEl.value.setAttribute(
      "aria-valuenow",
      String(Math.round(stats.progress * 100)),
    );
  }
}

function showMessage(kind: MessageKind | null): void {
  const el = noticeEl.value;
  if (el) {
    el.dataset.level = kind === null ? "" : MESSAGES[kind].level;
    el.textContent = kind === null ? "" : MESSAGES[kind].text;
  }
}

function open(): void {
  session?.dispose();
  showMessage(null);
  const next = new TypingSession({
    plan,
    settings: { ...settings.settings },
    appVersion: app.info?.version ?? "unknown",
    send: appendEvents,
    callbacks: {
      live: showLive,
      message: showMessage,
      paused: onPaused,
      ended: (sid, reason, saved) => {
        if (reason === "completed") {
          stepFigure(FIFTHS, false);
        }
        void onEnded(next, sid, saved);
      },
    },
  });
  const stream = streamEl.value as HTMLElement;
  next.attachView(
    isZen
      ? new ZenRenderer(stream)
      : new TextRenderer(windowEl.value as HTMLElement, stream, next.engine, {
          blind: isBlind,
          code: isCode,
        }),
  );
  session = next;
  setActiveSession(next);
  stepFigure(0, false);
  showLive({
    seconds: plan.seconds ?? 0,
    wpm: 0,
    accuracy: null,
    progress: isTimed ? 1 : 0,
    target: challenge?.kind === "speed_ladder" ? challenge.start : undefined,
  });
}

function onPaused(reason: PauseReason): void {
  pauseText.value = PAUSE_TEXT[reason];
  stepFigure(fifths, true);
  const dialog = dialogEl.value;
  if (!dialog) {
    return;
  }
  dialog.showModal();
  dialog.focus();
  resumeFocus = setTimeout(() => {
    resumeFocus = null;
    if (dialog.open) {
      resumeEl.value?.focus();
    }
  }, RESUME_FOCUS_DELAY_MS);
}

function closeDialog(): void {
  if (resumeFocus !== null) {
    clearTimeout(resumeFocus);
    resumeFocus = null;
  }
  dialogEl.value?.close();
}

async function onEnded(
  ended: TypingSession,
  sid: string | null,
  saved: boolean,
): Promise<void> {
  setActiveSession(null);
  if (
    sid !== null &&
    plan.importOffset !== undefined &&
    plan.source.kind === "import"
  ) {
    // Progress is a convenience, so a failure here only means starting a little earlier next time.
    await saveImportOffset(
      plan.source.id,
      plan.importOffset + ended.engine.cursor,
    ).catch(() => {});
  }
  if (closed) {
    return;
  }
  if (restarting) {
    restarting = false;
    open();
    return;
  }
  void store.ended(sid, ended.engine.cursor, saved, skipped);
}

function onKeyDown(event: KeyboardEvent): void {
  session?.handleKeyDown(event);
}
function onKeyUp(event: KeyboardEvent): void {
  session?.handleKeyUp(event);
}
function onBlur(): void {
  session?.handleBlur();
}

function resume(): void {
  closeDialog();
  stepFigure(fifths, false);
  session?.resume();
}

function restart(): void {
  closeDialog();
  restarting = true;
  void session?.finish("aborted");
}

/** Leaves the test for Home. Whatever was typed stays in the journal, as with any session. */
function skipTest(): void {
  skipped = true;
  void session?.finish("aborted");
}

function endSession(): void {
  closeDialog();
  // Zen has no end of its own, so ending it here is how it completes.
  void session?.finish(isZen ? "completed" : "aborted");
}

onMounted(async () => {
  // Wrapping is measured, so it has to happen with the real font.
  try {
    await document.fonts.load(
      isCode || isSymbols
        ? '400 21px "JetBrains Mono"'
        : '500 30px "Piazzolla"',
    );
  } catch {
    // The fallback font still works, and a resize would remeasure anyway.
  }
  if (closed) {
    return;
  }
  open();
  // Now the lines are placed, so it is known how much room there is above them. The text of Zen has the
  // whole window, and its old lines fade out under the figure.
  if (!isZen) {
    paper.keepAbove(windowEl.value ?? null);
  }
  window.addEventListener("keydown", onKeyDown, { capture: true });
  window.addEventListener("keyup", onKeyUp, { capture: true });
  window.addEventListener("blur", onBlur);
});

onBeforeUnmount(() => {
  closed = true;
  paper.keepAbove(null);
  if (resumeFocus !== null) {
    clearTimeout(resumeFocus);
  }
  window.removeEventListener("keydown", onKeyDown, { capture: true });
  window.removeEventListener("keyup", onKeyUp, { capture: true });
  window.removeEventListener("blur", onBlur);
  session?.dispose();
  setActiveSession(null);
  progress.clearBand();
});
</script>

<template>
  <main class="app" :class="{ 'app--zen': isZen }">
    <PaperFigure :figure="opening" still />
    <h1 class="visually-hidden">{{ title }}</h1>
    <header class="bar">
      <div class="bar__group">
        <span class="bar__mode">{{ modeName }}</span>
        <span v-if="plan.focus" class="bar__detail"
          >Focus on
          <b
            v-for="gram in plan.focus"
            :key="gram"
            class="gram"
            :class="{ 'gram--code': isSymbols }"
            >{{ gram }}</b
          ></span
        >
        <span
          v-else-if="plan.detail && !challenge"
          class="bar__detail"
          :title="plan.detail"
          >{{ plan.detail }}</span
        >
        <span v-for="tag in tags" :key="tag" class="tag">{{ tag }}</span>
      </div>
      <div class="bar__group">
        <span v-if="indents" class="bar__indents">{{ indents }}</span>
        <template v-if="!isZen">
          <span
            v-if="showsRecovery"
            class="stat stat--live"
            title="Time lost in the four presses after a symbol, against the rest of this session"
            ><b ref="recoveryEl" /> recovery after
            <span ref="recoverySymbolEl" class="code-char"
          /></span>
          <span v-if="isTimed" class="stat">
            <b ref="timeEl" :data-limit="plan.seconds" />
            left
          </span>
          <span v-else class="stat stat--live"><b ref="timeEl" /></span>
          <span v-if="isLadder" class="stat"
            >Target <b ref="targetEl" /> WPM</span
          >
          <!-- Blind mode hides how it is going until the end. -->
          <template v-if="!isBlind">
            <span class="stat stat--live"><b ref="wpmEl" /> WPM</span>
            <span class="stat stat--live"><b ref="accuracyEl" /> accuracy</span>
          </template>
        </template>
        <span>Esc to pause</span>
      </div>
    </header>
    <section class="stage" aria-label="Text to type">
      <div
        v-if="!isZen"
        ref="runEl"
        class="run"
        :class="{ 'run--limit': isTimed }"
        role="progressbar"
        :aria-label="runLabel"
        aria-valuemin="0"
        aria-valuemax="100"
      >
        <i ref="barEl" />
      </div>
      <div
        ref="windowEl"
        class="window"
        :class="{
          'window--zen': isZen,
          'window--code': isCode,
          'window--symbols': isSymbols,
        }"
      >
        <div ref="streamEl" class="stream" />
      </div>
      <div class="slot">
        <p ref="noticeEl" class="notice" role="status" data-level="" />
        <p v-if="isTest" class="source">
          Errors are fine, this only sets a baseline.
          <a class="link" href="#" @click.prevent="skipTest">Skip the test</a>
        </p>
        <p v-else-if="challenge || plan.caption" class="source">
          <!-- The rule stands here, where a whole sentence fits at every window size. -->
          <b v-if="challenge">{{ plan.detail }}</b>
          <template v-if="plan.file"
            ><span class="source__file" :title="plan.file">{{ plan.file }}</span
            >.</template
          >
          {{ plan.caption }}
        </p>
      </div>
    </section>
    <!-- Rewards are rare, so Vue may draw them. They take no focus and move no layout. -->
    <div class="deck gam">
      <div class="rewards" aria-live="polite">
        <div
          v-for="item in progress.band"
          :key="item.key"
          class="reward"
          :class="{
            'reward--level': item.lines.level,
            'reward--right': item.lines.side === 'right' && !item.lines.level,
          }"
          @animationend="progress.dismiss(item.key)"
        >
          <b
            ><StreakFlame v-if="item.lines.flame" lit />
            {{ item.lines.title }}</b
          >
          <span v-if="item.lines.text">{{ item.lines.text }}</span>
        </div>
      </div>
    </div>
    <dialog
      ref="dialogEl"
      class="pause"
      aria-label="Paused"
      tabindex="-1"
      @cancel.prevent="resume"
    >
      <h2>Paused</h2>
      <p>{{ pauseText }}</p>
      <div class="row">
        <button
          ref="resumeEl"
          type="button"
          class="btn btn--primary"
          @click="resume"
        >
          Resume
        </button>
        <button v-if="!isZen" type="button" class="btn" @click="restart">
          Restart
        </button>
        <button type="button" class="btn btn--quiet" @click="endSession">
          End session
        </button>
      </div>
    </dialog>
  </main>
</template>
