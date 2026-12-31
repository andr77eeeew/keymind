import type { SyncState } from "../typing/api";

/** What Settings says about sync (ADR-0026, ADR-0027). */

/** "just now", "5 minutes ago", then the date and time as this computer writes them. */
export function ago(when: string, now: Date): string {
  const then = new Date(when);
  const minutes = Math.floor((now.getTime() - then.getTime()) / 60_000);
  if (minutes < 1) {
    return "just now";
  }
  if (minutes < 60) {
    return minutes === 1 ? "a minute ago" : `${minutes} minutes ago`;
  }
  const time = then.toLocaleTimeString([], {
    hour: "2-digit",
    minute: "2-digit",
  });
  if (then.toDateString() === now.toDateString()) {
    return `today at ${time}`;
  }
  const date = then.toLocaleDateString("en", {
    day: "numeric",
    month: "long",
    ...(then.getFullYear() === now.getFullYear() ? {} : { year: "numeric" }),
  });
  return `on ${date} at ${time}`;
}

/** The line under the place. An error stands beside it and does not replace it. */
export function syncNote(state: SyncState, now: Date): string {
  if (state.running) {
    return "Syncing. You can keep typing.";
  }
  if (state.synced_at === null) {
    return state.error === null
      ? "Waiting for the first sync."
      : "Not synced yet.";
  }
  const last = `Last synced ${ago(state.synced_at, now)}.`;
  if (state.computers === null) {
    return last;
  }
  const place = state.with === "git" ? "repository" : "folder";
  return state.computers === 1
    ? `${last} Only this computer uses the ${place} so far.`
    : `${last} ${state.computers} computers use the ${place}.`;
}

/** Copies that no longer match are left as they are, and that is said. */
export function divergedNote(files: number): string {
  return files === 1
    ? "1 journal file from another computer does not match the copy here. The copy was kept."
    : `${files} journal files from other computers do not match the copies here. The copies were kept.`;
}
