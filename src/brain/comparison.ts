// ML against the heuristic in words and figures, for the Brain screen. Pure, so every state is tested
// without a screen. The rules behind it are in ADR-0031.
import type { Trend, TrendRange } from "../stats/trends";
import type { BrainReport, BrainSide, Experiment } from "../typing/api";

const DASH = "—";
const MINUS = "−";
const NAMES: Record<BrainSide, string> = {
  ml: "ML",
  heuristic: "Heuristic",
};
const SIDES: BrainSide[] = ["ml", "heuristic"];

/** 0.021 as "2.1%", -0.003 as "−0.3%". */
function percent(share: number): string {
  const value = Math.abs(100 * share).toFixed(1);
  return `${share < 0 && value !== "0.0" ? MINUS : ""}${value}%`;
}

export interface Verdict {
  /** The state in a few words. */
  tag: string;
  text: string;
  /** A second line with the figures or what comes next. */
  more: string | null;
}

function sessions(count: number): string {
  return count === 1 ? "1 session" : `${count} sessions`;
}

/** What the comparison says now, or why there is none. `ml` and `compare` are the switches. */
export function verdict(
  report: BrainReport,
  ml: boolean,
  compare: boolean,
): Verdict {
  const { check, comparison } = report;
  if (!ml) {
    return {
      tag: "ML is off",
      text: "Simple rules pick every session: the weakest open letter is in focus. Switch the ML brain on in Settings to let a learned model take part.",
      more: null,
    };
  }
  if (check === null || comparison === null) {
    return {
      tag: "Learning",
      text: "The brain is learning from everything you have typed. That takes a few seconds, and never happens while you type.",
      more: null,
    };
  }
  if (!check.passed) {
    return waitingForCheck(check);
  }
  const { winner } = comparison;
  if (!compare) {
    return {
      tag: "Not comparing",
      text:
        winner === "heuristic"
          ? "The heuristic picks every session: it was ahead when the comparison was switched off."
          : "ML picks every session. Without the comparison nobody can say whether it helps you more than simple rules.",
      more: "Switch the comparison on in Settings to go on with it.",
    };
  }
  if (winner !== null) {
    const name = winner === "ml" ? "ML" : "The heuristic";
    return {
      tag: `${name} is ahead`,
      text: `Its targets gained clearly more. It picks four sessions in five now, and the fifth keeps checking.`,
      more: lead(report),
    };
  }
  if (comparison.looks === 0) {
    return {
      tag: "Too early to say",
      text: `ML and the heuristic take turns, in random order. The first verdict comes once each of them has ${report.look_every} sessions with a result.`,
      more: pending(report),
    };
  }
  if (comparison.looks >= report.looks) {
    return {
      tag: "No clear difference",
      text: "They help you about equally. After this many sessions a difference that matters would have shown.",
      more: lead(report),
    };
  }
  return {
    tag: "Not conclusive yet",
    text: `Too close to call. The next verdict comes at ${report.look_every * (comparison.looks + 1)} sessions each.`,
    more: lead(report),
  };
}

function waitingForCheck(check: NonNullable<BrainReport["check"]>): Verdict {
  if (check.days < check.needed_days) {
    return {
      tag: "Still on the heuristic",
      text: `Simple rules pick every session for now. A learned model needs ${check.needed_days} days of practice before it can be tested on your typing.`,
      more: `${check.days} of ${check.needed_days} days so far.`,
    };
  }
  const known = check.student_ms !== null && check.trees_ms !== null;
  return {
    tag: "Still on the heuristic",
    text: "The learned model does not forecast your typing clearly better than simple averages do, so simple rules pick every session. It is tested again after each one.",
    more: known
      ? `On your last 14 days it was typically ${check.trees_ms?.toFixed(1)} ms off, and the averages ${check.student_ms?.toFixed(1)} ms.`
      : null,
  };
}

/** "ML is 0.5% ahead so far, and a verdict takes 2.1%." */
function lead({ comparison }: BrainReport): string | null {
  if (comparison === null || comparison.needed === null) {
    return null;
  }
  const ahead = comparison.ml.mean - comparison.heuristic.mean;
  const by = percent(Math.abs(ahead));
  const name = ahead >= 0 ? "ML is" : "The heuristic is";
  const now = by === "0.0%" ? "The two are level" : `${name} ${by} ahead`;
  return `${now} so far, and a verdict takes ${percent(comparison.needed)}.`;
}

function pending({ waiting }: BrainReport): string | null {
  if (waiting === 0) {
    return null;
  }
  return `${sessions(waiting)} ${waiting === 1 ? "waits" : "wait"} for the seven days after ${waiting === 1 ? "it" : "them"}.`;
}

export interface SideRow {
  name: string;
  /** "42 of 50": those with a result, of all that ended. */
  sessions: string;
  gain: string;
  finished: string;
  wpm: string;
}

/** The table of the comparison. Empty before its first session ends. */
export function sideRows({ comparison, sides }: BrainReport): SideRow[] {
  if (sides.ml.ended + sides.heuristic.ended === 0) {
    return [];
  }
  return SIDES.map((side) => {
    const taken = sides[side];
    const gain = comparison?.[side];
    const known = gain !== undefined && gain.sessions > 0;
    const doubt =
      known && gain.error > 0 ? ` ± ${(100 * gain.error).toFixed(1)}` : "";
    return {
      name: NAMES[side],
      sessions: `${gain?.sessions ?? 0} of ${taken.ended}`,
      gain: known ? percent(gain.mean) + doubt : DASH,
      finished:
        taken.ended > 0
          ? `${Math.round((100 * taken.finished) / taken.ended)}%`
          : DASH,
      wpm: taken.wpm === null ? DASH : String(Math.round(taken.wpm)),
    };
  });
}

export interface WeekTrends {
  ml: Trend;
  heuristic: Trend;
  range: TrendRange;
}

/** The weekly chart in percent, or `null` while no line has two points. */
export function weekTrends({ weeks }: BrainReport): WeekTrends | null {
  const of = (side: BrainSide): Trend => ({
    dates: weeks.map((week) => week.start),
    values: weeks.map((week) => {
      const gain = week[side];
      return gain === null ? null : 100 * gain;
    }),
  });
  const trends = { ml: of("ml"), heuristic: of("heuristic") };
  const known = (trend: Trend) => trend.values.filter((v) => v !== null);
  const [ml, heuristic] = [known(trends.ml), known(trends.heuristic)];
  if (Math.max(ml.length, heuristic.length) < 2) {
    return null;
  }
  // No gain is always on the chart, and so is a little air around the lines.
  const all = [0, ...ml, ...heuristic];
  return {
    ...trends,
    range: {
      min: Math.min(0, Math.floor(Math.min(...all))),
      max: Math.max(1, Math.ceil(Math.max(...all) + 0.2)),
    },
  };
}

export const STATUS_TEXT: Record<Experiment["status"], string> = {
  planned: "Planned",
  running: "Running",
  done: "Done",
};
