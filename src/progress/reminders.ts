import type { ReminderState } from "../typing/api";
import type { Settings } from "../typing/types";

/** What Settings says about the reminder (ADR-0024). The core decides when it comes. */

/** "HH:MM" as the time fields beside it show it, which is 24 or 12 hours by the locale. */
export function shownTime(time: string): string {
  const [hour = 0, minute = 0] = time.split(":").map(Number);
  return new Date(2000, 0, 1, hour, minute).toLocaleTimeString([], {
    hour: "2-digit",
    minute: "2-digit",
  });
}

/** Beside "Fixed time" and "Smart". `state` is null until the core has answered. */
export function whenNote(
  settings: Settings,
  state: ReminderState | null,
): string {
  if (state === null) {
    return "Smart picks a time from your real habits.";
  }
  if (state.usual === null) {
    return settings.reminder_when === "smart"
      ? `Smart needs ${state.days_needed} days of practice. Until then it uses the time below.`
      : `Smart picks a time from your real habits, after ${state.days_needed} days of practice.`;
  }
  const usual = shownTime(state.usual);
  return settings.reminder_when === "smart"
    ? `At ${usual}, when you usually start.`
    : `Smart would use ${usual}, when you usually start.`;
}

/** The fixed time does nothing while Smart knows the habit. */
export function followsHabit(
  settings: Settings,
  state: ReminderState | null,
): boolean {
  return settings.reminder_when === "smart" && (state?.usual ?? null) !== null;
}

/** Warns when quiet hours move the reminder or leave no room for it. */
export function quietNote(
  settings: Settings,
  state: ReminderState | null,
): string {
  if (state === null || !settings.reminders || !settings.quiet_hours) {
    return "No reminders in these hours.";
  }
  const at =
    settings.reminder_when === "smart" && state.usual !== null
      ? state.usual
      : settings.reminder_time;
  if (state.earliest === null) {
    return `These hours cover ${shownTime(at)} and the rest of the day, so no reminder comes.`;
  }
  return state.earliest === at
    ? "No reminders in these hours."
    : `These hours cover ${shownTime(at)}, so the reminder comes at ${shownTime(state.earliest)}.`;
}
