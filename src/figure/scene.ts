/** Where the figure stands and how it is drawn. Pure, so it can be tested without a canvas. */

export type FigureShape =
  | "sphere"
  | "glow"
  | "halo"
  | "ribbons"
  | "fan"
  | "stripes"
  | "petals"
  | "dunes"
  | "rings";
export type FigurePaint = "amber" | "blue" | "lilac" | "coral" | "teal";
export type Rgb = [number, number, number];

/** Where a figure stands without a slot: x as a fraction of the width of the paper, the rest in CSS pixels. */
export interface Place {
  x: number;
  y: number;
  /** For a window of 1100 px or wider. */
  size: number;
}

/** The sheets of a fan: how many there are, and how many have landed. Half a sheet still hangs. */
export interface Sheets {
  total: number;
  landed: number;
}

export interface Figure {
  shape: FigureShape;
  paint: FigurePaint;
  /** Only for a screen without a slot, where the text leaves a corner free. */
  place?: Place;
  /** A fan that is still being laid. Without it all its sheets are there. */
  sheets?: Sheets;
  /** Rings that run outwards faster than they usually do. */
  spreading?: boolean;
}

/** Sheets that land do not make another figure, but another number of them does. */
export function sameFigure(a: Figure | null, b: Figure | null): boolean {
  return (
    a?.shape === b?.shape &&
    a?.paint === b?.paint &&
    a?.sheets?.total === b?.sheets?.total &&
    a?.spreading === b?.spreading
  );
}

/** What the shader needs to know about a figure, in CSS pixels from the top left corner of the paper. */
export interface Scene {
  /** The number of the shape, its middle and its size. */
  shape: [number, number, number, number];
  /** The middle and half the size of the room. Paint never leaves it. */
  room: [number, number, number, number];
  /** How wide the sprayed edge of the room is. */
  edge: number;
}

/** The numbers the shader knows the shapes by. */
export const SHAPE_IDS: Record<FigureShape, number> = {
  sphere: 0,
  glow: 1,
  halo: 2,
  ribbons: 3,
  fan: 4,
  stripes: 5,
  petals: 6,
  dunes: 7,
  rings: 8,
};

/** Bare paper: a room without any space. */
export const NO_SCENE: Scene = {
  shape: [0, 0, 0, 1],
  room: [0, 0, 0, 0],
  edge: 1,
};

export type Box = Pick<DOMRect, "left" | "top" | "width" | "height">;

/** The side of its slot a figure leans to. */
export type SlotAlign = "start" | "end";

const LARGEST_BODY = 460;
/** The size of a body in a slot of side 1. The rest of the slot is for the spray around it. */
const BODY: Partial<Record<FigureShape, number>> = {
  sphere: 0.68,
  halo: 0.78,
  petals: 0.86,
  fan: 0.76,
  rings: 0.62,
  glow: 0.38,
};
/** The other shapes have no outline of their own. They fill the slot, and its edge is their edge. */
function areaSize(
  shape: FigureShape,
  { width, height }: Pick<Box, "width" | "height">,
): number {
  switch (shape) {
    case "ribbons":
      return Math.min(width / 1.15, height * 1.7);
    case "stripes":
      return Math.sqrt(width * height) * 0.6;
    default:
      return height / 0.92;
  }
}

/**
 * Fills the room a layout keeps for the figure, so the layout and not a number keeps it off the
 * text. A slot taller than the largest body holds it at its bottom, next to the words.
 */
export function sceneInSlot(
  shape: FigureShape,
  slot: Box,
  paper: Box,
  align: SlotAlign,
): Scene {
  const { width, height } = slot;
  const left = slot.left - paper.left;
  const top = slot.top - paper.top;
  const room: Scene["room"] = [
    left + width / 2,
    top + height / 2,
    width / 2,
    height / 2,
  ];
  const body = BODY[shape];
  if (body === undefined) {
    return {
      shape: [SHAPE_IDS[shape], room[0], room[1], areaSize(shape, slot)],
      room,
      edge: Math.min(90, Math.min(width, height) * 0.24),
    };
  }
  const side = Math.min(width, height, LARGEST_BODY);
  return {
    shape: [
      SHAPE_IDS[shape],
      align === "end" ? left + width - side / 2 : left + side / 2,
      top + height - side / 2,
      side * body,
    ],
    room,
    edge: Math.min(22, side * 0.09),
  };
}

const FULL_SIZE_WIDTH = 1100;
const SMALLEST_SCALE = 0.6;
const NO_WALLS = 1e4;

/** A narrower window draws a figure without a slot smaller, so it stays in its corner. */
export function sceneInCorner(
  shape: FigureShape,
  place: Place,
  width: number,
): Scene {
  const scale = Math.min(1, Math.max(SMALLEST_SCALE, width / FULL_SIZE_WIDTH));
  const x = place.x * width;
  return {
    shape: [SHAPE_IDS[shape], x, place.y, place.size * scale],
    room: [x, place.y, NO_WALLS, NO_WALLS],
    edge: 1,
  };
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
