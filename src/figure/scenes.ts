import type { ProgressTab, Screen } from "../stores/app";
import type { Mode } from "../typing/types";
import type { Figure } from "./scene";

/**
 * Which figure stands for what (ADR-0022). The paint keeps to one meaning: amber for what comes next,
 * blue for the past and for books, lilac for the brain and for what was earned, coral for code and for
 * rules, teal for a result.
 */
const SPHERE: Figure = { shape: "sphere", paint: "amber" };
const HALO: Figure = { shape: "halo", paint: "lilac" };
const RESULT: Figure = { shape: "rings", paint: "teal" };

const MODES: Record<Mode, Figure> = {
  adaptive: HALO,
  words: { shape: "ribbons", paint: "amber" },
  texts: { shape: "fan", paint: "blue" },
  code: { shape: "stripes", paint: "coral" },
  symbols: { shape: "petals", paint: "lilac" },
  zen: { shape: "glow", paint: "amber" },
  test: SPHERE,
};

const TABS: Record<ProgressTab, Figure> = {
  achievements: { shape: "petals", paint: "lilac" },
  quests: { shape: "sphere", paint: "coral" },
  challenges: { shape: "stripes", paint: "coral" },
};

/** Settings is all controls, so its paper is bare. The typing screen has a figure of its own. */
const SCREENS: Record<
  Exclude<Screen, "progress" | "settings" | "typing">,
  Figure
> = {
  onboarding: SPHERE,
  home: SPHERE,
  setup: SPHERE,
  brain: HALO,
  statistics: { shape: "dunes", paint: "blue" },
  summary: RESULT,
  past: RESULT,
  "test-result": RESULT,
};

/** The figure of a screen, or of the mode that is chosen or pointed at there. Null is bare paper. */
export function figureFor(
  screen: Screen,
  { mode, tab }: { mode?: Mode | null; tab?: ProgressTab } = {},
): Figure | null {
  switch (screen) {
    case "settings":
    case "typing":
      return null;
    case "progress":
      return TABS[tab ?? "achievements"];
    case "home":
    case "setup":
      return mode ? MODES[mode] : SCREENS[screen];
    default:
      return SCREENS[screen];
  }
}
