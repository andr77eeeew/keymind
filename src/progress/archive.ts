import type { Imported } from "../typing/api";

/** What Settings says about an import (ADR-0028). */

const count = (value: number, one: string, more: string) =>
  `${value.toLocaleString("en")} ${value === 1 ? one : more}`;

export function importNote({ sessions, texts }: Imported): string {
  const added = [
    ...(sessions ? [count(sessions, "session", "sessions")] : []),
    ...(texts > 0 ? [count(texts, "text", "texts")] : []),
  ];
  if (sessions === null) {
    const and = texts > 0 ? ` and ${added.join("")}` : "";
    return `Added the journals${and}, but the statistics could not be worked out.`;
  }
  return added.length > 0
    ? `Added ${added.join(" and ")}.`
    : "This ZIP has no sessions or texts that are not here already.";
}

/** Files that no longer match are left as they are, and that is said. */
export function keptNote(files: number): string {
  return files === 1
    ? "1 journal file in the ZIP does not match the copy here. The copy was kept."
    : `${files.toLocaleString("en")} journal files in the ZIP do not match the copies here. The copies were kept.`;
}
