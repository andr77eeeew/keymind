import { describe, expect, it } from "vitest";
import type {
  EventBoard,
  EventTask,
  EventWeek,
  WeekEvent,
} from "../typing/api";
import {
  eventLead,
  extraXp,
  homeEvent,
  mainMeter,
  pastLine,
  taskLines,
  weekDates,
} from "./events";

const NOW = new Date(2027, 0, 6);

function task(fields: Partial<EventTask> = {}): EventTask {
  return {
    title: "Type 1,500 symbols",
    value: 840,
    goal: 1500,
    unit: "",
    done: false,
    ...fields,
  };
}

function event(fields: Partial<WeekEvent> = {}): WeekEvent {
  return {
    id: "symbol-week",
    title: "Symbol week",
    first: "2027-01-04",
    last: "2027-01-10",
    mode: "symbols",
    set: null,
    xp: 2,
    xp_so_far: 84,
    main: task(),
    second: task({ title: "Five Symbols sessions", value: 3, goal: 5 }),
    second_xp: 60,
    text: "Type 1,500 symbols during Symbol week.",
    tier: 2,
    earned: null,
    ...fields,
  };
}

function week(fields: Partial<EventWeek> = {}): EventWeek {
  return {
    id: "code-week",
    title: "Code week",
    first: "2027-02-15",
    last: "2027-02-21",
    main: null,
    ...fields,
  };
}

const board = (fields: Partial<EventBoard> = {}): EventBoard => ({
  current: null,
  upcoming: [],
  past: [],
  ...fields,
});

describe("weekDates", () => {
  it("names the month once, or twice when the week crosses it", () => {
    expect(weekDates({ first: "2027-01-04", last: "2027-01-10" }, NOW)).toBe(
      "Jan 4 to 10",
    );
    expect(weekDates({ first: "2027-03-29", last: "2027-04-04" }, NOW)).toBe(
      "Mar 29 to Apr 4",
    );
  });

  it("adds the year when it is not this one", () => {
    const december = new Date(2026, 11, 31);
    expect(
      weekDates({ first: "2027-01-04", last: "2027-01-10" }, december),
    ).toBe("Jan 4 to 10, 2027");
  });
});

describe("eventLead", () => {
  it("opens with the event of the week", () => {
    expect(eventLead(board({ current: event() }))).toEqual({
      label: "Until Sunday, Jan 10",
      title: "Symbol week",
      body: "Sessions in the Symbols mode earn double XP. Adaptive keeps to letters.",
    });
    expect(
      eventLead(board({ current: event({ mode: "code", xp: 3 }) })).body,
    ).toBe("Sessions in the Code mode earn triple XP.");
  });

  it("names the next one in a week without an event", () => {
    const lead = eventLead(board({ upcoming: [week()] }));
    expect(lead.title).toBe("No event this week");
    expect(lead.body).toBe(
      "Code week starts on Monday, Feb 15. Practice earns XP as usual.",
    );
  });

  it("says so when the calendar ran out", () => {
    const past = [week({ main: task() })];
    expect(eventLead(board({ past })).body).toBe(
      "No more events are planned. Practice earns XP as usual.",
    );
  });

  it("keeps to the name of the tab while there is nothing to say", () => {
    expect(eventLead(null).title).toBe("Events");
    expect(eventLead(board())).toEqual(eventLead(null));
  });
});

describe("homeEvent", () => {
  it("shows the event, then the next one, then nothing", () => {
    expect(homeEvent(board({ current: event() }))).toEqual({
      title: "Symbol week",
      text: "Until Sunday, sessions in the Symbols mode earn double XP.",
    });
    expect(homeEvent(board({ upcoming: [week()] }))).toEqual({
      title: "No event this week",
      text: "Code week starts on Monday, Feb 15.",
    });
    expect(homeEvent(board())).toBeNull();
    expect(homeEvent(null)).toBeNull();
  });
});

describe("the tasks", () => {
  it("say what they give", () => {
    expect(taskLines(event())).toEqual([
      {
        key: "main",
        title: "Type 1,500 symbols",
        note: "Main task. Earns the achievement",
        done: false,
        value: "840",
        of: "of 1,500",
      },
      {
        key: "second",
        title: "Five Symbols sessions",
        note: "Until Sunday. 60 XP",
        done: false,
        value: "3",
        of: "of 5",
      },
    ]);
  });

  it("say what they gave", () => {
    const done = event({
      main: task({ value: 1500, done: true }),
      second: task({ value: 5, goal: 5, done: true }),
      earned: "2027-01-06T10:00:00Z",
    });
    expect(taskLines(done).map((line) => line.note)).toEqual([
      "Main task. Achievement earned",
      "Done. 60 XP earned",
    ]);
  });

  it("do not promise an achievement from an earlier run again", () => {
    const again = event({ earned: "2026-09-20T10:00:00Z" });
    expect(taskLines(again)[0].note).toBe(
      "Main task. You have its achievement",
    );
  });

  it("measure the main task, with its unit and never past the end", () => {
    const minutes = task({ value: 47.2, goal: 40, unit: "min", done: true });
    expect(mainMeter(event({ main: minutes }))).toEqual({
      label: "Type 1,500 symbols",
      value: 40,
      max: 40,
      text: "47 of 40 min",
      done: true,
    });
    expect(mainMeter(event(), "Main task").label).toBe("Main task");
  });
});

describe("pastLine", () => {
  it("says how far the main task got", () => {
    expect(pastLine(week({ main: task() }), NOW)).toEqual({
      key: "2027-02-15",
      title: "Code week",
      note: "Feb 15 to 21. Type 1,500 symbols",
      done: false,
      value: "840",
      of: "of 1,500",
    });
    expect(
      pastLine(week({ main: task({ value: 1620, done: true }) }), NOW)?.note,
    ).toBe("Feb 15 to 21. Achievement earned");
  });

  it("has no row without a result", () => {
    expect(pastLine(week(), NOW)).toBeNull();
  });
});

describe("extraXp", () => {
  it("starts a line", () => {
    expect(extraXp(event())).toBe("Double XP");
    expect(extraXp(event({ xp: 4 }))).toBe("4 times the XP");
  });
});
