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
  let html = reliefPage(options.typing ? { ...options, plain: true } : options);
  if (options.gam) html = html.replace('<div class="review__row"><label for="rv-vision">', '<div class="review__row"><span>Streak today</span><span class="review__seg"><button type="button" data-set-streak="today">Counts</button><button type="button" data-set-streak="open">Not yet</button></span></div>\n    <div class="review__row"><label for="rv-vision">');
  if (options.typing) html = html.replace('data-reward="level">Level</button>', 'data-reward="level">Level</button><button type="button" data-reward="streak">Streak</button>');
  const wants = figure || /data-(figure|sky)=/.test(options.body);
  return wants ? html.replace('<script src="assets/review.js"></script>\n', `<script src="assets/review.js"></script>\n${FIGURE}`) : html;
}

// A canvas for figure.js. still: one frame, redrawn only on a resize or a theme change (ADR-0019).
// sky: a minute of the day, for the sun, dusk or moon of that hour in place of a shape.
// slot: the figure fills the visible slot() of its screen, and x, y and size are for a screen with none.
export const paper = ({ shape = 'sphere', paint = 'amber', x = 0.9, y = 60, size = 280, still = false, slot: inSlot = false, sky = null, cls = 'paper' } = {}) => {
  const what = sky === null ? `data-figure="${shape}" data-paint="${paint}" data-x="${x}" data-y="${y}" data-size="${size}"` : `data-sky="${sky}"`;
  return `<canvas class="${cls}" ${what}${still ? ' data-still' : ''}${inSlot ? ' data-slot' : ''} aria-hidden="true"></canvas>`;
};

// ---- The streak. The number alone does not say whether today is already safe, so a flame does: full once
// today has its five minutes, an empty outline until then. Shape and words say it, not colour alone.
// st-on and st-off show one or the other, by the Mockup control or ?streak=open. A day that does not count
// yet is not in the number, so the same streak reads 22 before practice and 23 after (ADR-0013).
export const flame = (lit, cls = '') => `<svg class="flame${lit ? ' is-lit' : ''}${cls ? ` ${cls}` : ''}" viewBox="0 0 16 16" aria-hidden="true"><path d="M8.6 1.1c.4 2.9 4.6 4.5 4.6 8.7a5.2 5.2 0 0 1-10.4 0c0-2.1 1-3.5 2.2-4.5.1 1.2.6 1.9 1.4 2.2-.3-2.5.4-4.8 2.2-6.4z"/>${lit ? '<path class="flame__core" d="M8.2 8.4c.3 1.2 1.9 1.9 1.9 3.5a2.1 2.1 0 0 1-4.2 0c0-1.4 1.6-2 2.3-3.5z"/>' : ''}</svg>`;
export const streak = (on, off) => `<span class="st-on">${on}</span><span class="st-off">${off}</span>`;
const topStreak = (lit, n, words) => `<span class="streak" title="${words}">${flame(lit)}<b>${n}</b><span class="visually-hidden"> ${words}</span></span>`;
const TOP_STREAK = `<a class="top__stat" href="quests.html"><span>Streak</span><span data-show="full loading error">${streak(topStreak(true, 23, 'days. Today counts'), topStreak(false, 22, 'days. Today does not count yet'))}</span><span data-show="empty">${topStreak(false, 0, 'days. Your first session starts it')}</span></a>`;
// The line under a streak, in the words of the app.
export const streakNote = `<span data-show="full loading error">${streak('<b>Today counts.</b> One freeze left. It saves a missed day.', '<b>Five minutes today keeps it.</b> One freeze left. It saves a missed day.')}</span><span data-show="empty">Your first session starts it.</span>`;

// In a summary, beside the goals: whether this day is safe now.
export const STREAK_KEPT = `<p class="streak-row"><span class="st-on">${flame(true)}<span><b>Streak 23 days.</b> Today counts.</span></span><span class="st-off">${flame(false)}<span><b>Streak 22 days.</b> Two more minutes today keep it.</span></span></p>`;

// The window with the menu. Its live figure takes the paint of the section: amber for Home (what comes
// next), blue for Statistics (history), lilac for the Brain and Progress. It fills the slot the layout
// leaves for it; without a slot in view it is a glow in the top right corner. Settings, a screen of
// controls, keeps the paper bare. figure changes any option of paper(), or is false for none.
const CORNER = { shape: 'sphere', x: 0.95, y: -60, size: 220, slot: true };
const SECTION_PAINT = { home: 'amber', stats: 'blue', brain: 'lilac', progress: 'lilac' };
export function shell(active, content, { figure, ...options } = {}) {
  const html = reliefShell(active, content, options).replace(/<a class="top__stat" href="quests\.html">[^]*?<\/a>/, TOP_STREAK);
  const f = figure !== false && (figure || SECTION_PAINT[active]) ? { ...CORNER, paint: SECTION_PAINT[active], ...figure } : null;
  return f ? html.replace('<div class="shell">', `<div class="shell">\n${paper(f)}`) : html;
}

// ---- Canvas layouts (ADR-0019): no cards. One big idea on the left, rows on the right, the rest in bands.
// Classes sit on inner elements, because [data-show] and .v set display on the elements they switch.
export const huge = (text) => `<span class="huge">${text}</span>`;
export const display = (text, attrs = '') => `<span class="cv-display"${attrs}>${text}</span>`;
// Room for the figure, kept by the layout, so the figure is never under text. align: the side it leans to.
export const slot = (align = 'start') => `<div class="cv-slot" data-figure-slot="${align}" aria-hidden="true"></div>`;
const words = ({ label, title, headline, body, actions, note, extra }) => `${label ? `<p class="cv-label">${label}</p>` : ''}<h1>${title}${headline ? `<span class="cv-headline">${headline}</span>` : ''}</h1>${body ? `<div class="cv-body">${body}</div>` : ''}${extra ?? ''}${actions ? `<div class="cv-actions">${actions}</div>` : ''}${note ? `<p class="cv-muted">${note}</p>` : ''}`;
// The first screen: the figure over the words on the left, and side on the right.
export const hero = ({ align, side, ...text }) => `<div class="cv-hero"><div class="cv-lead">${slot(align)}${words(text)}</div><div class="cv-side">${side}</div></div>`;
// A shorter opening for screens that are mostly data or controls: words on the left, the figure on the right.
export const head = ({ figure = true, ...text }) => `<header class="cv-head"><div class="cv-lead">${words(text)}</div>${figure ? slot('end') : ''}</header>`;
export const part = (title, inner, more = '', cls = '') => `<section${cls ? ` class="${cls}"` : ''}><header class="cv-h"><h2 class="cv-label">${title}</h2>${more}</header>${inner}</section>`;
export const band = (title, inner, more = '', cls = '') => `<section class="cv-band ${cls}"><header class="cv-h"><h2 class="cv-title">${title}</h2>${more}</header>${inner}</section>`;
// Rows: a name in Piazzolla, a quiet line under it, and what to do or a figure on the right. A row is not
// a link itself, so Start and Change can both be links in it.
export const lines = (rows, cls = '') => `<ul class="lines${cls ? ` ${cls}` : ''}">${rows.join('')}</ul>`;
export const line = (name, sub, right = '') => `<li class="line"><span class="line__t"><b>${name}</b><small>${sub}</small></span>${right}</li>`;
export const go = (name, start, change) => `<span class="line__a">${change ? `<a class="link" href="${change}" aria-label="Change ${name}">Change</a>` : ''}<a class="line__go" href="${start}" aria-label="Start ${name}">Start</a></span>`;
export const fig = (n, unit, href) => (href ? `<a class="line__fig" href="${href}" aria-label="${n} ${unit}, open the summary"><em>${n}</em><small>${unit}</small></a>` : `<span class="line__fig"><em>${n}</em><small>${unit}</small></span>`);
export const tiles = (list) => `<ul class="tiles">${list.map(([value, label]) => `<li><b>${value}</b><span>${label}</span></li>`).join('')}</ul>`;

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
