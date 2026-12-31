import type { ProgressTab, Screen } from "../stores/app";
import type { Mode } from "../typing/types";
import type { Figure, FigurePaint, FigureShape } from "./scene";

/**
 * The paint a shape usually comes in (ADR-0022). It keeps to one meaning: amber for what comes next, blue
 * for the past and for books, lilac for the brain and for what was earned, coral for code and for rules,
 * teal for a result. Curtains are only there to choose, so any paint would do.
 */
const PAINTS: Record<FigureShape, FigurePaint> = {
  sphere: "amber",
  glow: "amber",
  halo: "lilac",
  ribbons: "amber",
  fan: "blue",
  stripes: "coral",
  petals: "lilac",
  dunes: "blue",
  rings: "teal",
  curtains: "coral",
};

export function usualPaint(shape: FigureShape): FigurePaint {
  return PAINTS[shape];
}

function usual(shape: FigureShape): Figure {
  return { shape, paint: PAINTS[shape] };
}

const SPHERE = usual("sphere");
const HALO = usual("halo");
const RESULT = usual("rings");

const MODES: Record<Mode, Figure> = {
  adaptive: HALO,
  words: usual("ribbons"),
  texts: usual("fan"),
  code: usual("stripes"),
  symbols: usual("petals"),
  zen: usual("glow"),
  test: SPHERE,
};

export function modeFigure(mode: Mode): Figure {
  return MODES[mode];
}

const TABS: Record<ProgressTab, Figure> = {
  achievements: usual("petals"),
  quests: { shape: "sphere", paint: "coral" },
  // A week with an event has the figure of its mode.
  events: { shape: "sphere", paint: "lilac" },
  challenges: usual("stripes"),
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
  statistics: usual("dunes"),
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
      return tab === "events" && mode
        ? MODES[mode]
        : TABS[tab ?? "achievements"];
    case "home":
    case "setup":
      return mode ? MODES[mode] : SCREENS[screen];
    default:
      return SCREENS[screen];
  }
}
