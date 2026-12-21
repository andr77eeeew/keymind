// Paper & Airbrush, part 2: onboarding and every typing screen with a keyboard. Onboarding draws a
// live figure: amber on the theme and layout steps,
// teal on the result.
import { ROWS, codeStream, display, fingerOf, hand, head, keyboard, LEFT, page, paper, region, relief, RIGHT, runBar, textStream, tiles, typedStage, typingScreen, variantsOf } from './lib.mjs';

export function codeOf(ch) {
  for (const row of ROWS) for (const k of row) if (k.base === ch || k.shift === ch) return k.code;
  return 'Space';
}
const fingerFor = (ch) => fingerOf[codeOf(ch)];
const steps = (now) => `<ol class="steps" aria-label="Setup steps">${['Layout', 'Starting test', 'Your relief'].map((s, i) => `<li${i === now ? ' aria-current="step"' : ''}>${s}</li>`).join('')}</ol>`;
const obTop = (now) => `<header class="top"><span class="wordmark">Keymind</span>${steps(now)}</header>`;
const mapPin = (x, y, text) => `<span class="pin" style="left:calc(50% + ${(x - 7.5).toFixed(2)} * (var(--key) + var(--key-gap)));top:calc(50% + ${(y - 3.5).toFixed(2)} * (var(--key) + var(--key-gap)))">${text}</span>`;
export { mapPin };

// ---- First launch: the one step the app has until stage 3. It has one choice and one button.
// Each picture carries its own data-theme, so it stays true whatever the page is showing.
const THEME_STEP = [['choose', 'Choosing'], ['save-error', 'Choice could not be saved']];
const vth = variantsOf(THEME_STEP);
const themeLine = '<i class="c done">the qu</i><i class="c cur">i</i><i class="c">et path up</i>';
const themePic = (t) => `<i class="themepic" data-theme="${t}" aria-hidden="true"><i class="themepic__t">${themeLine}</i></i>`;
const themeSplit = `<i class="themepic themepic--split" aria-hidden="true"><i data-theme="light"><i class="themepic__t">${themeLine}</i></i><i data-theme="dark"><i class="themepic__t">${themeLine}</i></i></i>`;
const themeCard = (value, name, text, pic) => `<label><input type="radio" name="theme" value="${value}" data-theme-choice${value === 'system' ? ' checked' : ''}>${pic}<b>${name}</b><span>${text}</span></label>`;
const onboardingTheme = page({
  title: 'Keymind setup: theme',
  description: 'First launch: choose how Keymind looks. The choice applies at once, and System is already selected.',
  variants: THEME_STEP,
  note: 'The whole page repaints when a choice changes, as it does in the app. Continue goes to the first Home.',
  body: `<div class="ob">${paper({ paint: 'amber', x: 0.92, y: -30, size: 240, slot: true })}<header class="top"><span class="wordmark">Keymind</span></header>
<main class="ob__body ob__body--narrow">
  <form class="ob__form" action="home-now.html" method="get">
    <input type="hidden" name="data" value="empty">
    ${head({ title: display('How should Keymind look?'), body: 'You can change this at any time in Settings.' })}
    <fieldset class="pick pick--theme">
      <legend class="visually-hidden">Theme</legend>
      ${themeCard('light', 'Light', 'Dark text on a light page', themePic('light'))}
      ${themeCard('dark', 'Dark', 'Light text on a dark page', themePic('dark'))}
      ${themeCard('system', 'System', 'Like Windows, now <span data-scheme-now>light</span>', themeSplit)}
    </fieldset>
    ${vth('save-error', '<div class="state state--error" role="status"><p class="state__h">Your choice could not be saved</p><p>Keymind keeps it for now and asks again at the next launch.</p></div>')}
    <div class="ob__foot"><button type="submit" class="btn btn--primary btn--big">Continue</button></div>
  </form>
</main></div>`,
});

const onboardingLayout = page({
  title: 'Keymind setup: layout',
  description: 'First run: choose the keyboard layout.',
  body: `<div class="ob">${paper({ paint: 'amber', x: 0.92, y: -30, size: 240, slot: true })}${obTop(0)}
<main class="ob__body">
  ${head({ title: display('Which layout do you type on?'), body: 'Keymind stores the physical key with every press, so adding a layout later keeps your statistics.' })}
  <fieldset class="pick pick--rows">
    <legend class="visually-hidden">Keyboard layout</legend>
    <label><input type="radio" name="layout" checked><b>English, QWERTY</b><span>Available now</span></label>
    <label><input type="radio" name="layout" disabled><b>Russian</b><span>Planned</span></label>
    <label><input type="radio" name="layout" disabled><b>Ukrainian</b><span>Planned</span></label>
  </fieldset>
  <div class="ob__kbd">
    ${hand('l', LEFT, null, 'Each tint is one finger')}
    ${keyboard({ targets: [], cls: 'kbd--zones', next: null })}
    ${hand('r', RIGHT, null, 'F and J have a ridge')}
  </div>
  <div class="ob__foot">
    <span class="muted" style="font-size:var(--text-sm)">You can change this in Settings.</span>
    <a class="btn btn--primary btn--big" href="onboarding-test.html">Continue to the test</a>
  </div>
</main></div>`,
});

const testText = 'the little house stood at the end of the road and every morning the same two birds came back to sit on the fence';
const onboardingTest = page({
  title: 'Keymind setup: starting test',
  description: 'First run: a one-minute test to set a baseline.',
  typing: true,
  body: typingScreen({
    title: 'Starting test',
    left: '<span class="bar__mode">Starting test</span><span>About one minute</span>',
    stage: typedStage({ stream: textStream(testText, { cursor: 22, errs: { 11: 'y' }, targets: null }), source: 'Errors are fine, this only sets a baseline. <a class="link" href="onboarding-result.html">Skip the test</a>' }),
    next: testText[22],
    finger: fingerFor(testText[22]),
    targets: [],
    time: '00:41',
    wpm: 34,
    acc: '93%',
  }),
});

const onboardingResult = page({
  title: 'Keymind setup: your relief',
  description: 'First run: the starting skill relief and the figures of the test.',
  body: `<div class="ob">${paper({ paint: 'teal', x: 0.92, y: -30, size: 240, slot: true })}${obTop(2)}
<main class="ob__body">
  ${head({
    title: display('This is your starting relief'),
    body: 'The higher the ground under a key, the slower or less accurate you are on it.',
    extra: `<div class="cv-extra">${tiles([['34', 'WPM'], ['93%', 'Accuracy'], ['61%', 'Rhythm evenness']])}</div>`,
  })}
  <div class="map">
    ${relief({ seedValue: 11 })}
    ${keyboard({ targets: ['KeyE', 'KeyS', 'KeyP'], cls: 'kbd--map' })}
    ${mapPin(4, 1.5, '<b>E</b> 212 ms')}
    ${mapPin(10.5, 1.5, '<b>P</b> 205 ms')}
  </div>
  <div class="ob__foot">
    <a class="link" href="onboarding-test.html">Retake the test</a>
    <a class="btn btn--primary btn--big" href="typing-words.html">Start your first session</a>
  </div>
</main></div>`,
});

const wordsText = 'season lesson great pass each early class reach idea press please glass team across bread speak loss dress mean clear test heat miss learn stress year guess real lead cross';
const typingWords = page({
  title: 'Typing: adaptive words',
  description: 'The main typing screen in adaptive mode, focused on one weak key.',
  typing: true,
  body: typingScreen({
    title: 'Adaptive session',
    left: '<span class="bar__mode">Adaptive</span><span>Focus on <b class="gram">e</b></span>',
    stage: typedStage({ stream: textStream(wordsText, { cursor: 26, errs: { 16: 'w' }, fixed: [9], targets: null }), run: runBar(26 / wordsText.length, 'Progress through the words') }),
    targets: ['KeyE'],
    next: wordsText[26],
    finger: fingerFor(wordsText[26]),
  }),
});

const walden = 'I went to the woods because I wished to live deliberately, to front only the essential facts of life, and see if I could not learn what it had to teach, and not, when I came to die, discover that I had not lived.';
const typingText = page({
  title: 'Typing: text',
  description: 'The typing screen with a public-domain passage.',
  typing: true,
  body: typingScreen({
    title: 'Text session',
    left: '<span class="bar__mode">Text</span><span>Walden, passage 12 of 240</span>',
    stage: typedStage({ stream: textStream(walden, { cursor: 41, errs: { 33: 'k' }, targets: null }), run: runBar(0.19, 'Progress through the text'), source: 'Henry David Thoreau, Walden (1854). Public domain.' }),
    next: walden[41],
    finger: fingerFor(walden[41]),
    targets: [],
  }),
});

const rust = `/// Mean of the last \`window\` samples.
pub fn rolling_mean(samples: &[f64], window: usize) -> Vec<f64> {
    let mut out = Vec::with_capacity(samples.len());
    for (i, _) in samples.iter().enumerate() {
        let start = i.saturating_sub(window - 1);
        let slice = &samples[start..=i];
        out.push(slice.iter().sum::<f64>() / slice.len() as f64);
    }
    out
}`;
const codeCursor = 77;
// Code of the user's own, from a folder, and a snippet with tabs for the setting Type them, Tabs.
const ownCode = `export async function loadForecast(city: string): Promise<Forecast> {
  const url = new URL("/v1/forecast", BASE_URL);
  url.searchParams.set("city", city);
  const response = await fetch(url, { signal: AbortSignal.timeout(5000) });
  if (!response.ok) {
    throw new Error(\`Forecast failed: \${response.status}\`);
  }
  return parseForecast(await response.json());
}`;
const tabCode = `func Reverse(items []string) []string {
	out := make([]string, 0, len(items))
	for i := len(items) - 1; i >= 0; i-- {
		out = append(out, items[i])
	}
	return out
}`;
// A tab keeps the room of its indent and says what it is: a dot stands for a space (redesign notes, 6).
const withTabs = (html) => html.replaceAll('<span class="c ind">\t</span>', '<span class="c ind ind--tab" data-ch="&#9;">⇥</span>').replaceAll('<span class="c ind done">\t</span>', '<span class="c ind ind--tab done" data-ch="&#9;">⇥</span>').replaceAll('<span class="c ind cur">\t</span>', '<span class="c ind ind--tab cur" data-ch="&#9;">⇥</span>');
const LONG_FILE = 'src/features/subscriptions/components/billing-history-table/useBillingHistoryPagination.ts';
const CODE = [['builtin', 'Built-in snippet'], ['fresh', 'Before a symbol was typed'], ['own', 'Your own code'], ['long', 'Your own code, long names'], ['tabs', 'Indents typed with Tab']];
const vc = variantsOf(CODE);
// The bar cuts a long name; the whole of it stays in the tooltip.
const detail = (names, text) => vc(names, `<span title="${text}">${text}</span>`, true);
// Before the first presses after a symbol there is nothing to measure. The words stay, so the bar keeps
// its shape when the figure arrives.
const recovery = (ms, symbol) => `<span class="stat stat--live" title="Time lost in the four presses after a symbol, against the rest of this session"><b>${ms}</b> recovery after ${symbol}</span>`;
const NO_RECOVERY = recovery('—', 'symbols');
const codeStage = (code, cursor, errs, source = '') => typedStage({ stream: withTabs(codeStream(code, cursor, errs)), cls: 'window--code', lines: 10, source, run: runBar(cursor / code.length, 'Progress through the text') });
const fileLine = (path) => `<span class="source__file" title="${path}">${path}</span>. Your file, read from its folder.`;
const typingCode = page({
  title: 'Typing: code',
  description: 'The typing screen in code mode: a mono font, visible indents and line ends, how the indents are typed, and the live time lost after a symbol.',
  typing: true,
  variants: CODE,
  reloadVariants: true,
  note: 'The recovery figure is a sample. In the app it follows the slowest symbol of the session.',
  body: typingScreen({
    title: 'Code session',
    left: `<span class="bar__mode">Code</span><span class="bar__detail">${detail('builtin fresh', 'Rust, built-in snippet')}${detail('own', 'TypeScript, weather-station')}${detail('long', 'TypeScript, customer-billing-and-subscriptions-platform')}${detail('tabs', 'Go, built-in snippet')}</span>`,
    right: `${vc('builtin fresh', '<span class="bar__auto">Auto-indent, 4 spaces</span>', true)}${vc('own long', '<span class="bar__auto">Auto-indent, 2 spaces</span>', true)}${vc('tabs', '<span>Type indents, Tab</span>', true)}${vc('builtin own long', recovery('410 ms', '<span class="code-char">{</span>'), true)}${vc('fresh', NO_RECOVERY, true)}${vc('tabs', recovery('265 ms', '<span class="code-char">[</span>'), true)}`,
    stage: `${vc('builtin', codeStage(rust, codeCursor, { 58: ':' }))}${vc('fresh', codeStage(rust, 3, {}))}${vc('own', codeStage(ownCode, 93, { 80: 'o' }, fileLine('src/api/forecast.ts')))}${vc('long', codeStage(ownCode, 93, { 80: 'o' }, fileLine(LONG_FILE)))}${vc('tabs', codeStage(tabCode, 78, { 52: ';' }))}`,
    next: rust[codeCursor],
    finger: fingerFor(rust[codeCursor]),
    targets: ['BracketLeft', 'BracketRight', 'Semicolon'],
    end: 'summary-practice.html?variant=code-early',
  }),
});

// ---- Symbols: short pieces of code on running lines, with one symbol in focus. The pieces are in the
// code font, where a bracket, a quote and a backtick are easy to tell apart.
const PIECES = 'open(late) (near) ((side)) even(rate, kind) [north] (whole) list[(page)] keep() (story) next(line) <space> (order) {paper} main(watch) (((three))) turn[small] (early) hold() plan(green) (river)';
const SYMBOLS = [['count', 'By count'], ['fresh', 'Before a symbol was typed']];
const vy = variantsOf(SYMBOLS);
const FOCUS_SYMBOL = '<span>Focus on <b class="gram gram--code">(</b></span>';
const typingSymbols = page({
  title: 'Typing: symbols',
  description: 'The typing screen of the Symbols mode: the symbol in focus, pieces of code, and the live time lost after a symbol.',
  typing: true,
  variants: SYMBOLS,
  reloadVariants: true,
  body: typingScreen({
    title: 'Symbols session',
    left: `<span class="bar__mode">Symbols</span>${FOCUS_SYMBOL}`,
    right: `${vy('count', recovery('286 ms', '<span class="code-char">(</span>'), true)}${vy('fresh', NO_RECOVERY, true)}`,
    stage: `${vy('count', typedStage({ stream: textStream(PIECES, { cursor: 31, errs: { 11: '9' }, fixed: [24], targets: null }), cls: 'window--symbols', run: runBar(0.17, 'Progress through the text') }))}${vy('fresh', typedStage({ stream: textStream(PIECES, { cursor: 0, targets: null }), cls: 'window--symbols', run: runBar(0, 'Progress through the text') }))}`,
    next: PIECES[31],
    finger: fingerFor(PIECES[31]),
    targets: ['Digit9'],
    time: '00:21',
    wpm: 34,
    acc: '96%',
    end: 'summary-practice.html?variant=symbols',
  }),
});
// The timed session is the same screen with a clock, a page of its own because its bar differs.
const typingSymbolsTime = page({
  title: 'Typing: symbols by time',
  description: 'A timed Symbols session: the clock counts down and the line above the text shortens.',
  typing: true,
  note: 'The clock runs from your first key in this demo.',
  body: typingScreen({
    title: 'Timed symbols session',
    left: `<span class="bar__mode">Symbols</span>${FOCUS_SYMBOL}`,
    right: NO_RECOVERY,
    stage: typedStage({ stream: textStream(PIECES, { cursor: 0, targets: null }), cls: 'window--symbols', run: runBar(1, 'Time left', 'run--limit'), notice: 'The clock starts with your first key.', level: 'ready' }),
    next: PIECES[0],
    finger: fingerFor(PIECES[0]),
    targets: ['Digit9'],
    time: '01:00',
    limit: 60,
    wpm: '—',
    acc: '—',
    end: 'summary-practice.html?variant=symbols-early',
  }),
});

// ---- Challenges (ADR-0014): the title of the challenge takes the place of the mode, its rule stands
// under the text, where a whole sentence fits at every window size, and the figures are only those that do not give the rule away.
const COMMON = 'state with little people around their work place about small while another house great never always under world after again those every thing still between right should through water might number found point other three because different';
const CHALLENGES = [['no-errors', 'No errors'], ['sudden-death', 'Sudden death'], ['blind', 'Blind mode'], ['speed-ladder', 'Speed ladder']];
const vq = variantsOf(CHALLENGES);
const named = (id, title) => vq(id, `<span class="bar__mode">${title}</span><span class="tag">Challenge</span>`, true);
const live = (names, html) => vq(names, `<span class="stat stat--live">${html}</span>`, true);
const PASSAGE_SOURCE = 'Henry David Thoreau, Walden (1854). Public domain.';
const passageStage = (cursor, rule) => typedStage({ stream: textStream(walden, { cursor, targets: null }), run: runBar(cursor / walden.length, 'Progress through the text'), source: `<b>${rule}</b> ${PASSAGE_SOURCE}` });
const endless = (cursor, rule) => typedStage({ stream: textStream(COMMON, { cursor, targets: null }), run: runBar(0.03, 'Progress through the words'), source: `<b>${rule}</b>` });
const typingChallenge = page({
  title: 'Typing: challenges',
  description: 'The four challenges while typing: No errors, Sudden death, Blind mode with no figures and no marks on errors, and Speed ladder with its target.',
  typing: true,
  variants: CHALLENGES,
  reloadVariants: true,
  note: 'Try it: the first error ends No errors and Sudden death, and Blind mode marks nothing.',
  body: typingScreen({
    title: 'Challenge',
    left: `${named('no-errors', 'No errors')}${named('sudden-death', 'Sudden death')}${named('blind', 'Blind mode')}${named('speed-ladder', 'Speed ladder')}`,
    right: `<span class="stat stat--live"><b data-stat="time">00:48</b></span>${vq('speed-ladder', '<span class="stat">Target <b>35</b> WPM</span>', true)}${live('no-errors sudden-death speed-ladder', '<b data-stat="wpm">47</b> WPM')}${live('no-errors sudden-death speed-ladder', '<b data-stat="acc">100%</b> accuracy')}`,
    stats: false,
    stage: `${vq('no-errors', passageStage(187, 'Finish a passage without one mistake.'))}${vq('sudden-death', endless(114, 'The first error ends the run.'))}${vq('blind', passageStage(142, 'What you type stays hidden until the end.'))}${vq('speed-ladder', endless(114, 'The target speed climbs every 30 seconds.'))}`,
    targets: [],
    next: null,
    end: 'summary-practice.html?variant=challenge-aborted',
  }),
});

// ---- A ghost race (ADR-0014): the same text as before, and a thin mark under the character the past
// run had reached by now. It jumps from character to character, so nothing glides, and it waits at the
// start until the first press.
const withGhost = (html, at) => { let n = -1; return html.replace(/<span class="c( |")/g, (m, end) => { n += 1; return n === at ? `<span class="c ghost${end}` : m; }); };
const RACE = [['ahead', 'You are ahead'], ['behind', 'The ghost is ahead'], ['start', 'Before the first press']];
const vg = variantsOf(RACE);
const raceStage = (cursor, ghost) => typedStage({ stream: withGhost(textStream(COMMON, { cursor, errs: cursor > 20 ? { 16: 'p' } : {}, targets: null }), ghost), run: runBar(cursor / COMMON.length, 'Progress through the words') });
const typingRace = page({
  title: 'Typing: ghost race',
  description: 'A race against your own past run: the same text, with a thin mark under the character the ghost has reached.',
  typing: true,
  variants: RACE,
  reloadVariants: true,
  note: 'The ghost starts with your first key and runs at 58 WPM here.',
  body: typingScreen({
    title: 'Words session',
    left: '<span class="bar__mode">Words</span><span class="tag">Racing your ghost</span><span class="bar__detail">25 words, top 1,000</span>',
    stage: `<div class="race" data-ghost-wpm="58">${vg('ahead', raceStage(52, 44))}${vg('behind', raceStage(44, 53))}${vg('start', raceStage(0, 0))}</div>`,
    targets: [],
    next: null,
    time: '00:09',
    wpm: 61,
    acc: '98%',
    end: 'summary-practice.html?variant=race-aborted',
  }),
});

const trackBar = (done, total, pct) => {
  const g = [3, 2, 4, 3, 2, 5, 3, 4, 2, 3, 4, 3, 2, 4, 3, 2, 5, 3];
  return `<div class="track__bar" role="progressbar" aria-label="Track progress" aria-valuenow="${done}" aria-valuemin="0" aria-valuemax="${total}">${g.slice(0, total).map((v, i) => `<i style="--g:${v}${i === done ? `;--p:${pct}%` : ''}" class="${i < done ? 'd' : i === done ? 'n' : ''}"></i>`).join('')}</div>`;
};
const lyricNow = 'the city hums along the evening rain';
const typingMusic = page({
  title: 'Typing: music',
  description: 'The typing screen following synced song lines and the track position.',
  typing: true,
  data: true,
  note: 'The lines are written for this mockup, not from a real song.',
  body: typingScreen({
    title: 'Music session',
    left: '<span class="bar__mode">Music</span><span>Sample Track by Sample Artist</span>',
    stage: region({
      full: `<div class="lyrics">
        <p class="past">sample lyric, written for this mockup</p>
        <div class="window"><div class="stream">${textStream(lyricNow, { cursor: 13, errs: { 6: 'r' }, targets: null })}</div></div>
        <div class="linetime" title="Time left on this line"><i style="--v:.42"></i></div>
        <p>no real song is quoted on this screen</p>
      </div>
      <div class="track"><span>1:12</span>${trackBar(6, 18, 40)}<span>3:48</span></div>
      <p class="source">Each mark is one line. Lyrics from LRCLIB, kept only in the local cache.</p>`,
      loading: `<div class="sk" style="width:min(100%,62ch)"><i style="--w:60%"></i><i style="--w:92%;height:32px"></i><i style="--w:70%"></i></div><p class="source">Looking up lyrics on LRCLIB</p>`,
      empty: ['Nothing is playing', 'Start a track in any player and Keymind picks it up from Windows media controls.', '<a class="btn" href="typing-text.html">Type a text instead</a>'],
      error: ['Lyrics are not available offline', 'LRCLIB could not be reached and this track is not in the local cache.', '<a class="btn" href="typing-text.html">Type a text instead</a>'],
    }),
    next: lyricNow[13],
    finger: fingerFor(lyricNow[13]),
    targets: [],
  }),
});

const subtitle = 'This is a placeholder subtitle written for the mockup, and nothing here comes from a real film or a real channel.';
const cues = (now) => ['A short opening line', 'Another sample subtitle', 'This is a placeholder subtitle', 'Next cue, still a sample', 'A closing sample line'].map((t, i) => `<li class="${i < now ? 'is-past' : i === now ? 'is-now' : ''}"${i === now ? ' aria-current="true"' : ''}>${t}</li>`).join('');
const videoModes = (now) => `<span class="seg"><a href="typing-video-pause.html"${now === 'pause' ? ' aria-current="true"' : ''}>Pause until typed</a><a href="typing-video-continuous.html"${now === 'cont' ? ' aria-current="true"' : ''}>Continuous</a></span>`;
const player = (veil) => `<div class="player">
  ${paper({ shape: 'dunes', paint: 'blue', x: 0.5, y: 150, size: 420, still: true, cls: 'player__frame' })}
  <span class="player__label">Sample frame, not a real video</span>
  ${veil}
  <div class="player__controls"><span>0:41</span>${trackBar(2, 9, 70)}<span>4:05</span></div>
</div>`;
const videoScreen = (mode) => {
  const isPause = mode === 'pause';
  const cursor = isPause ? 28 : 42;
  return page({
    title: `Typing: video, ${isPause ? 'pause until typed' : 'continuous'}`,
    description: `The typing screen under a video player with subtitles, ${isPause ? 'paused until the line is typed' : 'playing without stopping'}.`,
    typing: true,
    data: true,
    note: 'No real video or subtitles are used.',
    body: typingScreen({
      title: 'Video session',
      left: '<span class="bar__mode">Video</span><span title="sample.mp4 with sample.srt">sample.mp4 with sample.srt</span>',
      right: videoModes(isPause ? 'pause' : 'cont'),
      appCls: 'app--video',
      figure: null,
      deckCls: 'deck--compact',
      stage: region({
        full: `<div class="vid">
          ${player(isPause ? '<div class="player__veil"><b>Waiting for you</b><span>Plays on when this line is typed</span></div>' : '')}
          <ol class="cues" aria-label="Subtitle lines">${cues(2)}</ol>
        </div>
        <div class="window window--sub"><div class="stream">${textStream(subtitle, isPause ? { cursor, errs: { 17: 'o' }, targets: null } : { cursor, errs: { 17: 'o' }, missed: [24, 25, 26, 27, 28, 29, 30, 31], targets: null })}</div></div>`,
        loading: '<div class="sk" style="width:min(100%,800px)"><i style="--w:100%;height:200px"></i><i style="--w:70%"></i></div><p class="source">Reading subtitles</p>',
        empty: ['No video yet', 'Pick a local file with an .srt beside it, or paste a YouTube link.', '<button class="btn" type="button">Choose a video</button>'],
        error: ['The video could not be loaded', 'yt-dlp could not reach the network. Local files still work.', '<button class="btn" type="button">Choose a local file</button>'],
      }),
      next: subtitle[cursor],
      finger: fingerFor(subtitle[cursor]),
      targets: [],
    }),
  });
};

export const typingPages = {
  'onboarding-theme': onboardingTheme,
  'onboarding-layout': onboardingLayout,
  'onboarding-test': onboardingTest,
  'onboarding-result': onboardingResult,
  'typing-words': typingWords,
  'typing-text': typingText,
  'typing-code': typingCode,
  'typing-symbols': typingSymbols,
  'typing-symbols-time': typingSymbolsTime,
  'typing-challenge': typingChallenge,
  'typing-race': typingRace,
  'typing-music': typingMusic,
  'typing-video-pause': videoScreen('pause'),
  'typing-video-continuous': videoScreen('cont'),
};
