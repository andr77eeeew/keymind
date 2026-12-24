// The page: the choices, the five parts of the lab, and the text that is copied.
const $ = (id) => document.getElementById(id);
const make = (tag, props = {}, ...children) => { const el = Object.assign(document.createElement(tag), props); el.append(...children); return el; };
const query = new URLSearchParams(location.search);
const root = document.documentElement;
const embedded = query.has('embed');

// ---- Choices. Kept in this browser only.
const STORE = 'keymind-figure-lab';
const fresh = () => ({
  map: Object.fromEntries(SCREENS.map((s) => [s.id, [...s.start]])),
  typing: { figure: 'mode', paint: 'mode', step: 'both' },
  light: { light: LIGHT_START.light, dark: LIGHT_START.dark, size: 150, full: true },
  events: Object.fromEntries(EVENT_KINDS.map(([id]) => [id, true])),
  parts: Object.fromEntries(PARTS.map(([id]) => [id, true])),
  keysPaint: 'amber', icon: 'key', notes: '', saving: false,
});
let choices = fresh();
try {
  const kept = JSON.parse(localStorage.getItem(STORE) ?? '{}');
  for (const [key, value] of Object.entries(kept)) {
    if (!(key in choices)) continue;
    choices[key] = value && typeof value === 'object' ? { ...choices[key], ...value } : value;
  }
} catch { /* a preference only */ }
const keep = () => { try { localStorage.setItem(STORE, JSON.stringify(choices)); } catch { /* a preference only */ } $('out').value = summary(); };
const say = (text) => { $('said').textContent = text; };

// ---- Theme and motion
const calm = matchMedia('(prefers-reduced-motion: reduce)');
const theme = () => root.dataset.theme;
const paper = new Paper({
  live: () => !choices.saving && !calm.matches && !embedded,
  light: () => choices.light[theme()] / 100,
  lightOn: () => (choices.light.full ? 1 : 0),
  radius: () => choices.light.size,
});
function setTheme(name) {
  root.dataset.theme = name;
  $('dark').checked = name === 'dark';
  paper.redraw();
  drawStills();
}
$('dark').addEventListener('change', () => { setTheme($('dark').checked ? 'dark' : 'light'); try { localStorage.setItem('keymind-mock-theme', theme()); } catch { /* a preference only */ } });
const syncMotion = () => {
  $('saving').checked = choices.saving || calm.matches;
  $('saving').disabled = calm.matches;
  $('saving').parentElement.title = calm.matches ? 'Your system asks for less motion, so the figure is already one frame' : 'One frame, and no flow from figure to figure';
  paper.redraw();
  paper.sync();
};
$('saving').addEventListener('change', () => { choices.saving = $('saving').checked; keep(); syncMotion(); });
calm.addEventListener('change', syncMotion);

const options = (select, list) => select.replaceChildren(...list.map(([value, text]) => make('option', { value, textContent: text })));
const paintOptions = PAINT_NAMES.map((p) => [p, title(p)]);

// ---- 1. Screens
let screen = SCREEN[query.get('screen')] ? query.get('screen') : 'home';
const sceneOf = (id) => ({ figure: choices.map[id][0], paint: choices.map[id][1] });
const lineOf = ([name, note, value]) => {
  const right = value === 'Start' ? make('button', { type: 'button', className: 'line__go', textContent: 'Start', ariaLabel: `Start ${name}` }) : make('span', { className: 'line__fig', textContent: value });
  return make('li', { className: 'line' }, make('span', { className: 'line__t' }, make('b', { textContent: name }), make('small', { textContent: note })), right);
};
const lines = (rows) => make('ul', { className: 'lines' }, ...rows.map(lineOf));
const p = (className, textContent) => make('p', { className, textContent });

function mockOf(s) {
  const slot = make('div', { className: 'slot' });
  if (MODES.includes(s.id)) {
    slot.dataset.slot = 'end';
    const rail = make('ul', { className: 'rail' }, ...MODES.map((id) => {
      const b = make('button', { type: 'button', textContent: SCREEN[id].name });
      if (id === s.id) b.setAttribute('aria-current', 'true');
      b.addEventListener('click', () => { pick(id); $('mock').querySelector('[aria-current]').focus(); });
      return make('li', {}, b);
    }));
    return ['mock mock--setup', make('div', { className: 'opening' }, make('div', { className: 'words' }, p('display', 'Set up a session'), p('headline', s.name), p('body', s.body)), slot), rail, make('div', { className: 'side' }, lines(s.rows), make('div', { className: 'actions' }, make('button', { type: 'button', className: 'btn btn--primary', textContent: 'Start session' })))];
  }
  slot.dataset.slot = 'start';
  const lead = make('div', { className: 'lead' });
  if (s.id !== 'settings') lead.append(slot);
  if (s.label) lead.append(p('label', s.label));
  if (s.huge) lead.append(p('huge', s.huge));
  if (s.display) lead.append(p('display', s.display));
  if (s.head) lead.append(p('headline', s.head));
  if (s.body) lead.append(p('body', s.body));
  if (s.action) lead.append(make('div', { className: 'actions' }, make('button', { type: 'button', className: 'btn btn--primary', textContent: s.action })));
  return ['mock', lead, make('div', { className: 'side' }, p('label', s.side), lines(s.rows))];
}

function pick(id, flow = true) {
  screen = id;
  const [className, ...children] = mockOf(SCREEN[id]);
  $('mock').className = className;
  $('mock').replaceChildren(...children);
  document.querySelector(`[name="screen"][value="${id}"]`).checked = true;
  $('map-select').value = id;
  if (paper.host?.dataset.host === 'screens') paper.show(sceneOf(id), flow);
  syncPicks();
}
function syncPicks() {
  const [figure, paint] = choices.map[screen];
  $('figure-of').textContent = `Figure of ${SCREEN[screen].name}`;
  document.querySelector(`[name="figure"][value="${figure}"]`).checked = true;
  document.querySelector(`[name="paint"][value="${paint}"]`).checked = true;
  $('paints').classList.toggle('is-off', figure === 'none');
  document.querySelectorAll('[name="paint"]').forEach((r) => { r.disabled = figure === 'none'; });
  for (const s of SCREENS) {
    const [f, c] = choices.map[s.id];
    const note = $(`map-${s.id}`);
    note.textContent = f === 'none' ? 'bare' : f;
    note.dataset.paint = f === 'none' ? 'none' : c;
    note.title = f === 'none' ? 'Bare paper' : `${title(f)}, ${c}`;
  }
  drawThumbs();
}
function buildScreens() {
  $('map').append(...SCREENS.map((s) => make('label', { className: 'map__i' }, make('input', { type: 'radio', name: 'screen', value: s.id }), make('b', { textContent: s.name }), make('span', { id: `map-${s.id}` }))));
  options($('map-select'), SCREENS.map((s) => [s.id, s.name]));
  $('map').addEventListener('change', (e) => pick(e.target.value));
  $('map-select').addEventListener('change', (e) => pick(e.target.value));
  $('figs').append(...FIGURE_NAMES.map((f) => make('label', { className: 'fig' }, make('input', { type: 'radio', name: 'figure', value: f }), make('canvas', { ariaHidden: 'true' }), make('span', { textContent: title(f) }))));
  $('paints').append(...PAINT_NAMES.map((c) => { const i = make('i'); i.style.setProperty('--c', `var(--paint-${c})`); i.style.setProperty('--c2', `var(--paint-${c}-light)`); return make('label', { className: 'paint' }, make('input', { type: 'radio', name: 'paint', value: c }), i, make('span', { textContent: title(c) })); }));
  const change = (at) => (e) => { choices.map[screen][at] = e.target.value; keep(); syncPicks(); paper.show(sceneOf(screen)); if (screen === 'achievements') drawTiers(); };
  $('figs').addEventListener('change', change(0));
  $('paints').addEventListener('change', change(1));
  $('map-reset').addEventListener('click', () => { choices.map = fresh().map; keep(); syncPicks(); drawTiers(); paper.show(sceneOf(screen)); say('The starting map is back.'); });
}
function drawThumbs() {
  const paint = choices.map[screen][1];
  document.querySelectorAll('.fig').forEach((label) => {
    const canvas = label.querySelector('canvas');
    const { clientWidth: width, clientHeight: height } = canvas;
    if (width) still(canvas, figureAt({ figure: label.querySelector('input').value, paint }, { left: 1, top: 1, width: width - 2, height: height - 2 }, 'center'));
  });
}

// ---- 2. Events
let timers = [];
const later = (ms, run) => timers.push(setTimeout(run, ms));
let reading = null; // { names, done, scene }
const words = (label, head, body) => { $('event-label').textContent = label; $('event-head').textContent = head; $('event-body').textContent = body; };
const base = () => ({ ...sceneOf($('event-base').value) });
const texts = () => (choices.map.texts[0] === 'none' ? 'blue' : choices.map.texts[1]);
function rest(flow = true) {
  timers.forEach(clearTimeout); timers = []; reading = null;
  document.querySelectorAll('#tab-events .is-now').forEach((el) => el.classList.remove('is-now'));
  $('files-note').textContent = 'Walden, read to 36%'; $('files-count').textContent = '1';
  $('stats-note').textContent = 'Up to date'; $('reward-state').textContent = '9 of 10'; $('reward-name').className = '';
  words('Nothing is happening', SCREEN[$('event-base').value].name, 'The figure of the screen, at rest. Choose an event below.');
  paper.show(base(), flow);
}
const now = (id) => $(id).classList.add('is-now');
function importing(names) {
  rest(false);
  const total = names.length === 1 ? 4 : names.length;
  reading = { names, done: 0, scene: { figure: 'fan', paint: texts(), sheets: 0, sheetsTo: 0, total } };
  now('row-files');
  $('files-note').textContent = `Reading ${names[0]}`;
  words('Importing', names.length === 1 ? `Reading ${names[0]}` : `Reading ${names[0]}, 1 of ${names.length}`, 'A long book takes a moment. You can go on typing.');
  paper.show(reading.scene);
  const land = (n) => { reading.scene.sheetsTo = n; if (!paper.moves) paper.redraw(); };
  for (let n = 1; n <= total; n += 1) {
    later(900 * n, () => {
      land(n);
      if (names.length === 1) return;
      reading.done = n;
      $('files-count').textContent = String(1 + n);
      if (n < names.length) { $('files-note').textContent = `Reading ${names[n]}`; words('Importing', `Reading ${names[n]}, ${n + 1} of ${names.length}`, `${names[n - 1]} is in your library.`); }
    });
  }
  later(900 * total + 900, imported);
}
function imported() {
  const names = reading?.names ?? ['Middlemarch'];
  timers.forEach(clearTimeout); timers = []; reading = null;
  $('files-note').textContent = `${names.at(-1)}, not started`; $('files-count').textContent = String(1 + names.length);
  words('Imported', names.length === 1 ? `${names[0]} is in your library` : `${names.length} files are in your library`, 'They stay on this computer. Start with any of them.');
  if (names.length === 1) $('event-body').textContent = 'It stays on this computer. Start when you like.';
  paper.show(base());
  paper.rippleFrom($('row-files'));
}
const EVENTS = {
  rest: () => rest(),
  'import-one': () => importing(['Middlemarch']),
  'import-three': () => importing(['Middlemarch', 'Field notes', 'Letters']),
  done: () => {
    if (!reading) { rest(false); now('row-files'); paper.show({ figure: 'fan', paint: texts() }, false); }
    imported();
  },
  failed: () => {
    const scene = reading?.scene ?? { total: 4, sheets: 2 };
    const name = reading ? reading.names[Math.min(reading.done, reading.names.length - 1)] : 'Middlemarch';
    const before = reading?.done ?? 0;
    rest(false); now('row-files');
    $('files-note').textContent = `${name} was not added`; $('files-count').textContent = String(1 + before);
    words('Not imported', `${name} is protected`, 'Its text cannot be read, so it was not added. A DRM-free or TXT copy will work.');
    const sheets = Math.max(1, Math.floor(scene.sheets));
    paper.from = { figure: 'fan', paint: texts(), sheets, total: scene.total };
    paper.show({ figure: 'fan', paint: 'coral', sheets, total: scene.total });
  },
  rebuild: () => {
    rest(false); now('row-stats');
    $('stats-note').textContent = 'Rebuilding from the journal';
    words('Rebuilding', 'Reading your journal again', 'Statistics come back when it is done. You can go on typing.');
    paper.show({ figure: 'rings', paint: choices.map.statistics[1], rate: 0.9 });
    later(5000, () => {
      $('stats-note').textContent = 'Up to date';
      words('Rebuilt', 'Statistics are up to date', 'Nothing in your journal has changed.');
      paper.show(base()); paper.rippleFrom($('row-stats'));
    });
  },
  error: () => {
    rest(false); now('row-stats');
    $('stats-note').textContent = 'Could not be read';
    words('Something went wrong', 'Statistics could not be read', 'Your journal is safe. Rebuild the statistics from it.');
    const at = base();
    paper.from = at;
    paper.show({ ...at, figure: at.figure === 'none' ? 'sphere' : at.figure, paint: 'coral' });
  },
  reward: () => {
    rest(false); now('row-reward');
    $('reward-state').textContent = 'Earned'; $('reward-name').className = 'mark';
    words('Achievement earned', 'Warm hands', 'Bronze. You finished 10 sessions.');
    paper.rippleFrom($('row-reward'));
  },
  start: () => {
    rest(false);
    words('Starting', 'Words, 25 words', 'The typing screen opens next. Nothing moves there.');
    paper.rippleFrom($('event-start'));
  },
};
EVENTS['start-button'] = EVENTS.start;
function buildEvents() {
  options($('event-base'), SCREENS.map((s) => [s.id, s.name]));
  $('event-base').value = 'home';
  $('event-base').addEventListener('change', () => rest());
  document.querySelectorAll('[data-event]').forEach((b) => b.addEventListener('click', () => EVENTS[b.dataset.event]()));
}

// ---- 3. The typing screen: one frame at a time
const typing = { mode: 'words', at: 0, paused: false, step: 0, from: 0 };
const typingScene = () => {
  const [figure, paint] = choices.map[typing.mode];
  const f = choices.typing.figure === 'mode' ? figure : choices.typing.figure;
  const scene = { figure: f, paint: choices.typing.paint === 'mode' ? paint : choices.typing.paint };
  if (typing.mode === 'zen') return scene;
  const how = choices.typing.step;
  if (how !== 'turn') { scene.density = 0.45 + typing.step * 0.11; if (f === 'fan') Object.assign(scene, { density: 1, total: 6, sheets: typing.step + 1 }); }
  if (how !== 'build') { scene.turn = typing.step * 5; if (f === 'rings') scene.spread = typing.step * 0.2; }
  if (typing.paused) scene.density = (scene.density ?? 1) * 0.4;
  return scene;
};
const countFrames = () => { $('type-frames').textContent = `Frames drawn since the start: ${paper.frames - typing.from}`; };
function paintType() {
  const zen = typing.mode === 'zen';
  const text = TYPING[typing.mode][2];
  const step = zen ? 0 : Math.floor((typing.at / text.length) * 5);
  const redraw = !zen && step !== typing.step;
  typing.step = step;
  $('type-text').querySelectorAll('.c').forEach((c, i) => { c.className = i < typing.at ? 'c done' : i === typing.at ? 'c cur' : 'c'; });
  $('type-story').querySelectorAll('b').forEach((b, i) => b.style.setProperty('--v', Math.min(1, Math.max(0, (typing.at / text.length) * 5 - i))));
  $('type-story').setAttribute('aria-valuenow', Math.round((typing.at / text.length) * 100));
  $('type-state').textContent = typing.paused ? 'Paused' : zen ? 'Esc to pause' : typing.at >= text.length ? 'Done' : `${step} of 5 fifths`;
  $('type-pause').textContent = typing.paused ? 'Go on' : 'Pause';
  $('type-fifth').disabled = $('type-end').disabled = zen || typing.at >= text.length;
  $('type-pause').disabled = !zen && typing.at >= text.length;
  if (redraw) paper.show(typingScene(), false);
}
function openType() {
  const [name, detail, text] = TYPING[typing.mode];
  Object.assign(typing, { at: 0, paused: false, step: 0 });
  $('type').dataset.mode = typing.mode;
  $('type-slot').dataset.slot = typing.mode === 'zen' ? 'center' : 'end';
  $('type-mode').textContent = name; $('type-detail').textContent = detail;
  $('type-story').hidden = typing.mode === 'zen';
  $('type-text').replaceChildren(...text.split(/(?<= )/).map((word) => make('span', { className: 'w' }, ...[...word].map((c) => make('span', { className: 'c', textContent: c })))));
  paintType();
  typing.from = paper.frames;
  paper.show(typingScene(), false);
}
const typeOn = (n) => { typing.at = Math.min(TYPING[typing.mode][2].length, typing.at + n); paintType(); };
const pause = () => { typing.paused = !typing.paused; paintType(); if (typing.mode !== 'zen') paper.show(typingScene(), false); };
function buildTyping() {
  options($('type-as'), MODES.map((id) => [id, SCREEN[id].name]));
  options($('type-figure'), [['mode', 'By mode'], ...FIGURE_NAMES.map((f) => [f, title(f)])]);
  options($('type-paint'), [['mode', 'By mode'], ...paintOptions]);
  $('type-as').value = typing.mode;
  $('type-as').addEventListener('change', () => { typing.mode = $('type-as').value; openType(); });
  for (const key of ['figure', 'paint', 'step']) $(`type-${key}`).addEventListener('change', (e) => { choices.typing[key] = e.target.value; keep(); paper.show(typingScene(), false); });
  $('type-fifth').addEventListener('click', () => { typing.paused = false; const { length } = TYPING[typing.mode][2]; typeOn(Math.ceil(((typing.step + 1) * length) / 5) - typing.at); });
  $('type-end').addEventListener('click', () => { typing.paused = false; typeOn(9999); });
  $('type-pause').addEventListener('click', pause);
  $('type-again').addEventListener('click', openType);
  $('type-text').addEventListener('keydown', (e) => {
    if (e.ctrlKey || e.altKey || e.metaKey) return;
    if (e.key === 'Escape') { e.preventDefault(); pause(); }
    if (e.key === 'Backspace') { e.preventDefault(); typing.at = Math.max(typing.step === 5 ? typing.at : 0, typing.at - 1); paintType(); }
    if (e.key.length === 1) {
      e.preventDefault();
      if (typing.paused) pause();
      if (typing.mode === 'zen' && typing.at >= TYPING.zen[2].length) typing.at = 0;
      typeOn(1);
    }
  });
}

// ---- 4. The light
const measured = {};
const mark = (n, least) => `${n.toFixed(1)}:1, ${n >= least ? 'passes' : `under ${least}`}`;
function measure(name) {
  const m = measureLight(name, choices.light[name] / 100, choices.light.size);
  measured[name] = m;
  $(`light-${name}-now`).textContent = `${choices.light[name]}%`;
  $(`light-${name}-out`).textContent = m ? `Ink ${mark(m.ink, 12)}. Muted ${mark(m.muted, 4.5)}. Worst with ${m.paint}.` : 'Measuring needs WebGL.';
  $(`light-${name}`).closest('.light').classList.toggle('is-under', Boolean(m) && !lightPasses(m));
}
function buildLight() {
  for (const name of ['light', 'dark']) {
    const range = make('input', { type: 'range', id: `light-${name}`, min: 0, max: 100, step: 1, value: choices.light[name] });
    range.setAttribute('aria-describedby', `light-${name}-out`);
    $('lights').append(make('div', { className: 'light' }, make('label', { className: 'label', htmlFor: range.id, textContent: `${title(name)} theme` }), range, make('output', { id: `light-${name}-now` }), make('p', { id: `light-${name}-out`, className: 'light__out' })));
    let asked = 0;
    range.addEventListener('input', () => { choices.light[name] = Number(range.value); cancelAnimationFrame(asked); asked = requestAnimationFrame(() => { measure(name); keep(); paper.redraw(); }); });
  }
  $('light-size').addEventListener('change', () => { choices.light.size = Number($('light-size').value); syncLight(); keep(); });
  $('light-on').addEventListener('change', () => { choices.light.full = $('light-on').checked; keep(); paper.redraw(); });
  $('light-best').addEventListener('click', () => {
    if (!bench) return;
    for (const name of ['light', 'dark']) choices.light[name] = strongestLight(name, choices.light.size);
    syncLight(); keep(); paper.redraw();
    say(`Light theme ${choices.light.light}%, dark theme ${choices.light.dark}%.`);
  });
}
function syncLight() {
  $('light-size').value = String(choices.light.size);
  $('light-on').checked = choices.light.full;
  for (const name of ['light', 'dark']) { $(`light-${name}`).value = choices.light[name]; measure(name); }
}

// ---- 5. After Relief
// Weaker is denser. Under step 3 a key is close to the usual pace of the person and gets no paint.
const DENSITY = { 3: 0.4, 4: 0.7, 5: 1 };
function drawKeys() {
  const wrap = $('keys');
  const box = wrap.getBoundingClientRect();
  if (!box.width) return;
  const { metric } = wrap.dataset;
  const weak = [...wrap.querySelectorAll(`[data-${metric}]`)].filter((k) => DENSITY[k.dataset[metric]]);
  const spots = weak.map((k) => { const r = k.getBoundingClientRect(); return [r.left - box.left + r.width / 2, r.top - box.top + r.height / 2, Math.max(r.height, Math.min(r.width, r.height * 1.4)) * 0.8, DENSITY[k.dataset[metric]]]; });
  still(wrap.querySelector('canvas'), { shape: [FIGURES.spots, 0, 0, 1], box: [box.width / 2, box.height / 2, box.width / 2, box.height / 2], opt: [16, 16, 1, 0], total: 4, colors: paintOf(choices.keysPaint) }, { width: box.width, height: box.height, spots });
  wrap.setAttribute('aria-label', `Keyboard, ${metric === 'speed' ? 'time per key in ms' : 'errors in percent'}. Weakest: ${weak.sort((a, b) => b.dataset[`${metric}Value`] - a.dataset[`${metric}Value`]).slice(0, 5).map((k) => `${k.dataset.name} ${k.dataset[`${metric}Value`]}`).join(', ')}.`);
  $('keys-note').textContent = metric === 'speed' ? 'Denser paint is slower. The number is the time in ms, and your usual key takes ' + USUAL_MS + ' ms.' : 'Denser paint has more errors. The number is the share of wrong presses, in %.';
}
const TIERS = ['Bronze', 'Silver', 'Gold', 'Platinum'];
const TURNS = { 1: [0], 2: [-32, 32], 3: [0, 120, 240], 4: [0, 90, 180, 270] };
const petals = (n, state) => `<svg class="petals is-${state}" viewBox="0 0 48 48" aria-hidden="true">${state === 'hidden' ? '<path d="M24 45C8 33 11 10 24 3c13 7 16 30 0 42z"/><text x="24" y="32" text-anchor="middle">?</text>' : TURNS[n].map((a) => `<path d="M24 ${n < 3 ? '45C10 31 14 9 24 3c10 6 14 28 0 42' : '24C12 19 14 6 24 2c10 4 12 17 0 22'}z" transform="rotate(${a} 24 ${n < 3 ? 45 : 24})${n === 2 ? ' translate(2.4 4.5) scale(.9)' : ''}"/>`).join('')}</svg>`;
function drawTiers() {
  const paint = choices.map.achievements[0] === 'none' ? 'lilac' : choices.map.achievements[1];
  $('tiers').style.setProperty('--petal', `var(--paint-${paint})`);
  $('tiers').style.setProperty('--petal-light', `var(--paint-${paint}-light)`);
  const row = (name, note, cell) => `<div class="tiers__row"><p><b>${name}</b><span class="muted">${note}</span></p>${TIERS.map((t, i) => `<div>${cell(i + 1)}<span>${t}</span></div>`).join('')}</div>`;
  $('tiers').innerHTML = `<svg width="0" height="0" aria-hidden="true"><defs><linearGradient id="petal" x1="0" x2="1" y1=".2" y2=".5"><stop class="s1" offset="0"/><stop class="s2" offset=".55"/><stop class="s3" offset="1"/></linearGradient></defs></svg>${row('Earned', 'A petal for each tier, in the paint of Achievements', (n) => petals(n, 'earned'))}${row('Not yet', 'The outline alone', (n) => petals(n, 'locked'))}${row('Hidden', 'Only its tier is known', (n) => petals(n, 'hidden'))}${row('Now', 'Rings of a contour map', (n) => OLD_TIERS[n - 1])}`;
}
const MESSAGES = [
  ['Statistics could not be read', 'Your journal is safe. Rebuild the statistics from it.', 'Rebuild', true],
  ['No statistics yet', 'They appear after your first session.', 'Start session'],
  ['The brain is still reading your statistics', 'It starts from the most frequent letters until then.'],
];
function buildMessages() {
  const action = (text) => (text ? [make('button', { type: 'button', className: 'btn btn--sm', textContent: text })] : []);
  $('cards').append(...MESSAGES.map(([name, note, act, bad]) => make('div', { className: `card${bad ? ' card--bad' : ''}` }, make('b', { textContent: name }), make('span', { textContent: note }), ...action(act))));
  $('msgs').append(...MESSAGES.map(([name, note, act, bad]) => make('li', { className: `line${bad ? ' line--bad' : ''}` }, make('span', { className: 'line__t' }, make('b', { textContent: name }), make('small', { textContent: note })), ...action(act))));
}

// Icons are drawn for their size: grain and spray at 256, flat shapes and a thicker mark at 32 and 16.
const INK = '#211913'; const CREAM = '#f6efe3';
function drawIcon(canvas, id, size) {
  const dpr = Math.min(devicePixelRatio || 1, 2);
  const side = size * dpr;
  canvas.width = canvas.height = side;
  canvas.style.width = canvas.style.height = `${size}px`;
  const c = canvas.getContext('2d');
  const k = side / 256;
  const small = size < 64;
  const pad = small ? 0 : 8;
  const box = (x, y, w, h, r) => { c.beginPath(); c.roundRect(x * k, y * k, w * k, h * k, r * k); };
  const tile = id === 'sphere' ? INK : CREAM;
  const [paint, figure, fit] = { key: ['amber', 'glow', 172], sphere: ['amber', 'sphere', 212], letter: ['lilac', 'petals', 250] }[id];
  const [deep, light] = paintOf(paint);
  c.save();
  box(pad, pad, 256 - 2 * pad, 256 - 2 * pad, 58);
  c.clip();
  c.fillStyle = tile;
  c.fillRect(0, 0, side, side);
  if (!small && bench) {
    bench.draw({ width: size, height: size, dpr, from: { shape: [FIGURES[figure], 128, 128, fit], box: [128, 128, 160, 160], opt: [1, 1, id === 'key' ? 0.6 : 1, 4], total: 4, colors: [deep, light] }, ground: tile });
    c.drawImage(bench.gl.canvas, 0, 0);
  } else if (id !== 'key') {
    const g = c.createLinearGradient(50 * k, 40 * k, 200 * k, 215 * k);
    g.addColorStop(0, id === 'sphere' ? '#9a6a22' : light); g.addColorStop(0.55, deep); g.addColorStop(1, light);
    c.fillStyle = g; c.beginPath(); c.arc(128 * k, 128 * k, 104 * k, 0, 7); c.fill();
  }
  if (id === 'key') {
    const g = c.createLinearGradient(0, 60 * k, 0, 200 * k);
    g.addColorStop(0, light); g.addColorStop(0.5, deep);
    c.fillStyle = INK; box(small ? 56 : 66, small ? 48 : 60, small ? 144 : 124, small ? 164 : 142, 30); c.fill();
    c.fillStyle = g; box(small ? 56 : 66, small ? 48 : 60, small ? 144 : 124, small ? 128 : 124, 30); c.fill();
  }
  if (id === 'sphere') { c.fillStyle = INK; box(small ? 80 : 92, small ? 150 : 158, small ? 96 : 72, small ? 30 : 17, 15); c.fill(); }
  if (id === 'letter') { c.fillStyle = INK; c.font = `850 ${(small ? 236 : 190) * k}px Piazzolla, Georgia, serif`; c.textAlign = 'center'; c.fillText('K', 128 * k, (small ? 205 : 190) * k); }
  c.restore();
  c.lineWidth = (small ? 18 : 5) * k;
  c.strokeStyle = id === 'sphere' ? '#6b5a49' : INK;
  const half = pad + (small ? 9 : 2.5);
  box(half, half, 256 - 2 * half, 256 - 2 * half, 58 - half / 2);
  c.stroke();
}
function buildIcons() {
  const sizes = (draw) => [make('div', { className: 'icon__big' }, draw(256)), ...['light', 'dark'].map((bar) => make('div', { className: `icon__bar is-${bar}` }, draw(32), draw(16)))];
  $('icons').append(...ICONS.map(([id, name, note]) => {
    const input = make('input', { type: 'radio', name: 'icon', value: id, checked: choices.icon === id });
    return make('label', { className: 'icon' }, make('span', { className: 'icon__h' }, input, make('b', { textContent: name })), ...sizes((size) => { const c = make('canvas', { ariaHidden: 'true' }); Object.assign(c.dataset, { icon: id, size }); return c; }), make('small', { className: 'muted', textContent: note }));
  }), make('div', { className: 'icon icon--old' }, make('span', { className: 'icon__h' }, make('b', { textContent: 'Now' })), ...sizes((size) => { const i = make('img', { src: OLD_ICON, width: size, height: size, alt: '' }); return i; }), make('small', { className: 'muted', textContent: 'The key of Relief on contour lines.' })));
  $('icons').addEventListener('change', (e) => { choices.icon = e.target.value; keep(); });
}
const drawIcons = () => document.querySelectorAll('[data-icon]').forEach((c) => drawIcon(c, c.dataset.icon, Number(c.dataset.size)));
function buildRelief() {
  options($('keys-paint'), paintOptions);
  $('keys-paint').addEventListener('change', () => { choices.keysPaint = $('keys-paint').value; keep(); drawKeys(); });
  document.querySelectorAll('[data-metric]:is(button)').forEach((b) => b.addEventListener('click', () => {
    document.querySelectorAll('[data-metric]:is(button)').forEach((x) => x.setAttribute('aria-pressed', String(x === b)));
    $('keys').dataset.metric = b.dataset.metric; drawKeys();
  }));
  new ResizeObserver(drawKeys).observe($('keys'));
  buildMessages(); buildIcons(); drawTiers();
}

// ---- 6. Choices
function summary() {
  const list = (all, picked) => all.map(([id, name]) => `- ${picked[id] ? 'yes' : 'no'}: ${name}`);
  const { typing: t, light: l } = choices;
  const by = (v) => (v === 'mode' ? 'by mode' : v);
  const result = (name) => { const m = measured[name]; return m ? ` (ink ${m.ink.toFixed(1)}:1, muted ${m.muted.toFixed(1)}:1${lightPasses(m) ? '' : ', under the target'})` : ''; };
  return ['Keymind figure lab', '', 'Screens and modes',
    ...SCREENS.map((s) => { const [f, c] = choices.map[s.id]; const start = f === s.start[0] && (c === s.start[1] || f === 'none'); return `- ${s.name}: ${f === 'none' ? 'bare paper' : `${f}, ${c}`}${start ? '' : ` (was ${s.start[0] === 'none' ? 'bare paper' : s.start.join(', ')})`}`; }),
    '', 'Typing screen', `- figure ${by(t.figure)}, paint ${by(t.paint)}`, `- a step ${{ both: 'adds paint and turns the light', build: 'adds paint', turn: 'turns the light' }[t.step]}`,
    '', 'Light under the pointer', `- light theme ${l.light}%${result('light')}`, `- dark theme ${l.dark}%${result('dark')}`, `- size ${l.size} px, ${l.full ? 'full strength on the figure' : 'the same strength on the figure'}`,
    '', 'Events', ...list(EVENT_KINDS, choices.events), '', 'After Relief', ...list(PARTS, choices.parts), `- paint under weak keys: ${choices.keysPaint}`, `- app icon: ${choices.icon}`,
    ...(choices.notes.trim() ? ['', 'Notes', choices.notes.trim()] : []), ''].join('\n');
}
async function copy(button) {
  const text = summary();
  $('out').value = text;
  let done = true;
  try { await navigator.clipboard.writeText(text); } catch { done = false; }
  if (!done) { location.hash = 'choices'; open('choices'); $('out').focus(); $('out').select(); }
  say(done ? 'Choices copied.' : 'The browser did not allow copying. The text is selected, press Ctrl+C.');
  const name = button.textContent;
  button.textContent = done ? 'Copied' : 'Press Ctrl+C';
  setTimeout(() => { button.textContent = name; }, 1600);
}
const syncChecks = () => { for (const [box, key] of [['keep-events', 'events'], ['keep-parts', 'parts']]) $(box).querySelectorAll('input').forEach((i) => { i.checked = choices[key][i.value]; }); $('notes').value = choices.notes; };
function buildChoices() {
  for (const [box, key, all] of [['keep-events', 'events', EVENT_KINDS], ['keep-parts', 'parts', PARTS]]) {
    $(box).append(...all.map(([id, name]) => make('label', { className: 'check' }, make('input', { type: 'checkbox', value: id }), make('span', { textContent: name }))));
    $(box).addEventListener('change', (e) => { choices[key][e.target.value] = e.target.checked; keep(); });
  }
  $('notes').addEventListener('input', () => { choices.notes = $('notes').value; keep(); });
  document.querySelectorAll('[data-copy]').forEach((b) => b.addEventListener('click', () => copy(b)));
  $('reset').addEventListener('click', () => { choices = fresh(); keep(); syncAll(); say('Everything is as it was at the start.'); });
}
function syncAll() {
  syncChecks(); syncPicks(); syncLight(); syncMotion(); drawTiers(); drawKeys();
  for (const key of ['figure', 'paint', 'step']) $(`type-${key}`).value = choices.typing[key];
  $('keys-paint').value = choices.keysPaint;
  document.querySelector(`[name="icon"][value="${choices.icon}"]`).checked = true;
}

// ---- The parts, by the hash of the address
const TABS = ['screens', 'events', 'typing', 'light', 'relief', 'choices'];
function open(id) {
  const name = TABS.includes(id) ? id : 'screens';
  document.querySelectorAll('.tab').forEach((t) => { t.hidden = t.id !== `tab-${name}`; });
  document.querySelectorAll('.tabs a').forEach((a) => { if (a.hash === `#${name}`) a.setAttribute('aria-current', 'page'); else a.removeAttribute('aria-current'); });
  timers.forEach(clearTimeout); timers = [];
  paper.onframe = null;
  const host = document.querySelector(`[data-host="${name}"]`);
  if (name === 'screens') { paper.attach(host, sceneOf(screen)); drawThumbs(); }
  if (name === 'events') { paper.attach(host, base()); rest(false); }
  if (name === 'light') { paper.attach(host, sceneOf('home')); }
  if (name === 'typing') {
    paper.attach(host, typingScene());
    openType();
    paper.onframe = countFrames;
    // The canvas answers its first size with one more frame, which is not a step.
    setTimeout(() => { typing.from = paper.frames - 1; countFrames(); }, 200);
  }
  if (!host) paper.attach(null);
  if (name === 'relief') { drawKeys(); drawIcons(); }
  scrollTo(0, 0);
}
function drawStills() { drawThumbs(); drawKeys(); }

buildScreens(); buildEvents(); buildTyping(); buildLight(); buildRelief(); buildChoices();
pick(screen, false);
syncAll();
keep();
setTheme(theme());
open(location.hash.slice(1));
addEventListener('hashchange', () => open(location.hash.slice(1)));
// The thumbnails are as wide as their column, and the letter of an icon needs its font.
new ResizeObserver(drawThumbs).observe($('figs'));
document.fonts.load('850 100px Piazzolla').then(drawIcons, () => {});
// For checks from outside, such as the count of frames.
window.figureLab = { paper, bench, figureAt, still, measureLight, strongestLight };
