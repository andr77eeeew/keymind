// Single source for design/paper/tokens.css and tokens.json, direction "Paper & Airbrush".
// Role names are the ones of design/tokens.css, so porting the app is a swap of values, not of names.
// Values come from the Paper & Airbrush design system; the roles it has no word for (typed text,
// keys, heat, charts) are derived from its paints and checked below.
const fontUi = '"Golos Text", ui-sans-serif, system-ui, sans-serif';
const fontDisplay = '"Piazzolla", Georgia, "Times New Roman", serif';
const fontCode = '"JetBrains Mono", ui-monospace, Consolas, monospace';

export const scale = {
  space: { '3xs': '2px', '2xs': '4px', xs: '8px', sm: '12px', md: '16px', lg: '24px', xl: '40px', '2xl': '64px', '3xl': '96px' },
  text: { xs: '0.8125rem', sm: '0.9375rem', md: '1.0625rem', lg: '1.25rem', xl: '1.625rem', '2xl': '2.125rem', '3xl': '2.75rem', '4xl': '3.5rem', '5xl': '5rem', hero: '7.5rem' },
  // Typing text stays in the proportional UI face: its line breaks are measured once (ADR-0004).
  font: { ui: fontUi, display: fontDisplay, typing: fontDisplay, code: fontCode },
  weight: { regular: '400', medium: '500', strong: '600', display: '750', heavy: '850' },
  radius: { glyph: '4px', bar: '9px', ui: '16px', key: '9px', card: '26px', pill: '999px' },
  control: { sm: '36px', md: '44px', lg: '56px', hit: '44px' },
  stroke: { hair: '1px', ink: '1.5px' },
  ease: { out: 'cubic-bezier(0.16, 1, 0.3, 1)', settle: 'cubic-bezier(0.34, 1.3, 0.64, 1)', mark: 'cubic-bezier(0.5, 0, 0.2, 1)' },
  dur: { micro: '120ms', short: '220ms', long: '420ms', mark: '450ms', ripple: '900ms', reward: '2600ms' },
  z: { tooltip: '400', toast: '500', overlay: '600' },
};

export const sizes = {
  base: { 'typing-size': '30px', 'code-size': '21px', key: '50px', 'key-gap': '5px', 'key-font': '16px', 'bar-h': '60px', 'hand-w': '14px', 'hand-h': '76px', 'content-max': '1360px', 'typing-column': '960px', 'reward-band': '88px' },
  large: { 'typing-size': '40px', 'code-size': '28px', key: '68px', 'key-font': '20px', 'bar-h': '68px', 'hand-w': '18px', 'hand-h': '108px', 'content-max': '1560px', 'typing-column': '1240px' },
};

// Paints are the airbrush colours of the figure, the same in both themes. Each is a pair, deep and light.
export const paints = {
  amber: ['#edae49', '#f7d58b'], blue: ['#7fa8ff', '#b7d0ff'], lilac: ['#b79bf5', '#e2c2ff'],
  coral: ['#ff7a59', '#ffb45e'], teal: ['#5cc7b5', '#b8e8cf'],
};

export const themes = {
  light: {
    paper: '#f6efe3', 'paper-2': '#fffbf3', 'paper-3': '#efe4d2',
    ink: '#211913', 'ink-2': '#4a3d33', muted: '#685748',
    rule: '#d8cebf', 'rule-2': '#e8dfd1', 'field-edge': '#85725f', glass: 'rgba(255, 251, 243, 0.72)',
    accent: '#edae49', 'accent-ink': '#211913', 'accent-soft': '#f7d58b',
    signal: '#211913', 'signal-ink': '#fffbf3', focus: '#211913',
    upcoming: '#685748', done: '#211913',
    'caret-bg': '#edae49', 'caret-ink': '#211913', 'caret-mark': '#211913',
    'error-ink': '#211913', 'error-bg': '#ffb39a', 'error-mark': '#211913',
    target: '#6f4fc4', 'target-soft': '#e6daf9',
    ok: '#2f7a3b', 'ok-soft': '#cdeec4', bad: '#b8442a', 'bad-soft': '#ffd3c4',
    'mark-amber': '#ffb14acc', 'mark-blue': '#7fa8ffcc', 'mark-lilac': '#b79bf5cc', 'mark-coral': '#ff7a59cc', 'mark-teal': '#5cc7b5cc', 'mark-ok': '#a8e39c', 'mark-bad': '#ffb39a',
    'key-bg': 'rgba(255, 251, 243, 0.86)', 'key-edge': '#d3c7b6', 'key-ink': '#4a3d33', 'key-quiet': '#685748',
    'key-next-bg': '#edae49', 'key-next-ink': '#211913', 'key-wrong-bg': '#211913', 'key-wrong-ink': '#fffbf3',
    'hand-idle': '#e2d6c3', contour: '#9a7b55', 'key-lit': 'rgba(255, 253, 248, 0.9)', 'key-shade': 'rgba(60, 40, 20, 0.22)',
    'heat-0': '#f2e8d6', 'heat-1': '#f6d9a1', 'heat-2': '#efbd6c', 'heat-3': '#de963c', 'heat-4': '#a65b1e', 'heat-5': '#743f15',
    'heat-ink-0': '#211913', 'heat-ink-1': '#211913', 'heat-ink-2': '#211913', 'heat-ink-3': '#211913', 'heat-ink-4': '#fffbf3', 'heat-ink-5': '#fffbf3',
    'chart-1': '#3b5fc4', 'chart-2': '#c2541f', 'chart-grid': '#e2d8c9',
    shadow: 'rgba(60, 40, 20, 0.35)',
  },
  dark: {
    paper: '#16110d', 'paper-2': '#241c16', 'paper-3': '#2e241c',
    ink: '#f6efe3', 'ink-2': '#d3c6b7', muted: '#b4a493',
    rule: '#3d3128', 'rule-2': '#2c231c', 'field-edge': '#8c7b6a', glass: 'rgba(36, 28, 22, 0.72)',
    accent: '#edae49', 'accent-ink': '#16110d', 'accent-soft': '#5a421d',
    signal: '#f6efe3', 'signal-ink': '#16110d', focus: '#f6efe3',
    upcoming: '#b4a493', done: '#f6efe3',
    'caret-bg': '#edae49', 'caret-ink': '#16110d', 'caret-mark': '#16110d',
    'error-ink': '#f6efe3', 'error-bg': '#7a3020', 'error-mark': '#f6efe3',
    target: '#b79bf5', 'target-soft': '#3d3252',
    ok: '#8fd68a', 'ok-soft': '#2f4d2c', bad: '#ff9b7d', 'bad-soft': '#4f261b',
    'mark-amber': '#785426', 'mark-blue': '#425173', 'mark-lilac': '#5a4b6e', 'mark-coral': '#783d2d', 'mark-teal': '#335d54', 'mark-ok': '#2f6b3a', 'mark-bad': '#8a3a28',
    'key-bg': 'rgba(36, 28, 22, 0.88)', 'key-edge': '#3d3128', 'key-ink': '#e6dccd', 'key-quiet': '#b4a493',
    'key-next-bg': '#edae49', 'key-next-ink': '#16110d', 'key-wrong-bg': '#f6efe3', 'key-wrong-ink': '#16110d',
    'hand-idle': '#3d3128', contour: '#7e6548', 'key-lit': 'rgba(246, 239, 227, 0.08)', 'key-shade': 'rgba(0, 0, 0, 0.5)',
    'heat-0': '#2a211a', 'heat-1': '#46331a', 'heat-2': '#6a4a1d', 'heat-3': '#b07d33', 'heat-4': '#d99c47', 'heat-5': '#f7d58b',
    'heat-ink-0': '#f6efe3', 'heat-ink-1': '#f6efe3', 'heat-ink-2': '#f6efe3', 'heat-ink-3': '#16110d', 'heat-ink-4': '#16110d', 'heat-ink-5': '#16110d',
    'chart-1': '#7fa8ff', 'chart-2': '#ff8f6b', 'chart-grid': '#33291f',
    shadow: 'rgba(0, 0, 0, 0.7)',
  },
};

// ---- Colour maths for the contrast report. Translucent colours are composited on the paper.
const parse = (s) => {
  if (s.startsWith('#')) {
    const h = s.slice(1);
    const n = (i) => parseInt(h.slice(i, i + 2), 16) / 255;
    return { rgb: [n(0), n(2), n(4)], a: h.length === 8 ? n(6) : 1 };
  }
  const m = s.match(/rgba?\(([^)]+)\)/).at(1).split(',').map((v) => +v.trim());
  return { rgb: m.slice(0, 3).map((v) => v / 255), a: m[3] ?? 1 };
};
const lin = (v) => (v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4);
const over = (fg, bg) => { const f = parse(fg); const b = parse(bg).rgb; return f.rgb.map((v, i) => v * f.a + b[i] * (1 - f.a)); };
const lum = (rgb) => { const [r, g, b] = rgb.map(lin); return 0.2126 * r + 0.7152 * g + 0.0722 * b; };
export function contrast(fg, bg, paper) {
  const b = over(bg, paper); const f = parse(fg).a < 1 ? over(fg, `#${b.map((v) => Math.round(v * 255).toString(16).padStart(2, '0')).join('')}`) : parse(fg).rgb;
  const x = lum(f); const y = lum(b);
  return (Math.max(x, y) + 0.05) / (Math.min(x, y) + 0.05);
}

// [foreground, background, minimum]. The caret block is not checked against the paper: it carries an
// ink mark under the character, which is what makes it visible (see README, "Typed text").
export const contrastPairs = [
  ['ink', 'paper', 7], ['ink', 'paper-2', 7], ['ink', 'paper-3', 7], ['ink-2', 'paper', 7], ['ink', 'accent-soft', 7], ['muted', 'paper', 4.5], ['muted', 'paper-2', 4.5], ['muted', 'paper-3', 4.5],
  ['upcoming', 'paper', 4.5], ['done', 'paper', 7], ['caret-ink', 'caret-bg', 4.5], ['caret-mark', 'caret-bg', 3], ['error-ink', 'error-bg', 7], ['error-mark', 'error-bg', 3],
  ['signal-ink', 'signal', 7], ['accent-ink', 'accent', 4.5], ['focus', 'paper', 3], ['focus', 'paper-2', 3], ['field-edge', 'paper-2', 3], ['field-edge', 'paper', 3],
  ['key-ink', 'paper-2', 4.5], ['key-quiet', 'paper-2', 4.5], ['key-next-ink', 'key-next-bg', 4.5], ['key-wrong-ink', 'key-wrong-bg', 7], ['target', 'paper', 3], ['ink', 'target-soft', 7],
  ['ok', 'paper', 4.5], ['bad', 'paper', 4.5], ['ink', 'ok-soft', 7], ['ink', 'bad-soft', 7],
  ...['amber', 'blue', 'lilac', 'coral', 'teal', 'ok', 'bad'].map((t) => ['ink', `mark-${t}`, 4.5]),
  ['ink', 'glass', 7], ['chart-1', 'paper', 3], ['chart-2', 'paper', 3], ['chart-1', 'paper-2', 3], ['chart-2', 'paper-2', 3],
  ...[0, 1, 2, 3, 4, 5].map((i) => [`heat-ink-${i}`, `heat-${i}`, 4.5]),
];

// ---- Writers
const vars = (prefix, o) => Object.entries(o).map(([k, v]) => `--${prefix}-${k}: ${v};`).join(' ');
const colorBlock = (o) => Object.entries(o).map(([k, v]) => `  --color-${k}: ${v};`).join('\n');
const paintBlock = Object.entries(paints).map(([k, [deep, light]]) => `--paint-${k}: ${deep}; --paint-${k}-light: ${light};`).join(' ');

export function tokensCss() {
  return `/* Keymind design tokens, direction "Paper & Airbrush". Generated by design/paper/_build; edit tokens.mjs,
   not this file. Role names match design/tokens.css, so the app moves over by changing values only.
   Both themes share the same role names. Components use roles, never raw colours or font names. */
:root {
  ${vars('space', scale.space)}
  ${vars('text', scale.text)}
  ${vars('font', scale.font)}
  ${vars('weight', scale.weight)}
  ${vars('radius', scale.radius)}
  ${vars('control', scale.control)}
  ${vars('stroke', scale.stroke)}
  ${vars('ease', scale.ease)}
  ${vars('dur', scale.dur)}
  ${vars('z', scale.z)}
  ${paintBlock}
  --typing-weight: 500; --typing-spacing: -0.005em; --typing-lines: 4; --tracking-display: -0.025em; --tracking-number: -0.045em;
  ${Object.entries(sizes.base).map(([k, v]) => `--${k}: ${v};`).join(' ')}
  --shadow-key: inset 0 1px 0 var(--color-key-lit), 0 1px 0 var(--color-key-edge), 0 2px 3px -1px var(--color-key-shade);
  --shadow-lift: 0 18px 40px -22px var(--color-shadow);
}
/* Large window step: 1920 x 1080 gets bigger type and keys, not a wider line. */
@media (min-height: 950px) and (min-width: 1600px) {
  :root { ${Object.entries(sizes.large).map(([k, v]) => `--${k}: ${v};`).join(' ')} }
}
:root, [data-theme="light"] {
  color-scheme: light;
${colorBlock(themes.light)}
}
[data-theme="dark"] {
  color-scheme: dark;
${colorBlock(themes.dark)}
}
`;
}

export function tokensJson() {
  const leaf = (type) => (o) => Object.fromEntries(Object.entries(o).map(([k, v]) => [k, { $type: type, $value: v }]));
  return `${JSON.stringify({
    $description: 'Keymind design tokens, direction Paper & Airbrush. Generated by design/paper/_build. Role names match design/tokens.json.',
    color: { light: leaf('color')(themes.light), dark: leaf('color')(themes.dark) },
    paint: Object.fromEntries(Object.entries(paints).map(([k, [deep, light]]) => [k, { deep: { $type: 'color', $value: deep }, light: { $type: 'color', $value: light } }])),
    font: { family: leaf('fontFamily')(scale.font), weight: leaf('fontWeight')(scale.weight), size: leaf('dimension')(scale.text) },
    space: leaf('dimension')(scale.space),
    radius: leaf('dimension')(scale.radius),
    control: leaf('dimension')(scale.control),
    stroke: leaf('dimension')(scale.stroke),
    size: {
      $description: 'Typing-screen sizes. "large" applies from 1600 x 950 up.',
      base: leaf('dimension')(sizes.base),
      large: leaf('dimension')(sizes.large),
    },
    motion: { ease: leaf('cubicBezier')(scale.ease), duration: leaf('duration')(scale.dur) },
    z: leaf('number')(scale.z),
  }, null, 2)}\n`;
}
