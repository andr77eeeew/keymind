import { Batcher } from "./batcher";
import {
  classifyKey,
  HeldModifiers,
  isAppShortcut,
  type KeyInput,
} from "./classify";
import { placedPositions } from "./code";
import { TypingEngine } from "./engine";
import { Messages, type MessageKind } from "./messages";
import { probe } from "./probe";
import { RecoveryMeter, type Slowest } from "./recovery";
import type { TextView } from "./renderer";
import {
  SCHEMA_VERSION,
  type ChallengeRule,
  type GhostStep,
  type EndReason,
  type JournalEvent,
  type KeystrokeEvent,
  type SessionPlan,
  type SessionStarted,
  type Settings,
} from "./types";

const LAYOUT = "en-qwerty";
const LIVE_INTERVAL_MS = 500;
/** The time limit, the speed ladder and the ghost's marker all move on this tick. */
const TICK_MS = 100;
/** The ladder's ring of press times is compacted once this many old entries pile up. */
const RING_COMPACT = 1024;
/** A wrong key is often just a slip, so the message waits to see if the next one is right. */
const STOP_MESSAGE_DELAY_MS = 600;
const BACKSPACE_MESSAGE_MS = 3000;

export interface SessionEventLike extends KeyInput {
  timeStamp: number;
  preventDefault(): void;
  getModifierState?(key: string): boolean;
}

export interface LiveStats {
  /** Seconds of active typing, or the seconds left in a timed session. */
  seconds: number;
  wpm: number;
  /** Percent, `null` before the first press and in Zen. */
  accuracy: number | null;
  /** From 0 to 1: how much of the text is done, or how much of the time is left. */
  progress: number;
  /** The target WPM of the speed ladder now. */
  target?: number;
  /** In code: the symbol that cost the most time after it, once it has enough windows. */
  recovery?: Slowest | null;
}

type Ladder = Extract<ChallengeRule, { kind: "speed_ladder" }>;

/** The ladder's target after `elapsedMs` of active typing: it climbs by a step every step time. */
export function ladderTarget(rule: Ladder, elapsedMs: number): number {
  return rule.start + rule.step * Math.floor(elapsedMs / (rule.every * 1000));
}

export type PauseReason = "esc" | "blur";

export interface SessionCallbacks {
  live(stats: LiveStats): void;
  /** The one message the slot shows now, reported only when it changes. */
  message(kind: MessageKind | null): void;
  /** Esc or a lost focus. The view shows the pause dialog. */
  paused(reason: PauseReason): void;
  /**
   * The session is over. `sid` is null if no press was ever made, and `saved` is false if the
   * last events have not reached the disk yet.
   */
  ended(sid: string | null, reason: EndReason, saved: boolean): void;
}

/** A view for free typing, where text only grows at the end. */
export interface ZenView {
  append(key: string): void;
  backspace(): boolean;
  dispose(): void;
}

export interface SessionDeps {
  plan: SessionPlan;
  settings: Settings;
  appVersion: string;
  send(events: JournalEvent[]): Promise<void>;
  callbacks: SessionCallbacks;
  now?(): number;
  newId?(): string;
  wallClock?(): string;
}

/**
 * Connects a key press to the engine, the view and the journal. All state here is plain data, and
 * Vue never runs on this path. The live figures are written by a timer, not by the press.
 */
export class TypingSession {
  readonly engine: TypingEngine;
  private view: TextView | ZenView | null = null;
  private readonly plan: SessionPlan;
  private readonly settings: Settings;
  private readonly appVersion: string;
  private readonly callbacks: SessionCallbacks;
  private readonly now: () => number;
  private readonly newId: () => string;
  private readonly wallClock: () => string;
  private readonly batcher: Batcher<JournalEvent>;
  private readonly held = new HeldModifiers();

  private sid: string | null = null;
  private seq = 0;
  private t0 = 0;
  private lastPressT = 0;
  private pausedBeforeLastPress = 0;
  private zenLength = 0;
  private pausedAt: number | null = null;
  private pausedTotal = 0;
  private chars = 0;
  private correct = 0;
  private readonly messages: Messages;
  private stopMessage: ReturnType<typeof setTimeout> | null = null;
  private backspaceMessage: ReturnType<typeof setTimeout> | null = null;
  private ended = false;
  private liveTimer: ReturnType<typeof setInterval> | null = null;
  private tickTimer: ReturnType<typeof setInterval> | null = null;
  /** No errors and Sudden death end at the first wrong press. */
  private readonly endsOnError: boolean;
  private readonly ladder: Ladder | null;
  /** Enter and Tab are characters only where the text has them. */
  private readonly takesEnter: boolean;
  private readonly takesTab: boolean;
  /** Active times of correct presses, oldest first from `ringHead`, for the ladder's speed. */
  private ring: number[] = [];
  private ringHead = 0;
  /** The step of the ghost's trace shown now, and the position its marker stands on. */
  private ghostStep = -1;
  private ghostCursor = 0;
  /** Only code shows the recovery figure, so other modes do not pay for it. */
  private readonly recovery: RecoveryMeter | null;

  constructor(deps: SessionDeps) {
    this.plan = deps.plan;
    const challenge = deps.plan.challenge;
    // A challenge has its own rule for errors, and the journal records the policy it really ran.
    this.settings = challenge
      ? { ...deps.settings, on_error: "continue" }
      : deps.settings;
    this.endsOnError =
      challenge?.kind === "no_errors" || challenge?.kind === "sudden_death";
    this.ladder = challenge?.kind === "speed_ladder" ? challenge : null;
    this.appVersion = deps.appVersion;
    this.callbacks = deps.callbacks;
    this.now = deps.now ?? (() => performance.now());
    this.newId = deps.newId ?? (() => crypto.randomUUID());
    this.wallClock = deps.wallClock ?? localTimestamp;
    const { text } = deps.plan;
    this.takesEnter = this.isZen || text.includes("\n");
    this.takesTab = text.includes("\t");
    this.engine = new TypingEngine(
      text,
      this.settings.on_error,
      deps.plan.mode === "code" ? placedPositions(text, this.settings) : null,
    );
    // Symbols closes no brackets by itself: typing them is what it trains.
    this.recovery =
      deps.plan.mode === "code" || deps.plan.mode === "symbols"
        ? new RecoveryMeter()
        : null;
    this.messages = new Messages(deps.callbacks.message);
    this.batcher = new Batcher(deps.send, {
      onHealthChange: (healthy) => this.messages.set("disk", !healthy),
    });
    if (deps.plan.seconds !== undefined) {
      this.messages.set("ready", true);
    }
  }

  get isZen(): boolean {
    return this.plan.mode === "zen";
  }

  get started(): boolean {
    return this.sid !== null;
  }

  get isPaused(): boolean {
    return this.pausedAt !== null;
  }

  get sessionId(): string | null {
    return this.sid;
  }

  attachView(view: TextView | ZenView): void {
    this.view = view;
    if (this.plan.ghost && "moveGhost" in view) {
      view.moveGhost(this.ghostCursor);
    }
  }

  handleKeyDown(event: SessionEventLike): void {
    const handlerStart = probe ? performance.now() : 0;
    this.held.press(event.code);
    if (this.ended) {
      return;
    }
    if (this.isPaused) {
      // The dialog owns the keyboard, so Space and Enter must reach its buttons. A held Esc must
      // not close the dialog that its first press opened.
      if (isAppShortcut(event) || (event.repeat && event.key === "Escape")) {
        event.preventDefault();
      }
      return;
    }
    this.noteCapsLock(event);
    const decision = classifyKey(event);

    switch (decision.action) {
      case "char":
        event.preventDefault();
        this.onChar(event, decision.key);
        break;
      case "backspace":
        event.preventDefault();
        this.onBackspace(event);
        break;
      case "enter":
        event.preventDefault();
        if (this.takesEnter) {
          this.onChar(event, "\n");
        }
        break;
      case "tab":
        event.preventDefault();
        if (this.takesTab) {
          this.onChar(event, "\t");
        }
        break;
      case "modifier":
        if (this.started) {
          this.push(this.keystrokeBase(event, "modifier"));
        }
        break;
      case "layout":
        event.preventDefault();
        this.messages.set("layout", true);
        if (this.started) {
          this.push({
            ...this.keystrokeBase(event, "char"),
            key: decision.key,
            ignored: "layout",
          });
        }
        break;
      case "escape":
        event.preventDefault();
        this.pause("esc");
        break;
      case "none":
        if (decision.block) {
          event.preventDefault();
        }
        break;
    }
    if (probe) {
      probe.key(event.timeStamp, handlerStart, performance.now());
    }
  }

  handleKeyUp(
    event: Pick<SessionEventLike, "code" | "getModifierState">,
  ): void {
    this.held.release(event.code);
    if (!this.ended) {
      this.noteCapsLock(event);
    }
  }

  /** A blur pauses a running session, because no typing happens while another window has focus. */
  handleBlur(): void {
    this.held.reset();
    if (this.started) {
      this.pause("blur");
    }
  }

  pause(reason: PauseReason = "esc"): void {
    if (this.ended || this.isPaused) {
      return;
    }
    const at = this.now();
    this.pausedAt = at;
    this.stopTimers();
    this.recovery?.breakOff();
    if (this.started) {
      this.push({
        v: SCHEMA_VERSION,
        type: "session_paused",
        sid: this.sid as string,
        seq: this.nextSeq(),
        t: this.time(at),
      });
      this.batcher.flushSoon();
    }
    this.callbacks.paused(reason);
  }

  resume(): void {
    if (this.ended || this.pausedAt === null) {
      return;
    }
    const at = this.now();
    this.pausedTotal += at - this.pausedAt;
    this.pausedAt = null;
    if (this.started) {
      this.push({
        v: SCHEMA_VERSION,
        type: "session_resumed",
        sid: this.sid as string,
        seq: this.nextSeq(),
        t: this.time(at),
      });
      this.startTimers();
    }
  }

  /** Ends the session and waits until every event is on disk. */
  async finish(reason: EndReason): Promise<void> {
    if (this.ended) {
      return;
    }
    this.ended = true;
    this.stopTimers();
    if (this.started) {
      this.push({
        v: SCHEMA_VERSION,
        type: "session_ended",
        sid: this.sid as string,
        seq: this.nextSeq(),
        t: this.lastPressT,
        reason,
        duration: this.activeUntilLastPress(),
      });
    }
    this.clearMessageTimers();
    let saved = true;
    try {
      await this.batcher.drain();
    } catch {
      // The summary says so. The batcher keeps retrying in the background.
      saved = false;
    }
    this.callbacks.ended(this.sid, reason, saved);
  }

  /** Stops timers and the view. `finish` must have run if anything was typed. */
  dispose(): void {
    this.stopTimers();
    this.clearMessageTimers();
    this.view?.dispose();
    this.view = null;
  }

  private onChar(event: SessionEventLike, key: string): void {
    if (this.sid === null) {
      this.begin(event);
    }
    this.messages.set("layout", false);
    this.clearBackspaceMessage();

    const base = this.keystrokeBase(event, "char");
    this.notePress(base.t);
    this.chars += 1;

    if (this.isZen) {
      (this.view as ZenView | null)?.append(key);
      this.correct += 1;
      this.push({ ...base, key, pos: this.zenLength });
      this.zenLength += 1;
      return;
    }

    const result = this.engine.type(key);
    if (result === null) {
      return;
    }
    if (result.correct) {
      this.correct += 1;
      this.clearStopMessage();
      if (this.ladder) {
        this.ring.push(base.t - this.pausedTotal);
      }
    } else if (this.settings.on_error === "stop" && this.stopMessage === null) {
      this.stopMessage = setTimeout(() => {
        this.stopMessage = null;
        this.messages.set("stop", true);
      }, STOP_MESSAGE_DELAY_MS);
    }
    (this.view as TextView | null)?.moveCursor(this.engine.cursor);
    this.recovery?.press(base.t, result.expected, result.correct);
    this.push({
      ...base,
      key,
      expected: result.expected,
      correct: result.correct,
      pos: result.pos,
    });
    // A run its own rule ended counts as completed: it went as far as it could.
    if (this.engine.finished || (this.endsOnError && !result.correct)) {
      void this.finish("completed");
    }
  }

  private onBackspace(event: SessionEventLike): void {
    if (!this.started) {
      return;
    }
    const base = this.keystrokeBase(event, "backspace");

    if (this.isZen) {
      if ((this.view as ZenView | null)?.backspace()) {
        this.notePress(base.t);
        this.zenLength -= 1;
        this.push({ ...base, pos: this.zenLength });
      }
      return;
    }

    // The block belongs to the adaptive mode, where the brain wants the first attempt (SPEC).
    if (
      this.settings.backspace === "blocked" &&
      this.plan.mode === "adaptive"
    ) {
      // Corrections are off, so the press is recorded and changes nothing.
      this.push({ ...base, ignored: "policy" });
      this.showBackspaceMessage();
      return;
    }
    const cleared = this.engine.backspace();
    if (cleared === null) {
      return;
    }
    this.notePress(base.t);
    this.clearStopMessage();
    this.recovery?.breakOff();
    (this.view as TextView | null)?.moveCursor(this.engine.cursor);
    this.push({ ...base, pos: cleared });
  }

  private begin(event: SessionEventLike): void {
    this.sid = this.newId();
    this.t0 = event.timeStamp;
    this.messages.set("ready", false);
    const started: SessionStarted = {
      v: SCHEMA_VERSION,
      type: "session_started",
      sid: this.sid,
      seq: this.nextSeq(),
      ts: this.wallClock(),
      mode: this.plan.mode,
      layout: LAYOUT,
      source: this.plan.source,
      settings: this.settings,
      app: this.appVersion,
    };
    if (this.plan.challenge) {
      started.challenge = this.plan.challenge;
    }
    if (this.plan.ghost) {
      started.ghost = this.plan.ghost.sid;
    }
    this.push(started);
    this.startTimers();
  }

  private keystrokeBase(
    event: SessionEventLike,
    kind: KeystrokeEvent["kind"],
  ): KeystrokeEvent {
    const mods = this.held.snapshot(
      kind === "modifier" ? event.code : undefined,
    );
    const stroke: KeystrokeEvent = {
      v: SCHEMA_VERSION,
      type: "keystroke",
      sid: this.sid as string,
      seq: this.nextSeq(),
      t: roundTime(event.timeStamp - this.t0),
      kind,
      code: event.code,
    };
    if (mods) {
      stroke.mods = mods;
    }
    return stroke;
  }

  private notePress(t: number): void {
    this.lastPressT = t;
    this.pausedBeforeLastPress = this.pausedTotal;
  }

  private push(event: JournalEvent): void {
    this.batcher.push(event);
  }

  private nextSeq(): number {
    this.seq += 1;
    return this.seq;
  }

  private time(at: number): number {
    return roundTime(at - this.t0);
  }

  private activeElapsedMs(at: number): number {
    return Math.max(0, at - this.t0 - this.pausedTotal);
  }

  /** Mirrors the duration in `stats`: from the first press to the last, without pauses. */
  private activeUntilLastPress(): number {
    return roundTime(Math.max(0, this.lastPressT - this.pausedBeforeLastPress));
  }

  private startTimers(): void {
    this.stopTimers();
    const timed = this.plan.seconds !== undefined;
    // With the figures off and no limit, nothing on the screen would change. The ladder always
    // shows its target.
    if (
      !this.isZen &&
      (timed || this.ladder !== null || this.settings.live_figures)
    ) {
      this.liveTimer = setInterval(() => this.reportLive(), LIVE_INTERVAL_MS);
      this.reportLive();
    }
    if (timed || this.ladder !== null || this.plan.ghost) {
      this.tickTimer = setInterval(() => this.tick(), TICK_MS);
    }
  }

  private stopTimers(): void {
    if (this.liveTimer !== null) {
      clearInterval(this.liveTimer);
      this.liveTimer = null;
    }
    if (this.tickTimer !== null) {
      clearInterval(this.tickTimer);
      this.tickTimer = null;
    }
  }

  private reportLive(): void {
    const elapsed = this.activeElapsedMs(this.now());
    const limit = this.plan.seconds;
    const seconds =
      limit !== undefined
        ? Math.max(0, limit - elapsed / 1000)
        : elapsed / 1000;
    this.callbacks.live({
      seconds,
      progress:
        limit !== undefined
          ? seconds / limit
          : this.engine.cursor / this.plan.text.length,
      // Below a second the figure is noise.
      wpm: elapsed >= 1000 ? this.correct / 5 / (elapsed / 60000) : 0,
      accuracy:
        this.isZen || this.chars === 0
          ? null
          : (this.correct / this.chars) * 100,
      target: this.ladder ? ladderTarget(this.ladder, elapsed) : undefined,
      recovery: this.recovery?.slowest(),
    });
  }

  /** Work that follows the clock rather than the keys. A few comparisons, never a DOM read. */
  private tick(): void {
    const elapsed = this.activeElapsedMs(this.now());
    if (
      this.plan.seconds !== undefined &&
      elapsed >= this.plan.seconds * 1000
    ) {
      void this.finish("completed");
      return;
    }
    if (this.ladder && this.ladderFell(this.ladder, elapsed)) {
      void this.finish("completed");
      return;
    }
    if (this.plan.ghost) {
      this.moveGhost(this.plan.ghost.trace, elapsed);
    }
  }

  /**
   * True when the speed over the last window is under the target. Nothing is checked before one
   * whole window has passed. Old presses leave the ring from its head, so each costs O(1) once.
   */
  private ladderFell(rule: Ladder, elapsed: number): boolean {
    const windowMs = rule.window * 1000;
    if (elapsed < windowMs) {
      return false;
    }
    const from = elapsed - windowMs;
    while (
      this.ringHead < this.ring.length &&
      this.ring[this.ringHead] <= from
    ) {
      this.ringHead += 1;
    }
    if (this.ringHead >= RING_COMPACT) {
      this.ring = this.ring.slice(this.ringHead);
      this.ringHead = 0;
    }
    const count = this.ring.length - this.ringHead;
    const wpm = count / 5 / (windowMs / 60_000);
    return wpm < ladderTarget(rule, elapsed);
  }

  /** The ghost starts with the first press and walks its trace on the clock. */
  private moveGhost(trace: GhostStep[], elapsed: number): void {
    let step = this.ghostStep;
    while (step + 1 < trace.length && trace[step + 1].t <= elapsed) {
      step += 1;
    }
    if (step === this.ghostStep) {
      return;
    }
    this.ghostStep = step;
    const cursor = trace[step].cursor;
    if (cursor !== this.ghostCursor) {
      this.ghostCursor = cursor;
      (this.view as TextView | null)?.moveGhost(cursor);
    }
  }

  private noteCapsLock(
    event: Pick<SessionEventLike, "getModifierState">,
  ): void {
    if (event.getModifierState) {
      this.messages.set("caps", event.getModifierState("CapsLock"));
    }
  }

  private showBackspaceMessage(): void {
    this.clearBackspaceMessage();
    this.messages.set("backspace", true);
    this.backspaceMessage = setTimeout(() => {
      this.backspaceMessage = null;
      this.messages.set("backspace", false);
    }, BACKSPACE_MESSAGE_MS);
  }

  private clearBackspaceMessage(): void {
    if (this.backspaceMessage !== null) {
      clearTimeout(this.backspaceMessage);
      this.backspaceMessage = null;
      this.messages.set("backspace", false);
    }
  }

  private clearStopMessage(): void {
    if (this.stopMessage !== null) {
      clearTimeout(this.stopMessage);
      this.stopMessage = null;
    }
    this.messages.set("stop", false);
  }

  private clearMessageTimers(): void {
    if (this.stopMessage !== null) {
      clearTimeout(this.stopMessage);
      this.stopMessage = null;
    }
    if (this.backspaceMessage !== null) {
      clearTimeout(this.backspaceMessage);
      this.backspaceMessage = null;
    }
  }
}

function roundTime(ms: number): number {
  return Math.round(ms * 1000) / 1000;
}

/** Local time with its offset, so streaks can use the local date at a later stage. */
function localTimestamp(): string {
  const now = new Date();
  const pad = (n: number, width = 2): string => String(n).padStart(width, "0");
  const offset = -now.getTimezoneOffset();
  const sign = offset >= 0 ? "+" : "-";
  const abs = Math.abs(offset);
  return (
    `${now.getFullYear()}-${pad(now.getMonth() + 1)}-${pad(now.getDate())}` +
    `T${pad(now.getHours())}:${pad(now.getMinutes())}:${pad(now.getSeconds())}` +
    `${sign}${pad(Math.floor(abs / 60))}:${pad(abs % 60)}`
  );
}
