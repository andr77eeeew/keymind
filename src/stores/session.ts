import { defineStore } from "pinia";
import { computed, ref, shallowRef, watch } from "vue";
import {
  addCodeFolder,
  cleanText,
  codeFolderLanguages,
  deleteImport,
  ghostRace,
  importFile,
  lastSetups,
  listCodeFolders,
  listImports,
  removeCodeFolder,
  sessionSummary,
  statsStatus,
  type CodeFolder,
  type ImportedText,
  type LangCount,
  type LastSetupRow,
  type StatsStatus,
  type WeekEvent,
} from "../typing/api";
import { CODE_LANGS } from "../typing/code";
import {
  buildChallengePlan,
  buildPlan,
  PlanError,
  racePlan,
  type ChallengeStart,
  type SessionSetup,
} from "../typing/plan";
import {
  explainFolderError,
  explainImportError,
  homeChoices,
  mergeUsed,
  type Choice,
  type FailedImport,
  type Used,
} from "../typing/remembered";
import { SYMBOL_SETS } from "../typing/symbols";
import type {
  Mode,
  SessionPlan,
  SessionSummary,
  SymbolSet,
} from "../typing/types";
import { useAppStore } from "./app";
import { useBrainStore } from "./brain";
import { useProgressStore } from "./progress";
import { useReactionsStore } from "./reactions";
import { useSettingsStore } from "./settings";
import { useTestStore } from "./test";

export type WordsBy = "count" | "time";
export type TextSourceChoice = "passage" | "paste" | "import";
export type CodeSourceChoice = "builtin" | "folder";

/** What a summary needs after the plan is gone. */
export interface EndedSession {
  plan: SessionPlan;
  /** How far the cursor came. */
  cursor: number;
  /** False when the last events have not reached the disk. */
  saved: boolean;
}

export interface FailedRow extends FailedImport {
  id: number;
  name: string;
}

/** The choices on the setup screen, the session plan, and the result of the last session. */
export const useSessionStore = defineStore("session", () => {
  const app = useAppStore();
  const reactions = useReactionsStore();

  const mode = ref<Mode>("words");
  const wordsBy = ref<WordsBy>("count");
  const wordCount = ref(25);
  const wordSeconds = ref(60);
  const pool = ref(1000);
  const symbolSet = ref<SymbolSet>("all");
  const symbolsBy = ref<WordsBy>("count");
  const symbolCount = ref(25);
  const symbolSeconds = ref(60);
  const textSource = ref<TextSourceChoice>("passage");
  const difficulty = ref<number | null>(null);
  /** The language of code snippets, or `null` for any. */
  const codeLang = ref<string | null>(null);
  const codeSource = ref<CodeSourceChoice>("builtin");
  const folders = ref<CodeFolder[]>([]);
  const foldersState = ref<"loading" | "ready" | "error">("loading");
  const folderId = ref<string | null>(null);
  /** The language of the user's own code, or `null` for any. */
  const folderLang = ref<string | null>(null);
  /** What the chosen folder has, or `null` while it is read. */
  const langCounts = ref<LangCount[] | null>(null);
  /** From the press of "Add a folder" until the folder is read, with the dialog in between. */
  const addingFolder = ref(false);
  const folderError = ref<string | null>(null);
  /** The fragment typed last. The journal does not name it, so it lasts as long as the app runs. */
  let lastOwnSnippet: string | undefined;
  const pasted = ref("");
  const pasteCheck = ref<{ chars: number; removed: number } | null>(null);
  const imports = ref<ImportedText[]>([]);
  const importId = ref<string | null>(null);
  const libraryState = ref<"loading" | "ready" | "error">("loading");
  /** Names waiting to be imported. The first one is being read. */
  const importing = ref<string[]>([]);
  const failedImports = ref<FailedRow[]>([]);
  /** Notes under a file, such as how many characters were left out. */
  const importNotes = ref<Record<string, string>>({});
  const importError = ref<string | null>(null);

  // A plan can hold a whole book, and Vue must not walk it.
  const plan = shallowRef<SessionPlan | null>(null);
  const ended_ = shallowRef<EndedSession | null>(null);
  const summary = ref<SessionSummary | null>(null);
  const summaryFailed = ref(false);
  const startError = ref<string | null>(null);
  const starting = ref(false);
  /** The starting test could not be prepared, which Home says beside the start. */
  const testFailed = ref(false);
  /** A challenge or a race could not start, said where its button is. */
  const playError = ref<string | null>(null);
  // A failed start is said where it was asked for, and not on the next screen.
  watch(
    () => app.screen,
    () => {
      playError.value = null;
    },
  );

  const rows = ref<LastSetupRow[]>([]);
  /** Sessions that ended in this run, newest first. The projector reaches them a moment later. */
  const localUsed = ref<Used[]>([]);
  const setupsState = ref<"loading" | "ready" | "error">("loading");
  let choicesApplied = false;
  let idleSeen = false;
  let rebuilding = false;

  const used = computed(() => mergeUsed(rows.value, localUsed.value));
  /** Loading and failures show the default setup, because only a readable setup can be stuck. */
  const home = computed(() =>
    homeChoices(
      setupsState.value === "ready" && libraryState.value === "ready"
        ? used.value
        : [],
      imports.value,
      foldersState.value === "ready" ? folders.value : null,
    ),
  );
  /** Nothing typed yet, as opposed to not read yet. */
  const firstSession = computed(
    () => setupsState.value === "ready" && used.value.length === 0,
  );

  const selectedImport = computed(
    () => imports.value.find((item) => item.id === importId.value) ?? null,
  );

  const selectedFolder = computed(
    () => folders.value.find((folder) => folder.id === folderId.value) ?? null,
  );

  function currentSetup(): SessionSetup | null {
    switch (mode.value) {
      case "adaptive":
        return { mode: "adaptive" };
      case "test":
        // The starting test has its own screen and never starts from here.
        return null;
      case "words":
        return wordsBy.value === "count"
          ? {
              mode: "words",
              by: "count",
              count: wordCount.value,
              pool: pool.value,
            }
          : {
              mode: "words",
              by: "time",
              seconds: wordSeconds.value,
              pool: pool.value,
            };
      case "code": {
        const { settings } = useSettingsStore();
        const tabs =
          settings.code_indents === "typed" &&
          settings.code_indent_with === "tabs";
        if (codeSource.value === "folder") {
          return selectedFolder.value
            ? {
                mode: "code_folder",
                folder: selectedFolder.value,
                lang: folderLang.value,
                tabs,
                avoid: lastOwnSnippet,
              }
            : null;
        }
        const last = used.value.find((entry) => entry.mode === "code")?.source;
        return {
          mode: "code",
          lang: codeLang.value,
          tabs,
          avoid: last?.kind === "code" ? last.id : undefined,
        };
      }
      case "symbols":
        return symbolsBy.value === "count"
          ? {
              mode: "symbols",
              set: symbolSet.value,
              by: "count",
              count: symbolCount.value,
            }
          : {
              mode: "symbols",
              set: symbolSet.value,
              by: "time",
              seconds: symbolSeconds.value,
            };
      case "zen":
        return { mode: "zen" };
      case "texts":
        if (textSource.value === "passage") {
          return { mode: "passage", difficulty: difficulty.value };
        }
        if (textSource.value === "paste") {
          return { mode: "paste", text: pasted.value };
        }
        return selectedImport.value
          ? { mode: "import", item: selectedImport.value }
          : null;
    }
  }

  /** Puts a remembered setup into the choices of its mode. */
  function applyUsed(entry: Used): void {
    const { source } = entry;
    switch (source.kind) {
      case "words":
        pool.value = source.pool;
        if (source.seconds !== undefined) {
          wordsBy.value = "time";
          wordSeconds.value = source.seconds;
        } else {
          wordsBy.value = "count";
          wordCount.value = source.count ?? wordCount.value;
        }
        break;
      case "passage":
        textSource.value = "passage";
        difficulty.value = source.difficulty ?? null;
        break;
      case "paste":
        textSource.value = "paste";
        break;
      case "import":
        textSource.value = "import";
        if (imports.value.some((item) => item.id === source.id)) {
          importId.value = source.id;
        }
        break;
      case "code":
        codeSource.value = "builtin";
        // A language this version does not list has no button, so it falls back to any.
        codeLang.value =
          CODE_LANGS.find((lang) => lang.id === source.lang)?.id ?? null;
        break;
      case "code_folder":
        codeSource.value = "folder";
        if (
          foldersState.value !== "ready" ||
          folders.value.some((folder) => folder.id === source.id)
        ) {
          folderId.value = source.id;
          folderLang.value = source.lang ?? null;
        }
        break;
      case "symbols":
        // A set this version does not know falls back to all of them, as a language does in code.
        symbolSet.value = SYMBOL_SETS.some((set) => set.id === source.set)
          ? source.set
          : "all";
        if (source.seconds !== undefined) {
          symbolsBy.value = "time";
          symbolSeconds.value = source.seconds;
        } else {
          symbolsBy.value = "count";
          symbolCount.value = source.count ?? symbolCount.value;
        }
        break;
      case "zen":
      case "adaptive":
      case "test":
        // The brain or the test picks everything, so nothing is remembered.
        break;
    }
  }

  function applyRememberedOnce(): void {
    if (
      choicesApplied ||
      setupsState.value !== "ready" ||
      libraryState.value !== "ready" ||
      used.value.length === 0
    ) {
      return;
    }
    choicesApplied = true;
    // Oldest first, so that the newest setup of each mode is what stays.
    for (const entry of [...used.value].reverse()) {
      applyUsed(entry);
    }
    // The tray can start a session before Home has read the last one, and its mode stays.
    if (!starting.value && plan.value === null) {
      mode.value = used.value[0].mode;
    }
  }

  async function loadSetups(): Promise<void> {
    try {
      const read = await lastSetups();
      if (rebuilding) {
        return;
      }
      rows.value = read;
      setupsState.value = "ready";
      applyRememberedOnce();
    } catch {
      setupsState.value = "error";
    }
  }

  /** The first read of Home. While the tables start from nothing they would only mislead. */
  async function loadHome(): Promise<void> {
    await Promise.all([refreshImports(), refreshFolders()]);
    try {
      const status = await statsStatus();
      if (status.state === "rebuilding" && !idleSeen) {
        rebuilding = true;
        return;
      }
      if (status.state === "failed") {
        setupsState.value = "error";
        return;
      }
    } catch {
      setupsState.value = "error";
      return;
    }
    await loadSetups();
  }

  function statusChanged(status: StatsStatus): void {
    if (status.state === "idle") {
      idleSeen = true;
      rebuilding = false;
      void loadSetups();
    } else if (status.state === "rebuilding" && !idleSeen) {
      rebuilding = true;
      setupsState.value = "loading";
    } else if (status.state === "failed" && setupsState.value !== "ready") {
      setupsState.value = "error";
    }
  }

  /** Opens the setup screen on a mode, with the same choices as a remembered setup. */
  function openSetup(entry: Used): void {
    startError.value = null;
    applyUsed(entry);
    mode.value = entry.mode;
    app.go("setup");
  }

  /** The user's own files, wherever a link to them was. */
  function openLibrary(): void {
    startError.value = null;
    mode.value = "texts";
    textSource.value = "import";
    app.go("setup");
  }

  /** Prepares a session from the current choices and opens the typing screen. */
  async function start(setup = currentSetup()): Promise<void> {
    if (setup === null) {
      startError.value =
        mode.value === "code"
          ? "Choose a folder first."
          : "Choose a file first.";
      app.go("setup");
      return;
    }
    starting.value = true;
    startError.value = null;
    try {
      begin(await buildPlan(setup));
    } catch (cause) {
      let what = "The text";
      if (setup.mode === "passage") {
        what = "The passage";
      } else if (setup.mode === "code") {
        what = "The snippet";
      }
      startError.value =
        cause instanceof PlanError
          ? cause.message
          : `${what} could not be prepared. Nothing was started. Try again or pick another mode.`;
      app.go("setup");
    } finally {
      starting.value = false;
    }
  }

  /**
   * The short session of the tray: Adaptive, for five minutes. Next session after it is an
   * ordinary Adaptive one. A session that runs, and the first launch, are never interrupted.
   */
  async function startShort(): Promise<void> {
    if (app.screen === "typing" || app.onboarding || starting.value) {
      return;
    }
    mode.value = "adaptive";
    await start({ mode: "adaptive", short: true });
  }

  /**
   * The starting test, from the first launch, Home or the Brain screen. It is not a mode of the
   * setup screen, so a failure goes home and says so there.
   */
  async function startTest(): Promise<void> {
    starting.value = true;
    testFailed.value = false;
    try {
      begin(await buildPlan({ mode: "test" }));
    } catch {
      testFailed.value = true;
      app.onboarding = false;
      app.go("home");
    } finally {
      starting.value = false;
    }
  }

  /** Starts a remembered setup. One that cannot start opens its setup instead (ADR-0007). */
  async function startChoice(choice: Choice): Promise<void> {
    if (choice.noRepeat) {
      openSetup(choice.used);
      return;
    }
    applyUsed(choice.used);
    mode.value = choice.used.mode;
    await start();
  }

  /**
   * Starts the mode of the weekly event with its last setup. A main task that counts one set of
   * symbols changes the set, because the last one would hardly move it.
   */
  async function startEvent(event: WeekEvent): Promise<void> {
    const choice = [home.value.primary, ...home.value.others].find(
      (entry) => entry.used.mode === event.mode,
    );
    if (choice === undefined) {
      app.go("setup");
      return;
    }
    const { used: entry } = choice;
    const source =
      event.set !== null && entry.source.kind === "symbols"
        ? { ...entry.source, set: event.set }
        : entry.source;
    await startChoice({ ...choice, used: { ...entry, source } });
  }

  /** Starts a challenge from the Challenges tab, which shows a failure. */
  async function startChallenge(challenge: ChallengeStart): Promise<void> {
    starting.value = true;
    playError.value = null;
    try {
      begin(await buildChallengePlan(challenge));
    } catch {
      playError.value = `${challenge.title} could not be prepared. Nothing was started. Try again.`;
    } finally {
      starting.value = false;
    }
  }

  /** Races the best run on the text of session `sid`. */
  async function raceGhost(sid: string): Promise<void> {
    starting.value = true;
    playError.value = null;
    try {
      const race = await ghostRace(sid);
      if (race === null) {
        playError.value =
          "This ghost cannot run: its text is no longer built the same way.";
        return;
      }
      begin(racePlan(race));
    } catch {
      playError.value =
        "The ghost could not be read. Nothing was started. Try again.";
    } finally {
      starting.value = false;
    }
  }

  function begin(next: SessionPlan): void {
    plan.value = next;
    lastOwnSnippet = next.ownSnippet ?? lastOwnSnippet;
    summary.value = null;
    summaryFailed.value = false;
    playError.value = null;
    app.go("typing");
  }

  function noteUsed(entry: Used): void {
    localUsed.value = [
      entry,
      ...localUsed.value.filter((other) => other.mode !== entry.mode),
    ];
  }

  /** The test step is answered once a test ends in any way, so the first launch does not ask again. */
  function testEnded(
    sid: string | null,
    saved: boolean,
    skipped: boolean,
  ): void {
    void useSettingsStore().change("test_done", true);
    if (sid === null || skipped) {
      app.onboarding = false;
      app.go("home");
      return;
    }
    useTestStore().follow(sid, saved);
    app.go("test-result");
  }

  /**
   * Opens the result of a session, or goes home if nothing was typed. `skipped` is a starting test
   * left by its Skip link, which goes home whatever was typed.
   */
  async function ended(
    sid: string | null,
    cursor = 0,
    saved = true,
    skipped = false,
  ): Promise<void> {
    const finished = plan.value;
    plan.value = null;
    if (finished?.mode === "test") {
      testEnded(sid, saved, skipped);
      return;
    }
    if (sid === null || finished === null) {
      app.go("home");
      return;
    }
    ended_.value = { plan: finished, cursor, saved };
    // A challenge has its own start, so it is never a setup to repeat (ADR-0014).
    if (!finished.challenge) {
      noteUsed({
        mode: finished.mode,
        source: finished.source,
        thisDevice: true,
      });
    }
    summary.value = null;
    summaryFailed.value = false;
    // A session moved the offset of its file, and Next session may be pressed at once.
    const { source } = finished;
    if (source.kind === "import") {
      const item = imports.value.find((entry) => entry.id === source.id);
      if (item) {
        item.offset = (finished.importOffset ?? 0) + cursor;
      }
    }
    app.go("summary");
    if ((source.kind === "adaptive" || source.kind === "symbols") && saved) {
      useBrainStore().followEnded(sid);
    }
    if (saved) {
      useProgressStore().followEnded(sid);
    }
    if (!saved) {
      // The summary reads the journal, which does not have the end of this session yet.
      summaryFailed.value = true;
      return;
    }
    try {
      summary.value = await sessionSummary(sid);
      summaryFailed.value = summary.value === null;
    } catch {
      summaryFailed.value = true;
    }
    if (source.kind === "import") {
      await refreshImports();
    }
  }

  async function refreshImports(): Promise<void> {
    try {
      imports.value = await listImports();
      libraryState.value = "ready";
      importError.value = null;
      if (selectedImport.value === null) {
        importId.value = imports.value[0]?.id ?? null;
      }
      applyRememberedOnce();
    } catch {
      libraryState.value = "error";
    }
  }

  async function refreshFolders(): Promise<void> {
    try {
      folders.value = await listCodeFolders();
      foldersState.value = "ready";
      if (selectedFolder.value === null) {
        chooseFolder(
          (folders.value.find((folder) => folder.found) ?? folders.value[0])
            ?.id ?? null,
        );
      }
    } catch {
      foldersState.value = "error";
    }
  }

  function chooseFolder(id: string | null): void {
    folderId.value = id;
    folderLang.value = null;
  }

  /** Reads the languages of the chosen folder, for the setup screen only. */
  let langToken = 0;
  async function loadFolderLangs(): Promise<void> {
    langToken += 1;
    const token = langToken;
    langCounts.value = null;
    const folder = selectedFolder.value;
    if (!folder?.found) {
      return;
    }
    let counts: LangCount[] = [];
    try {
      counts = await codeFolderLanguages(folder.id);
    } catch {
      // Any language is still there, and starting says what is wrong.
    }
    if (token !== langToken) {
      return;
    }
    langCounts.value = counts;
    if (!counts.some((count) => count.id === folderLang.value)) {
      folderLang.value = null;
    }
  }

  async function addFolder(): Promise<void> {
    addingFolder.value = true;
    folderError.value = null;
    try {
      const added = await addCodeFolder();
      if (added !== null) {
        await refreshFolders();
        chooseFolder(added.id);
      }
    } catch (cause) {
      folderError.value = explainFolderError(String(cause));
    } finally {
      addingFolder.value = false;
    }
  }

  async function removeFolder(id: string): Promise<void> {
    folderError.value = null;
    try {
      await removeCodeFolder(id);
    } catch {
      folderError.value = "This folder could not be removed from the list.";
    }
    await refreshFolders();
  }

  /** Files are read one at a time, because each import rewrites the list of texts. */
  let pump: Promise<void> | null = null;
  let failureId = 0;

  /** Every file since the queue was last empty, for the header and the figure. */
  let batch = { names: [] as string[], failed: [] as string[], done: 0 };

  async function runImports(queue: File[]): Promise<void> {
    while (queue.length > 0) {
      const file = queue[0];
      try {
        const item = await importFile(file);
        await refreshImports();
        importId.value = item.id;
        if (item.removed > 0) {
          importNotes.value[item.id] =
            `Imported. ${item.removed.toLocaleString("en")} characters have no key on this layout and were left out.`;
        }
      } catch (cause) {
        batch.failed.push(file.name);
        failureId += 1;
        failedImports.value.push({
          id: failureId,
          name: file.name,
          ...explainImportError(String(cause)),
        });
      }
      queue.shift();
      importing.value.shift();
      batch.done += 1;
      if (queue.length > 0) {
        reactions.importGoesOn([...batch.names], batch.done);
      }
    }
    pump = null;
    reactions.importEnded(batch.names, batch.failed);
    batch = { names: [], failed: [], done: 0 };
  }

  const queue: File[] = [];

  function addImports(files: readonly File[]): Promise<void> {
    if (files.length === 0) {
      return Promise.resolve();
    }
    const names = files.map((file) => file.name);
    queue.push(...files);
    importing.value.push(...names);
    batch.names.push(...names);
    reactions.importGoesOn([...batch.names], batch.done);
    pump ??= runImports(queue);
    return pump;
  }

  function dismissFailure(id: number): void {
    failedImports.value = failedImports.value.filter(
      (failure) => failure.id !== id,
    );
    if (failedImports.value.length === 0 && reactions.news?.bad) {
      reactions.clearNews();
    }
  }

  async function removeImport(id: string): Promise<void> {
    try {
      await deleteImport(id);
      if (importId.value === id) {
        importId.value = null;
      }
      await refreshImports();
    } catch (cause) {
      importError.value = `This file could not be removed: ${String(cause)}`;
    }
  }

  /** Counts what a paste leaves out, with the same cleaning that a session uses. */
  let pasteToken = 0;
  async function checkPaste(): Promise<void> {
    pasteToken += 1;
    const token = pasteToken;
    if (pasted.value.trim() === "") {
      pasteCheck.value = null;
      return;
    }
    try {
      const { text, removed } = await cleanText(pasted.value);
      if (token === pasteToken) {
        pasteCheck.value = { chars: text.length, removed };
      }
    } catch {
      // Starting reports the failure, so the count can simply stay away.
      pasteCheck.value = null;
    }
  }

  return {
    mode,
    wordsBy,
    wordCount,
    wordSeconds,
    pool,
    symbolSet,
    symbolsBy,
    symbolCount,
    symbolSeconds,
    textSource,
    difficulty,
    codeLang,
    codeSource,
    folders,
    foldersState,
    folderId,
    folderLang,
    langCounts,
    addingFolder,
    folderError,
    selectedFolder,
    pasted,
    pasteCheck,
    imports,
    importId,
    libraryState,
    importing,
    failedImports,
    importNotes,
    importError,
    selectedImport,
    plan,
    endedSession: ended_,
    summary,
    summaryFailed,
    startError,
    starting,
    testFailed,
    playError,
    setupsState,
    home,
    firstSession,
    loadHome,
    statusChanged,
    openLibrary,
    openSetup,
    start,
    startChoice,
    startShort,
    startTest,
    startEvent,
    startChallenge,
    raceGhost,
    begin,
    ended,
    refreshImports,
    refreshFolders,
    chooseFolder,
    loadFolderLangs,
    addFolder,
    removeFolder,
    addImports,
    dismissFailure,
    removeImport,
    checkPaste,
  };
});
