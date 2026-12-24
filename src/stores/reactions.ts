import { defineStore } from "pinia";
import { computed, ref, shallowRef } from "vue";
import {
  figureNow,
  imported,
  importing,
  plainNews,
  sheetsFor,
  sheetsLeft,
  type News,
} from "../figure/mood";
import { paper } from "../figure/paper";
import type { Figure, Sheets } from "../figure/scene";
import { useSettingsStore } from "./settings";

/** A short text is in before the first sheet has landed, so the figure takes its time. */
export const FIGURE_AT_LEAST_MS = 2200;
/** How long the figure stays coral after a failed import. The words stay until they are read. */
export const FAILED_FIGURE_MS = 6000;
/** Good news leaves on its own after this long on a screen. */
export const GOOD_NEWS_MS = 6000;
/** After an update the core may rebuild on its own, and mostly in no time. */
export const QUIET_REBUILD_MS = 500;

/**
 * What goes on behind the screens: an import, a rebuild, and how each ended (ADR-0022). The header says
 * it in words, and the figure shows it when the policy Reactions is on.
 */
export const useReactionsStore = defineStore("reactions", () => {
  const settings = useSettingsStore();

  /** The files of the running import, and how many are done. */
  const files = shallowRef<{ names: string[]; done: number } | null>(null);
  const sheets = shallowRef<Sheets | null>(null);
  const notAdded = ref(false);
  const rebuilding = ref(false);
  /** The rings outlast a rebuild that was too short to see. */
  const spreading = ref(false);
  const news = shallowRef<News | null>(null);

  let readSince = 0;
  let sheetsTimer: ReturnType<typeof setTimeout> | undefined;
  let rebuildSince = 0;
  let quietTimer: ReturnType<typeof setTimeout> | undefined;
  let ringsTimer: ReturnType<typeof setTimeout> | undefined;

  /** The line of the header, or null when nothing is new. */
  const line = computed<News | null>(() => {
    if (files.value) {
      return importing(files.value.names, files.value.done);
    }
    return rebuilding.value ? plainNews("Rebuilding statistics") : news.value;
  });

  /** An import began, got more files or finished one of them. */
  function importGoesOn(names: string[], done: number): void {
    if (files.value === null) {
      clearTimeout(sheetsTimer);
      readSince = performance.now();
      notAdded.value = false;
      news.value = null;
    }
    files.value = { names, done };
    sheets.value = sheetsFor(names.length, done);
  }

  function importEnded(names: string[], failed: string[]): void {
    files.value = null;
    news.value = imported(names, failed);
    notAdded.value = failed.length > 0;
    sheets.value = notAdded.value
      ? sheetsLeft(names.length, failed.length)
      : sheetsFor(names.length, names.length);
    sheetsTimer = setTimeout(
      () => {
        sheets.value = null;
        if (!notAdded.value) {
          ripple();
        }
        notAdded.value = false;
      },
      notAdded.value ? FAILED_FIGURE_MS : restOf(readSince),
    );
  }

  /** `asked` is a rebuild the user started, which shows at once. */
  function rebuildBegan(asked: boolean): void {
    if (rebuilding.value || (!asked && quietTimer !== undefined)) {
      return;
    }
    clearTimeout(quietTimer);
    const show = () => {
      clearTimeout(ringsTimer);
      if (files.value === null) {
        // An import that has ended must not hide what goes on now.
        clearTimeout(sheetsTimer);
        sheets.value = null;
        notAdded.value = false;
      }
      rebuildSince = performance.now();
      rebuilding.value = true;
      spreading.value = true;
      news.value = null;
    };
    if (asked) {
      show();
    } else {
      quietTimer = setTimeout(show, QUIET_REBUILD_MS);
    }
  }

  function rebuildEnded(ok: boolean): void {
    clearTimeout(quietTimer);
    quietTimer = undefined;
    if (!rebuilding.value) {
      return;
    }
    rebuilding.value = false;
    if (!ok) {
      // The screens say what went wrong.
      spreading.value = false;
      return;
    }
    news.value = plainNews("Statistics are up to date");
    ringsTimer = setTimeout(() => {
      spreading.value = false;
      ripple();
    }, restOf(rebuildSince));
  }

  function restOf(since: number): number {
    return Math.max(0, since + FIGURE_AT_LEAST_MS - performance.now());
  }

  function clearNews(): void {
    news.value = null;
  }

  /**
   * What the paper of a screen shows now. `behind` is false on a screen without a header, which has no
   * line to say what goes on behind it.
   */
  function shown(
    own: Figure | null,
    error: boolean,
    behind = true,
  ): Figure | null {
    if (!settings.settings.reactions) {
      return own;
    }
    return figureNow(own, {
      error,
      reading: behind ? sheets.value : null,
      notAdded: notAdded.value,
      rebuilding: behind && spreading.value,
    });
  }

  /** A ripple from the thing it is about, or from the figure. */
  function ripple(from: Element | null = null): void {
    if (settings.settings.reactions) {
      paper.ripple(from);
    }
  }

  return {
    line,
    news,
    importGoesOn,
    importEnded,
    rebuildBegan,
    rebuildEnded,
    clearNews,
    shown,
    ripple,
  };
});
