// What XP, levels and rewards say, in words, for the summary and the reward band. Pure, so the
// wording is tested without a screen. The numbers come from the rules engine (ADR-0013).
import type { Goals, Quest, Reward, SessionXp, Streak } from "../typing/api";

/** Shorter sessions earn nothing. The same as `rules::xp::MIN_PRACTICE_MS`. */
export const MIN_PRACTICE_MS = 10_000;
/** Ten XP for each minute of practice, so the base is minutes times ten. */
const XP_PER_MINUTE = 10;

export interface XpRow {
  label: string;
  value: string;
  /** The total, drawn in bold. */
  total?: boolean;
}

/** "3 min" or "3.5 min": the base is whole tenths of a minute, so one decimal is exact. */
function minutes(base: number): string {
  const value = base / XP_PER_MINUTE;
  return Number.isInteger(value) ? `${value} min` : `${value.toFixed(1)} min`;
}

/** The rows of the XP table on the summary, from practice to what was earned. */
export function xpRows(xp: SessionXp): XpRow[] {
  const earned: XpRow = { label: "Earned", value: `${xp.xp} XP`, total: true };
  if (xp.practice_ms < MIN_PRACTICE_MS) {
    return [{ label: "Under 10 s of practice", value: "0" }, earned];
  }
  const rows: XpRow[] = [
    { label: `${minutes(xp.base)} of practice`, value: String(xp.base) },
  ];
  if (xp.mode === "zen") {
    rows.push({ label: "Zen, nothing to check", value: "× 0.5" });
  } else if (xp.accuracy === null) {
    rows.push({ label: "No accuracy", value: "× 0" });
  } else {
    rows.push({
      label: `Accuracy ${Math.round(xp.accuracy)}%`,
      value: `× ${(xp.accuracy / 100).toFixed(2)}`,
    });
  }
  if (xp.mode === "adaptive") {
    rows.push({ label: "Gain on the focus key", value: `+${xp.bonus}` });
  }
  rows.push(earned);
  return rows;
}

/** What one reward shows in the band of the typing screen. */
export interface BandLines {
  title: string;
  text: string;
  /** XP sits on the left of the band, quests and levels on the right. */
  side: "left" | "right";
  level: boolean;
}

/** The level a `level-N` reward reached, or `null` for another id. */
export function levelOfId(id: string): number | null {
  const match = /^level-(\d+)$/.exec(id);
  return match ? Number(match[1]) : null;
}

/** `null` for a reward this version does not know, which the band skips. */
export function bandLines(reward: Reward): BandLines | null {
  switch (reward.kind) {
    case "level": {
      const level = levelOfId(reward.id);
      return level === null
        ? null
        : {
            title: `Level ${level}`,
            text: "The summary has the details",
            side: "right",
            level: true,
          };
    }
    case "quest": {
      const xp = reward.xp ? `+${reward.xp} XP` : "";
      return {
        title: "Quest done",
        text: reward.title ? [reward.title, xp].filter(Boolean).join(", ") : xp,
        side: "right",
        level: false,
      };
    }
    case "achievement":
      return {
        title: "Achievement",
        text: "The summary has the details",
        side: "right",
        level: false,
      };
    default:
      return null;
  }
}

// ---- Streak, goals and quests -----------------------------------------------------------------

/** A meter as the mockups draw it: a label, the bar, and "7 of 10 min" on the right. */
export interface MeterView {
  label: string;
  value: number;
  max: number;
  text: string;
  done: boolean;
}

/**
 * Whole units, rounded down, so "10 of 10" never shows before the quest is done. Times are
 * rounded, since the target compares whole milliseconds.
 */
function amount(value: number, unit: string): string {
  const whole = unit === "ms" ? Math.round(value) : Math.floor(value + 1e-9);
  return whole.toLocaleString("en");
}

function outOf(value: number, goal: number, unit: string): string {
  const text = `${amount(value, unit)} of ${amount(goal, unit)}`;
  return unit ? `${text} ${unit}` : text;
}

export function questMeter(quest: Quest): MeterView {
  const label =
    quest.period === "personal"
      ? quest.now_ms === null
        ? "Not measured yet"
        : `Now ${Math.round(quest.now_ms)} ms`
      : "Progress";
  return {
    label,
    value: Math.min(quest.value, quest.goal),
    max: quest.goal,
    text: outOf(quest.value, quest.goal, quest.unit),
    done: quest.done,
  };
}

/** The tag beside a quest. Home names the kind, the Quests tab names when it ends. */
export function questTag(quest: Quest, where: "home" | "quests"): string {
  if (quest.period === "personal") {
    return where === "home" ? "From the brain" : "Personal";
  }
  if (where === "home") {
    return quest.period === "daily" ? "Daily" : "Weekly";
  }
  return quest.period === "daily" ? "Today" : "Until Sunday";
}

export function daysText(days: number): string {
  return `${days.toLocaleString("en")} ${days === 1 ? "day" : "days"}`;
}

/** The line under the streak on Home. */
export function streakLine(streak: Streak, freeze: boolean): string {
  if (streak.days === 0) {
    return streak.longest > 0
      ? `Five minutes today starts a new one. Your longest was ${daysText(streak.longest)}.`
      : "Your first session starts it.";
  }
  const today = streak.today ? "Today counts." : "Five minutes today keeps it.";
  if (!freeze) {
    return today;
  }
  if (streak.freezes === 0) {
    return `${today} A freeze comes with every 7 days.`;
  }
  const left = streak.freezes === 1 ? "One freeze left" : "Two freezes left";
  return `${today} ${left}. It saves a missed day.`;
}

/** "Streak 23 days, one freeze left" on the Progress page. */
export function streakHead(streak: Streak, freeze: boolean): string {
  const head = `Streak ${daysText(streak.days)}`;
  if (!freeze || streak.days === 0) {
    return head;
  }
  const left =
    ["no freezes", "one freeze", "two freezes"][streak.freezes] ??
    "two freezes";
  return `${head}, ${left} left`;
}

export function goalMeters(goals: Goals): {
  today: MeterView;
  week: MeterView;
} {
  return {
    today: {
      label: "Today",
      value: Math.min(goals.today_minutes, goals.goal_minutes),
      max: goals.goal_minutes,
      text: outOf(goals.today_minutes, goals.goal_minutes, "min"),
      done: goals.today_minutes >= goals.goal_minutes,
    },
    week: {
      label: "This week",
      value: Math.min(goals.week_sessions, goals.goal_sessions),
      max: goals.goal_sessions,
      text: outOf(goals.week_sessions, goals.goal_sessions, "sessions"),
      done: goals.week_sessions >= goals.goal_sessions,
    },
  };
}
