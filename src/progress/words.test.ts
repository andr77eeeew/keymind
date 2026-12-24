import { describe, expect, it } from "vitest";
import type {
  Achievement,
  Goals,
  Quest,
  SessionXp,
  Streak,
} from "../typing/api";
import {
  achievementGroups,
  achievementMeter,
  bandLines,
  dayLines,
  earnedOn,
  goalMeters,
  levelHead,
  levelOfId,
  questFigure,
  questMeter,
  questNote,
  questTag,
  streakHead,
  streakKept,
  streakLine,
  streakToday,
  xpRows,
} from "./words";

function xp(fields: Partial<SessionXp>): SessionXp {
  return {
    mode: "adaptive",
    reason: "completed",
    practice_ms: 186_000,
    accuracy: 97,
    base: 31,
    bonus: 12,
    xp: 42,
    new_level: null,
    achievements: [],
    earned: [],
    ...fields,
  };
}

describe("xpRows", () => {
  it("reads like the summary mockup for an adaptive session", () => {
    expect(xpRows(xp({ practice_ms: 180_000, base: 30, xp: 41 }))).toEqual([
      { label: "3 min of practice", value: "30" },
      { label: "Accuracy 97%", value: "× 0.97" },
      { label: "Focus gain, up to 20", value: "+12" },
    ]);
  });

  it("shows a part of a minute with one decimal", () => {
    expect(xpRows(xp({}))[0]).toEqual({
      label: "3.1 min of practice",
      value: "31",
    });
  });

  it("shows the focus gain of a Symbols session, which its XP counts too", () => {
    expect(xpRows(xp({ mode: "symbols" }))).toContainEqual({
      label: "Focus gain, up to 20",
      value: "+12",
    });
  });

  it("has no focus row in a mode without a focus", () => {
    const labels = xpRows(xp({ mode: "words", bonus: 0 })).map(
      (row) => row.label,
    );
    expect(labels).not.toContain("Focus gain, up to 20");
  });

  it("gives Zen its fixed factor instead of accuracy", () => {
    expect(xpRows(xp({ mode: "zen", accuracy: null, bonus: 0 }))[1]).toEqual({
      label: "Zen, nothing to check",
      value: "× 0.5",
    });
  });

  it("says why a short session earned nothing", () => {
    expect(
      xpRows(xp({ practice_ms: 9_000, base: 0, bonus: 0, xp: 0 })),
    ).toEqual([{ label: "Under 10 s of practice", value: "0" }]);
  });
});

describe("bandLines", () => {
  it("puts a level on the right, in the accent", () => {
    expect(bandLines({ ts: "t", id: "level-15", kind: "level" })).toMatchObject(
      { title: "Level 15", side: "right", level: true },
    );
  });

  it("names a finished quest and its XP", () => {
    expect(
      bandLines({
        ts: "t",
        id: "quest-2026-11-05-one",
        kind: "quest",
        xp: 20,
        title: "Finish three sessions",
      }),
    ).toMatchObject({
      title: "Quest done",
      text: "Finish three sessions, +20 XP",
      side: "right",
      level: false,
    });
    expect(bandLines({ ts: "t", id: "q", kind: "quest", xp: 20 })?.text).toBe(
      "+20 XP",
    );
  });

  it("names an achievement by its title", () => {
    expect(
      bandLines({
        ts: "t",
        id: "achievement-clean-run",
        kind: "achievement",
        title: "Clean run",
      }),
    ).toMatchObject({ title: "Achievement", text: "Clean run", level: false });
    expect(
      bandLines({ ts: "t", id: "achievement-x", kind: "achievement" })?.text,
    ).toBe("The summary has the details");
  });

  it("says that today counts, with the flame", () => {
    expect(dayLines(23)).toEqual({
      title: "Day 23",
      text: "Today counts for your streak",
      side: "right",
      level: false,
      flame: true,
    });
  });

  it("skips what this version does not know", () => {
    expect(bandLines({ ts: "t", id: "x", kind: "unknown" })).toBeNull();
    expect(bandLines({ ts: "t", id: "level-x", kind: "level" })).toBeNull();
  });

  it("reads the level from its id", () => {
    expect(levelOfId("level-2")).toBe(2);
    expect(levelOfId("quest-level-2")).toBeNull();
  });
});

function quest(fields: Partial<Quest>): Quest {
  return {
    id: "quest-2026-11-05-ten",
    period: "daily",
    title: "Type 10 minutes at 96% or better",
    value: 7.9,
    goal: 10,
    unit: "min",
    done: false,
    xp: 20,
    gram: null,
    target_ms: null,
    now_ms: null,
    ...fields,
  };
}

describe("quests", () => {
  it("counts whole minutes, so ten of ten waits for the quest", () => {
    expect(questMeter(quest({}))).toEqual({
      label: "Progress",
      value: 7.9,
      max: 10,
      text: "7 of 10 min",
      done: false,
    });
    expect(questMeter(quest({ value: 9.99 })).text).toBe("9 of 10 min");
    expect(questMeter(quest({ value: 1, goal: 1, unit: "" })).text).toBe(
      "1 of 1",
    );
  });

  it("shows the latest time of a personal quest", () => {
    const personal = quest({
      period: "personal",
      value: 9,
      goal: 15,
      unit: "ms",
      gram: "ss",
      target_ms: 190,
      now_ms: 196.4,
    });
    expect(questMeter(personal)).toMatchObject({
      label: "Now 196 ms",
      text: "9 of 15 ms",
    });
    expect(questMeter({ ...personal, now_ms: null }).label).toBe(
      "Not measured yet",
    );
  });

  it("splits the figure of a row and says when it is done", () => {
    expect(questFigure(quest({}))).toEqual({ value: "7", of: "of 10 min" });
    expect(questNote(quest({}))).toBe("Daily");
    expect(questNote(quest({ period: "weekly", done: true }))).toBe(
      "Weekly. Done",
    );
    expect(questNote(quest({ period: "personal", now_ms: 411.6 }))).toBe(
      "From the brain. Now 412 ms",
    );
  });

  it("tags by kind on Home and by deadline on the Quests tab", () => {
    expect(questTag(quest({}), "home")).toBe("Daily");
    expect(questTag(quest({}), "quests")).toBe("Today");
    expect(questTag(quest({ period: "weekly" }), "quests")).toBe(
      "Until Sunday",
    );
    expect(questTag(quest({ period: "personal" }), "home")).toBe(
      "From the brain",
    );
    expect(questTag(quest({ period: "personal" }), "quests")).toBe("Personal");
  });
});

function streak(fields: Partial<Streak>): Streak {
  return { days: 23, longest: 30, freezes: 1, today: true, ...fields };
}

describe("streak", () => {
  it("says what keeps it and what a freeze does", () => {
    expect(streakLine(streak({}), true)).toBe(
      "Today counts. One freeze left. It saves a missed day.",
    );
    expect(streakLine(streak({ freezes: 2 }), true)).toBe(
      "Today counts. Two freezes left. Each saves a missed day.",
    );
    expect(streakLine(streak({ today: false, freezes: 0 }), true)).toBe(
      "Five minutes today keeps it. A freeze comes with every 7 days.",
    );
    expect(streakLine(streak({ freezes: 2 }), false)).toBe("Today counts.");
  });

  it("starts from nothing, and remembers the longest", () => {
    expect(streakLine(streak({ days: 0, longest: 0, freezes: 0 }), true)).toBe(
      "Your first session starts it.",
    );
    expect(streakLine(streak({ days: 0, freezes: 0 }), true)).toBe(
      "Five minutes today starts a new one. Your longest was 30 days.",
    );
  });

  it("says beside the goals of a summary what the day still needs", () => {
    const goals = (today_minutes: number): Goals => ({
      today_minutes,
      goal_minutes: 10,
      week_sessions: 1,
      goal_sessions: 5,
      suggested_minutes: null,
    });
    expect(streakKept(streak({}), goals(12))).toEqual({
      head: "Streak 23 days.",
      text: "Today counts.",
    });
    const open = streak({ today: false });
    expect(streakKept(open, goals(3.2)).text).toBe(
      "Two more minutes today keep it.",
    );
    expect(streakKept(open, goals(4.5)).text).toBe(
      "One more minute today keeps it.",
    );
    expect(streakKept(streak({ days: 0, today: false }), goals(0.4))).toEqual({
      head: "No streak yet.",
      text: "Five more minutes today start one.",
    });
  });

  it("says what the flame means", () => {
    expect(streakToday(streak({}))).toBe("Today counts");
    expect(streakToday(streak({ today: false }))).toBe(
      "Today does not count yet",
    );
    expect(streakToday(streak({ days: 0, today: false }))).toBe(
      "Five minutes today starts a new one",
    );
    expect(streakToday(streak({ days: 0, longest: 0, today: false }))).toBe(
      "Your first session starts it",
    );
  });

  it("heads the Progress page", () => {
    expect(streakHead(streak({}), true)).toBe(
      "Streak 23 days, one freeze left",
    );
    expect(streakHead(streak({ days: 1 }), false)).toBe("Streak 1 day");
    expect(streakHead(streak({ days: 0 }), true)).toBe("Streak 0 days");
  });
});

describe("goals", () => {
  const goals: Goals = {
    today_minutes: 12.6,
    goal_minutes: 20,
    week_sessions: 5,
    goal_sessions: 5,
    suggested_minutes: null,
  };

  it("draws today in minutes and the week in sessions", () => {
    const meters = goalMeters(goals);
    expect(meters.today).toMatchObject({
      text: "12 of 20 min",
      done: false,
    });
    expect(meters.week).toMatchObject({
      text: "5 of 5 sessions",
      done: true,
    });
  });

  it("keeps the bar full past the goal", () => {
    const meters = goalMeters({ ...goals, today_minutes: 31 });
    expect(meters.today).toMatchObject({ value: 20, text: "31 of 20 min" });
  });
});

function achievement(fields: Partial<Achievement>): Achievement {
  return {
    id: "achievement-level-ground",
    tier: 2,
    hidden: false,
    title: "Level ground",
    text: "Bring 10 transitions under 150 ms.",
    earned: null,
    value: 6,
    goal: 10,
    unit: "pairs",
    ...fields,
  };
}

describe("achievements", () => {
  it("words each kind of meter", () => {
    expect(achievementMeter(achievement({}))).toEqual({
      label: "Transitions",
      value: 6,
      max: 10,
      text: "6 of 10",
      done: false,
    });
    expect(
      achievementMeter(achievement({ value: 61.97, goal: 100, unit: "hours" }))
        ?.text,
    ).toBe("61 of 100");
    expect(
      achievementMeter(
        achievement({ value: 96.48, goal: 97, unit: "percent" }),
      ),
    ).toMatchObject({ label: "Best session", text: "96.4 of 97%" });
    expect(
      achievementMeter(achievement({ value: 52.6, goal: 60, unit: "wpm" }))
        ?.text,
    ).toBe("52 of 60 WPM");
    expect(
      achievementMeter(achievement({ value: 212, goal: 500, unit: "chars" })),
    ).toMatchObject({ label: "Best run", text: "212 of 500" });
  });

  it("has no meter without progress", () => {
    expect(
      achievementMeter(achievement({ value: null, goal: null, unit: null })),
    ).toBeNull();
  });

  it("splits earned, in progress and hidden", () => {
    const groups = achievementGroups([
      achievement({ id: "a", earned: "2026-11-30T10:00:00Z" }),
      achievement({ id: "b", earned: "2026-09-12T10:00:00Z" }),
      achievement({ id: "c" }),
      achievement({ id: "streak", unit: null, value: null, goal: null }),
      achievement({ id: "h", hidden: true, title: null, text: null }),
      achievement({ id: "h2", hidden: true, earned: "2026-10-01T10:00:00Z" }),
    ]);
    expect(groups.earned.map((item) => item.id)).toEqual(["b", "h2", "a"]);
    expect(groups.inProgress.map((item) => item.id)).toEqual(["c"]);
    expect(groups.hidden.map((item) => item.id)).toEqual(["h"]);
    expect(groups.total).toBe(6);
  });

  it("dates an achievement, with the year only when it is not this one", () => {
    const now = new Date(2026, 11, 1);
    expect(earnedOn("2026-09-12T10:00:00Z", now)).toBe("Sep 12");
    expect(earnedOn("2025-09-12T10:00:00Z", now)).toBe("Sep 12, 2025");
    expect(earnedOn("not a date", now)).toBe("");
  });

  it("heads the tab with the level", () => {
    expect(levelHead({ level: 14, total: 0, into: 2340, need: 3000 })).toBe(
      "Level 14, 2,340 of 3,000 XP",
    );
  });
});
