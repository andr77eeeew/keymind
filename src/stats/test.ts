import type { SessionRow } from "../typing/api";
import { summaryFigures, type Figure } from "../typing/summary";

/** WPM, accuracy and rhythm evenness, worded as on a summary. */
export function testFigures(row: SessionRow): Figure[] {
  return summaryFigures(false, false, row).figures.filter((figure) =>
    ["WPM", "Accuracy", "Rhythm evenness"].includes(figure.label),
  );
}
