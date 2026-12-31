import { invoke } from "@tauri-apps/api/core";
import { createPinia, setActivePinia } from "pinia";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { WeekEvent } from "../typing/api";
import type { SessionPlan } from "../typing/types";
import { useAppStore } from "./app";
import { useReactionsStore } from "./reactions";
import { useSessionStore } from "./session";
import { useTestStore } from "./test";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));

const WORDS_PLAN: SessionPlan = {
  mode: "words",
  text: "ab",
  source: { kind: "words", seed: 1, pool: 1000, count: 1 },
  detail: "",
};

const TEST_PLAN: SessionPlan = {
  mode: "test",
  text: "the cat",
  source: { kind: "test", passages: ["p1"], seconds: 60 },
  seconds: 60,
  detail: "One minute",
};

describe("the short session of the tray", () => {
  const NEXT = {
    text: "ten eat",
    source: { kind: "adaptive", seed: 1, recipe: { focus: "e" } },
    choice: { focus: "e" },
    informed: true,
  };

  beforeEach(() => {
    setActivePinia(createPinia());
    vi.mocked(invoke).mockReset();
    vi.mocked(invoke).mockResolvedValue(NEXT);
  });

  it("is an Adaptive session of the short length", async () => {
    const store = useSessionStore();
    await store.startShort();
    expect(invoke).toHaveBeenCalledWith(
      "next_adaptive",
      expect.objectContaining({ short: true }),
    );
    expect(store.plan).toMatchObject({ mode: "adaptive", text: "ten eat" });
    expect(useAppStore().screen).toBe("typing");
  });

  it("leaves the ordinary length to the session after it", async () => {
    const store = useSessionStore();
    await store.startShort();
    await store.start();
    expect(invoke).toHaveBeenLastCalledWith(
      "next_adaptive",
      expect.objectContaining({ short: false }),
    );
  });

  it("never interrupts a session or the first launch", async () => {
    const store = useSessionStore();
    const app = useAppStore();
    app.go("typing");
    await store.startShort();
    app.go("onboarding");
    app.onboarding = true;
    await store.startShort();
    expect(invoke).not.toHaveBeenCalled();
  });

  it("keeps its mode when Home reads the last setups later", async () => {
    const store = useSessionStore();
    await store.startShort();
    vi.mocked(invoke).mockImplementation(async (command) => {
      if (command === "stats_status") {
        return { state: "idle", skipped: 0 };
      }
      return command === "last_setups"
        ? [
            {
              mode: "zen",
              source: { kind: "zen" },
              ts: "2026-12-30T10:00:00Z",
              this_device: true,
            },
          ]
        : [];
    });
    await store.loadHome();
    expect(store.home.primary.used.mode).toBe("zen");
    expect(store.mode).toBe("adaptive");
  });
});

describe("the starting test", () => {
  beforeEach(() => {
    setActivePinia(createPinia());
    vi.mocked(invoke).mockReset();
  });

  it("starts as a one-minute session of the passages the core picked", async () => {
    vi.mocked(invoke).mockResolvedValue({ text: "the cat", passages: ["p1"] });
    const store = useSessionStore();
    await store.startTest();
    expect(invoke).toHaveBeenCalledWith("starting_test", {
      seed: expect.any(Number),
    });
    expect(store.plan).toMatchObject(TEST_PLAN);
    expect(useAppStore().screen).toBe("typing");
  });

  it("goes home and says so when it cannot be prepared", async () => {
    vi.mocked(invoke).mockRejectedValue("content is missing");
    const store = useSessionStore();
    useAppStore().onboarding = true;
    await store.startTest();
    expect(store.testFailed).toBe(true);
    expect(useAppStore().screen).toBe("home");
    expect(useAppStore().onboarding).toBe(false);
  });

  it("opens its result, marks the step done and is not a setup to repeat", async () => {
    vi.mocked(invoke).mockImplementation(async (command: string) =>
      command === "stats_status" ? { state: "working" } : undefined,
    );
    const store = useSessionStore();
    store.begin(TEST_PLAN);
    await store.ended("t1");
    expect(useAppStore().screen).toBe("test-result");
    expect(useTestStore().sid).toBe("t1");
    expect(invoke).toHaveBeenCalledWith("set_setting", {
      key: "test_done",
      value: true,
    });
    expect(store.home.primary.used.mode).not.toBe("test");
    expect(store.home.others.map((choice) => choice.used.mode)).not.toContain(
      "test",
    );
  });

  it("goes home when skipped, whatever was typed", async () => {
    vi.mocked(invoke).mockResolvedValue(undefined);
    const store = useSessionStore();
    useAppStore().onboarding = true;
    store.begin(TEST_PLAN);
    await store.ended("t1", 3, true, true);
    expect(useAppStore().screen).toBe("home");
    expect(useAppStore().onboarding).toBe(false);
    expect(invoke).toHaveBeenCalledWith("set_setting", {
      key: "test_done",
      value: true,
    });
  });
});

describe("session store", () => {
  beforeEach(() => {
    setActivePinia(createPinia());
    vi.mocked(invoke).mockReset();
  });

  it("opens the typing screen with the plan", async () => {
    vi.mocked(invoke).mockResolvedValue("some words");
    const store = useSessionStore();
    await store.start();
    expect(store.plan?.text).toBe("some words");
    expect(useAppStore().screen).toBe("typing");
  });

  it("opens the setup and explains when the text cannot be prepared", async () => {
    vi.mocked(invoke).mockRejectedValue("content is missing");
    const store = useSessionStore();
    store.mode = "texts";
    await store.start();
    expect(store.plan).toBeNull();
    expect(store.startError).toBe(
      "The passage could not be prepared. Nothing was started. Try again or pick another mode.",
    );
    expect(useAppStore().screen).toBe("setup");
  });

  it("asks for a file when none is chosen", async () => {
    const store = useSessionStore();
    store.mode = "texts";
    store.textSource = "import";
    await store.start();
    expect(store.startError).toBe("Choose a file first.");
    expect(invoke).not.toHaveBeenCalled();
  });

  it("goes home when nothing was typed", async () => {
    const store = useSessionStore();
    await store.ended(null);
    expect(useAppStore().screen).toBe("home");
    expect(invoke).not.toHaveBeenCalled();
  });

  it("shows the summary of a session", async () => {
    const summary = { sid: "s", wpm: 50 };
    vi.mocked(invoke).mockResolvedValue(summary);
    const store = useSessionStore();
    store.begin(WORDS_PLAN);
    await store.ended("s");
    expect(invoke).toHaveBeenCalledWith("session_summary", { sid: "s" });
    expect(store.summary).toEqual(summary);
    expect(useAppStore().screen).toBe("summary");
  });

  it("keeps the summary screen working when the summary cannot be read", async () => {
    vi.mocked(invoke).mockRejectedValue("disk");
    const store = useSessionStore();
    store.begin(WORDS_PLAN);
    await store.ended("s");
    expect(store.summaryFailed).toBe(true);
    expect(useAppStore().screen).toBe("summary");
  });

  it("selects a new import and reports what was left out", async () => {
    const item = { id: "a", title: "A", chars: 9, removed: 3, offset: 0 };
    vi.mocked(invoke).mockImplementation((command) =>
      Promise.resolve(command === "import_file" ? item : [item]),
    );
    const store = useSessionStore();
    await store.addImports([new File(["text"], "a.txt")]);
    expect(store.importId).toBe("a");
    expect(store.importNotes.a).toContain("3 characters");
    expect(store.importing).toEqual([]);
  });

  it("adds a failed import as a row without losing the library", async () => {
    vi.mocked(invoke).mockRejectedValue("not a book");
    const store = useSessionStore();
    await store.addImports([new File(["x"], "a.epub")]);
    expect(store.failedImports).toMatchObject([
      { name: "a.epub", head: "This file could not be read" },
    ]);
    expect(store.imports).toEqual([]);
  });

  it("reads files one at a time, because each import rewrites the list", async () => {
    const running: string[] = [];
    let release = () => {};
    const gate = new Promise<void>((resolve) => {
      release = resolve;
    });
    vi.mocked(invoke).mockImplementation(async (command) => {
      if (command === "import_file") {
        running.push("start");
        await gate;
        running.push("end");
        return { id: "a", title: "A", chars: 1, removed: 0, offset: 0 };
      }
      return [];
    });
    const store = useSessionStore();
    const first = store.addImports([new File(["1"], "1.txt")]);
    const second = store.addImports([new File(["2"], "2.txt")]);
    expect(store.importing).toEqual(["1.txt", "2.txt"]);
    await vi.waitFor(() => expect(running).toEqual(["start"]));
    release();
    await Promise.all([first, second]);
    expect(running).toEqual(["start", "end", "start", "end"]);
    // Both were one import, so they end as one.
    expect(useReactionsStore().line?.after).toBe("2 files added");
  });

  it("starts a remembered setup, and opens the setup of one that cannot start", async () => {
    vi.mocked(invoke).mockImplementation((command) =>
      Promise.resolve(
        command === "last_setups"
          ? [
              {
                mode: "texts",
                sid: "s",
                ts: "2026-11-04T12:00:00+02:00",
                source: { kind: "paste", chars: 5 },
                this_device: true,
              },
            ]
          : command === "stats_status"
            ? { state: "idle" }
            : command === "generate_words"
              ? "some words"
              : [],
      ),
    );
    const store = useSessionStore();
    await store.loadHome();
    expect(store.home.primary.noRepeat?.heading).toBe("Paste a new text");

    await store.startChoice(store.home.primary);
    expect(useAppStore().screen).toBe("setup");
    expect(store.mode).toBe("texts");
    expect(store.textSource).toBe("paste");

    const words = store.home.others.find((row) => row.name === "Words");
    await store.startChoice(words as (typeof store.home.others)[number]);
    expect(useAppStore().screen).toBe("typing");
    expect(store.plan?.mode).toBe("words");
  });

  it("waits for a rebuild before it believes the setups", async () => {
    vi.mocked(invoke).mockImplementation((command) =>
      Promise.resolve(
        command === "stats_status" ? { state: "rebuilding" } : [],
      ),
    );
    const store = useSessionStore();
    await store.loadHome();
    expect(store.setupsState).toBe("loading");
    expect(store.firstSession).toBe(false);

    store.statusChanged({ state: "idle" });
    await vi.waitFor(() => expect(store.setupsState).toBe("ready"));
    expect(store.firstSession).toBe(true);
  });

  it("shows the default setup when the setups cannot be read", async () => {
    vi.mocked(invoke).mockImplementation((command) =>
      command === "stats_status"
        ? Promise.resolve({ state: "failed", message: "disk" })
        : Promise.resolve([]),
    );
    const store = useSessionStore();
    await store.loadHome();
    expect(store.setupsState).toBe("error");
    expect(store.home.primary.line).toBe("The brain picks the session");
  });

  it("remembers a session that just ended, before the projector reaches it", async () => {
    vi.mocked(invoke).mockImplementation((command) =>
      Promise.resolve(
        command === "stats_status"
          ? { state: "idle" }
          : command === "session_summary"
            ? { sid: "s" }
            : [],
      ),
    );
    const store = useSessionStore();
    await store.loadHome();
    store.begin({ ...WORDS_PLAN, mode: "zen", source: { kind: "zen" } });
    await store.ended("s");
    expect(store.home.primary.name).toBe("Zen");
  });

  it("says nothing about figures when the last events are not on the disk", async () => {
    const store = useSessionStore();
    store.begin(WORDS_PLAN);
    await store.ended("s", 1, false);
    expect(store.summaryFailed).toBe(true);
    expect(store.endedSession?.saved).toBe(false);
    expect(invoke).not.toHaveBeenCalledWith("session_summary", { sid: "s" });
  });
});

describe("code from the user's folders", () => {
  const SHOP = { id: "f1", name: "shop", path: "C:/shop", found: true };
  const BLOG = { id: "f2", name: "blog", path: "C:/blog", found: true };
  const SNIPPET = { lang: "go", text: "a\nb", indent: 4, file: "a.go" };
  let answers: Record<string, unknown>;

  beforeEach(() => {
    setActivePinia(createPinia());
    answers = {
      list_code_folders: [SHOP],
      code_folder_languages: [{ id: "go", files: 2 }],
      pick_own_snippet: SNIPPET,
    };
    vi.mocked(invoke).mockReset();
    vi.mocked(invoke).mockImplementation((command) => {
      const answer = answers[command];
      return answer instanceof Error
        ? Promise.reject(answer.message)
        : Promise.resolve(answer);
    });
  });

  it("does not give the same fragment twice in a row", async () => {
    const store = useSessionStore();
    await store.refreshFolders();
    store.mode = "code";
    store.codeSource = "folder";
    await store.start();
    await store.start();
    const picks = vi
      .mocked(invoke)
      .mock.calls.filter(([command]) => command === "pick_own_snippet")
      .map(([, args]) => (args as { avoid: string | null }).avoid);
    expect(picks).toEqual([null, "a\nb"]);
  });

  it("asks for a folder when there is none", async () => {
    answers.list_code_folders = [];
    const store = useSessionStore();
    await store.refreshFolders();
    store.mode = "code";
    store.codeSource = "folder";
    await store.start();
    expect(store.startError).toBe("Choose a folder first.");
  });

  it("selects an added folder and changes nothing when the dialog is closed", async () => {
    const store = useSessionStore();
    await store.refreshFolders();
    answers.add_code_folder = null;
    await store.addFolder();
    expect(store.folderId).toBe("f1");
    answers.add_code_folder = BLOG;
    answers.list_code_folders = [SHOP, BLOG];
    store.folderLang = "go";
    await store.addFolder();
    expect(store.folderId).toBe("f2");
    expect(store.folderLang).toBeNull();
    expect(store.addingFolder).toBe(false);
  });

  it("says why a folder was refused and keeps the list", async () => {
    const store = useSessionStore();
    await store.refreshFolders();
    answers.add_code_folder = new Error("this folder has no code to type");
    await store.addFolder();
    expect(store.folderError).toMatch(/^Nothing to type/);
    expect(store.folders).toEqual([SHOP]);
    expect(store.addingFolder).toBe(false);
  });

  it("moves to another folder when the chosen one is removed", async () => {
    answers.list_code_folders = [SHOP, BLOG];
    const store = useSessionStore();
    await store.refreshFolders();
    answers.list_code_folders = [BLOG];
    await store.removeFolder("f1");
    expect(invoke).toHaveBeenCalledWith("remove_code_folder", { id: "f1" });
    expect(store.folderId).toBe("f2");
  });

  it("drops a language that the folder no longer has", async () => {
    const store = useSessionStore();
    await store.refreshFolders();
    store.folderLang = "go";
    await store.loadFolderLangs();
    expect(store.folderLang).toBe("go");
    answers.code_folder_languages = [{ id: "rust", files: 1 }];
    await store.loadFolderLangs();
    expect(store.folderLang).toBeNull();
    expect(store.langCounts).toEqual([{ id: "rust", files: 1 }]);
  });

  it("starts again from a remembered folder", async () => {
    answers.list_code_folders = [BLOG, SHOP];
    answers.list_imports = [];
    answers.stats_status = { state: "idle" };
    answers.last_setups = [
      {
        mode: "code",
        sid: "s",
        ts: "2026-12-03T10:00:00Z",
        source: { kind: "code_folder", id: "f1", typed: "go", lang: "go" },
        this_device: true,
      },
    ];
    const store = useSessionStore();
    await store.loadHome();
    expect(store.home.primary.line).toBe("Go from shop");
    await store.startChoice(store.home.primary);
    expect(store.plan?.source).toEqual({
      kind: "code_folder",
      id: "f1",
      typed: "go",
      lang: "go",
    });
  });
});

describe("Symbols", () => {
  beforeEach(() => {
    setActivePinia(createPinia());
    vi.mocked(invoke).mockReset();
  });

  it("takes the set and the length of the last session, and a set it does not know as all", () => {
    const store = useSessionStore();
    store.openSetup({
      mode: "symbols",
      source: {
        kind: "symbols",
        seed: 1,
        set: "digits",
        focus: "7",
        seconds: 30,
      },
      thisDevice: true,
    });
    expect(store.mode).toBe("symbols");
    expect(store.symbolSet).toBe("digits");
    expect(store.symbolsBy).toBe("time");
    expect(store.symbolSeconds).toBe(30);
    store.openSetup({
      mode: "symbols",
      source: {
        kind: "symbols",
        seed: 1,
        set: "arrows" as never,
        focus: "→",
        count: 50,
      },
      thisDevice: true,
    });
    expect(store.symbolSet).toBe("all");
    expect(store.symbolsBy).toBe("count");
    expect(store.symbolCount).toBe(50);
  });

  it("starts the event with the set its main task counts", async () => {
    vi.mocked(invoke).mockResolvedValue({
      text: "1 2",
      source: { kind: "symbols", seed: 1, set: "digits", focus: "1" },
      choice: { set: "digits", focus: "1", reason: "new", symbols: [] },
      informed: true,
    });
    const store = useSessionStore();
    const event = { mode: "symbols", set: "digits" } as WeekEvent;
    await store.startEvent(event);
    expect(invoke).toHaveBeenCalledWith(
      "next_symbols_session",
      expect.objectContaining({ set: "digits" }),
    );
    expect(store.mode).toBe("symbols");

    // Any symbol counts in Symbol week, so the last set stays.
    store.symbolSet = "brackets";
    await store.startEvent({ ...event, set: null });
    expect(invoke).toHaveBeenLastCalledWith(
      "next_symbols_session",
      expect.objectContaining({ set: "all" }),
    );
  });

  it("starts with the choices of the setup screen", async () => {
    vi.mocked(invoke).mockResolvedValue({
      text: "a(b)",
      source: {
        kind: "symbols",
        seed: 1,
        set: "brackets",
        focus: "(",
        count: 10,
      },
      choice: { set: "brackets", focus: "(", reason: "new", symbols: [] },
      informed: true,
    });
    const store = useSessionStore();
    store.mode = "symbols";
    store.symbolSet = "brackets";
    store.symbolCount = 10;
    await store.start();
    expect(invoke).toHaveBeenCalledWith(
      "next_symbols_session",
      expect.objectContaining({ set: "brackets", count: 10, seconds: null }),
    );
    expect(store.plan?.focus).toEqual(["("]);
    expect(useAppStore().screen).toBe("typing");
  });
});
