import { describe, expect, it } from "vitest";
import tokens from "../../design/paper/tokens.css?raw";
import styles from "../styles/paper.css?raw";
import { hexToRgb, type Rgb } from "./scene";

/** The light under the pointer once made text unreadable on dark paper: 1.6:1 instead of 16:1. */
const dark = tokens.indexOf("color-scheme: dark");
const THEMES = { light: tokens.slice(0, dark), dark: tokens.slice(dark) };

function token(theme: keyof typeof THEMES, name: string): Rgb {
  const find = (css: string) =>
    new RegExp(`${name}:\\s*(#[0-9a-f]{6})`, "i").exec(css)?.[1];
  const hex = find(THEMES[theme]) ?? find(tokens);
  if (!hex) {
    throw new Error(`No ${name} in the tokens`);
  }
  return hexToRgb(hex, [0, 0, 0]);
}

/** The strength in the middle of the light, as a fraction. */
function strength(theme: keyof typeof THEMES): number {
  const found = [...styles.matchAll(/--light-strength: (\d+)%;/g)];
  return Number(found[theme === "light" ? 0 : 1][1]) / 100;
}

function luminance(color: Rgb): number {
  const [r, g, b] = color.map((c) =>
    c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4,
  );
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

function contrast(a: Rgb, b: Rgb): number {
  const [high, low] = [luminance(a), luminance(b)].sort((x, y) => y - x);
  return (high + 0.05) / (low + 0.05);
}

describe.each(["light", "dark"] as const)(
  "the pointer light on %s paper",
  (theme) => {
    it.each(["amber", "blue", "lilac", "coral", "teal"])(
      "keeps the text readable in %s",
      (paint) => {
        const paper = token(theme, "--color-paper");
        const light = token(theme, `--paint-${paint}`);
        const share = strength(theme);
        const lit = paper.map((c, i) => c + (light[i] - c) * share) as Rgb;
        expect(contrast(token(theme, "--color-ink"), lit)).toBeGreaterThan(12);
        expect(contrast(token(theme, "--color-muted"), lit)).toBeGreaterThan(
          4.5,
        );
      },
    );
  },
);
