/** Where the figure stands and how it is drawn. Pure, so it can be tested without a canvas. */

export type FigureShape = "sphere" | "glow" | "halo";
export type FigurePaint = "amber" | "blue" | "lilac" | "teal";
export type Rgb = [number, number, number];

export interface Figure {
  shape: FigureShape;
  paint: FigurePaint;
  /** The middle, as a fraction of the width of the paper. */
  x: number;
  /** The middle, in CSS pixels from the top of the paper. */
  y: number;
  /** The diameter in CSS pixels, for a window of 1100 px or wider. */
  size: number;
}

/** The numbers the shader knows the shapes by. */
const SHAPE_IDS: Record<FigureShape, number> = { sphere: 0, glow: 1, halo: 2 };

const FULL_SIZE_WIDTH = 1100;
const SMALLEST_SCALE = 0.6;

/**
 * The figure in the units of the shader: x from -0.5 to 0.5, y upwards, and one is the width of the
 * paper. A narrower window draws the figure smaller, so it stays in its corner.
 */
export function placeFigure(
  figure: Figure,
  width: number,
  height: number,
): [number, number, number, number] {
  const scale = Math.min(1, Math.max(SMALLEST_SCALE, width / FULL_SIZE_WIDTH));
  return [
    SHAPE_IDS[figure.shape],
    figure.x - 0.5,
    (height / 2 - figure.y) / width,
    (figure.size * scale) / width,
  ];
}

/** `#rrggbb` as three numbers from 0 to 1, or `fallback` for anything else. */
export function hexToRgb(hex: string, fallback: Rgb): Rgb {
  const found = /^#([0-9a-f]{6})$/i.exec(hex.trim());
  if (!found) {
    return fallback;
  }
  const n = parseInt(found[1], 16);
  return [((n >> 16) & 255) / 255, ((n >> 8) & 255) / 255, (n & 255) / 255];
}

const CALM_MS = 1000 / 30;
const BUSY_MS = 1000 / 60;
/** A frame that comes this early is taken, or a 60 Hz screen would drop to 20 frames a second. */
const EARLY_MS = 3;

/** Whether enough time has passed to draw again. A screen of 144 Hz must not cost more than 60. */
export function frameIsDue(sinceLastMs: number, calm: boolean): boolean {
  return sinceLastMs >= (calm ? CALM_MS : BUSY_MS) - EARLY_MS;
}
