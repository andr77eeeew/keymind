import { describe, expect, it } from "vitest";
import type { SyncState } from "../typing/api";
import { ago, divergedNote, syncNote } from "./sync";

const NOW = new Date(2026, 11, 31, 18, 0);
const before = (minutes: number) =>
  new Date(NOW.getTime() - minutes * 60_000).toISOString();

const STATE: SyncState = {
  on: true,
  with: "folder",
  folder: "D:\\Cloud",
  repository: null,
  running: false,
  connecting: false,
  synced_at: before(5),
  computers: 2,
  diverged: 0,
  error: null,
  sign_in: false,
};

describe("the time of a sync", () => {
  it("counts minutes for an hour, then names the time and the day", () => {
    expect(ago(before(0), NOW)).toBe("just now");
    // A clock that was set back.
    expect(ago(before(-3), NOW)).toBe("just now");
    expect(ago(before(1), NOW)).toBe("a minute ago");
    expect(ago(before(59), NOW)).toBe("59 minutes ago");
    expect(ago(before(120), NOW)).toMatch(/^today at /);
    expect(ago(before(24 * 60), NOW)).toMatch(/^on December 30 at /);
    expect(ago(before(400 * 24 * 60), NOW)).toMatch(/2025 at /);
  });
});

describe("the note about sync", () => {
  it("says when and with how many computers", () => {
    expect(syncNote(STATE, NOW)).toBe(
      "Last synced 5 minutes ago. 2 computers use the folder.",
    );
    expect(syncNote({ ...STATE, computers: 1 }, NOW)).toContain(
      "Only this computer",
    );
    expect(syncNote({ ...STATE, with: "git" }, NOW)).toContain(
      "2 computers use the repository",
    );
    expect(syncNote({ ...STATE, computers: null }, NOW)).toBe(
      "Last synced 5 minutes ago.",
    );
  });

  it("says when nothing was synced yet", () => {
    const never = { ...STATE, synced_at: null, computers: null };
    expect(syncNote({ ...never, running: true }, NOW)).toMatch(/^Syncing/);
    expect(syncNote(never, NOW)).toMatch(/^Waiting/);
    expect(syncNote({ ...never, error: "x" }, NOW)).toBe("Not synced yet.");
  });

  it("counts the files that do not match", () => {
    expect(divergedNote(1)).toMatch(/^1 journal file /);
    expect(divergedNote(3)).toMatch(/^3 journal files /);
  });
});
