// Home, the adaptive session summary, statistics and the brain panel, in Paper & Airbrush, in the canvas layouts.
import { band, display, errStep, esc, fig, fingerAvg, fingerErrAvg, fingerNames, flame, go, gram, head, hero, huge, keyboard, keyErr, keyMedian, keyMs, line, lines, medianOf, meter, msStep, page, part, region, reseed, rnd, sec, shell, SPRAY_NOTE, sprayKeys, streak, STREAK_KEPT, streakNote, tiles, variantsOf } from './lib.mjs';

// ---- Line chart: one axis, 2px line, last point marked and labelled
// Without min and max the range follows the app (src/stats/trends.ts): whole fives a little wider than the
// data, and three labels on the axis, the ends and one round number between them.
export function trendRange(values, ceiling) {
  const low = Math.min(...values); const high = Math.max(...values);
  const pad = Math.max((high - low) * 0.15, 1);
  let min = Math.max(0, Math.floor((low - pad) / 5) * 5);
  let max = Math.ceil((high + pad) / 5) * 5;
  if (ceiling !== undefined) max = Math.min(ceiling, max);
  if (max <= min) max = min + 5;
  const step = max - min >= 10 ? 5 : 1;
  return { min, max, ticks: [min, Math.round((min + max) / 2 / step) * step, max] };
}
export function lineChart({ title, unit = '', series, labels, min, max, ticks, ceiling, legend = false, w = 420, h = 170 }) {
  if (min === undefined) ({ min, max, ticks } = trendRange(series.flatMap((s) => s.values), ceiling));
  // B leaves air between the lowest value label and the first date, which sit at the same corner.
  const L = 34; const R = 40; const T = 10; const B = 30;
  const px = (i) => L + (i / (labels.length - 1)) * (w - L - R);
  const py = (v) => T + (1 - (v - min) / (max - min)) * (h - T - B);
  const grid = ticks.map((t) => `<line class="grid-l" x1="${L}" x2="${w - R}" y1="${py(t)}" y2="${py(t)}"/><text x="${L - 6}" y="${py(t) + 4}" text-anchor="end">${t}</text>`).join('');
  const lines = series.map((s, n) => {
    const d = s.values.map((v, i) => `${i ? 'L' : 'M'}${px(i).toFixed(1)} ${py(v).toFixed(1)}`).join('');
    const last = s.values[s.values.length - 1];
    return `<path class="ln s${n + 1}" d="${d}"/><circle class="d${n + 1}" cx="${px(labels.length - 1)}" cy="${py(last)}" r="4"/><text class="end" x="${px(labels.length - 1) + 8}" y="${py(last) + 4}">${Math.round(last)}</text>`;
  }).join('');
  const data = esc(JSON.stringify({ labels, unit: unit ? ` ${unit}` : '', range: [L, w - R], series: series.map((s) => ({ name: s.name, values: s.values })) }));
  const table = `<details class="tv"><summary>View as table</summary><div class="tbl-scroll"><table class="tbl"><thead><tr><th>Date</th>${series.map((s) => `<th class="n">${esc(s.name)}</th>`).join('')}</tr></thead><tbody>${labels.map((l, i) => `<tr><td>${l}</td>${series.map((s) => `<td class="n">${s.values[i]}${unit}</td>`).join('')}</tr>`).join('')}</tbody></table></div></details>`;
  const key = legend ? `<div class="row" style="margin-bottom:var(--space-2xs)">${series.map((s, n) => `<span class="keyline"><i class="k${n + 1}"></i>${esc(s.name)}</span>`).join('')}</div>` : '';
  return `<figure class="chart" tabindex="0" role="img" aria-label="${esc(title)}, use arrow keys to read values" data-points="${data}">
    <figcaption class="chart__t">${title}</figcaption>${key}
    <svg viewBox="0 0 ${w} ${h}" aria-hidden="true">${grid}<text x="${L}" y="${h - 4}">${labels[0]}</text><text x="${w - R}" y="${h - 4}" text-anchor="end">${labels[labels.length - 1]}</text><line class="x" y1="${T}" y2="${h - B}"/>${lines}</svg>
    ${table}
  </figure>`;
}

// One day has no line to draw. The value stands as a figure, in the space the chart takes, with its date.
// The words hold for a first day ever and for a period with one day of typing in it.
export const oneDay = ({ title, value, unit, date }) => `<figure class="chart chart--one">
    <figcaption class="chart__t">${title}</figcaption>
    <div class="chart__one"><p class="figure"><b>${value}</b><span>${unit} on ${date}</span></p><p class="sec__note">The only day with typing in this period. A line needs two.</p></div>
  </figure>`;

const days = Array.from({ length: 30 }, (_, i) => { const d = new Date(Date.UTC(2026, 9, 6 + i)); return `${d.toLocaleString('en', { month: 'short', timeZone: 'UTC' })} ${d.getUTCDate()}`; });
// Sample trend: a noisy line from start to end, ending on the value the summary reports.
function walk(start, end, noise, s, dec = 0) {
  reseed(s * 99991);
  return days.map((_, i) => {
    const line = start + ((end - start) * i) / (days.length - 1);
    return +(i === days.length - 1 ? end : line + (rnd() - 0.5) * noise).toFixed(dec);
  });
}

const SESSIONS = [
  ['Today, 12:04', 'Adaptive', '03:06', 58, '97%', 'e −24 ms'],
  ['Yesterday, 18:40', 'Code', '02:41', 41, '94%', 'none', 'code'],
  ['Yesterday, 12:01', 'Adaptive', '03:00', 56, '96%', 's −9 ms'],
  ['Nov 2, 20:15', 'Music', '03:48', 52, '93%', 'none'],
  ['Nov 2, 12:10', 'Words', '05:00', 61, '98%', 'none'],
];

// ---- Home
// In the canvas style: one big idea on the left (the key the next session works on), the rows of
// sessions on the right, and the rest of the dashboard below the fold, each part in its own band.
// The other modes keep the order they were used in, and each row says what it would repeat. A Symbols
// row names the set and the length, because its focus is picked again. When the last session was in
// another mode, that mode takes the lead; if its folder is gone, the lead says so (ADR-0007, ADR-0016).
const HOME = [['adaptive', 'Adaptive leads'], ['code', 'Last session was Code'], ['symbols', 'Last session was Symbols'], ['folder-removed', 'Code folder removed from the list'], ['folder-missing', 'Code folder not found'], ['folder-device', 'Code folder on another computer'], ['folder-row', 'A Code row cannot repeat']];
const vh = variantsOf(HOME);
const START = (href, label = 'Start session') => `<a class="btn btn--primary btn--big" href="${href}" autofocus>${label}</a>`;
const change = (href) => `<a class="link" href="${href}">Change setup</a>`;
const choose = (label, href) => `<span class="line__a"><a class="line__go" href="${href}">${label}</a></span>`;
const ROW = {
  adaptive: line('Adaptive', 'The brain picks the session', go('Adaptive', 'typing-words.html', '')),
  words: line('Words', '25 words from the 1,000 most common', go('Words', 'plain-words.html', 'session-setup.html')),
  texts: line('Texts', 'Walden, continues at 36%', go('Texts', 'plain-text.html', 'session-setup.html?variant=file-list')),
  code: line('Code', 'A Rust snippet', go('Code', 'typing-code.html', 'session-setup.html?variant=code-builtin')),
  folder: line('Code', 'The folder is no longer on your list', choose('Choose', 'session-setup.html?variant=code-folders')),
  symbols: line('Symbols', '25 pieces with brackets<span class="gam" data-show="full">. Double XP this week</span>', go('Symbols', 'typing-symbols.html', 'session-setup.html?variant=symbols-count')),
  zen: line('Zen', 'No setup and no figures', go('Zen', 'typing-zen.html', '')),
};
const homeSide = (rows) => `${part('Other sessions', lines(rows.map((id) => ROW[id]), 'lines--close'), '<a class="link" href="session-setup.html">All modes</a>')}
    ${part('Recent sessions', region({
      full: lines(SESSIONS.slice(0, 2).map(([when, mode, time, wpm, acc, , v]) => line(mode, `${when}. ${time} at ${acc}`, fig(wpm, 'WPM', v ? `summary-saved.html?variant=${v}` : 'session-summary.html'))), 'lines--close'),
      rows: 3,
      empty: ['No sessions yet', 'Your first session shows up here.', ''],
      error: ['Sessions could not be loaded', 'Your journal is safe. Rebuild the statistics from it.', '<button class="btn" type="button">Rebuild from the journal</button>'],
    }), '<a class="link" href="statistics-later.html">Statistics</a>')}`;
const homeLead = (lead, rows) => hero({ align: 'end', note: 'Enter starts it.', ...lead, side: homeSide(rows) });
const adaptiveLead = {
  label: '<span data-show="full">Your next session works on</span><span data-show="empty">Before your first session</span><span data-show="loading error">Your next session</span>',
  title: `<span data-show="full">${huge('e')}<span class="cv-headline">your weakest key right now</span></span><span data-show="empty">${display('One minute to start')}</span><span data-show="loading error">${display('Adaptive words')}</span>`,
  body: '<span data-show="full">It takes about 412 ms, and the bar is 343 ms. <mark class="mark">About 3 minutes</mark>, mostly words with e.</span><span data-show="empty">Your first session measures your keys. A short test can draw it first.</span><span data-show="loading">About 3 minutes. The brain is still reading your statistics.</span><span data-show="error">About 3 minutes. Your statistics could not be read, so the brain starts from the most frequent letters.</span>',
  actions: `${START('typing-words.html')}<a class="link" data-show="full loading error" href="brain-later.html">Why this key</a><a class="link" data-show="empty" href="onboarding-test.html">Take the starting test</a>`,
};
const folderLead = (title, body, label = 'Choose a folder', href = 'session-setup.html?variant=code-folders') => ({ label: 'Code', title: display(title), body, actions: START(href, label), note: 'Enter opens it.' });
const REST = ['adaptive', 'words', 'texts', 'symbols', 'zen'];
const homeHeros = [
  vh('adaptive', homeLead(adaptiveLead, ['code', 'symbols', 'words', 'texts', 'zen'])),
  vh('code', homeLead({ label: 'Start where you left off', title: display('A Rust snippet'), body: 'Another one each time, so the same snippet does not come twice in a row.', actions: `${START('typing-code.html')}${change('session-setup.html?variant=code-builtin')}` }, REST)),
  vh('symbols', homeLead({ label: 'Start where you left off', title: `${huge('25')}<span class="cv-headline">pieces with brackets</span>`, body: 'The brain picks the weakest symbol of the set each time.', actions: `${START('typing-symbols.html')}${change('session-setup.html?variant=symbols-count')}` }, ['adaptive', 'code', 'words', 'texts', 'zen'])),
  vh('folder-removed', homeLead(folderLead('Choose a folder with code', 'The folder from your last session is no longer on your list.'), REST)),
  vh('folder-missing', homeLead(folderLead('weather-station was not found', 'The folder was moved or deleted, or its drive is not connected.', 'Choose a folder', 'session-setup.html?variant=code-missing'), REST)),
  vh('folder-device', homeLead(folderLead('Your code is on another computer', 'Folders stay on the computer they were added on.', 'Add a folder', 'session-setup.html?variant=code-empty'), REST)),
  vh('folder-row', homeLead(adaptiveLead, ['folder', 'symbols', 'words', 'texts', 'zen'])),
].join('\n  ');
const home = page({
  title: 'Keymind: home',
  description: 'Dashboard: the key the next session works on, the other modes with their last setups, recent sessions, the keyboard with paint under the weak keys, level, goals, quests and the event.',
  data: true,
  gam: true,
  variants: HOME,
  body: shell('home', `<div class="cv">
  ${homeHeros}

  ${band('Your keys', region({
    full: `<p class="cv-muted">${SPRAY_NOTE}</p>${sprayKeys()}`,
    loading: '<div class="sk"><i style="--w:100%;height:190px"></i></div>',
    empty: ['No keys measured yet', 'A one-minute test measures the first ones.', '<a class="btn" href="onboarding-test.html">Take the starting test</a>'],
    error: ['The statistics could not be read', 'Your journal is safe. Rebuild the statistics from it and your keys come back.', '<button class="btn" type="button">Rebuild from the journal</button>'],
  }), '<span class="seg" data-show="full" data-seg-target=".spray" data-seg-attr="metric" role="group" aria-label="Measure"><button type="button" data-value="speed" aria-pressed="true">Speed</button><button type="button" data-value="errors" aria-pressed="false">Errors</button></span>')}

  <section class="cv-band cv-trio gam" aria-label="Level, streak and goals">
    <div class="cv-stat">
      <header class="cv-h"><h2 class="cv-label">Level</h2><a class="link" href="achievements.html">Achievements</a></header>
      <p class="cv-num"><span data-show="full loading error">14</span><span data-show="empty">1</span></p>
      <div data-show="full loading error">${meter({ label: 'XP to level 15', value: 2340, max: 3100, text: '2,340 of 3,100' })}</div><div data-show="empty">${meter({ label: 'XP to level 2', value: 0, max: 500, text: '0 of 500' })}</div>
    </div>
    <div class="cv-stat">
      <header class="cv-h"><h2 class="cv-label">Streak</h2></header>
      <p class="cv-num"><span data-show="full loading error">${streak(`${flame(true)}23`, `${flame(false)}22`)}</span><span data-show="empty">${flame(false)}0</span><small>days</small></p>
      <p class="cv-muted">${streakNote}</p>
    </div>
    <div class="cv-stat">
      <header class="cv-h"><h2 class="cv-label">Goals</h2><a class="link" href="quests.html">Edit</a></header>
      <div class="stack" style="gap:var(--space-md)">
        <div data-show="full loading error"><div class="st-on">${meter({ label: 'Today', value: 12, max: 20, text: '12 of 20 min' })}</div><div class="st-off">${meter({ label: 'Today', value: 3, max: 20, text: '3 of 20 min' })}</div></div><div data-show="empty">${meter({ label: 'Today', value: 0, max: 15, text: '0 of 15 min' })}</div>
        <div data-show="full loading error">${meter({ label: 'This week', value: 3, max: 5, text: '3 of 5 sessions' })}</div><div data-show="empty">${meter({ label: 'This week', value: 0, max: 5, text: '0 of 5 sessions' })}</div>
      </div>
    </div>
  </section>

  <div class="cv-band cv-pair gam">
    <section aria-labelledby="quests-h">
      <header class="cv-h"><h2 id="quests-h" class="cv-title">Quests</h2><a class="link" href="quests.html">All quests</a></header>
      ${region({
        full: `<ul class="lines">
          ${line('Bring e under 392 ms', 'From the brain. Now 412 ms', fig(24, 'of 44 ms'))}
          ${line('Type 10 minutes at 96% or better', 'Daily', streak(fig(7, 'of 10 min'), fig(3, 'of 10 min')))}
          ${line('Five adaptive sessions', 'Weekly', fig(3, 'of 5'))}
        </ul>`,
        empty: ['No quests right now', 'New daily quests appear tomorrow.', ''],
        error: ['Quests could not be loaded', 'A rule file has an error. Practice still counts.', '<a class="btn" href="settings.html#data">Open data settings</a>'],
      })}
    </section>
    <section aria-labelledby="event-h">
      <header class="cv-h"><h2 id="event-h" class="cv-title"><span data-show="full">Symbol week</span><span data-show="loading empty error">Event</span></h2><a class="link" href="events.html">Open event</a></header>
      ${region({
        full: `<p class="cv-body" style="margin-top:0">Until Sunday, sessions in the Symbols mode earn double XP.</p>
          <div style="margin-top:var(--space-md)">${meter({ label: 'Type 2,000 symbols', value: 840, max: 2000, text: '840 of 2,000' })}</div>`,
        empty: ['No event this week', 'Home row week starts on Monday, Nov 16.', ''],
        error: ['The event could not be read', 'Its content file has an error.', ''],
      })}
    </section>
  </div>
</div>`),
});

// ---- Session summary
const summary = page({
  title: 'Session summary',
  description: 'What the session did to its focus key and the pairs into it, then the speed, accuracy, XP, goals and a tip.',
  gam: true,
  data: true,
  // This session reached level 15, so the bar says it too.
  body: shell('home', `<div class="cv">
  ${hero({
    label: 'Adaptive session, today at 12:04',
    title: `${huge('24')}<span class="cv-headline">ms faster on ${gram('e')}</span>`,
    body: `<b class="cv-gram">re</b> sped up too, by <mark class="mark" data-tone="teal">27 ms</mark>. <b class="cv-gram">he</b> was 4 ms slower this time.`,
    actions: '<a class="btn btn--primary btn--big" href="typing-words.html" autofocus>Next session</a><a class="btn btn--big" href="session-setup.html?variant=adaptive">Change setup</a><a class="link" href="home.html">Back to home</a>',
    side: `<div class="gam" role="status">${lines([line('<mark class="mark">Level 15</mark>', 'Reached in this session', '<a class="link" href="achievements.html">See what opened</a>')])}</div>
    ${part('This session', tiles([['58', 'WPM'], ['97%', 'Accuracy'], ['72%', 'Rhythm evenness'], ['03:06', 'Time']]))}
    ${part('Targets', `${lines([
      line('e', '412 ms before, 388 ms now. 2.1% errors', fig('−24', 'ms')),
      line('re', '398 ms before, 371 ms now. 1.6% errors', fig('−27', 'ms')),
      line('he', '376 ms before, 380 ms now. 2.9% errors', fig('+4', 'ms')),
      line('de', 'Too few samples to say', fig('—', 'ms')),
    ])}<p class="cv-muted">Before is the brain's estimate at the start.</p>`)}`,
  })}
  <div class="cv-band cv-trio">
    ${part('XP', `<p class="cv-num">49<small>XP</small></p><table class="tbl"><tbody>
      <tr><td>3 min of practice</td><td class="n">30</td></tr>
      <tr><td>Accuracy 97%</td><td class="n">× 0.97</td></tr>
      <tr><td>Focus gain, up to 20</td><td class="n">+20</td></tr>
    </tbody></table>`, '', 'gam')}
    ${part('Errors', `<p class="cv-num">21<small>errors</small></p><div class="bars">
      <div><span>Substitution</span><i class="bar-h" style="--v:.72"></i><b>13</b></div>
      <div><span>Omission</span><i class="bar-h" style="--v:.28"></i><b>5</b></div>
      <div><span>Transposition</span><i class="bar-h" style="--v:.17"></i><b>3</b></div>
    </div>`)}
    ${part('Goals', `<div class="stack">
      <div class="st-on">${meter({ label: 'Today', value: 22, max: 20, text: '22 of 20 min', state: 'done' })}</div><div class="st-off">${meter({ label: 'Today', value: 3, max: 20, text: '3 of 20 min' })}</div>
      ${meter({ label: 'This week', value: 3, max: 5, text: '3 of 5 sessions' })}
      ${meter({ label: 'Quest: bring e under 392 ms', value: 44, max: 44, text: 'Done, +30 XP', state: 'done' })}
      ${STREAK_KEPT}
    </div>`, '', 'gam')}
  </div>
  ${band('Tip', '<p>Your left ring finger is 22 ms slower than your left index.</p><p class="cv-muted">Based on 412 presses across your last 5 sessions.</p>', '<a class="link" href="settings.html#progress">Tips settings</a>')}
</div>`, { figure: { paint: 'teal' } }).replace('<span data-show="full loading error">14</span>', '<span data-show="full loading error">15</span>'),
});

// ---- Statistics
// `statistics` is what the app shows now (ADR-0009). `statistics-later` keeps what needs data from later
// stages: recovery, streak, errors by type, fatigue, cells in focus and the gain on targets.
const legend = (lo, hi) => `<span class="legend"><span>${lo}</span><span class="legend__ramp">${[0, 1, 2, 3, 4, 5].map((i) => `<i data-h="${i}"></i>`).join('')}</span><span>${hi}</span></span>`;
const fingerOrder = ['lp', 'lr', 'lm', 'li', 'lt', 'rt', 'ri', 'rm', 'rr', 'rp'];
const short = { lp: 'Pinky', lr: 'Ring', lm: 'Mid', li: 'Index', lt: 'Thumb', rt: 'Thumb', ri: 'Index', rm: 'Mid', rr: 'Ring', rp: 'Pinky' };
const fingersChart = () => {
  const present = fingerOrder.filter((f) => fingerAvg[f]);
  const top = Math.max(...present.map((f) => fingerAvg[f]));
  return `<div class="fingers">${present.map((f) => `<div data-tip="${fingerNames[f]}: ${fingerAvg[f]} ms, ${fingerErrAvg[f]}% errors"><i class="c-bar" data-h="${msStep(fingerAvg[f], keyMedian)}" style="--v:${(fingerAvg[f] / top).toFixed(2)}"></i><b>${fingerAvg[f]}</b><span>${short[f]}</span></div>`).join('')}</div><div class="fingers__hands"><span>Left hand</span><span>Right hand</span></div>`;
};
const LETTERS = 'abcdefghijklmnopqrstuvwxyz'.split('');
// Transitions are measured against their own median, as keys are against theirs.
function matrix(focus) {
  reseed(77);
  const rare = /^(q[^u]|[jqxz][jqxz]|[vw]x|x[vwk]|k[qz]|z[fgkx]|[bcfgjkmpvwxz][qxz]|j[bcdfgklmnpstvw])/;
  const cells = [];
  LETTERS.forEach((a) => LETTERS.forEach((b) => {
    const g = a + b;
    if (rare.test(g)) { cells.push({ g }); return; }
    const base = (keyMs[`Key${a.toUpperCase()}`] + keyMs[`Key${b.toUpperCase()}`]) / 2;
    const same = a === b ? 18 : 0;
    const ms = Math.round(base + same + (rnd() - 0.5) * 34);
    const err = +(((keyErr[`Key${a.toUpperCase()}`] ?? 1.2) + (keyErr[`Key${b.toUpperCase()}`] ?? 1.2)) / 2 + rnd() * 1.1).toFixed(1);
    cells.push({ g, ms: g === 'ea' ? 188 : g === 'ss' ? 196 : ms, err: g === 'ea' ? 3.8 : g === 'ss' ? 5.1 : err });
  }));
  const median = medianOf(cells.filter((c) => c.ms).map((c) => c.ms));
  const out = ['<span></span>', ...LETTERS.map((l) => `<span>${l}</span>`)];
  LETTERS.forEach((a, row) => {
    out.push(`<span>${a}</span>`);
    cells.slice(row * 26, row * 26 + 26).forEach((c) => {
      if (!c.ms) { out.push(`<i data-s="x" data-tip="${c.g}: too few samples"></i>`); return; }
      const st = msStep(c.ms, median); const e = errStep(c.err);
      out.push(`<i data-h="${st}" data-s="${st}" data-e="${e}"${focus && ['re', 'he', 'de'].includes(c.g) ? ' class="is-focus-cell"' : ''} data-tip="${c.g}: ${c.ms} ms, ${c.err}% errors"></i>`);
    });
  });
  return `<div class="mx-wrap"><div class="mx" id="mx" data-metric="speed" role="img" aria-label="Transition matrix. The first letter is the row, the second is the column. The table beside it lists the slowest transitions.">${out.join('')}</div></div>`;
}
// The date a transition was last typed. Today in these mockups is Nov 4, the last day of the trends.
const slowest = [['pe', 203, 4.9, 'Nov 1'], ['ex', 198, 4.4, 'Oct 27'], ['ss', 196, 5.1, 'Nov 4'], ['sw', 194, 3.7, 'Nov 2'], ['ax', 192, 3.4, 'Oct 24'], ['ze', 189, 3.3, 'Oct 30'], ['ea', 188, 3.8, 'Nov 4'], ['qu', 186, 3.1, 'Oct 31']];
const slowestTable = (one) => `<table class="tbl tbl--rows"><thead><tr><th>Transition</th><th class="n">Time</th><th class="n">Errors</th><th>Last typed</th></tr></thead><tbody>${slowest.map(([g, ms, e, d]) => `<tr><td>${gram(g)}</td><td class="n">${ms} ms</td><td class="n">${e}%</td><td>${one ? 'Nov 4' : d}</td></tr>`).join('')}</tbody></table>`;

// A row or a record opens the saved summary of that session. Each kind is a variant of summary-saved.
const SAVED = (v) => `summary-saved.html${v ? `?variant=${v}` : ''}`;
const STATS_RECENT = [
  ['Today, 01:11', 'Words', '00:45', 67, '97%', '', 'none'],
  ['Today, 00:58', 'Adaptive', '02:10', 55, '96%', '', 'e −24 ms'],
  ['Yesterday, 21:30', 'Texts', '04:02', 52, '99%', 'file', 'none'],
  ['Yesterday, 18:20', 'Zen', '04:12', 49, 'None', '', 'none'],
  ['Nov 2, 20:15', 'Words', '00:38', 47, '94%', 'closed', 'none'],
  ['Nov 2, 12:10', 'Texts', '00:46', 52, '98%', '', 'none'],
];
const ONE_DAY_RECENT = [['Today, 01:11', 'Words', '00:45', 67, '97%', '', 'none'], ['Today, 00:58', 'Adaptive', '02:10', 55, '96%', '', 'e −24 ms'], ['Today, 00:40', 'Texts', '04:02', 52, '99%', 'file', 'none'], ['Today, 00:31', 'Words', '00:38', 47, '94%', 'closed', 'none']];
const recentStats = (gain, rows = STATS_RECENT) => lines(rows.map(([when, mode, time, wpm, acc, v, f]) => line(mode, `${when}. ${time}${acc === 'None' ? '' : ` at ${acc}`}${gain && f !== 'none' ? `. ${f}` : ''}`, fig(wpm, 'WPM', SAVED(v)))));
const record = (label, value, unit, date, v) => line(v === undefined ? label : `<a href="${SAVED(v)}">${label}</a>`, date, fig(value, unit));

const WPM = walk(44, 58, 3, 3);
const ACC = walk(93, 97, 1.4, 5, 1);
const RHY = walk(58, 72, 4, 9);
const trends = (one) => [
  ['Speed, WPM', 'WPM', '', WPM, '58', 'WPM', undefined],
  ['Accuracy, %', 'Accuracy', '%', ACC, '97%', 'Accuracy', 100],
  ['Rhythm evenness, %', 'Rhythm evenness', '%', RHY, '72%', 'Rhythm evenness', 100],
].map(([title, name, unit, values, today, word, ceiling]) => `<section>${one
  ? oneDay({ title, value: today, unit: word, date: 'Nov 4' })
  : lineChart({ title, series: [{ name, values }], labels: days, unit, ceiling })}</section>`).join('\n  ');

// Trends of the statistics count text, or Code and Symbols: a line of both would only show which of them
// was typed that day. The switch appears once a Code or Symbols session exists (ADR-0017, ADR-0018).
const CODE_DAYS = days.filter((_, i) => i % 3 === 2);
const codeWalk = (values) => values.filter((_, i) => i % 3 === 2);
const codeTrends = () => [
  ['Speed, WPM', 'WPM', '', codeWalk(walk(33, 41, 3, 13)), undefined],
  ['Accuracy, %', 'Accuracy', '%', codeWalk(walk(91, 94, 1.6, 15, 1)), 100],
  ['Rhythm evenness, %', 'Rhythm evenness', '%', codeWalk(walk(57, 68, 5, 19)), 100],
].map(([title, name, unit, values, ceiling]) => `<section>${lineChart({ title, series: [{ name, values }], labels: CODE_DAYS, unit, ceiling })}</section>`).join('\n  ');
const noTrends = (text) => ['Speed, WPM', 'Accuracy, %', 'Rhythm evenness, %'].map((title) => `<section><p class="chart__t">${title}</p><p class="sec__note">${text}</p></section>`).join('\n  ');
const LATER = [['text', 'Trends of text'], ['code', 'Trends of code and symbols'], ['code-empty', 'No code or symbols in this period'], ['few', 'Fatigue without data yet']];
const vl = variantsOf(LATER);
const trendsOf = (now) => `<span class="seg" role="group" aria-label="Trends of"><button type="button" ${now === 't' ? 'data-pick' : 'data-go="text"'} aria-pressed="${now === 't'}">Text</button><button type="button" ${now === 'c' ? 'data-pick' : 'data-go="code"'} aria-pressed="${now === 'c'}">Code &amp; symbols</button></span>`;
const trendsBand = (now, inner) => band('Trends', `<div class="cv-trio">${inner}</div>`, trendsOf(now));

// The most typed symbols and digits. The figures under a name are the same four the app has: time,
// errors, recovery and what Shift costs against the plain character on the same key.
const SYMBOL_ROWS = [['(', '286 ms', '4.0%', '286 ms', '+94 ms'], [')', '241 ms', '2.8%', '120 ms', '+61 ms'], ['.', '172 ms', '1.1%', '38 ms', '—'], [',', '181 ms', '1.4%', '44 ms', '—'], ['=', '263 ms', '3.2%', '152 ms', '—'], ['"', '277 ms', '3.9%', '164 ms', '+72 ms'], ['{', '342 ms', '6.1%', '410 ms', '+118 ms'], ['}', '318 ms', '4.4%', '97 ms', '+104 ms'], [':', '255 ms', '2.6%', '110 ms', '+58 ms'], ['_', '331 ms', '5.7%', '205 ms', '+87 ms'], ['1', '294 ms', '3.3%', '71 ms', '—'], ['0', '301 ms', '3.8%', '66 ms', '—']];
const symbolsTable = `<table class="tbl tbl--symbols"><thead><tr><th>Symbol</th><th class="n">Time</th><th class="n">Errors</th><th class="n">Recovery</th><th class="n">Shift cost</th></tr></thead><tbody>${SYMBOL_ROWS.map(([c, ...rest]) => `<tr><td><span class="code-char">${esc(c)}</span></td>${rest.map((v) => `<td class="n">${v}</td>`).join('')}</tr>`).join('')}</tbody></table><p class="sec__note sec__note--after">Recovery is the time lost in the four presses after a symbol. Shift cost compares a character with the plain one on its key, such as { with [.</p>`;
const fatigue = lineChart({ title: 'Fatigue: accuracy by minute in session', series: [{ name: 'Accuracy', values: [98, 98, 97.8, 97.6, 97.5, 97.2, 97.1, 96.8, 96.4, 96, 95.6, 95.1, 94.7, 94.4, 94.1] }], labels: Array.from({ length: 15 }, (_, i) => `min ${i + 1}`), unit: '%', ceiling: 100, w: 1060, h: 200 });

const STATS = [['many', 'Thirty days'], ['one-day', 'One day of data']];
const vst = variantsOf(STATS);
const statsGrid = (later) => `<div class="cv">
  ${later ? `${vl('text few', trendsBand('t', trends(false)))}${vl('code', trendsBand('c', codeTrends()))}${vl('code-empty', trendsBand('c', noTrends('No Code or Symbols session in this period.')))}` : `<div class="cv-trio">
  ${vst('many', trends(false))}${vst('one-day', trends(true))}
  </div>`}
  <div class="grid">
  ${sec('Keyboard', `<div class="sec__tools">
      <span class="row">
        <span class="seg" data-seg-target="#heat" data-seg-attr="view" role="group" aria-label="Group by"><button type="button" data-value="keys" aria-pressed="true">Keys</button><button type="button" data-value="fingers" aria-pressed="false">Fingers</button></span>
        <span class="seg" data-seg-target="#heat" data-seg-attr="metric" role="group" aria-label="Measure"><button type="button" data-value="speed" aria-pressed="true">Speed</button><button type="button" data-value="errors" aria-pressed="false">Errors</button></span>
      </span>
      ${legend('Fast, clean', 'Slow, many errors')}
    </div>
    <div class="heat" id="heat" data-view="keys" data-metric="speed">${keyboard({ heat: true, targets: [], cls: 'kbd--heat', hidden: false })}</div>`, '', 's8')}
  ${sec('By finger', `${fingersChart()}<p class="sec__note sec__note--after">Average time to press, in ms. Your left ring finger is 22 ms slower than your left index.</p>`, '', 's4')}
  ${sec('Transitions', `<div class="sec__tools">
      <span class="seg" data-seg-target="#mx" data-seg-attr="metric" role="group" aria-label="Measure"><button type="button" data-value="speed" aria-pressed="true">Speed</button><button type="button" data-value="errors" aria-pressed="false">Errors</button></span>
      <span class="sec__note">${later ? 'Row is the first key. Outlined cells are in focus.' : 'Row is the first key.'}</span>
    </div>${matrix(later)}`, '', 's6')}
  ${later ? sec('Slowest transitions', slowestTable(false), '', 's6') : `${vst('many', sec('Slowest transitions', slowestTable(false), '', 's6'))}${vst('one-day', sec('Slowest transitions', slowestTable(true), '', 's6'))}`}
  ${later ? `${sec('Symbols', `${vl('text code few', symbolsTable)}${vl('code-empty', '<p class="sec__note">No symbols or digits were typed in this period.</p>')}`, '', 's8')}
  ${sec('Errors by type', `<div class="bars">
      <div><span>Substitution</span><i class="bar-h" style="--v:.68"></i><b>68%</b></div>
      <div><span>Omission</span><i class="bar-h" style="--v:.2"></i><b>20%</b></div>
      <div><span>Transposition</span><i class="bar-h" style="--v:.12"></i><b>12%</b></div>
    </div>`, '', 's4')}
  <section class="sec s12">${vl('text code code-empty', fatigue)}${vl('few', '<p class="chart__t">Fatigue: accuracy by minute in session</p><p class="sec__note">A minute shows up once 5 sessions have reached it.</p>')}</section>` : ''}
  </div>
  <div class="cv-pair">
  <section><header class="cv-h"><h2 class="cv-title">Records</h2></header><ul class="lines">
      ${record('Best speed', '67', 'WPM', 'Nov 4', '')}
      ${record('Best accuracy', '99.1%', 'accuracy', later ? 'Nov 3' : `${vst('many', 'Nov 3', true)}${vst('one-day', 'Nov 4', true)}`, 'file')}
      ${later ? `${record('Fastest recovery after <span class="code-char">{</span>', '310', 'ms', 'Nov 3')}${record('Longest streak', '23', 'days', 'Now').replace('class="line"', 'class="line gam"')}` : ''}
    </ul>${later ? '<p class="cv-muted">Speed and accuracy records count text, not code or symbols.</p>' : ''}</section>
  <section><header class="cv-h"><h2 class="cv-title">Recent sessions</h2></header>${later ? recentStats(true) : `${vst('many', recentStats(false))}${vst('one-day', recentStats(false, ONE_DAY_RECENT))}`}</section>
  </div>
</div>`;
// The opening holds the last day of the trends below it. Without data it is only the name of the screen.
const statsHead = head({
  title: display('Statistics'),
  body: '<span class="seg" data-toggle role="group" aria-label="Period"><button type="button" aria-pressed="false">7 days</button><button type="button" aria-pressed="true">30 days</button><button type="button" aria-pressed="false">All time</button></span>',
  extra: `<div class="cv-extra" data-show="full">${part('Nov 4, your latest day', tiles([['58', 'WPM'], ['97%', 'Accuracy'], ['72%', 'Rhythm evenness']]))}</div>`,
});
const statsRegion = (later) => region({
  full: statsGrid(later),
  rows: 5,
  empty: ['No statistics yet', 'Finish one session and the heatmap, matrix and trends fill in.', '<a class="btn btn--primary" href="plain-words.html">Start session</a>'],
  error: ['The statistics could not be read', 'The local database is damaged or out of date. Your journal is safe; rebuild from it.', '<button class="btn" type="button">Rebuild from the journal</button>'],
});
const statistics = page({
  title: 'Keymind: statistics',
  description: 'Keyboard heatmap by keys and fingers, transition matrix, trends, records and recent sessions, as the app has them now.',
  data: true,
  variants: STATS,
  note: 'Speed is coloured against your own median key, errors in absolute percent. Today is Nov 4 here.',
  body: shell('stats', `<div class="cv">${statsHead}${statsRegion(false)}</div>`, { nav: ['home', 'stats', 'brain', 'settings'], gam: false }),
});
const statisticsLater = page({
  title: 'Keymind: statistics with code and symbols',
  description: 'Statistics once Code and Symbols are practised: trends of either kind, the symbols table, recovery, errors by type, fatigue, cells in focus and the gain on targets.',
  data: true,
  gam: true,
  variants: LATER,
  body: shell('stats', `<div class="cv">${statsHead}${statsRegion(true)}</div>`),
});

// ---- Brain
// `brain` is what the app has at stage 3: the heuristic picks one key (ADR-0010). `brain-later` keeps the
// ML comparison of stage 8 in place of the "Still on the heuristic" note.
const weeks = ['Sep 28', 'Oct 5', 'Oct 12', 'Oct 19', 'Oct 26', 'Nov 2'];
const LETTER_ROWS = [['e', '412 ms', '2.4%', 'Too slow'], ['t', '251 ms', '1.8%', 'Within the bar'], ['a', '298 ms', '2.1%', 'Within the bar'], ['o', '322 ms', '5.4%', 'Too many errors'], ['i', '276 ms', '2.9%', 'Within the bar'], ['n', '305 ms', '3.1%', 'Within the bar'], ['s', '361 ms', '3.4%', 'Too slow'], ['r', '287 ms', '2.6%', 'Within the bar']];
// The marker says how a letter stands: amber is slow, coral has errors, green is within the bar. The words
// under it say the same, so colour is never alone.
const TONE = { 'Too slow': 'amber', 'Too many errors': 'coral', 'Within the bar': 'ok' };
const letterTiles = (rows) => `<ul class="tiles tiles--letters">${rows.map(([g, ms, err, s]) => `<li><b>${TONE[s] ? `<mark class="mark" data-tone="${TONE[s]}">${g}</mark>` : g}</b><span>${ms ? `${ms}, ${err}` : 'Not typed yet'}</span><span>${s}</span></li>`).join('')}</ul>`;
const FRESH_ROWS = ['e', 't', 'a', 'o', 'i', 'n'].map((g) => [g, '', '', 'Needs samples']);
const pickBars = `<div class="bars">
        <div><span>Finger pair</span><i class="bar-h" style="--v:.34"></i><b>34%</b></div>
        <div><span>Row change</span><i class="bar-h" style="--v:.27"></i><b>27%</b></div>
        <div><span>Minutes into session</span><i class="bar-h" style="--v:.18"></i><b>18%</b></div>
        <div><span>Time since last practice</span><i class="bar-h" style="--v:.11"></i><b>11%</b></div>
        <div><span>Position in word</span><i class="bar-h" style="--v:.06"></i><b>6%</b></div>
        <div><span>Shift needed</span><i class="bar-h" style="--v:.04"></i><b>4%</b></div>
      </div>`;
const mlSections = `${sec('ML against the heuristic', `<p class="tag tag--strong" style="margin-block:var(--space-xs) var(--space-sm)">Not conclusive yet</p>
    <p style="font-size:var(--text-sm);margin-bottom:var(--space-md)">Too close to call. ML saves 5 ms more so far, but that is within chance.</p>
    <p class="cv-muted" style="margin-bottom:var(--space-md)">The difference is 5 ms, give or take 6.</p>
    <table class="tbl"><thead><tr><th>Sessions alternate</th><th class="n">Sessions</th><th class="n">Gain on targets</th><th class="n">Session WPM</th></tr></thead><tbody>
      <tr><td>ML</td><td class="n">42</td><td class="n">−14 ms ± 5</td><td class="n">55</td></tr>
      <tr><td>Heuristic</td><td class="n">41</td><td class="n">−9 ms ± 4</td><td class="n">56</td></tr>
    </tbody></table>
    <p class="muted" style="font-size:var(--text-xs);margin-top:var(--space-xs)">The reward is gain on targeted transitions. Session WPM is shown for context and is not rewarded.</p>`, '', 's6')}
  <div class="s6">${lineChart({
    title: 'Time saved on targeted transitions, ms per week',
    legend: true,
    series: [{ name: 'ML', values: [4, 6, 9, 10, 12, 14] }, { name: 'Heuristic', values: [5, 5, 7, 8, 8, 9] }],
    labels: weeks,
    min: 0,
    max: 20,
    ticks: [0, 10, 20],
    w: 560,
    h: 220,
  })}</div>
  ${sec('Experiments', `<table class="tbl tbl--rows"><thead><tr><th>Experiment</th><th>Change</th><th>Status</th><th>Result</th></tr></thead><tbody>
    <tr><td class="tnum">exp-004</td><td>Add time since last practice</td><td><span class="tag tag--strong">Running</span></td><td>Waiting for sessions</td></tr>
    <tr><td class="tnum">exp-003</td><td>Longer forgetting window</td><td><span class="tag">Done</span></td><td>No clear gain, rolled back</td></tr>
  </tbody></table>`, '', 's12')}`;
// `fresh` is the first launch: nothing is typed, so the brain starts with the most frequent letter.
function brainFull({ later = false, fresh = false } = {}) {
  return `<div class="cv">
  ${hero({
    align: 'end',
    label: `In focus <mark class="mark" data-tone="lilac">${later ? 'Chosen by ML, A/B session' : 'Chosen by the heuristic'}</mark>`,
    title: huge('e'),
    headline: fresh ? 'the most frequent letter' : 'the weakest open key',
    body: fresh
      ? 'Nothing is typed yet, so the brain starts here. Your first session gives it data.'
      : 'It takes about 412 ms, and the bar is 343 ms. Transitions into it: <b class="cv-gram">re</b>, <b class="cv-gram">he</b>, <b class="cv-gram">de</b>.',
    actions: '<a class="btn btn--primary btn--big" href="typing-words.html" autofocus>Start session</a>',
    side: `${part('Recipe for the next session', tiles([['60%', 'Words with e'], [fresh ? '0%' : '10%', fresh ? 'Review, nothing is due' : 'Review'], [fresh ? '40%' : '30%', 'Any open letters'], ['3 min', 'About this long']]))}
    ${part('Open letters', `<p class="cv-muted cv-muted--lead">${fresh ? `0 of 6 keep within the bar of 343 ms and 5% errors. ${gram('s')} opens` : `5 of 8 keep within the bar of 343 ms and 5% errors. ${gram('h')} opens`} once all of them do.</p>${letterTiles(fresh ? FRESH_ROWS : LETTER_ROWS)}`, '<a class="link" href="settings.html#brain">Letter settings</a>')}`,
  })}
  <div class="cv-band cv-pair">
    ${part('Due for review', fresh
      ? '<div class="state state--empty"><p class="state__h">Nothing is due</p><p>A key or transition comes back here once you have learned it and not typed it for a while.</p></div>'
      : lines([['st', 'Nov 1'], ['n', 'Oct 30'], ['ta', 'Oct 28']].map(([g, when]) => line(g, `Last typed ${when}`))))}
    ${later ? part('What drove the pick', pickBars) : part('Still on the heuristic', '<p>For now simple rules pick each session: the weakest open key is in focus, and letters open by frequency. A learned model comes later, and it has to beat these rules before it takes over.</p>')}
  </div>
  ${later ? `<div class="grid">${mlSections}</div>` : ''}
</div>`;
}
const brainPage = (later) => page({
  title: later ? 'Keymind: brain, later stages' : 'Keymind: brain',
  description: later
    ? 'The brain once ML picks sessions: what drove the pick, and how ML compares with the heuristic.'
    : 'What the heuristic works on next and why, the recipe, keys due for review and the open letters.',
  data: true,
  gam: later,
  note: later ? '' : 'Empty is the first launch: the brain starts with the most frequent letter. Error keeps the way back to the journal.',
  body: shell('brain', region({
    full: brainFull({ later }),
    loading: `<div class="cv">${head({ title: display('Brain') })}<div class="sk"><i style="--w:92%"></i><i style="--w:74%"></i><i style="--w:84%"></i><i style="--w:60%"></i></div></div>`,
    empty: brainFull({ later, fresh: true }),
    error: `<div class="cv">${head({ title: display('Brain') })}<div class="state state--error"><p class="state__h">The brain could not read your statistics</p><p>Adaptive still starts from the most frequent letters, and your journal is safe. Rebuild the statistics from it.</p><div class="state__a"><button class="btn" type="button">Rebuild from the journal</button></div></div></div>`,
  }), { figure: { shape: 'halo' }, ...(later ? {} : { nav: ['home', 'stats', 'brain', 'settings'], gam: false }) }),
});
const brain = brainPage(false);
const brainLater = brainPage(true);

export const dataPages = { home, 'session-summary': summary, statistics, 'statistics-later': statisticsLater, brain, 'brain-later': brainLater };
