// Summaries with everything a practised session has: XP, errors by type, goals, and what is special to
// Code, Symbols, a challenge or a ghost race. The plain summaries of the first builds stay in
// screens-session.mjs. One result is the big idea on the left; the figures and the rest are on the right.
import { display, esc, fig, gram, hero, huge, line, lines, meter, page, part, region, shell, STREAK_KEPT, tierMark, tiles, variantsOf } from './lib.mjs';

const RHYTHM_NOTE = 'Rhythm evenness is how steady the gaps between your keys were. Higher is steadier.';
const EARLY_NOTE = 'These figures cover what you typed.';
export const codeChar = (c) => `<span class="code-char">${esc(c)}</span>`;
export const codeGram = (c) => gram(c).replace('class="gram"', 'class="gram gram--code"');

// ---- XP, errors and goals: the band under the first screen. Errors come right after XP (redesign notes).
export const xpPart = ({ min, base, acc, bonus = null, event = null, total }) => part('XP', `<p class="cv-num">${total}<small>XP</small></p><table class="tbl"><tbody>
      <tr><td>${min} min of practice</td><td class="n">${base}</td></tr>
      <tr><td>Accuracy ${acc}%</td><td class="n">× ${(acc / 100).toFixed(2)}</td></tr>
      ${bonus === null ? '' : `<tr><td>Focus gain, up to 20</td><td class="n">+${bonus}</td></tr>`}
      ${event === null ? '' : `<tr><td>Symbol week, double XP</td><td class="n">+${event}</td></tr>`}
    </tbody></table>`, '', 'gam');
// Three types of error, then the slowest recovery and the presses with a wrong Shift (ADR-0017).
export const errorsPart = ({ kinds = null, recovery = null, shift = 0 }) => {
  const total = kinds ? kinds.reduce((a, b) => a + b, 0) : 0;
  const bars = total ? `<div class="bars">${['Substitution', 'Omission', 'Transposition'].map((name, i) => `<div><span>${name}</span><i class="bar-h" style="--v:${(kinds[i] / total).toFixed(3)}"></i><b>${kinds[i]}</b></div>`).join('')}</div>` : '<p class="cv-muted">No errors in this session.</p>';
  const rows = `${recovery ? `<tr><td>Slowest recovery after ${codeChar(recovery[0])}</td><td class="n">${recovery[1]} ms</td></tr>` : ''}${shift ? `<tr><td>Shift errors</td><td class="n">${shift}</td></tr>` : ''}`;
  return part('Errors', `<p class="cv-num">${total}<small>${total === 1 ? 'error' : 'errors'}</small></p>${bars}${rows ? `<table class="tbl tbl--after"><tbody>${rows}</tbody></table>` : ''}`);
};
// An event adds its main task to the goals of a session that counts toward it.
const goalsPart = (event) => part('Goals', `<div class="stack">
      <div class="st-on">${meter({ label: 'Today', value: 12, max: 20, text: '12 of 20 min' })}</div><div class="st-off">${meter({ label: 'Today', value: 3, max: 20, text: '3 of 20 min' })}</div>
      ${meter({ label: 'This week', value: 3, max: 5, text: '3 of 5 sessions' })}
      ${meter({ label: `Quest: bring e under 392 ms`, value: 24, max: 44, text: '24 of 44 ms' })}
      ${event ? meter({ label: 'Symbol week, symbols', value: event[0], max: 2000, text: `${event[0]} of 2,000` }) : ''}
      ${STREAK_KEPT}
    </div>`, '', 'gam');
const achievementPart = (tier, name, title) => part('Achievements', `<ul class="ach-grid"><li class="ach is-earned">${tierMark(tier)}<div><p class="ach__t">${title}</p><div class="ach__m"><span class="tag tag--accent">${name}</span></div></div></li></ul>`, '<a class="link" href="achievements.html">All achievements</a>', 'gam');

// ---- What each session was. title is the big idea; tilesOf are the figures beside it.
const big = (value, words) => `${huge(value)}<span class="cv-headline">${words}</span>`;
// When the speed is the big idea, it is not said again beside it.
const figures = ([wpm, acc, cpm, rhythm, time], lead) => tiles([...(lead ? [] : [[wpm, 'WPM']]), [acc, 'Accuracy'], [cpm, 'CPM'], [rhythm, 'Rhythm evenness'], [time, 'Time']]);
const GHOST = '<a class="btn btn--big gam" href="typing-race.html">Race your ghost</a>';
const ALL = '<a class="link" href="challenges.html">All challenges</a>';
const symbolTarget = part('Targets', `${lines([line(codeChar('('), '312 ms before, 288 ms now. 4.0% errors', fig('−24', 'ms'))])}<p class="cv-muted">Before is the brain's estimate at the start.</p>`);

const PRACTICE = [
  ['code', 'Code'], ['code-early', 'Code, ended early'], ['symbols', 'Symbols'], ['symbols-early', 'Symbols by time, ended early'], ['words', 'Words, with a ghost to race'],
  ['challenge-best', 'Challenge, new best'], ['challenge-passed', 'Challenge, behind your best'], ['challenge-failed', 'Challenge, not passed'], ['challenge-aborted', 'Challenge, left early'],
  ['race-won', 'Race, won'], ['race-lost', 'Race, lost'], ['race-tie', 'Race, a tie'], ['race-aborted', 'Race, left early'], ['unsaved', 'Not on the disk yet'],
];
const vp = variantsOf(PRACTICE);
const again = { next: 'typing-challenge.html', nextLabel: 'Try again' };
const words = { next: 'plain-words.html', sub: 'Words, 25 words from the 1,000 most common' };
const S = {
  code: { h: 'Session complete', title: big('41', 'WPM'), sub: 'Code, a Rust snippet', figs: ['41', '94.1%', '205', '68%', '02:41'], xp: { min: 2.6, base: 26, acc: 94, total: 24 }, errors: { kinds: [22, 7, 4], recovery: ['{', 410], shift: 6 }, next: 'typing-code.html', setup: 'code-builtin' },
  'code-early': { h: 'Session ended early', title: big('38', 'WPM'), sub: 'Code, your own TypeScript', early: true, figs: ['38', '92.6%', '190', '64%', '00:44'], xp: { min: 0.7, base: 7, acc: 93, total: 7 }, errors: { kinds: [8, 2, 0], recovery: ['(', 335], shift: 1 }, next: 'typing-code.html?variant=own', setup: 'code-folders' },
  symbols: { h: 'Session complete', title: big('24', `ms faster on ${codeGram('(')}`), sub: `Symbols, brackets, focus on ${codeChar('(')}`, targets: true, figs: ['34', '96.2%', '171', '71%', '00:52'], xp: { min: 0.8, base: 8, acc: 96, bonus: 20, event: 28, total: 56 }, event: [840], errors: { kinds: [5, 1, 0], recovery: ['(', 286], shift: 3 }, next: 'typing-symbols.html', setup: 'symbols-count' },
  'symbols-early': { h: 'Session ended early', title: big('31', 'WPM'), sub: 'Symbols, stopped at 00:18 of 01:00', early: true, targets: 'few', figs: ['31', '93.6%', '154', '66%', '00:18'], xp: { min: 0.3, base: 3, acc: 94, event: 3, total: 6 }, event: [840], errors: { kinds: [2, 1, 0], shift: 1 }, next: 'typing-symbols-time.html', setup: 'symbols-time' },
  words: { h: 'Session complete', title: big('58', 'WPM'), ...words, figs: ['58', '97.2%', '291', '84%', '00:27'], xp: { min: 0.4, base: 4, acc: 97, total: 4 }, errors: { kinds: [3, 1, 0] }, extra: GHOST, setup: 'words-count' },
  'challenge-best': { h: 'Sudden death', title: big('512', 'characters'), sub: 'The first error ended the run. <mark class="mark" data-tone="teal">New best</mark>', figs: ['54', '99.8%', '270', '82%', '01:54'], xp: { min: 1.9, base: 19, acc: 100, total: 19 }, errors: { kinds: [1, 0, 0] }, more: achievementPart(2, 'Silver', 'Still standing'), ...again },
  'challenge-passed': { h: 'Sudden death', title: big('212', 'characters'), sub: 'The first error ended the run. Your best: 512 characters.', figs: ['56', '99.5%', '280', '80%', '00:45'], xp: { min: 0.7, base: 7, acc: 100, total: 7 }, errors: { kinds: [1, 0, 0] }, ...again },
  'challenge-failed': { h: 'No errors', title: `${display('Not passed')}<span class="cv-headline">87 characters before the first error</span>`, sub: 'Your best: 312 characters.', figs: ['52', '98.9%', '258', '78%', '00:20'], xp: { min: 0.3, base: 3, acc: 99, total: 3 }, errors: { kinds: [1, 0, 0] }, ...again },
  'challenge-aborted': { h: 'Speed ladder', title: display('Session ended early'), sub: 'Left before the end, so this run has no result.', early: true, figs: ['49', '96.1%', '244', '77%', '00:52'], xp: { min: 0.8, base: 8, acc: 96, total: 8 }, errors: { kinds: [6, 2, 0] }, ...again },
  'race-won': { h: 'You beat your ghost', title: big('1.8', 'seconds faster than your ghost'), ...words, figs: ['63', '98.6%', '314', '86%', '00:25'], xp: { min: 0.4, base: 4, acc: 99, total: 4 }, errors: { kinds: [2, 0, 0] }, more: achievementPart(1, 'Bronze', 'Past self'), extra: GHOST, setup: 'words-count' },
  'race-lost': { h: 'Your ghost was faster', title: big('2.4', 'seconds behind your ghost'), ...words, figs: ['53', '95.1%', '266', '74%', '00:29'], xp: { min: 0.4, base: 4, acc: 95, total: 4 }, errors: { kinds: [5, 1, 1] }, extra: GHOST, setup: 'words-count' },
  'race-tie': { h: 'Session complete', title: display('A tie with your ghost'), ...words, figs: ['58', '97.0%', '290', '82%', '00:27'], xp: { min: 0.4, base: 4, acc: 97, total: 4 }, errors: { kinds: [3, 1, 0] }, extra: GHOST, setup: 'words-count' },
  'race-aborted': { h: 'Ghost race', title: display('Session ended early'), ...words, sub: 'Left before the end, so the race has no result.', early: true, figs: ['55', '96.0%', '274', '76%', '00:12'], xp: { min: 0.2, base: 2, acc: 96, total: 2 }, errors: { kinds: [2, 0, 0] }, extra: GHOST, setup: 'words-count' },
};
const actions = ({ next, nextLabel = 'Next session', extra = '', setup }) => `<a class="btn btn--primary btn--big" href="${next}">${nextLabel}</a>${extra || (setup ? `<a class="btn btn--big" href="session-setup.html?variant=${setup}">Change setup</a>` : '')}${extra && setup ? `<a class="link" href="session-setup.html?variant=${setup}">Change setup</a>` : ''}${nextLabel === 'Try again' ? ALL : ''}<a class="link" href="home.html">Back to home</a>`;
const FEW = part('Targets', `${lines([line(codeChar('('), 'Too few samples to say', fig('—', 'ms'))])}<p class="cv-muted">Before is the brain's estimate at the start.</p>`);
// While the figures load, or if they cannot be read, the heading is the plain name of the state.
const summaryOf = (r) => `${hero({
  label: `<span data-show="full">${r.h}</span>`,
  title: `<span data-show="full">${r.title}</span><span data-show="loading empty error">${display('Session ended')}</span>`,
  body: `<span data-show="full">${r.sub}</span>`,
  actions: actions(r),
  side: region({
    full: `<div class="cv-side">${part('This session', `${figures(r.figs, r.title.includes('>WPM<'))}<p class="cv-muted">${r.early ? `${EARLY_NOTE} ` : ''}${RHYTHM_NOTE}</p>`)}${r.targets === 'few' ? FEW : r.targets ? symbolTarget : ''}${r.more ?? ''}</div>`,
    rows: 4,
    empty: ['Nothing was typed', 'No session was recorded, so there is nothing to show. The app goes straight home in this case.', ''],
    error: ['The summary could not be read', 'Your typing is safe in the journal. Later sessions are not affected.', ''],
  }),
})}
  <div data-show="full"><div class="cv-band cv-trio">${xpPart(r.xp)}${errorsPart(r.errors)}${goalsPart(r.event)}</div></div>`;
const unsaved = hero({
  label: 'Session ended',
  title: display('The session could not be saved yet'),
  body: 'Words, 25 words from the 1,000 most common',
  actions: actions({ next: 'plain-words.html', setup: 'words-count' }),
  side: '<div class="state state--error" role="alert"><p class="state__h">Your typing has not reached the disk yet</p><p>Keymind keeps trying while it runs, so leave it open until the disk responds.</p></div>',
});
const summaryPractice = page({
  title: 'Keymind: session summary, all parts',
  description: 'Summaries of Code, Symbols, challenges and ghost races: the result first, then the figures, XP, errors by type and goals.',
  data: true,
  gam: true,
  variants: PRACTICE,
  note: 'The adaptive summary is a separate mockup.',
  body: shell('home', `<div class="cv">${Object.entries(S).map(([id, r]) => vp(id, `<div class="cv">${summaryOf(r)}</div>`)).join('\n')}${vp('unsaved', unsaved)}</div>`, { figure: { paint: 'teal' } }),
});

export const practicePages = { 'summary-practice': summaryPractice };
