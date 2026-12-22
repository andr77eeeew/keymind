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
  /** The diameter in CSS pixels, for a window of 1100 px or wider. A slot sets its own place. */
  size: number;
}

/** The numbers the shader knows the shapes by. */
const SHAPE_IDS: Record<FigureShape, number> = { sphere: 0, glow: 1, halo: 2 };

const FULL_SIZE_WIDTH = 1100;
const SMALLEST_SCALE = 0.6;

/** Where a figure stands: x as a fraction of the width of the paper, y and size in CSS pixels. */
export type Place = Pick<Figure, "x" | "y" | "size">;

export type Box = Pick<DOMRect, "left" | "top" | "width" | "height">;

/** The side of its slot a figure leans to. */
export type SlotAlign = "start" | "end";

const LARGEST_IN_SLOT = 380;
/** The body is a little smaller than its slot, because the sprayed edge needs the rest. */
const BODY_IN_SLOT = 0.88;

/**
 * Fills the room a layout keeps for the figure, so the layout and not a number keeps it off the
 * text. A slot taller than the largest figure holds it at its bottom, next to the words.
 */
export function placeInSlot(slot: Box, paper: Box, align: SlotAlign): Place {
  const side = Math.min(slot.width, slot.height, LARGEST_IN_SLOT);
  const left = align === "end" ? slot.left + slot.width - side : slot.left;
  return {
    x: (left + side / 2 - paper.left) / paper.width,
    y: slot.top + slot.height - side / 2 - paper.top,
    size: side * BODY_IN_SLOT,
  };
}

/** A narrower window draws a figure without a slot smaller, so it stays in its corner. */
export function placeInCorner(figure: Figure, width: number): Place {
  const scale = Math.min(1, Math.max(SMALLEST_SCALE, width / FULL_SIZE_WIDTH));
  return { x: figure.x, y: figure.y, size: figure.size * scale };
}

/**
 * The figure in the units of the shader: x from -0.5 to 0.5, y upwards, and one is the width of the
 * paper.
 */
export function toShape(
  shape: FigureShape,
  place: Place,
  width: number,
  height: number,
): [number, number, number, number] {
  return [
    SHAPE_IDS[shape],
    place.x - 0.5,
    (height / 2 - place.y) / width,
    place.size / width,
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
