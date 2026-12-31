import type { ReminderState } from "../typing/api";
import type { Settings } from "../typing/types";

/** What Settings says about the reminder (ADR-0024). The core decides when it comes. */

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
  return settings.reminder_when === "smart"
    ? `At ${state.usual}, when you usually start.`
    : `Smart would use ${state.usual}, when you usually start.`;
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
  const at = followsHabit(settings, state)
    ? state.usual
    : settings.reminder_time;
  if (state.earliest === null) {
    return `These hours cover ${at} and the rest of the day, so no reminder comes.`;
  }
  return state.earliest === at
    ? "No reminders in these hours."
    : `These hours cover ${at}, so the reminder comes at ${state.earliest}.`;
}
