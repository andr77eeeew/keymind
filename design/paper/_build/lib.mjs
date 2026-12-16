// Shared builders for the Paper & Airbrush screens. Most come from the Relief build, because the
// markup is the same: this direction changes the stylesheet, the tokens and, group by group, the
// layout. The builders defined here replace the Relief ones of the same name (an explicit export wins
// over `export *`).
import { page as reliefPage, relief, shell as reliefShell, typingScreen as reliefTypingScreen } from '../../_build/lib.mjs';

export * from '../../_build/lib.mjs';

const FIGURE = '<script src="assets/paper-airbrush.js"></script>\n<script src="assets/figure.js"></script>\n';

// The figure scripts load when the body holds a figure, or when a page asks with figure: true.
// Typing screens open without the on-screen keyboard, as the app has them; the Mockup control brings
// it back as the stage 12 variant.
export function page({ figure = false, ...options }) {
  const html = reliefPage(options.typing ? { ...options, plain: true } : options);
  const wants = figure || /data-(figure|sky)=/.test(options.body);
  return wants ? html.replace('<script src="assets/review.js"></script>\n', `<script src="assets/review.js"></script>\n${FIGURE}`) : html;
}

// A canvas for figure.js. still: one frame, redrawn only on a resize or a theme change (ADR-0019).
// sky: a minute of the day, for the sun, dusk or moon of that hour in place of a shape.
export const paper = ({ shape = 'sphere', paint = 'amber', x = 0.9, y = 60, size = 280, still = false, sky = null, cls = 'paper' } = {}) => {
  const what = sky === null ? `data-figure="${shape}" data-paint="${paint}" data-x="${x}" data-y="${y}" data-size="${size}"` : `data-sky="${sky}"`;
  return `<canvas class="${cls}" ${what}${still ? ' data-still' : ''} aria-hidden="true"></canvas>`;
};

// The window with the menu. Its live figure sits in the top right corner, in the paint of the section:
// amber for Home (what comes next), blue for Statistics (history), lilac for the Brain and Progress.
// Settings, a screen of controls, keeps the paper bare. figure takes
// the options of paper() instead, or false for none.
const CORNER = { shape: 'sphere', x: 0.95, y: -60, size: 220 };
const SECTION_PAINT = { home: 'amber', stats: 'blue', brain: 'lilac', progress: 'lilac' };
export function shell(active, content, { figure, ...options } = {}) {
  const html = reliefShell(active, content, options);
  const f = figure ?? (SECTION_PAINT[active] ? { ...CORNER, paint: SECTION_PAINT[active] } : null);
  return f ? html.replace('<div class="shell">', `<div class="shell">\n${paper(f)}`) : html;
}

// The progress line above the text. Same markup as Relief, so the demo script still drives --v; the
// stylesheet cuts it into five segments, as the story bar of the system does.
export { runBar } from '../../_build/lib.mjs';

// The typing screen: the Relief frame with three changes. A still figure sits behind the bar (none
// on video, where the player is the picture). The contour ground under the keyboard is gone: the
// relief is drawn only where it carries data. The ripple, a wave across the keyboard band, is gone
// too: nothing on the typing screen animates (redesign note 4).
const RIPPLE = /\s*<svg class="ripple"[^]*?<\/svg>/;
export function typingScreen({ figure = {}, ...options }) {
  const html = reliefTypingScreen(options).replace(relief(), '').replace(RIPPLE, '');
  if (figure === null) return html;
  return html.replace(/<main class="app[^"]*">/, (open) => `${open}\n  ${paper({ x: 0.94, y: -20, size: 260, still: true, ...figure })}`);
}
