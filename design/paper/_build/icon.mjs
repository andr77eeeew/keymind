// Generates design/icon.svg and design/icon-small.svg, the sources of the app icon (ADR-0022).
// Run: node design/paper/_build/icon.mjs
// The icon is the current character of the typing screen: an amber key on its ink mark, over amber spray. At
// 32 px and below the spray would be dirt, so the small drawing has only the key, larger, and a thicker edge.
import { writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const out = join(dirname(fileURLToPath(import.meta.url)), '..', '..');

// An SVG icon is a standalone file, so it holds resolved colours, not token references. The tile is cream in
// both themes: Windows shows one icon on a light and a dark taskbar.
const CREAM = '#f6efe3';
const INK = '#211913';
const AMBER = '#edae49';
const AMBER_LIGHT = '#f7d58b';

const SIZE = 256;
const box = (x, y, w, h, r, more) => `<rect x="${x}" y="${y}" width="${w}" height="${h}" rx="${r}" ${more}/>`;

// A fixed generator, so the file is the same after every run.
function random(seed) {
  let s = seed;
  return () => (s = (s * 16807) % 2147483647) / 2147483647;
}

// Paint lands in grains: many near the key, single dots far from it. Grains share one path per colour, so the
// file stays small.
function spray() {
  const next = random(20261224);
  const grains = { [AMBER]: '', [AMBER_LIGHT]: '' };
  for (let i = 0; i < 2600; i += 1) {
    const angle = next() * Math.PI * 2;
    const far = 46 + Math.abs(next() + next() + next() - 1.5) * 62;
    const [x, y, r] = [128 + far * Math.cos(angle), 130 + far * Math.sin(angle), 0.5 + next() * 0.9];
    grains[next() < 0.6 ? AMBER : AMBER_LIGHT] += `M${(x - r).toFixed(1)} ${y.toFixed(1)}a${r.toFixed(1)} ${r.toFixed(1)} 0 1 0 ${(2 * r).toFixed(1)} 0a${r.toFixed(1)} ${r.toFixed(1)} 0 1 0 ${(-2 * r).toFixed(1)} 0`;
  }
  return Object.entries(grains).map(([color, d]) => `<path fill="${color}" d="${d}"/>`).join('\n');
}

function icon(small) {
  const pad = small ? 0 : 8;
  const edge = small ? 18 : 5;
  const inner = pad + edge / 2;
  const tile = box(inner, inner, SIZE - 2 * inner, SIZE - 2 * inner, 58 - inner / 2, `fill="${CREAM}" stroke="${INK}" stroke-width="${edge}"`);
  const [x, y, w, lip, face] = small ? [56, 48, 144, 164, 128] : [66, 60, 124, 142, 124];
  const glow = `<circle cx="128" cy="130" r="112" fill="url(#glow)"/>\n<g clip-path="url(#tile)">${spray()}</g>`;
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${SIZE} ${SIZE}">
<defs>
<linearGradient id="key" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="${AMBER_LIGHT}"/><stop offset=".6" stop-color="${AMBER}"/></linearGradient>
<radialGradient id="glow"><stop offset=".45" stop-color="${AMBER}" stop-opacity=".85"/><stop offset=".75" stop-color="${AMBER_LIGHT}" stop-opacity=".45"/><stop offset="1" stop-color="${AMBER_LIGHT}" stop-opacity="0"/></radialGradient>
<clipPath id="tile">${box(pad + edge, pad + edge, SIZE - 2 * (pad + edge), SIZE - 2 * (pad + edge), 50, '')}</clipPath>
</defs>
${tile}
${small ? '' : glow}
${box(x, y, w, lip, 30, `fill="${INK}"`)}
${box(x, y, w, face, 30, 'fill="url(#key)"')}
</svg>
`;
}

writeFileSync(join(out, 'icon.svg'), icon(false));
writeFileSync(join(out, 'icon-small.svg'), icon(true));
