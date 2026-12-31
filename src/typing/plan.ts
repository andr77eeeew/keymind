import { localDate } from "../stats/trends";
import {
  cleanText,
  generateWords,
  loadImport,
  nextAdaptive,
  nextSymbolsSession,
  pickOwnSnippet,
  pickPassage,
  pickSnippet,
  startingTest,
  type ChallengeView,
  type CodeFolder,
  type GhostRace,
  type ImportedText,
} from "./api";
import { langLabel, withTabs } from "./code";
import { poolText } from "./remembered";
import { symbolsLine } from "./symbols";
import type { ChallengeRun, SessionPlan, SymbolSet } from "./types";

/** More words than anyone types in the longest timed session, which is two minutes. */
const TIMED_WORD_COUNT = 800;
/** The starting test is one minute long (SPEC, "Режимы"). */
export const TEST_SECONDS = 60;
/** Words for the endless challenges: more than anyone types before the rule ends the run. */
export const ENDLESS_WORD_COUNT = 2000;

export type SessionSetup =
  /** `short` is the session of the tray: five minutes, enough for the streak (ADR-0023). */
  | { mode: "adaptive"; short?: boolean }
  | { mode: "test" }
  | { mode: "words"; by: "count"; count: number; pool: number }
  | { mode: "words"; by: "time"; seconds: number; pool: number }
  | { mode: "passage"; difficulty: number | null }
  | { mode: "paste"; text: string }
  | { mode: "import"; item: ImportedText }
  | {
      mode: "code";
      /** `null` is any language. */
      lang: string | null;
      /** The user types indents as tabs, so the text has to hold them. */
      tabs: boolean;
      /** The snippet typed last, which should not come twice in a row. */
      avoid?: string;
    }
  | {
      mode: "code_folder";
      folder: CodeFolder;
      lang: string | null;
      tabs: boolean;
      /** The text typed last, as the core gave it. */
      avoid?: string;
    }
  | { mode: "symbols"; set: SymbolSet; by: "count"; count: number }
  | { mode: "symbols"; set: SymbolSet; by: "time"; seconds: number }
  | { mode: "zen" };

/** Thrown when a setup cannot give a text, with a message the user can act on. */
export class PlanError extends Error {}

function randomSeed(): number {
  return crypto.getRandomValues(new Uint32Array(1))[0];
}

/** "Jane Austen, Pride and Prejudice (1813)" gives the two names, or nothing for another form. */
export function bookOf(
  source: string,
): { author: string; title: string } | null {
  const match = /^([^,]+), (.+) \(\d+\)$/.exec(source);
  return match ? { author: match[1], title: match[2] } : null;
}

/** Builds what a session needs. Everything slow happens here, before the typing screen opens. */
export async function buildPlan(
  setup: SessionSetup,
  seed: number = randomSeed(),
): Promise<SessionPlan> {
  switch (setup.mode) {
    case "adaptive": {
      const next = await nextAdaptive(
        seed,
        localDate(new Date()),
        setup.short ?? false,
      );
      return {
        mode: "adaptive",
        text: next.text,
        source: next.source,
        detail: `Focus on ${next.choice.focus}`,
        focus: [next.choice.focus],
      };
    }
    case "test": {
      const test = await startingTest(seed);
      return {
        mode: "test",
        text: test.text,
        source: {
          kind: "test",
          passages: test.passages,
          seconds: TEST_SECONDS,
        },
        seconds: TEST_SECONDS,
        detail: "One minute",
      };
    }
    case "words":
      return setup.by === "count"
        ? {
            mode: "words",
            text: await generateWords(setup.pool, setup.count, seed),
            source: {
              kind: "words",
              seed,
              pool: setup.pool,
              count: setup.count,
            },
            detail: `${setup.count} words, top ${poolText(setup.pool)}`,
          }
        : {
            mode: "words",
            text: await generateWords(setup.pool, TIMED_WORD_COUNT, seed),
            source: {
              kind: "words",
              seed,
              pool: setup.pool,
              seconds: setup.seconds,
            },
            seconds: setup.seconds,
            detail: `${setup.seconds} seconds, top ${poolText(setup.pool)}`,
          };
    case "passage": {
      const passage = await pickPassage(setup.difficulty, seed);
      return {
        mode: "texts",
        text: passage.text,
        source:
          setup.difficulty === null
            ? { kind: "passage", id: passage.id }
            : {
                kind: "passage",
                id: passage.id,
                difficulty: setup.difficulty,
              },
        detail: bookOf(passage.source)?.title ?? "Passage",
        caption: `${passage.source}. Public domain.`,
        passageSource: passage.source,
      };
    }
    case "paste": {
      const { text } = await cleanText(setup.text);
      if (text.length === 0) {
        throw new PlanError(
          "Nothing here can be typed on the English layout, the only one available for now.",
        );
      }
      return {
        mode: "texts",
        text,
        source: { kind: "paste", chars: text.length },
        detail: "Your text",
        caption: "Your text. It is not kept.",
      };
    }
    case "import": {
      const full = await loadImport(setup.item.id);
      // A finished book starts over, rather than giving an empty session.
      const offset = setup.item.offset < full.length ? setup.item.offset : 0;
      return {
        mode: "texts",
        text: full.slice(offset),
        source: { kind: "import", id: setup.item.id, offset },
        detail: setup.item.title,
        caption: "Your file. It stays on this computer.",
        importOffset: offset,
        importChars: full.length,
      };
    }
    case "code": {
      const snippet = await pickSnippet(setup.lang, setup.avoid ?? null, seed);
      return {
        mode: "code",
        text: setup.tabs
          ? withTabs(snippet.text, snippet.indent)
          : snippet.text,
        source:
          setup.lang === null
            ? { kind: "code", id: snippet.id }
            : { kind: "code", id: snippet.id, lang: setup.lang },
        detail: `${langLabel(snippet.lang)}, built-in snippet`,
        indent: snippet.indent,
      };
    }
    case "code_folder": {
      const { folder, lang } = setup;
      const snippet = await pickOwnSnippet(
        folder.id,
        lang,
        setup.avoid ?? null,
        seed,
      ).catch((cause: unknown) => {
        throw folderPlanError(String(cause), folder, lang);
      });
      return {
        mode: "code",
        text: setup.tabs
          ? withTabs(snippet.text, snippet.indent)
          : snippet.text,
        source: {
          kind: "code_folder",
          id: folder.id,
          typed: snippet.lang,
          ...(lang === null ? {} : { lang }),
        },
        detail: `${langLabel(snippet.lang)}, ${folder.name}`,
        file: snippet.file,
        caption: "Your file, read from its folder.",
        indent: snippet.indent,
        ownSnippet: snippet.text,
      };
    }
    case "symbols": {
      const timed = setup.by === "time";
      const next = await nextSymbolsSession(
        setup.set,
        timed ? 0 : setup.count,
        timed ? setup.seconds : null,
        seed,
        localDate(new Date()),
      );
      return {
        mode: "symbols",
        text: next.text,
        source: next.source,
        ...(timed ? { seconds: setup.seconds } : {}),
        detail: timed
          ? symbolsLine(setup.set, undefined, setup.seconds)
          : symbolsLine(setup.set, setup.count),
        focus: [next.choice.focus],
      };
    }
    case "zen":
      return {
        mode: "zen",
        text: "",
        source: { kind: "zen" },
        detail: "",
      };
  }
}

function folderPlanError(
  message: string,
  folder: CodeFolder,
  lang: string | null,
): PlanError {
  if (message.includes("not found at")) {
    return new PlanError(
      `${folder.name} was not found. It was moved or deleted, or its drive is not connected.`,
    );
  }
  if (message.includes("no code to type")) {
    return new PlanError(
      `${folder.name} has no ${lang === null ? "" : `${langLabel(lang)} `}code to type. Choose another language or folder.`,
    );
  }
  return new PlanError(
    `${folder.name} could not be read. Nothing was started. Try again or choose another folder.`,
  );
}

/** What starting a challenge needs: a row of the Challenges tab, or the session that just ran it. */
export type ChallengeStart = Pick<
  ChallengeView,
  "id" | "title" | "text" | "rule"
>;

/** The same challenge again, with the rule the ended session ran under. */
export function challengeAgain(plan: SessionPlan): ChallengeStart | null {
  if (!plan.challenge) {
    return null;
  }
  const { id, ...rule } = plan.challenge;
  return { id, title: plan.challengeTitle ?? id, text: plan.detail, rule };
}

/**
 * A challenge session (ADR-0014). No errors and Blind mode type a passage, Sudden death and the
 * speed ladder type words without end. Its mode stays words or texts, so the statistics and the
 * brain count it like any other session.
 */
export async function buildChallengePlan(
  challenge: ChallengeStart,
  seed: number = randomSeed(),
): Promise<SessionPlan> {
  const run = { id: challenge.id, ...challenge.rule } as ChallengeRun;
  const rule = challenge.rule;
  const common = {
    challenge: run,
    challengeTitle: challenge.title,
    detail: challenge.text,
  };
  switch (rule.kind) {
    case "sudden_death":
    case "speed_ladder":
      return {
        ...common,
        mode: "words",
        text: await generateWords(rule.pool, ENDLESS_WORD_COUNT, seed),
        source: {
          kind: "words",
          seed,
          pool: rule.pool,
          count: ENDLESS_WORD_COUNT,
        },
      };
    case "no_errors":
    case "blind": {
      const passage = await pickPassage(null, seed);
      return {
        ...common,
        mode: "texts",
        text: passage.text,
        source: { kind: "passage", id: passage.id },
        caption: `${passage.source}. Public domain.`,
        passageSource: passage.source,
      };
    }
  }
}

/** A race against a ghost, on the text the core built again for it. */
export function racePlan(race: GhostRace): SessionPlan {
  const plan: SessionPlan = {
    mode: race.mode,
    text: race.text,
    source: race.source,
    detail: "",
    ghost: race.ghost,
  };
  const { source } = race;
  switch (source.kind) {
    case "words":
      plan.detail = `${source.count ?? 0} words, top ${poolText(source.pool)}`;
      break;
    case "passage":
      plan.detail = race.passage_source
        ? (bookOf(race.passage_source)?.title ?? "Passage")
        : "Passage";
      if (race.passage_source) {
        plan.caption = `${race.passage_source}. Public domain.`;
        plan.passageSource = race.passage_source;
      }
      break;
    case "adaptive":
      plan.detail = `Focus on ${source.recipe.focus}`;
      plan.focus = [source.recipe.focus];
      break;
    default:
      break;
  }
  return plan;
}
