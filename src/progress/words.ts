// What XP, levels and rewards say, in words, for the summary and the reward band. Pure, so the
// wording is tested without a screen. The numbers come from the rules engine (ADR-0013).
import type { Reward, SessionXp } from "../typing/api";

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
    case "quest":
      return {
        title: "Quest done",
        text: reward.xp ? `+${reward.xp} XP` : "",
        side: "right",
        level: false,
      };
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
