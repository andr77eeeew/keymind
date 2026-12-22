// What a summary opens with: one result set huge, and the figures it does not repeat (ADR-0019).
// Pure, so the wording is tested without a screen.
import { targetChange } from "../brain/view";
import { beats, resultText } from "../progress/challenges";
import type { Race, SessionChallenge, SessionTarget } from "./api";
import type { Figure, SummaryContent } from "./summary";

/** A piece of a line: plain, a gram, a symbol in the code font, or a marked result. */
export interface Span {
  text: string;
  as?: "gram" | "code" | "mark";
}

export interface Opening {
  /** The small line over the result: what ended, or how the race went. */
  label: string;
  /** One figure, huge. */
  big?: string;
  /** Words instead of a figure, for a result that has none. */
  title?: string;
  headline?: Span[];
  body: Span[];
  /** The figures beside it, without the one the opening shows. */
  figures: Figure[];
}

export interface Outcome {
  content: SummaryContent;
  /** The targets of an Adaptive or a Symbols session, and nothing for the rest. */
  targets: readonly SessionTarget[];
  challenge: SessionChallenge | null;
  race: Race | null;
  /** What the session did to its targets, its challenge or its race is still being counted. */
  waiting?: boolean;
  /** A saved summary, which does not say what the best result was at the time. */
  past?: boolean;
}

/** Below this a race shows as 0.0 seconds, so it says so in words. */
const SAME_TIME_MS = 50;

/** The symbol of `sub` in the code font: a bare `(` reads as punctuation. */
function subSpans(content: SummaryContent): Span[] {
  const { sub, symbol } = content;
  const before = "focus on ";
  const at = symbol === undefined ? -1 : sub.indexOf(`${before}${symbol}`);
  if (symbol === undefined || at < 0) {
    return [{ text: sub }];
  }
  const start = at + before.length;
  const after = sub.slice(start + symbol.length);
  return [
    { text: sub.slice(0, start) },
    { text: symbol, as: "code" },
    ...(after ? [{ text: after }] : []),
  ];
}

/** The date of a saved summary, which its `sub` ends with. */
function whenOf(content: SummaryContent): string {
  const cut = content.sub.lastIndexOf(". ");
  return cut < 0 ? "" : content.sub.slice(cut + 2);
}

function without(figures: readonly Figure[], label: string): Figure[] {
  return figures.filter((figure) => figure.label !== label);
}

function challengeOpening(outcome: Outcome, run: SessionChallenge): Opening {
  const { content, past } = outcome;
  const { result, best_before: before, unit } = run;
  const label = run.title ?? "Challenge";
  const when: Span[] = past ? [{ text: ` ${whenOf(content)}` }] : [];
  if (result === null) {
    return {
      label,
      title: "Session ended early",
      body: [
        { text: "Left before the end, so this run has no result." },
        ...when,
      ],
      figures: content.figures,
    };
  }

  const body: Span[] = [];
  if (run.kind === "sudden_death") {
    body.push({ text: "The first error ended the run." });
  }
  if (!past) {
    if (body.length > 0) {
      body.push({ text: " " });
    }
    body.push(
      before === null || beats(result, before)
        ? { text: "New best", as: "mark" }
        : { text: `Your best: ${resultText(unit, before)}.` },
    );
  }
  body.push(...when);

  const count = Math.round(result.value);
  if (result.passed === false) {
    const chars = `${count.toLocaleString("en")} ${count === 1 ? "character" : "characters"}`;
    return {
      label,
      title: "Not passed",
      headline: [{ text: `${chars} before the first error` }],
      body,
      figures: content.figures,
    };
  }
  switch (unit) {
    case "percent":
      return {
        label,
        big: resultText(unit, result),
        headline: [{ text: "accuracy" }],
        body,
        figures: without(content.figures, "Accuracy"),
      };
    case "wpm":
      // The step the run held, not its speed, which stays among the figures.
      return {
        label,
        big: String(count),
        headline: [{ text: "WPM held" }],
        body,
        figures: content.figures,
      };
    default:
      return {
        label,
        big: count.toLocaleString("en"),
        headline: [{ text: count === 1 ? "character" : "characters" }],
        body,
        figures: content.figures,
      };
  }
}

function raceOpening(content: SummaryContent, race: Race): Opening {
  const body = subSpans(content);
  const { figures } = content;
  const same = race.margin_ms < SAME_TIME_MS;
  const seconds = (race.margin_ms / 1000).toFixed(1);
  if (race.won === null) {
    return {
      label: "Ghost race",
      title: "Session ended early",
      body: [
        { text: "Left before the end, so the race has no result. " },
        ...body,
      ],
      figures,
    };
  }
  if (race.won) {
    return same
      ? {
          label: "Ghost race",
          title: "You beat your ghost",
          headline: [{ text: "by less than a tenth of a second" }],
          body,
          figures,
        }
      : {
          label: "You beat your ghost",
          big: seconds,
          headline: [{ text: "seconds faster than your ghost" }],
          body,
          figures,
        };
  }
  return same
    ? {
        label: content.heading,
        title: "A tie with your ghost",
        body,
        figures,
      }
    : {
        label: "Your ghost was faster",
        big: seconds,
        headline: [{ text: "seconds behind your ghost" }],
        body,
        figures,
      };
}

/** What happened to the other targets: the one that gained most, and the one that lost most. */
function othersSpans(targets: readonly SessionTarget[]): Span[] {
  const changes = targets
    .slice(1)
    .map((target) => ({ gram: target.gram, by: targetChange(target) ?? 0 }))
    .sort((a, b) => a.by - b.by);
  const best = changes[0];
  const worst = changes[changes.length - 1];
  const spans: Span[] = [];
  if (best !== undefined && best.by < 0) {
    spans.push(
      { text: best.gram, as: "gram" },
      { text: " sped up too, by " },
      { text: `${-best.by} ms`, as: "mark" },
      { text: "." },
    );
  }
  if (worst !== undefined && worst.by > 0) {
    if (spans.length > 0) {
      spans.push({ text: " " });
    }
    spans.push(
      { text: worst.gram, as: "gram" },
      { text: ` was ${worst.by} ms slower this time.` },
    );
  }
  return spans;
}

/**
 * The result of a session. A challenge opens with its own result and a race with its margin. An
 * Adaptive or a Symbols session opens with the gain on its focus, but only when there was one: a
 * slower focus is a row among the targets, and the speed opens the summary as in any other mode.
 */
export function summaryOpening(outcome: Outcome): Opening {
  const { content, targets, challenge, race } = outcome;
  const sub = subSpans(content);
  if (outcome.waiting) {
    return {
      label: "",
      title: content.heading,
      body: sub,
      figures: content.figures,
    };
  }
  if (challenge) {
    return challengeOpening(outcome, challenge);
  }
  if (race) {
    return raceOpening(content, race);
  }

  const focus = targets[0];
  const change = focus === undefined ? null : targetChange(focus);
  if (focus !== undefined && change !== null && change < 0) {
    const others = othersSpans(targets);
    return {
      label: content.heading,
      big: String(-change),
      headline: [
        { text: "ms faster on " },
        {
          text: focus.gram,
          as: content.symbol === undefined ? "gram" : "code",
        },
      ],
      body:
        others.length === 0
          ? sub
          : [
              ...sub,
              { text: /[.]$/.test(content.sub) ? " " : ". " },
              ...others,
            ],
      figures: content.figures,
    };
  }

  const [speed, ...rest] = content.figures;
  return {
    label: content.heading,
    big: speed.value,
    headline: [{ text: speed.label }],
    body: sub,
    figures: rest,
  };
}
