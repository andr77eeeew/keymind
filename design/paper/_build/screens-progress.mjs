// Achievements, quests, events, challenges, settings, tray, in Paper & Airbrush, in the canvas layouts.
import { band, display, fig, flame, gram, head, huge, line, lines, meter, page, part, progressTabs, region, sec, shell, streak, streakNote, tierMark, variantsOf } from './lib.mjs';

const TIER = { 1: 'Bronze', 2: 'Silver', 3: 'Gold', 4: 'Platinum' };
const ach = ({ tier, title, text, state = 'locked', when, value, max, label, unit = '' }) => `<li class="ach is-${state}">
  ${tierMark(tier)}
  <div>
    <p class="ach__t">${title}</p>
    <p class="ach__d">${text}</p>
    <div class="ach__m"><span class="tag${state === 'earned' ? ' tag--accent' : ''}">${TIER[tier]}</span>${when ? `<span class="muted">${when}</span>` : ''}</div>
    ${value !== undefined ? meter({ label, value, max, text: `${value.toLocaleString('en')} of ${max.toLocaleString('en')}${unit}` }) : ''}
  </div>
</li>`;
const hiddenAch = (i) => `<li class="ach is-locked">${tierMark(1, true)}<div><p class="ach__t">Hidden achievement ${i}</p><p class="ach__d">Revealed only after you earn it.</p></div></li>`;
export { ach };

// Every tab opens with the tabs, then its one big idea: a count, a streak, the event or the rules.
const progress = (tab, opening, rest) => shell('progress', `<div class="cv"><div class="cv-open">${progressTabs(tab)}${head(opening)}</div>
${rest}</div>`);

const achievements = page({
  title: 'Keymind: achievements',
  description: 'Achievements in four difficulty tiers plus hidden ones.',
  data: true,
  gam: true,
  body: progress('achievements', {
    label: '<span data-show="full loading error">Level 14, 2,340 of 3,100 XP</span><span data-show="empty">Level 1, 0 of 500 XP</span>',
    title: `<span data-show="full">${huge('14')}<span class="cv-headline">of 42 achievements earned</span></span><span data-show="loading empty error">${display('Achievements')}</span>`,
  }, `<div data-show="full loading"><div class="row" style="justify-content:space-between">
  <div class="tier-key" aria-label="Tiers are counted by petals">${[1, 2, 3, 4].map((t) => `<span>${tierMark(t)}${TIER[t]}</span>`).join('')}</div>
  <span class="seg" data-toggle role="group" aria-label="Show"><button type="button" aria-pressed="true">All</button><button type="button" aria-pressed="false">Earned</button><button type="button" aria-pressed="false">In progress</button></span>
</div></div>
${region({
    // Real achievements of content/rules/achievements.toml. A limit of a best result says what the number
    // is: Accuracy, Speed or Best run, and not Best session, which reads oddly beside a challenge.
    full: `${sec('Earned', `<ul class="ach-grid">
      ${ach({ tier: 1, title: 'First steps', text: 'Finish your first session.', state: 'earned', when: 'Sep 12' })}
      ${ach({ tier: 1, title: 'Careful start', text: 'Type 2 minutes in one session at 96% or better.', state: 'earned', when: 'Sep 14' })}
      ${ach({ tier: 1, title: 'Forty', text: 'Finish a session at 40 WPM.', state: 'earned', when: 'Sep 30' })}
      ${ach({ tier: 2, title: 'Two weeks running', text: 'Keep a 14-day streak.', state: 'earned', when: 'Oct 26' })}
      ${ach({ tier: 2, title: 'Still standing', text: 'Type 500 characters in Sudden death.', state: 'earned', when: 'Nov 3' })}
      ${ach({ tier: 1, title: 'Past self', text: 'Beat your ghost.', state: 'earned', when: 'Nov 4' })}
    </ul>`)}
    ${sec('In progress', `<ul class="ach-grid">
      ${ach({ tier: 2, title: 'Level ground', text: 'Bring 10 transitions under 150 ms.', value: 6, max: 10, label: 'Transitions' })}
      ${ach({ tier: 2, title: 'Sixty', text: 'Finish a session at 60 WPM.', value: 58, max: 60, label: 'Best speed', unit: ' WPM' })}
      ${ach({ tier: 2, title: 'Eyes closed', text: 'Finish Blind mode at 95% accuracy.', value: 94.2, max: 95, label: 'Best run', unit: '%' })}
      ${ach({ tier: 2, title: 'Climber', text: 'Hold 50 WPM on the speed ladder.', value: 45, max: 50, label: 'Best run', unit: ' WPM' })}
      ${ach({ tier: 3, title: 'Long practice', text: 'Practice for 100 hours in all.', value: 62, max: 100, label: 'Hours' })}
      ${ach({ tier: 4, title: 'No weak keys', text: 'Every letter under 150 ms at 98% accuracy.', value: 9, max: 26, label: 'Letters' })}
    </ul>`)}
    ${sec('Hidden', `<ul class="ach-grid">${hiddenAch(1)}${hiddenAch(2)}${hiddenAch(3)}${hiddenAch(4)}${hiddenAch(5)}</ul>`, '<span class="muted" style="font-size:var(--text-sm)">5 still hidden</span>')}`,
    rows: 6,
    empty: ['No achievements yet', 'Your first one comes with your first session.', '<a class="btn btn--primary" href="typing-words.html">Start session</a>'],
    error: ['Achievements could not be loaded', 'A rule file has an error, so nothing was granted or lost.', '<a class="btn" href="settings.html#data">Open data settings</a>'],
  })}`),
});

// A quest is a row: what to do, a quiet line, and how far it is. A finished one gets the green marker.
const questRow = (title, text, [n, unit], done = false) => line(done ? `<mark class="mark" data-tone="ok">${title}</mark>` : title, text, fig(n, unit));
const quests = page({
  title: 'Keymind: quests',
  description: 'Day and week goals, daily, weekly and personal quests.',
  data: true,
  gam: true,
  body: progress('quests', {
    label: 'Streak',
    title: `<span data-show="full loading error">${streak(`<span class="huge">23${flame(true)}</span>`, `<span class="huge">22${flame(false)}</span>`)}<span class="cv-headline">days in a row</span></span><span data-show="empty">${huge('0')}<span class="cv-headline">days, for now</span></span>`,
    body: streakNote,
    extra: `<div class="st-off"><div data-show="full loading error" class="streak-left">${meter({ label: 'Until today counts', value: 3, max: 5, text: '3 of 5 min' })}</div></div>`,
  }, `${region({
    full: `<div class="cv">
  <div class="cv-pair">
  ${part('From the brain', `${lines([questRow(`Bring ${gram('e')} under 392 ms`, 'Now 412 ms, from 436 ms on Monday. 30 XP', ['24', 'of 44 ms'])])}<p class="cv-muted">Your first adaptive session of the week sets one.</p>`)}
  ${part('Your goals', `<div class="stack goals">
    <div class="st-on">${meter({ label: 'Today', value: 12, max: 20, text: '12 of 20 min' })}</div><div class="st-off">${meter({ label: 'Today', value: 3, max: 20, text: '3 of 20 min' })}</div>
    ${meter({ label: 'This week', value: 3, max: 5, text: '3 of 5 sessions' })}
    <p class="muted" style="font-size:var(--text-sm)">Set your own, or let Suggest pick one from your recent days.</p>
  </div>`, '<a class="btn btn--sm" href="settings.html#goals">Edit goals</a>')}
  </div>
  <div class="cv-pair">
  ${part('Daily', lines([
    line('Type 10 minutes at 96% or better', 'Today. 20 XP', streak(fig('7', 'of 10 min'), fig('3', 'of 10 min'))),
    questRow('Finish a session with no Backspace', 'Today. 20 XP', ['0', 'of 1']),
  ]))}
  ${part('Weekly', lines([
    questRow('Five adaptive sessions', 'Until Sunday. 60 XP', ['3', 'of 5']),
    questRow('Practice 5 minutes on four days', 'Done. 60 XP earned', ['4', 'of 4'], true),
  ]))}
  </div>
</div>`,
    rows: 5,
    empty: ['No quests right now', 'New daily quests appear tomorrow.', ''],
    error: ['Quests could not be loaded', 'A rule file has an error. Practice still counts.', '<a class="btn" href="settings.html#data">Open data settings</a>'],
  })}`),
});

// ---- Events. Always a whole week, Monday to Sunday, like the weekly quests and goal. An event has a main
// task, whose achievement is its memento, a second task paid like a weekly quest, and one mode with double
// XP. A past event keeps the progress of its main task. Only Symbol week comes from SPEC: the other
// names are samples.
const EVENTS = [['active', 'Event on'], ['done', 'Main task done'], ['none', 'No event this week'], ['first', 'The first event']];
const ve = variantsOf(EVENTS);
const eventTask = (done) => part('Tasks', lines([
  done ? questRow('Type 2,000 symbols', 'Main task. Achievement earned', ['2,000', 'of 2,000'], true) : line('Type 2,000 symbols', 'Main task. Earns the achievement', fig('840', 'of 2,000')),
  line('Five Symbols sessions', 'Until Sunday. 60 XP', fig(done ? '4' : '3', 'of 5')),
]));
const eventRewards = (done) => part('Rewards', `${lines([line('Double XP', 'Every Symbols session, until Sunday', fig(done ? '+186' : '+84', 'XP so far'))])}<ul class="ach-grid">${ach({ tier: 2, title: 'Symbol week', text: 'Type 2,000 symbols during Symbol week.', ...(done ? { state: 'earned', when: 'Nov 4' } : { value: 840, max: 2000, label: 'Symbols' }) })}</ul>`);
const upcoming = part('Coming up', lines([line('Home row week', 'Nov 16 to 22'), line('Shift week', 'Nov 30 to Dec 6'), line('Long text week', 'Dec 14 to 20')]));
const past = part('Past events', lines([
  line('Number week', 'Oct 12 to 18. Achievement earned', fig('1,620', 'of 1,500 digits')),
  line('Rhythm week', 'Sep 21 to 27', fig('3', 'of 5 sessions')),
  line('Capital week', 'Aug 31 to Sep 6', fig('212', 'of 600 capitals')),
]));
const events = page({
  title: 'Keymind: events',
  description: 'A theme for a week, Monday to Sunday, with dates in local content files.',
  data: true,
  gam: true,
  variants: EVENTS,
  body: progress('events', {
    label: `<span data-show="full">${ve('active done first', 'Until Sunday, Nov 8', true)}${ve('none', 'Events run from Monday to Sunday', true)}</span><span data-show="loading empty error">Events run offline, by your local date</span>`,
    title: `<span data-show="full">${ve('active done first', display('Symbol week'), true)}${ve('none', display('No event this week'), true)}</span><span data-show="loading empty error">${display('Events')}</span>`,
    body: `<span data-show="full">${ve('active done first', 'Sessions in the Symbols mode earn double XP. Adaptive keeps to letters.', true)}${ve('none', 'Home row week starts on Monday, Nov 16. Practice earns XP as usual.', true)}</span>`,
    actions: `<span data-show="full">${ve('active done first', '<a class="btn btn--primary btn--big" href="typing-symbols.html">Start a Symbols session</a>', true)}</span>`,
  }, `${region({
    full: `<div class="cv">
  ${ve('active first', `<div class="cv-pair">${eventTask(false)}${eventRewards(false)}</div>`)}${ve('done', `<div class="cv-pair">${eventTask(true)}${eventRewards(true)}</div>`)}
  <div class="cv-pair">${upcoming}<div>${ve('active done none', past)}${ve('first', part('Past events', '<p class="cv-muted">An event stays here after its week, with how far you got.</p>'))}</div></div>
</div>`,
    rows: 5,
    empty: ['No events are planned', 'Events come from local content files, and none were found. Practice earns XP as usual.', ''],
    error: ['The events could not be read', 'Their content file has an error, so events are off. Practice still counts.', ''],
  })}`),
});

const challenge = (name, rule, best, unit, href = 'typing-race.html') => line(name, rule, `<span class="line__a">${fig(best, unit)}<a class="line__go" href="${href}" aria-label="Start ${name}">Start</a></span>`);
const challenges = page({
  title: 'Keymind: challenges',
  description: 'Special conditions: no errors, sudden death, blind mode, speed ladder, ghost race.',
  data: true,
  gam: true,
  body: progress('challenges', { title: display('Challenges'), headline: 'Special rules, on purpose' }, `${region({
    full: `<div class="cv-pair">
  ${part('Pick one', lines([
    challenge('No errors', 'Finish a passage without one mistake.', '312', 'characters', 'typing-challenge.html'),
    challenge('Sudden death', 'The first error ends the run.', '512', 'characters', 'typing-challenge.html?variant=sudden-death'),
    challenge('Blind mode', 'What you type stays hidden until the end.', '94.2%', 'accuracy', 'typing-challenge.html?variant=blind'),
    challenge('Speed ladder', 'The target speed climbs every 30 seconds.', '45', 'WPM', 'typing-challenge.html?variant=speed-ladder'),
  ]), '<span class="cv-muted">The figure is your best.</span>')}
  ${part('Race your ghost', lines([
    challenge('Walden', 'Ghost set on Oct 29.', '64', 'WPM'),
    challenge('25 words, top 1,000', 'Ghost set on Nov 4.', '63', 'WPM'),
    challenge('Adaptive, focus e', 'Ghost set on Nov 4.', '58', 'WPM'),
  ]), '<span class="cv-muted">The figure is your best run.</span>')}
</div>`,
    rows: 6,
    empty: ['No challenges available', 'Challenges come from local content files, and none were found.', '<a class="btn" href="settings.html#data">Open data settings</a>'],
    error: ['Challenges could not be loaded', 'A rule file has an error. Other modes still work.', '<a class="btn" href="settings.html#data">Open data settings</a>'],
  })}`),
});

// ---- Settings
// A switch takes the title of its row as its name: On and Off alone say nothing to a screen reader.
const sw = (id, on = true, attrs = '') => `<label class="switch"><input type="checkbox" role="switch" id="${id}"${on ? ' checked' : ''} ${attrs}><span class="switch__t"></span><span class="switch__state">${on ? 'On' : 'Off'}</span></label>`;
const seg = (label, opts, active = 0, dis = []) => `<span class="seg" data-toggle role="group" aria-label="${label}">${opts.map((o, i) => `<button type="button" aria-pressed="${i === active}"${dis.includes(i) ? ' disabled' : ''}>${o}</button>`).join('')}</span>`;
const sel = (id, label, opts, active = 0) => `<select class="select" id="${id}" aria-label="${label}">${opts.map((o, i) => `<option${i === active ? ' selected' : ''}>${o}</option>`).join('')}</select>`;
const setting = (title, text, control, { dep, labelFor } = {}) => `<div class="setting${dep ? ' setting--dep' : ''}"${dep ? ` data-dep="${dep}"` : ''}><div>${labelFor ? `<label class="setting__t" for="${labelFor}">${title}</label>` : `<p class="setting__t">${title}</p>`}${text ? `<p class="setting__d">${text}</p>` : ''}</div><div class="setting__c">${control.replace('role="switch"', `role="switch" aria-label="${title}"`)}</div></div>`;
const group = (id, title, inner) => `<section class="sec" id="${id}"><header class="sec__h"><h2>${title}</h2></header>${inner}</section>`;
// Settings, Data: the statistics row in each state of a rebuild. A rebuild never blocks typing, so only
// the button waits. Lines left out stay said under the row until the journal changes.
const DATA = [['idle', 'As usual'], ['goal-error', 'Goals, not a number in range'], ['goal-none', 'Goals, nothing to suggest yet'], ['rebuilding', 'Data, rebuilding'], ['rebuilt', 'Data, rebuilt'], ['rebuild-error', 'Data, rebuild failed'], ['damaged', 'Data, journal lines left out']];
const vd = variantsOf(DATA);
const REBUILD = '<button class="btn" type="button">Rebuild from the journal</button>';
const statsRow = (extra = '', button = REBUILD) => `<div class="setting"><div><p class="setting__t">Statistics</p><p class="setting__d">Worked out from your journal. Rebuilding reads the journal again and does not change it.</p>${extra}</div><div class="setting__c">${button}</div></div>`;
const STATS_ROW = [
  vd('idle goal-error goal-none', statsRow()),
  vd('rebuilding', statsRow('<p class="setting__d" role="status">Rebuilding. You can keep typing.</p>', '<button class="btn" type="button" disabled>Rebuild from the journal</button>')),
  vd('rebuilt', statsRow('<p class="setting__d" role="status">The statistics were rebuilt.</p>')),
  vd('rebuild-error', statsRow('<p class="field__error" role="alert">The statistics could not be rebuilt: the journal folder could not be read at C:\\Users\\me\\AppData\\Roaming\\Keymind\\journal: Access is denied.</p>')),
  vd('damaged', statsRow('<p class="setting__d">3 lines of the journal could not be read and were left out.</p>')),
].join('');
// Goals: minutes a day and sessions a week. A number is saved when the field is left, and only in range.
const goalMinutes = ({ value = 20, help = 'Suggest sets 25 minutes, the middle of your recent days.', off = false, error = false }, id) => `<div class="setting setting--dep" data-dep="s-gam"><div><label class="setting__t" for="${id}">Daily goal, minutes</label><p class="setting__d">${help}</p>${error ? `<p class="field__error" id="${id}-e" role="alert">Use a whole number from 1 to 600.</p>` : ''}</div><div class="setting__c"><input class="input input--num" id="${id}" type="number" inputmode="numeric" min="1" max="600" value="${value}"${error ? ` aria-invalid="true" aria-describedby="${id}-e"` : ''}><button type="button" class="btn btn--sm"${off ? ' disabled' : ''}>Suggest</button></div></div>`;
const GOALS_ROWS = [
  vd('idle rebuilding rebuilt rebuild-error damaged', goalMinutes({}, 's-goal-1')),
  vd('goal-error', goalMinutes({ value: 0, error: true }, 's-goal-2')),
  vd('goal-none', goalMinutes({ value: 15, help: 'Suggest needs three days of practice to go on.', off: true }, 's-goal-3')),
  setting('Weekly goal, sessions', 'Sessions of at least ten seconds of practice, Monday to Sunday.', '<input class="input input--num" id="s-week" type="number" inputmode="numeric" min="1" max="100" value="5">', { dep: 's-gam', labelFor: 's-week' }),
].join('');
const NAV = [['typing', 'Typing'], ['code', 'Code'], ['progress', 'Progress'], ['brain', 'Brain'], ['reminders', 'Reminders'], ['app', 'App'], ['layouts', 'Layouts'], ['sync', 'Sync'], ['integrations', 'Integrations'], ['data', 'Data']];

const settings = page({
  title: 'Keymind: settings',
  description: 'Every policy and feature, on by default and switchable.',
  gam: true,
  variants: DATA,
  note: 'The states change the goal rows under Progress and the Statistics row under Data.',
  body: shell('settings', `<div class="cv">${head({ figure: false, title: display('Settings'), body: 'Everything can be turned off. Two things start off: auto-closing brackets, and sync until you pick a target.' })}
<div class="set-layout">
  <nav class="set-nav" aria-label="Settings sections">${NAV.map(([id, label]) => `<a href="#${id}">${label}</a>`).join('')}</nav>
  <div class="set-body">
    ${group('typing', 'Typing', [
    setting('Backspace', 'When blocked, a correction does nothing in Adaptive. The other modes always allow it. The original error is always counted.', seg('Backspace', ['Allowed', 'Blocked in Adaptive'])),
    setting('On error', 'Keep typing, or wait for the right key.', seg('On error', ['Keep going', 'Stop until correct'])),
    setting('Letters', 'Adaptive starts with six common letters and opens the next one when all of them are learned. Any letter you already type well opens at once.', seg('Letters', ['By frequency', 'All at once'])),
    setting('Live figures', 'WPM, accuracy and elapsed time while you type. A time limit always shows, and the summary keeps every figure.', sw('s-figures')),
    setting('On-screen keyboard', 'The finger hint is part of the keyboard.', sel('s-kbd', 'On-screen keyboard', ['On, with finger hint', 'Only on error', 'Off']), { labelFor: 's-kbd' }),
    setting('Sounds', '', sw('s-sound')),
    setting('Sound set', '', sel('s-soundset', 'Sound set', ['Soft', 'Mechanical', 'Tick']), { dep: 's-sound', labelFor: 's-soundset' }),
  ].join(''))}
    ${group('code', 'Code', [
    setting('Indents', 'Automatic moves you past the indent after Enter.', seg('Indents', ['Automatic', 'Type them'])),
    setting('Indent with', 'For indents you type. One Tab is one level.', seg('Indent with', ['Spaces', 'Tabs'], 0, [0, 1])),
    setting('Auto-close brackets', 'Typing { also places }, and the cursor jumps over it. You get no practice on closing brackets then.', sw('s-brackets', false)),
    setting('Show special symbols', 'Line ends, indent dots and bolder symbols.', sw('s-symbols')),
  ].join(''))}
    ${group('progress', 'Progress', [
    setting('Gamification', 'Off is clean mode: no XP, levels, quests, events or achievements anywhere. Turned back on, it grants what you earned meanwhile.', sw('s-gam')),
    setting('Events', 'A theme for one week, with two tasks and double XP in one mode. Off hides the tab and the extra XP.', sw('s-events'), { dep: 's-gam' }),
    setting('Streaks', 'A day counts at five minutes of practice. Off hides the streak.', sw('s-streak'), { dep: 's-gam' }),
    setting('Streak freeze', 'A freeze saves a missed day. You earn one every 7 days and keep up to two.', sw('s-freeze'), { dep: 's-gam' }),
    `<div id="goals">${GOALS_ROWS}</div>`,
    setting('Reward animations', 'Rewards show at the bottom edge, never over the text. Off shows them without movement.', sw('s-reward'), { dep: 's-gam' }),
    setting('Tips', 'Each tip shows the data behind it.', sw('s-tips')),
  ].join(''))}
    ${group('brain', 'Brain', [
    setting('Who picks your sessions', 'ML starts after a cold start on the heuristic. Heuristic only keeps it that way.', seg('Who picks your sessions', ['ML with heuristic', 'Heuristic only'])),
    setting('A/B comparison', 'Sessions alternate between ML and the heuristic to measure which helps more.', sw('s-ab')),
  ].join(''))}
    ${group('reminders', 'Reminders', [
    setting('Reminders', 'A Windows notification. Works while the window is closed.', sw('s-rem')),
    setting('When', 'Smart picks a time from your real habits.', seg('When', ['Fixed time', 'Smart']), { dep: 's-rem' }),
    setting('Time', '', '<input class="input" id="s-time" type="time" value="12:00">', { dep: 's-rem', labelFor: 's-time' }),
    setting('Quiet hours', 'No reminders in this window.', sw('s-quiet') + '<input class="input" style="width:140px" type="time" value="22:00" aria-label="Quiet hours from"><span class="muted">to</span><input class="input" style="width:140px" type="time" value="08:00" aria-label="Quiet hours until">', { dep: 's-rem' }),
  ].join(''))}
    ${group('app', 'App', [
    setting('Start with Windows', '', sw('s-auto')),
    setting('Keep in the tray', 'Closing the window keeps Keymind running.', sw('s-tray')),
    setting('Theme', 'System follows the Windows setting, also while Keymind is open.', `<span class="seg" role="group" aria-label="Theme"><button type="button" data-set-theme="light">Light</button><button type="button" data-set-theme="dark">Dark</button><button type="button" data-set-theme="system">System</button></span>`),
    setting('Interface language', 'More languages come with their keyboard layouts.', `<select class="select" id="s-lang"><option selected>English</option><option disabled>Russian, planned</option><option disabled>Ukrainian, planned</option></select>`, { labelFor: 's-lang' }),
  ].join(''))}
    ${group('layouts', 'Layouts', [
    setting('Layout', 'Statistics use the physical key, so they carry over.', `<select class="select" id="s-layout"><option selected>English, QWERTY</option><option disabled>Russian, planned</option><option disabled>Ukrainian, planned</option></select>`, { labelFor: 's-layout' }),
  ].join(''))}
    ${group('sync', 'Sync', [
    setting('Sync journals', 'Off until you pick a target. Only journals sync, the database stays on this computer.', seg('Sync journals', ['Off', 'Folder', 'Git'], 1)),
    `<div class="setting setting--dep"><div><label class="setting__t" for="s-folder">Folder</label><p class="setting__d">Google Drive for desktop, OneDrive or Dropbox.</p></div><div class="setting__c"><input class="input" id="s-folder" value="G:\\My Drive\\keymind" aria-invalid="true" aria-describedby="s-folder-e"><p class="field__error" id="s-folder-e">This folder is not available. Is the drive mounted?</p></div></div>`,
    `<div class="setting setting--dep"><div><label class="setting__t" for="s-git">Git remote</label><p class="setting__d">A private repository. Used when the target is Git.</p></div><div class="setting__c"><input class="input" id="s-git" placeholder="git@example.com:me/journals.git" disabled></div></div>`,
  ].join(''))}
    ${group('integrations', 'Integrations', [
    setting('Lyrics from LRCLIB', 'Uses the network, and cached lyrics still work offline.', sw('s-lrclib')),
    setting('Windows media controls', 'Reads the current track from any player.', sw('s-media')),
    setting('YouTube through yt-dlp', 'Local video with .srt files works without it.', sw('s-yt')),
  ].join(''))}
    ${group('data', 'Data', [
    setting('Export everything', 'One ZIP with journals and settings.', '<button class="btn" type="button">Export ZIP</button>'),
    setting('Import', 'Merges journals from a ZIP. Nothing is overwritten.', '<button class="btn" type="button">Import ZIP</button>'),
    STATS_ROW,
    setting('Telemetry', 'None. Your data only leaves this computer through the sync you choose.', '<span class="muted" style="font-size:var(--text-sm)">No telemetry</span>'),
  ].join(''))}
  </div>
</div></div>`),
});

// ---- Tray and reminder
const tray = page({
  title: 'Keymind: tray and reminder',
  description: 'Content of the tray menu and the reminder notification, both drawn by Windows.',
  gam: true,
  body: shell('settings', `<div class="cv">${head({ figure: false, title: display('Tray and reminder'), body: 'Windows draws both. We design what they say.' })}
<div class="tray-grid">
  ${sec('Tray menu', `<ul class="nmenu" aria-label="Tray menu content">
      <li class="is-hover"><span>Start short session</span></li>
      <li><span>Open Keymind</span></li>
      <li class="sep"></li>
      <li class="is-disabled gam"><span>Today: 12 of 20 min</span></li>
      <li class="is-disabled gam"><span>Streak: 23 days, today counts</span></li>
      <li class="sep"></li>
      <li><span>Reminders</span><span class="chk">on</span></li>
      <li><span>Quiet until tomorrow</span></li>
      <li class="sep"></li>
      <li><span>Quit</span></li>
    </ul>
    <p class="muted" style="font-size:var(--text-xs);margin-top:var(--space-sm);max-width:44ch">A native menu in Tauri 2: text items, checks and separators, in the system look. The two status lines are read-only and update in the background.</p>`)}
  ${sec('Reminder', `<div class="stack">
      <div class="toast"><small>Keymind</small><b>Ten minutes on ea?</b><span>Your weak spot from yesterday. Click to start a short session.</span></div>
      <div class="toast"><small>Keymind, streak on</small><b>Day 23 is waiting</b><span>Five minutes keeps your streak. Click to start.</span></div>
      <div class="toast"><small>Keymind, clean mode</small><b>Time for practice</b><span>Click to start a short session.</span></div>
    </div>
    <p class="muted" style="font-size:var(--text-xs);margin-top:var(--space-sm);max-width:44ch">Title and body only: notification action buttons in the Tauri 2 plugin are mobile only.</p>`)}
  ${sec('When it cannot show', lines([
    line('Quiet hours', 'The reminder waits and is dropped if the day ends.'),
    line('Do not disturb', 'Windows holds it. Keymind does not retry.'),
    line('Goal already met', 'No reminder today.'),
  ]))}
</div></div>`),
});

export const progressPages = { achievements, quests, events, challenges, settings, tray };
