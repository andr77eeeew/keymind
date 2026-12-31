// What XP, levels and rewards say, in words, for the summary and the reward band. Pure, so the
// wording is tested without a screen. The numbers come from the rules engine (ADR-0013).
import type {
  Achievement,
  AchievementUnit,
  Goals,
  Level,
  Quest,
  Reward,
  SessionXp,
  Streak,
  Tier,
} from "../typing/api";

/** Shorter sessions earn nothing. The same as `rules::xp::MIN_PRACTICE_MS`. */
export const MIN_PRACTICE_MS = 10_000;
/** Ten XP for each minute of practice, so the base is minutes times ten. */
const XP_PER_MINUTE = 10;

/** "double XP", the way the summary and the event say it. */
export function xpTimes(factor: number): string {
  if (factor === 2) {
    return "double XP";
  }
  return factor === 3 ? "triple XP" : `${factor} times the XP`;
}

export interface XpRow {
  label: string;
  value: string;
}

/** "3 min" or "3.5 min": the base is whole tenths of a minute, so one decimal is exact. */
function minutes(base: number): string {
  const value = base / XP_PER_MINUTE;
  return Number.isInteger(value) ? `${value} min` : `${value.toFixed(1)} min`;
}

/**
 * How the XP of a session adds up. The summary shows the total over these rows. None for a session too
 * short to earn any, which the summary says in words: a huge zero reads as a failure.
 */
export function xpRows(xp: SessionXp): XpRow[] {
  if (xp.practice_ms < MIN_PRACTICE_MS) {
    return [];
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
  if (xp.mode === "adaptive" || xp.mode === "symbols") {
    rows.push({ label: "Focus gain, up to 20", value: `+${xp.bonus}` });
  }
  if (xp.event !== null && xp.event_xp > 0) {
    // The total holds the extra part, so the two give the factor the session was started with.
    const factor = Math.round(xp.xp / (xp.xp - xp.event_xp));
    rows.push({
      label: `${xp.event_title ?? "Weekly event"}, ${xpTimes(factor)}`,
      value: `+${xp.event_xp.toLocaleString("en")}`,
    });
  }
  return rows;
}

/** What one reward shows in the band of the typing screen. */
export interface BandLines {
  title: string;
  text: string;
  /** XP sits on the left of the band, quests and levels on the right. */
  side: "left" | "right";
  level: boolean;
  /** A lit streak flame before the title. */
  flame?: boolean;
}

/** What the band says when today starts to count for the streak. */
export function dayLines(days: number): BandLines {
  return {
    title: `Day ${days.toLocaleString("en")}`,
    text: "Today counts for your streak",
    side: "right",
    level: false,
    flame: true,
  };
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
        text: reward.title ?? "The summary has the details",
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

export function outOf(value: number, goal: number, unit: string): string {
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

/** How far a quest is, as the figure at the end of its row: "24" over "of 44 ms". */
export function questFigure(quest: Quest): { value: string; of: string } {
  const [value, of] = questMeter(quest).text.split(" of ");
  return { value, of: `of ${of}` };
}

/** Home names the kind of a quest, the Quests tab says when it ends and what it is worth. */
export type QuestPlace = "home" | "quests";

const QUEST_KINDS = {
  daily: "Daily",
  weekly: "Weekly",
  personal: "From the brain",
} as const;

/** The line under a quest. */
export function questNote(quest: Quest, where: QuestPlace): string {
  const now = questMeter(quest).label;
  if (where === "home") {
    const kind = QUEST_KINDS[quest.period];
    if (quest.done) {
      return `${kind}. Done`;
    }
    return quest.period === "personal" ? `${kind}. ${now}` : kind;
  }
  if (quest.done) {
    return `Done. ${quest.xp} XP earned`;
  }
  if (quest.period !== "personal") {
    return `${quest.period === "daily" ? "Today" : "Until Sunday"}. ${quest.xp} XP`;
  }
  // The goal is the whole way down to the target, so the two give the time it started from.
  return quest.now_ms === null || quest.target_ms === null
    ? `${now}. ${quest.xp} XP`
    : `${now}, from ${Math.round(quest.target_ms + quest.goal)} ms. ${quest.xp} XP`;
}

export function daysText(days: number): string {
  return `${days.toLocaleString("en")} ${days === 1 ? "day" : "days"}`;
}

/** What the flame in the header means, for its tooltip and for a screen reader. */
export function streakToday(streak: Streak): string {
  if (streak.days === 0) {
    return streak.longest > 0
      ? "Five minutes today starts a new one"
      : "Your first session starts it";
  }
  return streak.today ? "Today counts" : "Today does not count yet";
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
  return streak.freezes === 1
    ? `${today} One freeze left. It saves a missed day.`
    : `${today} Two freezes left. Each saves a missed day.`;
}

const COUNTS = ["", "One", "Two", "Three", "Four", "Five"];
/** Minutes of practice that keep a day. The same as `rules::streak::DAY_MS`. */
const STREAK_MINUTES = 5;

/** The streak under the goals of a summary: whether the day is safe, and what is left if not. */
export function streakKept(
  streak: Streak,
  goals: Goals,
): { head: string; text: string } {
  const head =
    streak.days === 0 ? "No streak yet." : `Streak ${daysText(streak.days)}.`;
  if (streak.today) {
    return { head, text: "Today counts." };
  }
  const left = Math.min(
    STREAK_MINUTES,
    Math.max(1, Math.ceil(STREAK_MINUTES - goals.today_minutes)),
  );
  const one = left === 1;
  const minutes = `${COUNTS[left]} more ${one ? "minute" : "minutes"} today`;
  const verb = streak.days === 0 ? "start" : "keep";
  return {
    head,
    text: `${minutes} ${verb}${one ? "s" : ""} ${streak.days === 0 ? "one" : "it"}.`,
  };
}

/** The personal quest among the goals of a summary. */
export function questGoal(quest: Quest): MeterView {
  const meter = questMeter(quest);
  return {
    ...meter,
    label: `Quest: bring ${quest.gram ?? ""} under ${quest.target_ms ?? ""} ms`,
    text: quest.done ? `Done, +${quest.xp} XP` : meter.text,
  };
}

/** What follows the number of days in the opening of the Quests tab. */
export function streakDays(streak: Streak): string {
  if (streak.days === 0) {
    return "days, for now";
  }
  return streak.days === 1 ? "day so far" : "days in a row";
}

/** How far today is from counting for the streak, or `null` once it counts. */
export function streakMeter(streak: Streak, goals: Goals): MeterView | null {
  return streak.today
    ? null
    : {
        label: "Until today counts",
        value: Math.min(goals.today_minutes, STREAK_MINUTES),
        max: STREAK_MINUTES,
        text: outOf(
          Math.min(goals.today_minutes, STREAK_MINUTES),
          STREAK_MINUTES,
          "min",
        ),
        done: false,
      };
}

/** A goal that is met says how much there was: "30 of 5 sessions" reads as a mistake. */
function goalText(value: number, goal: number, unit: string): string {
  if (value < goal) {
    return outOf(value, goal, unit);
  }
  const count = amount(value, unit);
  return `Done, ${count} ${count === "1" ? unit.replace(/s$/, "") : unit}`;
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
      text: goalText(goals.today_minutes, goals.goal_minutes, "min"),
      done: goals.today_minutes >= goals.goal_minutes,
    },
    week: {
      label: "This week",
      value: Math.min(goals.week_sessions, goals.goal_sessions),
      max: goals.goal_sessions,
      text: goalText(goals.week_sessions, goals.goal_sessions, "sessions"),
      done: goals.week_sessions >= goals.goal_sessions,
    },
  };
}

// ---- Achievements ------------------------------------------------------------------------------

export const TIER_NAMES: Record<Tier, string> = {
  1: "Bronze",
  2: "Silver",
  3: "Gold",
  4: "Platinum",
};

/** The meter label and the unit after "6 of 10" for each kind of condition. */
const ACHIEVEMENT_UNITS: Record<AchievementUnit, [string, string]> = {
  sessions: ["Sessions", ""],
  hours: ["Hours", ""],
  days: ["Days", ""],
  level: ["Level", ""],
  quests: ["Quests", ""],
  letters: ["Letters", ""],
  accuracy: ["Best accuracy", "%"],
  rhythm: ["Best rhythm", "%"],
  speed: ["Best speed", "WPM"],
  // A challenge: Blind mode, then the speed ladder.
  percent: ["Best run", "%"],
  wpm: ["Best run", "WPM"],
  minutes: ["Longest session", "min"],
  chars: ["Best run", ""],
  ms: ["Best gain", "ms"],
  keys: ["Letters", ""],
  pairs: ["Transitions", ""],
  wins: ["Wins", ""],
};

/** The meter of an achievement still in progress, or `null` when it has none. */
export function achievementMeter(achievement: Achievement): MeterView | null {
  const { value, goal, unit } = achievement;
  if (value === null || goal === null || unit === null) {
    return null;
  }
  const [label, after] = ACHIEVEMENT_UNITS[unit];
  // A percentage keeps one decimal, so 96.4 of 97% does not read as 96 of 97%.
  const shown = (n: number) =>
    after === "%"
      ? (Math.floor(n * 10 + 1e-9) / 10).toLocaleString("en")
      : amount(n, unit);
  const numbers = `${shown(value)} of ${shown(goal)}`;
  return {
    label,
    value: Math.min(value, goal),
    max: goal,
    text:
      after === "%" ? `${numbers}%` : after ? `${numbers} ${after}` : numbers,
    done: value >= goal,
  };
}

/** "Sep 12", with the year when it is not this one. */
export function earnedOn(ts: string, now: Date = new Date()): string {
  const date = new Date(ts);
  if (Number.isNaN(date.getTime())) {
    return "";
  }
  const sameYear = date.getFullYear() === now.getFullYear();
  return date.toLocaleDateString("en", {
    month: "short",
    day: "numeric",
    ...(sameYear ? {} : { year: "numeric" }),
  });
}

export interface AchievementGroups {
  /** Oldest first. */
  earned: Achievement[];
  inProgress: Achievement[];
  hidden: Achievement[];
  /** How many of `total` are earned, and how many more came from events, which can be missed. */
  count: number;
  fromEvents: number;
  total: number;
}

/**
 * The three sections of the Achievements tab. A condition the policies leave uncounted, such as a
 * streak while streaks are off, waits out of sight until it counts again.
 */
export function achievementGroups(items: Achievement[]): AchievementGroups {
  const earned = items
    .filter((item) => item.earned !== null)
    .sort((a, b) => Date.parse(a.earned ?? "") - Date.parse(b.earned ?? ""));
  return {
    earned,
    inProgress: items.filter(
      (item) => item.earned === null && !item.hidden && item.unit !== null,
    ),
    hidden: items.filter((item) => item.earned === null && item.hidden),
    count: earned.filter((item) => !item.event).length,
    fromEvents: earned.filter((item) => item.event).length,
    total: items.filter((item) => !item.event).length,
  };
}

/** "Level 14, 2,340 of 3,100 XP" over the opening of the Achievements tab. */
export function levelHead(level: Level): string {
  return `Level ${level.level}, ${level.into.toLocaleString("en")} of ${level.need.toLocaleString("en")} XP`;
}
