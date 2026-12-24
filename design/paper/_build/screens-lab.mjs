// The figure lab: a page to try the figure of every screen, what it does on an event, the typing screen,
// the light under the pointer and what replaces the last of Relief, and to copy the choices as text.
// Everything is inside the one file, fonts too, so it opens from the file system and can be sent as it
// is. The sources are in figure-lab/.
import { readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { errStep, esc, keyErr, keyMedian, keyMs, msStep, ROWS } from './lib.mjs';
import { themes, tokensCss } from './tokens.mjs';

const here = dirname(fileURLToPath(import.meta.url));
const read = (name) => readFileSync(join(here, 'figure-lab', name), 'utf8');
const FONTS = join(here, '..', 'screens', 'assets', 'fonts');
const face = (family, weight, file) => `@font-face { font-family: "${family}"; font-weight: ${weight}; font-display: swap; src: url("data:font/woff2;base64,${readFileSync(join(FONTS, file)).toString('base64')}") format("woff2"); }`;
const fonts = [
  face('Golos Text', 400, 'golos-text-latin-400-normal.woff2'),
  face('Golos Text', 500, 'golos-text-latin-500-normal.woff2'),
  face('Golos Text', 600, 'golos-text-latin-600-normal.woff2'),
  face('Piazzolla', '300 900', 'piazzolla-latin-wght-normal.woff2'),
  face('JetBrains Mono', 400, 'jetbrains-mono-latin-400-normal.woff2'),
].join('\n');

// A little under the strongest light that passes at 150 px, 59% and 7%: another graphics card draws the
// grain a little differently.
const LIGHT_START = { light: 50, dark: 5 };

const label = (k) => (k.mod ? k.label : k.code === 'Space' ? 'Space' : /^[a-z]$/.test(k.base) ? k.base.toUpperCase() : k.base);
const keys = ROWS.map((row) => `<div class="keys__row">${row.map((k) => {
  const ms = keyMs[k.code];
  const width = k.u ? ` style="--u:${k.u}"` : '';
  if (!ms) return `<span class="k k--mod"${width}><b>${label(k)}</b></span>`;
  const errors = (keyErr[k.code] ?? 1.2).toFixed(1);
  return `<span class="k"${width} data-name="${esc(label(k))}" data-speed="${msStep(ms, keyMedian)}" data-errors="${errStep(keyErr[k.code])}" data-speed-value="${ms}" data-errors-value="${errors}"><b>${esc(label(k))}</b><small class="k__s">${ms}</small><small class="k__e">${errors}</small></span>`;
}).join('')}</div>`).join('\n');

// What the app had before ADR-0022, for the comparison: a tier as rings of a contour map.
function oldTier(tier) {
  let d = '';
  for (let i = 0; i < tier; i += 1) {
    const R = 21 - i * 5; let path = '';
    for (let a = 0; a <= 24; a += 1) {
      const th = (a / 24) * Math.PI * 2;
      const rr = R + Math.sin(th * 3 + i * 1.7) * 1.1 + Math.cos(th * 2 + i) * 0.8;
      path += `${a ? 'L' : 'M'}${(24 + rr * Math.cos(th)).toFixed(1)} ${(24 + rr * Math.sin(th)).toFixed(1)}`;
    }
    d += `<path d="${path}Z"/>`;
  }
  return `<svg class="tier" viewBox="0 0 48 48" aria-hidden="true">${d}</svg>`;
}

const icon = readFileSync(join(here, 'figure-lab', 'old-icon.svg'), 'utf8');
const pick = ({ paper, ink, muted }) => ({ paper, ink, muted });
const data = `const THEMES = ${JSON.stringify({ light: pick(themes.light), dark: pick(themes.dark) })};
const USUAL_MS = ${Math.round(keyMedian)};
const LIGHT_START = ${JSON.stringify(LIGHT_START)};
const OLD_TIERS = ${JSON.stringify([1, 2, 3, 4].map((t) => oldTier(t)))};
const OLD_ICON = ${JSON.stringify(`data:image/svg+xml;base64,${Buffer.from(icon).toString('base64')}`)};`;

// split and join: a replacement string would read the dollar signs of the code as patterns.
const put = (text, mark, value) => text.split(mark).join(value);

export const labPage = `<!doctype html>
<html lang="en" data-theme="light">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Keymind: figure lab</title>
<meta name="description" content="Try the figure of every screen, its reactions, the typing screen, the light and what replaces Relief, and copy the choices.">
<link rel="icon" href="data:,">
<script>(function(){var d=document.documentElement,p=new URLSearchParams(location.search),t=p.get('theme');if(!t){try{t=localStorage.getItem('keymind-mock-theme')}catch(e){}}if(t!=='light'&&t!=='dark')t=matchMedia('(prefers-color-scheme: dark)').matches?'dark':'light';d.dataset.theme=t;if(p.get('embed'))d.dataset.embed='1';})();</script>
<style>
${fonts}
${tokensCss()}
${read('lab.css')}</style>
</head>
<body>
${put(read('page.html'), '<!--KEYS-->', keys).trim()}
<script>
(() => {
'use strict';
${data}
${['shader.js', 'screens.js', 'paper.js', 'main.js'].map(read).join('\n')}
})();
</script>
</body>
</html>
`;
