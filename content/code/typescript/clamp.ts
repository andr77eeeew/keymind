export const clamp = (value: number, low: number, high: number) =>
  Math.min(Math.max(value, low), high);

export const lerp = (a: number, b: number, t: number) =>
  a + (b - a) * clamp(t, 0, 1);

export const toHex = (rgb: number) =>
  `#${(rgb & 0xffffff).toString(16).padStart(6, "0")}`;
