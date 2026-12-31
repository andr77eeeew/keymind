// Mirrors the journal schema in src-tauri/src/journal/event.rs. See ADR-0003.

import type { FigurePaint, FigureShape } from "../figure/scene";

export const SCHEMA_VERSION = 1;

export type OnError = "continue" | "stop";
export type BackspacePolicy = "allowed" | "blocked";
export type Theme = "light" | "dark" | "system";
/** The figure behind the screens moves, or is drawn once to save power (ADR-0021). */
export type PaperFigure = "live" | "still";
/** The figure behind the text: the one of the mode, or a shape. */
export type TypingFigure = "mode" | FigureShape;
/** Its colour: the usual one of the figure, or a paint. */
export type TypingColour = "figure" | FigurePaint;
export type LetterPolicy = "gradual" | "all";
/** Automatic indents are placed after Enter, so they are not typed. */
export type CodeIndents = "auto" | "typed";
export type CodeIndentWith = "spaces" | "tabs";

/** Mirrors `settings::Settings`. */
export interface Settings {
  on_error: OnError;
  backspace: BackspacePolicy;
  theme: Theme;
  paper_figure: PaperFigure;
  /** The figure shows an import, a rebuild, an error or a reward. The words never depend on it. */
  reactions: boolean;
  typing_figure: TypingFigure;
  typing_colour: TypingColour;
  live_figures: boolean;
  theme_chosen: boolean;
  letters: LetterPolicy;
  /** The learned model may choose adaptive sessions once its check passed (ADR-0031). */
  ml_brain: boolean;
  /** It takes turns with the heuristic, so their results can be compared. */
  compare_brains: boolean;
  test_done: boolean;
  /** Off is the clean mode: no XP, levels or rewards anywhere. */
  gamification: boolean;
  reward_animations: boolean;
  streaks: boolean;
  /** A freeze saves a missed day of the streak. */
  streak_freeze: boolean;
  /** Minutes of practice a day, 1 to 600. */
  goal_minutes: number;
  /** Sessions a week, 1 to 100. */
  goal_sessions: number;
  /** Weekly events, their tab and their extra XP (ADR-0020). Means nothing in the clean mode. */
  events: boolean;
  code_indents: CodeIndents;
  /** Only means something for typed indents. */
  code_indent_with: CodeIndentWith;
  /** Closing brackets place themselves, as in an editor (ADR-0015). */
  code_brackets: boolean;
  /** Indents, line ends and symbols stand out in code. */
  code_symbols: boolean;
  /** Closing the window keeps the app in the tray (ADR-0023). */
  tray: boolean;
  /** Windows starts the app, in the tray. */
  autostart: boolean;
  /** One notification on a day without enough practice (ADR-0024). */
  reminders: boolean;
  /** `smart` follows the usual start of the last practice days. */
  reminder_when: ReminderWhen;
  /** Times of day are "HH:MM", as a time field gives them. */
  reminder_time: string;
  quiet_hours: boolean;
  /** Quiet hours may run past midnight. */
  quiet_from: string;
  quiet_to: string;
  /** One tip after a session (ADR-0025). It has nothing to do with the clean mode. */
  tips: boolean;
}

export type ReminderWhen = "fixed" | "smart";

/** Mirrors `journal::event::Recipe`. */
export interface Recipe {
  v: number;
  /** `heuristic` or `ml`. */
  brain: string;
  /** Chance decided between the two (ADR-0031). */
  compare?: boolean;
  letters: string;
  /** A letter, or two for a transition. */
  focus: string;
  /** Recipes of version 2, from 0 to 1. */
  shares?: { focus: number; review: number };
  review?: string[];
  words: number;
  /** The focus key first, then transitions into it. Early recipes have none. */
  targets?: string[];
  /** Estimates at the start, only for targets with enough samples to know. */
  before: Record<string, number>;
  /** What spoke for the choice of the learned model. */
  why?: Record<string, number>;
}

export type TextSource =
  | {
      kind: "words";
      seed: number;
      pool: number;
      count?: number;
      seconds?: number;
    }
  | { kind: "passage"; id: string; difficulty?: number }
  | { kind: "paste"; chars: number }
  | { kind: "import"; id: string; offset: number }
  | { kind: "zen" }
  /** `lang` is the language asked for, and missing means any. */
  | { kind: "code"; id: string; lang?: string }
  /** A part of a file in one of the user's folders. `typed` is its language (ADR-0016). */
  | { kind: "code_folder"; id: string; typed: string; lang?: string }
  | { kind: "adaptive"; seed: number; recipe: Recipe }
  | { kind: "test"; passages: string[]; seconds: number }
  /** Pieces of code with the symbol the brain chose in focus (ADR-0018). */
  | {
      kind: "symbols";
      seed: number;
      set: SymbolSet;
      focus: string;
      /** The brain's estimate of the focus at the start, in ms, when it knew enough. */
      before?: number;
      count?: number;
      seconds?: number;
    };

/** Mirrors `journal::event::SymbolSet`. */
export type SymbolSet =
  "all" | "brackets" | "operators" | "punctuation" | "digits" | "shift";

/** Mirrors `journal::event::ChallengeRule`: the four kinds the code knows (ADR-0014). */
export type ChallengeRule =
  | { kind: "no_errors" }
  | { kind: "sudden_death"; pool: number }
  | { kind: "blind" }
  | {
      kind: "speed_ladder";
      pool: number;
      /** WPM of the first step. */
      start: number;
      /** WPM added at each step. */
      step: number;
      /** Seconds of each step. */
      every: number;
      /** Seconds the speed is measured over. */
      window: number;
    };

/** Mirrors `journal::event::ChallengeRun`: a challenge as one session ran it. */
export type ChallengeRun = { id: string } & ChallengeRule;

/** Where the ghost's cursor stood from `t`, in ms of active typing since its first press. */
export interface GhostStep {
  t: number;
  cursor: number;
}

/** The run a race is against. Mirrors `commands::GhostRun`. */
export interface GhostPlan {
  sid: string;
  ts: string;
  wpm: number;
  duration_ms: number;
  trace: GhostStep[];
}

export type Mode =
  "adaptive" | "words" | "texts" | "code" | "symbols" | "zen" | "test";
export type EndReason = "completed" | "aborted";

interface SessionEvent {
  v: number;
  sid: string;
  seq: number;
}

export interface SessionStarted extends SessionEvent {
  type: "session_started";
  ts: string;
  mode: Mode;
  layout: string;
  source: TextSource;
  settings: Settings;
  app: string;
  challenge?: ChallengeRun;
  /** The session this one raced. */
  ghost?: string;
  /** The weekly event that gives it extra XP. The core writes it, whatever the window sends. */
  event?: { id: string; xp: number };
}

export interface KeystrokeEvent extends SessionEvent {
  type: "keystroke";
  t: number;
  kind: "char" | "backspace" | "modifier";
  code: string;
  key?: string;
  expected?: string;
  correct?: boolean;
  pos?: number;
  mods?: string[];
  ignored?: "layout" | "policy";
}

export interface SessionMark extends SessionEvent {
  type: "session_paused" | "session_resumed";
  t: number;
}

export interface SessionEnded extends SessionEvent {
  type: "session_ended";
  t: number;
  reason: EndReason;
  duration: number;
}

export type JournalEvent =
  SessionStarted | KeystrokeEvent | SessionMark | SessionEnded;

/** Mirrors `stats::SessionSummary`. */
export interface SessionSummary {
  sid: string;
  reason: string | null;
  duration_ms: number;
  chars: number;
  correct: number;
  backspaces: number;
  cpm: number;
  wpm: number;
  accuracy: number | null;
  rhythm: number | null;
}

/** What a session needs to start. The text is ready before the typing screen opens. */
export interface SessionPlan {
  mode: Mode;
  /** Empty in Zen. */
  text: string;
  source: TextSource;
  /** A time limit for timed Words. */
  seconds?: number;
  /** Shown beside the mode, such as "25 words, top 1,000". Empty in Zen. */
  detail: string;
  /** Letters, transitions or a symbol in focus, shown beside the mode. */
  focus?: string[];
  /** Spaces in one level of indent, for a code session. */
  indent?: number;
  /** The user's own code as the core gave it, so that it does not come twice in a row. */
  ownSnippet?: string;
  /** The user's own file under its folder. A long path is cut on the screen, never the caption. */
  file?: string;
  /** Shown under the text, such as the author of a passage. */
  caption?: string;
  /** Author, title and year of a passage. */
  passageSource?: string;
  /** Where the text starts inside an imported file, to save progress. */
  importOffset?: number;
  /** The length of the whole imported file. */
  importChars?: number;
  /** A challenge session and its title. */
  challenge?: ChallengeRun;
  challengeTitle?: string;
  /** A race against this run. */
  ghost?: GhostPlan;
}
