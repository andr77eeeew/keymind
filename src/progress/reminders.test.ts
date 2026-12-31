import { createPinia, setActivePinia } from "pinia";
import { beforeEach, describe, expect, it } from "vitest";
import { useSettingsStore } from "../stores/settings";
import type { ReminderState } from "../typing/api";
import type { Settings } from "../typing/types";
import { followsHabit, quietNote, shownTime, whenNote } from "./reminders";

const NEW: ReminderState = { usual: null, days_needed: 5, earliest: "12:00" };
const KNOWN: ReminderState = {
  usual: "19:10",
  days_needed: 5,
  earliest: "19:10",
};

describe("the reminder in Settings", () => {
  let fixed: Settings;
  let smart: Settings;

  beforeEach(() => {
    setActivePinia(createPinia());
    fixed = useSettingsStore().settings;
    smart = { ...fixed, reminder_when: "smart" };
  });

  it("says what Smart does, before and after there is a habit", () => {
    expect(whenNote(smart, NEW)).toContain("needs 5 days");
    expect(whenNote(smart, KNOWN)).toBe(
      `At ${shownTime("19:10")}, when you usually start.`,
    );
    expect(whenNote(fixed, KNOWN)).toContain(`would use ${shownTime("19:10")}`);
    expect(whenNote(fixed, null)).toContain("real habits");
  });

  it("keeps the fixed time in use until Smart knows better", () => {
    expect(followsHabit(smart, NEW)).toBe(false);
    expect(followsHabit(smart, KNOWN)).toBe(true);
    expect(followsHabit(fixed, KNOWN)).toBe(false);
    expect(followsHabit(smart, null)).toBe(false);
  });

  it("warns when quiet hours move the reminder or drop it", () => {
    expect(quietNote(fixed, NEW)).toBe("No reminders in these hours.");
    const early = { ...fixed, reminder_time: "06:30" };
    expect(quietNote(early, { ...NEW, earliest: "08:00" })).toBe(
      `These hours cover ${shownTime("06:30")}, so the reminder comes at ${shownTime("08:00")}.`,
    );
    const late = { ...fixed, reminder_time: "22:30" };
    expect(quietNote(late, { ...NEW, earliest: null })).toContain(
      "no reminder comes",
    );
    expect(quietNote(smart, { ...KNOWN, earliest: null })).toContain(
      shownTime("19:10"),
    );
    expect(
      quietNote({ ...late, reminders: false }, { ...NEW, earliest: null }),
    ).toBe("No reminders in these hours.");
  });
});
