import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { Finger } from "../stats/keyboard";
import type {
  ChallengeRule,
  GhostPlan,
  JournalEvent,
  Mode,
  SessionSummary,
  Settings,
  SymbolSet,
  TextSource,
} from "./types";

// One typed function per Tauri command, so the rest of the UI never spells a command name.

export interface Passage {
  id: string;
  text: string;
  source: string;
  difficulty: number;
}

export interface CleanText {
  text: string;
  removed: number;
}

export interface ImportedText {
  id: string;
  title: string;
  chars: number;
  removed: number;
  offset: number;
}

/** Mirrors `queries::LastSetup`. */
export interface LastSetupRow {
  mode: string;
  sid: string;
  ts: string;
  source: TextSource | null;
  this_device: boolean;
}

/** Mirrors `ProjectorStatus`, as far as the UI needs it. */
export type StatsStatus =
  | { state: "working" | "rebuilding" }
  | { state: "idle" }
  | { state: "failed"; message: string };

/** Mirrors `queries::KeyRow`. */
export interface KeyRow {
  layout: string;
  code: string;
  presses: number;
  samples: number;
  mean_ms: number | null;
  errors: number;
}

/** Mirrors `queries::BigramRow`. */
export interface BigramRow {
  layout: string;
  first: string;
  second: string;
  presses: number;
  samples: number;
  mean_ms: number | null;
  errors: number;
  last_date: string;
}

/** Mirrors `queries::DayRow`. */
export interface DayRow {
  date: string;
  /** Code sessions have rows of their own, so the trends show text or code. */
  code: boolean;
  sessions: number;
  duration_ms: number;
  wpm: number | null;
  accuracy: number | null;
  rhythm: number | null;
}

export interface StatsRecord {
  value: number;
  sid: string;
  date: string;
}

/** Speed and accuracy records count text only, since code is slower by nature. */
export interface Records {
  best_wpm: StatsRecord | null;
  best_accuracy: StatsRecord | null;
  /** The best completed session after the symbol with the most windows of all time. */
  fastest_recovery: RecoveryRecord | null;
}

export interface RecoveryRecord extends StatsRecord {
  symbol: string;
}

/** Mirrors `queries::Recovery`: the symbol that cost a session the most time after it. */
export interface Recovery {
  symbol: string;
  ms: number;
  windows: number;
}

export interface ErrorKinds {
  substitutions: number;
  omissions: number;
  transpositions: number;
}

/** Mirrors `queries::SessionDetails` (ADR-0017). */
export interface SessionDetails extends ErrorKinds {
  /** The right key with the wrong Shift. */
  shift_errors: number;
  /** `null` without a symbol of enough windows. */
  recovery: Recovery | null;
}

/** Mirrors `queries::SymbolRow`: a symbol over the period. */
export interface SymbolRow {
  symbol: string;
  presses: number;
  samples: number;
  mean_ms: number | null;
  errors: number;
  shift_errors: number;
  windows: number;
  /** `null` below the windows a period needs. */
  recovery_ms: number | null;
  /** Slower than the plain character of its key, for a character that needs Shift. */
  shift_cost_ms: number | null;
}

/** Mirrors `queries::MinuteRow`. The UI decides how many sessions are enough. */
export interface MinuteRow {
  /** From 1. */
  minute: number;
  sessions: number;
  accuracy: number;
}

/** Mirrors `queries::SessionTarget`: what an adaptive session measured on one target. */
export interface SessionTarget {
  gram: string;
  /** `null` when the brain knew too little about it at the start. */
  before_ms: number | null;
  /** The same estimate for the text of this session, which the gain is counted from (ADR-0029). */
  expected_ms: number | null;
  presses: number;
  samples: number;
  /** Mean time in this session, from any number of samples. */
  ms: number | null;
  errors: number;
}

/** Mirrors `queries::SessionRow`. It has every field of a `SessionSummary`. */
export interface SessionRow extends SessionSummary {
  ts: string;
  mode: string;
  source: TextSource | null;
  /** Adaptive sessions only, the focus key first. */
  targets: SessionTarget[];
  /** Only for a single session read for its summary. */
  details: SessionDetails | null;
}

export interface Skipped {
  bad_lines: number;
  unknown: number;
  duplicates: number;
  orphans: number;
}

/** Mirrors `queries::StatsOverview`. Records and recent sessions ignore the period. */
export interface StatsOverview {
  keys: KeyRow[];
  bigrams: BigramRow[];
  days: DayRow[];
  records: Records;
  recent: SessionRow[];
  skipped: Skipped;
  error_kinds: ErrorKinds;
  symbols: SymbolRow[];
  fatigue: MinuteRow[];
}

export function appendEvents(events: JournalEvent[]): Promise<void> {
  return invoke("append_events", { events });
}

export function sessionSummary(sid: string): Promise<SessionSummary | null> {
  return invoke("session_summary", { sid });
}

export function generateWords(
  pool: number,
  count: number,
  seed: number,
): Promise<string> {
  return invoke("generate_words", { pool, count, seed });
}

/** Mirrors `brain::model::Estimate`. */
export interface Estimate {
  ms: number;
  ms_upper: number;
  error: number;
  error_upper: number;
  confidence: number;
  samples: number;
  total_samples: number;
  mastered: boolean;
}

export interface BrainTarget {
  gram: string;
  estimate: Estimate;
  /** The last day it was practised, `YYYY-MM-DD`. */
  last_date: string | null;
  /** Keeps within the bar now, the rule that opens letters. */
  meets_bar: boolean;
}

export type BrainReason = "new" | "slow" | "errors";

/** Mirrors `brain::heuristic::Choice`. */
export interface BrainChoice {
  brain: "heuristic" | "ml";
  /** Chance decided between the two, so the session counts in their comparison (ADR-0031). */
  compare: boolean;
  letters: { open: string[]; next: string | null; new: string[] };
  /** A letter, or two for a transition. */
  focus: string;
  reason: BrainReason;
  targets: BrainTarget[];
  review: BrainTarget[];
  /** What spoke for the choice of the learned model, as shares of the time of its target. */
  why: Record<string, number>;
  /** Every open letter, in the order it opened. */
  open_keys: BrainTarget[];
  chars_per_minute: number;
}

/** The bar a key has to keep within: time in ms, errors from 0 to 1, and samples. */
export interface BrainBar {
  ms: number;
  errors: number;
  samples: number;
}

/** Mirrors `commands::BrainView`. Shares are from 0 to 1. */
export interface BrainView extends BrainChoice {
  shares: { focus: number; review: number; general: number };
  minutes: number;
  bar: BrainBar;
  /** False when the statistics could not be read and the brain started from nothing. */
  informed: boolean;
  /** True once any letter has data. */
  known: boolean;
}

/** Mirrors `commands::AdaptivePlan`. */
export interface AdaptivePlan {
  text: string;
  source: Extract<TextSource, { kind: "adaptive" }>;
  choice: BrainChoice;
  /** False when the statistics could not be read and the brain started from nothing. */
  informed: boolean;
}

/**
 * `today` is the local date, which only the UI knows. `short` is the session of the tray, which
 * lasts five minutes (ADR-0023).
 */
export function nextAdaptive(
  seed: number,
  today: string,
  short: boolean,
): Promise<AdaptivePlan> {
  return invoke("next_adaptive", { seed, today, short });
}

/** Mirrors `brain::symbols::SymbolChoice`. */
export interface SymbolChoice {
  set: SymbolSet;
  focus: string;
  reason: BrainReason;
  /** Every symbol of the set in its order. */
  symbols: BrainTarget[];
}

/** Mirrors `commands::SymbolsPlan`. */
export interface SymbolsPlan {
  text: string;
  source: Extract<TextSource, { kind: "symbols" }>;
  choice: SymbolChoice;
  informed: boolean;
}

/** `count` pieces, or `seconds` when it is set. `today` is the local date. */
export function nextSymbolsSession(
  set: SymbolSet,
  count: number,
  seconds: number | null,
  seed: number,
  today: string,
): Promise<SymbolsPlan> {
  return invoke("next_symbols_session", { set, count, seconds, seed, today });
}

export type BrainSide = "ml" | "heuristic";

/** Mirrors `brain::check::Check`. */
export interface BrainCheck {
  passed: boolean;
  days: number;
  needed_days: number;
  /** The typical error of each forecast in ms, without and with the trees. */
  student_ms: number | null;
  trees_ms: number | null;
}

/** Mirrors `brain::compare::Gain`. Gains are shares of the time of a target: 0.03 is 3% faster. */
export interface BrainGain {
  sessions: number;
  mean: number;
  /** Its standard error, or 0 while it cannot be told. */
  error: number;
}

/** Mirrors `brain::compare::Comparison`. */
export interface BrainComparison {
  ml: BrainGain;
  heuristic: BrainGain;
  looks: number;
  /** Who was ahead at the last look. */
  winner: BrainSide | null;
  /** The lead that a verdict would take now. */
  needed: number | null;
}

/** Mirrors `brain::compare::Week`. `start` is its Monday. */
export interface BrainWeek {
  start: string;
  ml: number | null;
  heuristic: number | null;
}

/** Mirrors `projector::history::Taken`. */
export interface BrainTaken {
  ended: number;
  finished: number;
  wpm: number | null;
}

/** Mirrors `rules::experiments::Experiment`. */
export interface Experiment {
  id: string;
  change: string;
  status: "planned" | "running" | "done";
  result: string;
}

/** Mirrors `commands::BrainReport`. */
export interface BrainReport {
  /** `null` until the first training of this run is over. */
  check: BrainCheck | null;
  comparison: BrainComparison | null;
  weeks: BrainWeek[];
  /** Compared sessions whose seven days are not over. */
  waiting: number;
  sides: Record<BrainSide, BrainTaken>;
  look_every: number;
  looks: number;
  /** Newest first. `null` when the file could not be read. */
  experiments: Experiment[] | null;
}

export function brainReport(): Promise<BrainReport> {
  return invoke("brain_report");
}

export function brainNext(today: string): Promise<BrainView> {
  return invoke("brain_next", { today });
}

export function pickPassage(
  difficulty: number | null,
  seed: number,
): Promise<Passage> {
  return invoke("pick_passage", { difficulty, seed });
}

/** Mirrors `generator::Snippet`. */
export interface Snippet {
  id: string;
  lang: string;
  /** Lines joined with line feeds, indented with spaces. */
  text: string;
  /** Spaces in one level of indent. */
  indent: number;
}

/** A `null` language is any of them, and `avoid` is the snippet typed last. */
export function pickSnippet(
  lang: string | null,
  avoid: string | null,
  seed: number,
): Promise<Snippet> {
  return invoke("pick_snippet", { lang, avoid, seed });
}

/** Mirrors `imports::code::FolderView`. */
export interface CodeFolder {
  id: string;
  name: string;
  path: string;
  /** False when it was moved or deleted, or its drive is not there. */
  found: boolean;
}

export interface LangCount {
  id: string;
  files: number;
}

/** Mirrors `imports::code::OwnSnippet`. */
export interface OwnSnippet {
  lang: string;
  text: string;
  indent: number;
  /** The path inside the folder, for the screen only. */
  file: string;
}

export function listCodeFolders(): Promise<CodeFolder[]> {
  return invoke("list_code_folders");
}

/** The core opens the system dialog. `null` means the user closed it. */
export function addCodeFolder(): Promise<CodeFolder | null> {
  return invoke("add_code_folder");
}

/** Forgets the folder. Its files are not touched. */
export function removeCodeFolder(id: string): Promise<void> {
  return invoke("remove_code_folder", { id });
}

/** The most common language first. It walks through the whole folder. */
export function codeFolderLanguages(id: string): Promise<LangCount[]> {
  return invoke("code_folder_languages", { id });
}

/** `avoid` is the text typed last, as the core gave it. */
export function pickOwnSnippet(
  id: string,
  lang: string | null,
  avoid: string | null,
  seed: number,
): Promise<OwnSnippet> {
  return invoke("pick_own_snippet", { id, lang, avoid, seed });
}

export function cleanText(text: string): Promise<CleanText> {
  return invoke("clean_text", { text });
}

/** The file goes as a raw body, because a JSON array of a whole book would be slow and large. */
export async function importFile(file: File): Promise<ImportedText> {
  const body = new Uint8Array(await file.arrayBuffer());
  return invoke("import_file", body, {
    headers: { "x-file-name": encodeURIComponent(file.name) },
  });
}

export function listImports(): Promise<ImportedText[]> {
  return invoke("list_imports");
}

export function loadImport(id: string): Promise<string> {
  return invoke("load_import", { id });
}

export function saveImportOffset(id: string, offset: number): Promise<void> {
  return invoke("save_import_offset", { id, offset });
}

export function deleteImport(id: string): Promise<void> {
  return invoke("delete_import", { id });
}

export function lastSetups(): Promise<LastSetupRow[]> {
  return invoke("last_setups");
}

export function statsStatus(): Promise<StatsStatus> {
  return invoke("stats_status");
}

/** `fromDate` is the local `YYYY-MM-DD` a period starts on, or `null` for all time. */
export function statsOverview(fromDate: string | null): Promise<StatsOverview> {
  return invoke("stats_overview", { fromDate });
}

export function statsSession(sid: string): Promise<SessionRow | null> {
  return invoke("stats_session", { sid });
}

/** Returns at once. The status events follow the work. */
export function rebuildStats(): Promise<void> {
  return invoke("rebuild_stats");
}

/** The projector reports here while it works. Returns a function that stops listening. */
export function onStatsStatus(
  handler: (status: StatsStatus) => void,
): Promise<() => void> {
  return listen<StatsStatus>("stats-status", (event) => handler(event.payload));
}

/** A training is over, so the next session may be another one. Returns a function that stops. */
export function onBrainLearned(handler: () => void): Promise<() => void> {
  return listen("brain-learned", () => handler());
}

/** Mirrors `rules::levels::Level`. */
export interface Level {
  level: number;
  /** All XP earned. */
  total: number;
  /** XP past the start of this level. */
  into: number;
  /** XP from the start of this level to the next. */
  need: number;
}

/** Mirrors `queries::SessionXp`. */
export interface SessionXp {
  mode: string;
  /** `null` until the session has ended, while its XP can still grow. */
  reason: string | null;
  practice_ms: number;
  accuracy: number | null;
  /** XP for the minutes of practice, before accuracy. */
  base: number;
  /** XP for the gain on the focus key. */
  bonus: number;
  xp: number;
  /** The weekly event that gave it extra XP, how much of `xp` that is, and its title. */
  event: string | null;
  event_xp: number;
  event_title: string | null;
  /** The level this session reached, when it crossed into one. */
  new_level: number | null;
  /** Ids of the achievements the session earned. */
  achievements: string[];
  /** The same achievements, as the rule file names them. */
  earned: EarnedAchievement[];
}

/** Mirrors `commands::Earned`. */
export interface EarnedAchievement {
  id: string;
  title: string;
  tier: Tier;
}

/** 1 bronze, 2 silver, 3 gold, 4 platinum. */
export type Tier = 1 | 2 | 3 | 4;

/** What an achievement meter counts. Mirrors `achievements::Condition::unit`. */
export type AchievementUnit =
  | "sessions"
  | "hours"
  | "days"
  | "level"
  | "quests"
  | "letters"
  | "accuracy"
  | "rhythm"
  | "speed"
  | "percent"
  | "wpm"
  | "minutes"
  | "chars"
  | "ms"
  | "keys"
  | "pairs"
  | "wins";

/** Mirrors `achievements::AchievementView`. A hidden one not yet earned has no title or text. */
export interface Achievement {
  id: string;
  tier: Tier;
  hidden: boolean;
  /** From a weekly event. It is listed only once it is earned. */
  event: boolean;
  title: string | null;
  text: string | null;
  /** When it was granted, RFC 3339. */
  earned: string | null;
  value: number | null;
  goal: number | null;
  unit: AchievementUnit | null;
}

/** Mirrors `commands::Achievements`. */
export interface Achievements {
  board: { items: Achievement[] } | null;
  /** The rule file error, when there is one. */
  error: string | null;
}

/** Mirrors `journal::event::RewardGranted`, with the title the core adds to a quest. */
export interface Reward {
  ts: string;
  id: string;
  kind: "level" | "achievement" | "quest" | "unknown";
  xp?: number;
  title?: string | null;
}

/** Mirrors `rules::streak::Streak`. */
export interface Streak {
  days: number;
  longest: number;
  /** Freezes waiting to save a missed day. */
  freezes: number;
  /** Today already counts. */
  today: boolean;
}

/** Mirrors `rules::goals::Goals`. */
export interface Goals {
  today_minutes: number;
  goal_minutes: number;
  week_sessions: number;
  goal_sessions: number;
  /** `null` with fewer than three days of practice. */
  suggested_minutes: number | null;
}

/** Mirrors `rules::quests::QuestView`. */
export interface Quest {
  id: string;
  period: "daily" | "weekly" | "personal";
  title: string;
  value: number;
  goal: number;
  /** "min", "days", "ms" or nothing for a count. */
  unit: string;
  done: boolean;
  xp: number;
  /** The personal quest's key, its target and its latest time. */
  gram: string | null;
  target_ms: number | null;
  now_ms: number | null;
}

/** Mirrors `rules::quests::QuestBoard`. */
export interface QuestBoard {
  daily: Quest[];
  weekly: Quest[];
  personal: Quest | null;
}

/** Mirrors `projector::progress::Progress`. */
export interface Progress {
  level: Level;
  streak: Streak;
  goals: Goals;
  /** `null` when a rule file has an error, which `quests_error` names. */
  quests: QuestBoard | null;
  quests_error: string | null;
}

/** Mirrors `rules::events::TaskView`. */
export interface EventTask {
  title: string;
  value: number;
  goal: number;
  /** "min", "days", "ms" or nothing for a count. */
  unit: string;
  done: boolean;
}

/** The event of this week. Mirrors `rules::events::EventView`. */
export interface WeekEvent {
  id: string;
  title: string;
  /** Monday and Sunday, "2027-01-04". */
  first: string;
  last: string;
  /** The mode with extra XP, and how many times its XP counts. */
  mode: Mode;
  /** The set of symbols the main task counts, when only one does. */
  set: SymbolSet | null;
  xp: number;
  xp_so_far: number;
  main: EventTask;
  second: EventTask;
  second_xp: number;
  text: string;
  tier: Tier;
  /** When its achievement was granted, this week or in an earlier one. RFC 3339. */
  earned: string | null;
}

/** An event of another week. A past one says how far its main task got. */
export interface EventWeek {
  id: string;
  title: string;
  first: string;
  last: string;
  main: EventTask | null;
}

export interface EventBoard {
  current: WeekEvent | null;
  /** The nearest first. */
  upcoming: EventWeek[];
  /** The latest first. */
  past: EventWeek[];
}

export interface WeeklyEvents {
  board: EventBoard | null;
  /** The rule file error, when there is one. */
  error: string | null;
}

export function weeklyEvents(): Promise<WeeklyEvents> {
  return invoke("weekly_events");
}

/** Level, streak, goals and quests in one read. */
export function progressOverview(): Promise<Progress> {
  return invoke("progress_overview");
}

export function progressLevel(): Promise<Level> {
  return invoke("progress_level");
}

/** `null` until the projector reaches the session. */
export function achievements(): Promise<Achievements> {
  return invoke("achievements");
}

export function sessionXp(sid: string): Promise<SessionXp | null> {
  return invoke("session_xp", { sid });
}

/** A reward the rules engine has just granted. Returns a function that stops listening. */
export function onReward(
  handler: (reward: Reward) => void,
): Promise<() => void> {
  return listen<Reward>("reward", (event) => handler(event.payload));
}

/** Today has just started to count for the streak. `days` is the streak with today in it. */
export function onDayCounted(
  handler: (days: number) => void,
): Promise<() => void> {
  return listen<{ days: number }>("day-counted", (event) =>
    handler(event.payload.days),
  );
}

/** Mirrors `shell::LaunchAction`: what the tray asks the window to do. */
export type LaunchAction = "short_session";

/** Gives the request of the tray once, or null. */
export function takeLaunchAction(): Promise<LaunchAction | null> {
  return invoke("take_launch_action");
}

/** The tray asked for something while the window was open. */
export function onLaunchAction(handler: () => void): Promise<() => void> {
  return listen("launch-action", handler);
}

/** Mirrors `shell::autostart::AutostartState`. */
export type AutostartState = "on" | "off" | "blocked" | "unavailable";

export function autostartState(): Promise<AutostartState> {
  return invoke("autostart_state");
}

/** Mirrors `shell::reminders::ReminderState`. */
export interface ReminderState {
  /** The usual start of a practice day, or null before there are enough days. */
  usual: string | null;
  days_needed: number;
  /** When the reminder comes, or null when quiet hours cover the rest of the day. */
  earliest: string | null;
}

export function reminderState(): Promise<ReminderState> {
  return invoke("reminder_state");
}

/** The tray or another computer changed a setting while the window was open. */
export function onSettingsChanged(
  handler: (settings: Settings) => void,
): Promise<() => void> {
  return listen<Settings>("settings-changed", (event) =>
    handler(event.payload),
  );
}

/** Mirrors `sync::SyncWith`. */
export type SyncWith = "folder" | "git";

/** Mirrors `sync::SyncState` (ADR-0026, ADR-0027). */
export interface SyncState {
  on: boolean;
  with: SyncWith;
  /** Kept while it is not in use, so it can be turned on again. */
  folder: string | null;
  /** The address of the Git repository, kept in the same way. */
  repository: string | null;
  running: boolean;
  /** Git tries a repository, and may have a window open to sign in. */
  connecting: boolean;
  /** The last exchange without an error, in RFC 3339. */
  synced_at: string | null;
  /** This computer and the others that share there, or null before the first exchange since the start. */
  computers: number | null;
  /** Files of other computers that do not match the copies here. */
  diverged: number;
  error: string | null;
  /** The error goes away when the user signs in. */
  sign_in: boolean;
}

export function syncState(): Promise<SyncState> {
  return invoke("sync_state");
}

/** Opens the folder dialog of the system. Null when it was closed without a choice. */
export function chooseSyncFolder(): Promise<SyncState | null> {
  return invoke("choose_sync_folder");
}

/** Takes as long as the user needs to sign in. Nothing changes when it fails. */
export function connectSyncRepository(address: string): Promise<SyncState> {
  return invoke("connect_sync_repository", { address });
}

/** Null turns sync off. A place has to be there before it can be turned on. */
export function setSync(target: SyncWith | null): Promise<SyncState> {
  return invoke("set_sync", { with: target });
}

/** Returns at once. The work is told through `onSyncState`. */
export function syncNow(): Promise<void> {
  return invoke("sync_now");
}

export function onSyncState(
  handler: (state: SyncState) => void,
): Promise<() => void> {
  return listen<SyncState>("sync-state", (event) => handler(event.payload));
}

/** Asks where to save the ZIP and writes it. Null when the dialog was closed without a choice. */
export function exportArchive(): Promise<string | null> {
  return invoke("export_archive");
}

/** Mirrors `archive::Imported` (ADR-0028). */
export interface Imported {
  /** Null when the statistics could not be worked out. The journals are here all the same. */
  sessions: number | null;
  texts: number;
  /** Journal files that do not match the copies here. */
  diverged: number;
}

/** Asks for a ZIP and adds what is not here yet. Null when the dialog was closed without a choice. */
export function importArchive(): Promise<Imported | null> {
  return invoke("import_archive");
}

export function getSettings(): Promise<Settings> {
  return invoke("get_settings");
}

export function setSetting<K extends keyof Settings>(
  key: K,
  value: Settings[K],
): Promise<Settings> {
  return invoke("set_setting", { key, value });
}

/** Mirrors `settings::FirstRun`: the first-launch steps still to show. */
export interface FirstRun {
  theme: boolean;
  test: boolean;
}

export function firstRun(): Promise<FirstRun> {
  return invoke("first_run");
}

/** Mirrors `commands::TestText`. */
export interface TestText {
  text: string;
  passages: string[];
}

export function startingTest(seed: number): Promise<TestText> {
  return invoke("starting_test", { seed });
}

/** The keys of one starting test on their own. Empty until the projector reaches its end. */
export function sessionKeys(sid: string): Promise<KeyRow[]> {
  return invoke("session_keys", { sid });
}

// ---- Challenges and the ghost (ADR-0014) --------------------------------------------------------

export type ChallengeKind = ChallengeRule["kind"];
/** What a challenge result counts. Mirrors `challenges::ChallengeKind::unit`. */
export type ChallengeUnit = "chars" | "percent" | "wpm";

/** Mirrors `challenges::RunResult`. */
export interface RunResult {
  value: number;
  /** Only No errors passes or fails. */
  passed: boolean | null;
}

/** Mirrors `projector::challenges::ChallengeView`. */
export interface ChallengeView {
  id: string;
  title: string;
  text: string;
  kind: ChallengeKind | null;
  unit: ChallengeUnit | null;
  rule: ChallengeRule;
  best: RunResult | null;
  runs: number;
}

/** Mirrors `commands::GhostItem`: a text with a ghost, for the Challenges tab. */
export interface GhostItem {
  sid: string;
  device: string;
  ts: string;
  date: string;
  mode: Mode;
  source: TextSource;
  duration_ms: number;
  wpm: number;
  accuracy: number | null;
  runs: number;
  last_ts: string;
  passage_source: string | null;
}

/** Mirrors `commands::Challenges`. */
export interface Challenges {
  /** `null` when the rule file has an error, which `error` names. */
  board: ChallengeView[] | null;
  ghosts: GhostItem[];
  error: string | null;
}

export function challenges(): Promise<Challenges> {
  return invoke("challenges");
}

/** Mirrors `projector::challenges::Race`. */
export interface Race {
  ghost: string;
  ghost_ms: number;
  duration_ms: number;
  /** `null` when the race was left with Esc. */
  won: boolean | null;
  margin_ms: number;
}

/** Mirrors `commands::ChallengeOfSession`. */
export interface SessionChallenge {
  id: string;
  title: string | null;
  kind: ChallengeKind | null;
  unit: ChallengeUnit | null;
  /** `null` when the run was left with Esc. */
  result: RunResult | null;
  best_before: RunResult | null;
}

/** Mirrors `commands::SessionPlay`. */
export interface SessionPlay {
  challenge: SessionChallenge | null;
  race: Race | null;
  /** The run a new race on this text would be against. */
  ghost: string | null;
}

/** What a summary shows about challenges and races. Empty until the projector reaches it. */
export function sessionPlay(sid: string): Promise<SessionPlay> {
  return invoke("session_play", { sid });
}

/** Mirrors `rules::tips::Tip`: what the last two weeks say, and the presses behind it. */
export type Tip = { presses: number } & (
  | { kind: "slow_finger"; finger: Finger; slower_ms: number }
  | { kind: "slow_hand"; hand: "left" | "right"; slower_ms: number }
  | { kind: "same_finger"; pair: string | null; slower_ms: number }
  | { kind: "recovery"; symbol: string; lost_ms: number }
  | {
      kind: "fatigue";
      minutes: number;
      before: number;
      after: number;
      sessions: number;
    }
);

/** The tip for the session that has just ended, or null when there is nothing worth telling. */
export function sessionTip(): Promise<Tip | null> {
  return invoke("session_tip");
}

/** Mirrors `commands::GhostRace`. */
export interface GhostRace {
  mode: Mode;
  source: TextSource;
  text: string;
  passage_source: string | null;
  ghost: GhostPlan;
}

/** A race on the text of `sid`. `null` when that text cannot be built again as it was. */
export function ghostRace(sid: string): Promise<GhostRace | null> {
  return invoke("ghost_race", { sid });
}
