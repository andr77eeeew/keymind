// What the weekly events say, in words (ADR-0020). Pure, so the wording is tested without a screen.
import type {
  EventBoard,
  EventTask,
  EventWeek,
  WeekEvent,
} from "../typing/api";
import { MODE_NAMES } from "../typing/remembered";
import { outOf, xpTimes, type MeterView } from "./words";

/** The dates of the core are local days, and `new Date("2027-01-04")` would read them as UTC. */
function localDay(day: string): Date {
  const [year, month, date] = day.split("-").map(Number);
  return new Date(year, month - 1, date);
}

const monthDay = (date: Date) =>
  date.toLocaleDateString("en", { month: "short", day: "numeric" });

/** "Jan 4 to 10", "Mar 29 to Apr 4", and the year of the last day when it is not this one. */
export function weekDates(
  week: { first: string; last: string },
  now: Date = new Date(),
): string {
  const [first, last] = [localDay(week.first), localDay(week.last)];
  const end =
    first.getMonth() === last.getMonth()
      ? String(last.getDate())
      : monthDay(last);
  const year =
    last.getFullYear() === now.getFullYear() ? "" : `, ${last.getFullYear()}`;
  return `${monthDay(first)} to ${end}${year}`;
}

/** An event always starts on Monday. */
function starts(week: EventWeek): string {
  return `${week.title} starts on Monday, ${monthDay(localDay(week.first))}.`;
}

/** "Double XP", at the start of a line about the mode that earns more this week. */
export function extraXp(event: WeekEvent): string {
  const times = xpTimes(event.xp);
  return `${times[0].toUpperCase()}${times.slice(1)}`;
}

export interface EventLead {
  label: string;
  title: string;
  body: string;
}

/** The opening of the Events tab. Without a board it is loading or could not be read. */
export function eventLead(board: EventBoard | null): EventLead {
  const event = board?.current;
  if (event) {
    const letters =
      event.mode === "symbols" ? " Adaptive keeps to letters." : "";
    return {
      label: `Until Sunday, ${monthDay(localDay(event.last))}`,
      title: event.title,
      body: `Sessions in the ${MODE_NAMES[event.mode]} mode earn ${xpTimes(event.xp)}.${letters}`,
    };
  }
  if (board && (board.upcoming.length > 0 || board.past.length > 0)) {
    const next: EventWeek | undefined = board.upcoming[0];
    return {
      label: "Events run from Monday to Sunday",
      title: "No event this week",
      body: `${next ? starts(next) : "No more events are planned."} Practice earns XP as usual.`,
    };
  }
  return {
    label: "Events run offline, by your local date",
    title: "Events",
    body: "",
  };
}

/** The event on Home. Nothing at all when nothing is planned. */
export function homeEvent(
  board: EventBoard | null,
): { title: string; text: string } | null {
  if (board?.current) {
    const { title, mode, xp } = board.current;
    return {
      title,
      text: `Until Sunday, sessions in the ${MODE_NAMES[mode]} mode earn ${xpTimes(xp)}.`,
    };
  }
  const next: EventWeek | undefined = board?.upcoming[0];
  return next ? { title: "No event this week", text: starts(next) } : null;
}

export interface EventLine {
  key: string;
  title: string;
  note: string;
  done: boolean;
  value: string;
  of: string;
}

function line(task: EventTask, key: string, note: string): EventLine {
  const [value, of] = outOf(task.value, task.goal, task.unit).split(" of ");
  return {
    key,
    title: task.title,
    note,
    done: task.done,
    value,
    of: `of ${of}`,
  };
}

/** The two tasks of the week. */
export function taskLines(event: WeekEvent): EventLine[] {
  let reward = "Earns the achievement";
  if (event.main.done) {
    reward = "Achievement earned";
  } else if (event.earned !== null) {
    reward = "You have its achievement";
  }
  return [
    line(event.main, "main", `Main task. ${reward}`),
    line(
      event.second,
      "second",
      event.second.done
        ? `Done. ${event.second_xp} XP earned`
        : `Until Sunday. ${event.second_xp} XP`,
    ),
  ];
}

/** A past event: how far its main task got. */
export function pastLine(
  week: EventWeek,
  now: Date = new Date(),
): EventLine | null {
  if (week.main === null) {
    return null;
  }
  const { main } = week;
  const result = main.done ? "Achievement earned" : main.title;
  return {
    ...line(main, week.first, `${weekDates(week, now)}. ${result}`),
    title: week.title,
  };
}

/** The main task as a meter, on Home, in its achievement and among the goals of a summary. */
export function mainMeter(
  event: WeekEvent,
  label = event.main.title,
): MeterView {
  const { value, goal, unit, done } = event.main;
  return {
    label,
    value: Math.min(value, goal),
    max: goal,
    text: outOf(value, goal, unit),
    done,
  };
}
