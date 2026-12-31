import type { Mode, TypingColour, TypingFigure } from "../typing/types";
import type { Figure, FigureShape, Place } from "./scene";
import { modeFigure, usualPaint } from "./scenes";

/** The progress line of the typing screen has as many parts, so the figure changes with it. */
export const FIFTHS = 5;
/** How much paint there is before the first word. The rest comes with the text. */
const FIRST_DENSITY = 0.45;
/** Seconds the light has gone on by the next fifth, as if the figure had moved all along. */
const TURN = 5;
/** What is left of the paint while the session is paused. */
const PAUSED = 0.4;
/** Old lines of Zen pass over a figure the user chose for it, so there it is pale. */
const UNDER_ZEN = 0.4;

/** The top right corner, which the text leaves free in every window. */
const CORNER: Place = { x: 0.94, y: -20, size: 382 };
/** Zen has nothing at the top, so its glow lies above the middle of the text. */
const ABOVE: Place = { x: 0.5, y: -170, size: 1000 };

export function typingPlace(mode: Mode, shape: FigureShape): Place {
  return mode === "zen" && shape === "glow" ? ABOVE : CORNER;
}

/** The figure behind the text (ADR-0022): of the mode, or the one the user chose. */
export function typingFigure(
  mode: Mode,
  figure: TypingFigure,
  colour: TypingColour,
): Figure {
  const own: Figure =
    figure === "mode"
      ? modeFigure(mode)
      : { shape: figure, paint: usualPaint(figure) };
  const pale = mode === "zen" && own.shape !== "glow";
  return {
    ...own,
    ...(colour !== "figure" && { paint: colour }),
    ...(pale && { density: UNDER_ZEN }),
  };
}

/** What there is to choose from, in the order of Settings. */
export const TYPING_FIGURES: readonly TypingFigure[] = [
  "mode",
  "sphere",
  "halo",
  "petals",
  "fan",
  "rings",
  "glow",
  "ribbons",
  "dunes",
  "stripes",
  "curtains",
];
export const TYPING_COLOURS: readonly TypingColour[] = [
  "figure",
  "amber",
  "blue",
  "lilac",
  "coral",
  "teal",
];
/** The modes that stand for "By mode" in a sample. */
const SAMPLE_MODES: readonly Mode[] = ["adaptive", "words", "texts", "code"];

/** What a choice of figure and colour looks like: one figure, or those of several modes. */
export function sampleOf(figure: TypingFigure, colour: TypingColour): Figure[] {
  const modes = figure === "mode" ? SAMPLE_MODES : SAMPLE_MODES.slice(0, 1);
  return modes.map((mode) => typingFigure(mode, figure, colour));
}

/** The whole fifths that are behind. The progress of a timed session is the time that is left. */
export function fifthsDone(progress: number, timed: boolean): number {
  const done = timed ? 1 - progress : progress;
  // A share such as 3 of 5 must not end up just below its fifth.
  return Math.min(FIFTHS, Math.max(0, Math.floor(done * FIFTHS + 1e-6)));
}

/** The figure after so many fifths. A fan gains sheets, any other shape gains paint. */
export function atFifth(
  figure: Figure,
  fifths: number,
  paused: boolean,
): Figure {
  const fan = figure.shape === "fan";
  const density = fan
    ? 1
    : FIRST_DENSITY + ((1 - FIRST_DENSITY) * fifths) / FIFTHS;
  return {
    ...figure,
    density: paused ? density * PAUSED : density,
    turn: fifths * TURN,
    ...(fan && { sheets: { total: FIFTHS + 1, landed: fifths + 1 } }),
  };
}
