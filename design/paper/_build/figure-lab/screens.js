// The screens and modes, their starting figures, and a small copy of each screen. The words are
// those of the app and the mockups. rows: [name, quiet line, figure or action].
const MODES = ['adaptive', 'words', 'texts', 'code', 'symbols', 'zen'];
const SCREENS = [
  { id: 'home', name: 'Home', start: ['sphere', 'amber'], label: 'Your next session works on', huge: 'e', head: 'your weakest key right now', body: 'It takes about 412 ms, and the bar is 343 ms.', action: 'Start session', side: 'Other sessions', rows: [['Code', 'A Rust snippet', 'Start'], ['Symbols', '25 pieces with brackets', 'Start'], ['Words', '25 words from the 1,000 most common', 'Start'], ['Texts', 'Walden, continues at 36%', 'Start']] },
  { id: 'adaptive', name: 'Adaptive', start: ['halo', 'lilac'], body: 'The brain picks the key and the words.', rows: [['Focus', 'The weakest open key', 'e'], ['Length', 'About 3 minutes', '3 min']] },
  { id: 'brain', name: 'Brain', start: ['halo', 'lilac'], label: 'In focus. Chosen by the heuristic', huge: 'e', head: 'the weakest open key', body: 'It takes about 412 ms, and the bar is 343 ms.', action: 'Start session', side: 'Recipe for the next session', rows: [['Words with e', 'The key in focus', '60%'], ['Review', 'st, n and ta are due', '10%'], ['Any open letters', '8 of 26 are open', '30%']] },
  { id: 'words', name: 'Words', start: ['ribbons', 'amber'], body: 'Common English words in random order.', rows: [['Length', 'By count', '25'], ['Word set', 'The most common English words', '1,000']] },
  { id: 'texts', name: 'Texts', start: ['fan', 'blue'], body: 'Books, your own words or your own files.', rows: [['Walden', 'Your file, read to 36%', '36%'], ['Passages', 'Public-domain books', '412']] },
  { id: 'code', name: 'Code', start: ['stripes', 'coral'], body: 'Snippets in six languages, or your own folders.', rows: [['Language', 'Built-in code', 'Rust'], ['Auto-indent', 'Enter also types the indent', 'On']] },
  { id: 'symbols', name: 'Symbols', start: ['petals', 'lilac'], body: 'Short pieces with the symbols you miss.', rows: [['Set', 'Brackets', '( ) [ ]'], ['Length', 'By count', '25']] },
  { id: 'zen', name: 'Zen', start: ['glow', 'amber'], body: 'Type anything. No setup and no figures.', rows: [] },
  { id: 'statistics', name: 'Statistics', start: ['dunes', 'blue'], label: 'Nov 4, your latest day', huge: '58', head: 'WPM at 97% accuracy', body: 'Rhythm evenness was 72%.', side: 'Records', rows: [['Fastest session', 'Oct 30, Words', '64'], ['Longest streak', 'Now', '23'], ['Most accurate', 'Oct 21, Texts', '99%'], ['Longest session', 'Nov 1, Zen', '41 min']] },
  { id: 'summaries', name: 'Summaries', start: ['rings', 'teal'], label: 'Session complete', huge: '58', head: 'WPM', body: 'Words, 25 words from the 1,000 most common.', action: 'Next session', side: 'This session', rows: [['Accuracy', 'Two errors, both fixed', '97.2%'], ['Rhythm evenness', 'Higher is steadier', '84%'], ['Time', 'From the first press', '00:27']] },
  { id: 'achievements', name: 'Achievements', start: ['petals', 'lilac'], label: 'Progress', huge: '14', head: 'of 42 achievements earned', side: 'Earned last', rows: [['Past self', 'Beat your ghost', 'Nov 4'], ['Still standing', '500 characters in Sudden death', 'Nov 3'], ['Two weeks running', 'Keep a 14-day streak', 'Oct 26']] },
  { id: 'quests', name: 'Quests', start: ['sphere', 'coral'], label: 'Streak', huge: '23', head: 'days, and today counts', side: 'Today', rows: [['Train your focus key once', '20 XP', 'Done'], ['Finish three sessions', '30 XP', '2 of 3'], ['Practice for an hour', 'This week, 80 XP', '38 min']] },
  { id: 'challenges', name: 'Challenges', start: ['stripes', 'coral'], label: 'Progress', display: 'Challenges', body: 'Special rules and races with your own past.', side: 'Choose a rule', rows: [['No errors', 'Finish a passage without one mistake', 'Start'], ['Sudden death', 'The first error ends the run', 'Start'], ['Blind mode', 'What you type stays hidden', 'Start'], ['Speed ladder', 'The target climbs every 30 seconds', 'Start']] },
  { id: 'settings', name: 'Settings', start: ['none', 'amber'], display: 'Settings', body: 'A screen of controls has nothing to illustrate.', side: 'Practice', rows: [['Live figures', 'Speed and accuracy while you type', 'On'], ['Stop on error', 'The text waits for the right key', 'Off'], ['Paper', 'Live, or one frame to save power', 'Live']] },
];
const SCREEN = Object.fromEntries(SCREENS.map((s) => [s.id, s]));
const FIGURE_NAMES = ['sphere', 'halo', 'petals', 'fan', 'rings', 'glow', 'ribbons', 'dunes', 'curtains', 'stripes', 'none'];
const FIGURE_LABEL = { none: 'Bare' };
const PAINT_NAMES = ['amber', 'blue', 'lilac', 'coral', 'teal'];
const title = (s) => FIGURE_LABEL[s] ?? s[0].toUpperCase() + s.slice(1);

const TYPING = {
  adaptive: ['Adaptive', 'Works on e', 'the green sleeve we keep here needs seven even seams before the week ends and the sheets were pressed'],
  words: ['Words', '25 words, top 1,000', 'state with little people around their work place about small while another house great never always under world after again'],
  texts: ['Texts', 'Walden, 36%', 'I went to the woods because I wished to live deliberately, to front only the essential facts of life, and see what it had to teach'],
  code: ['Code', 'Rust, built-in', 'fn median(mut list: Vec<u32>) -> Option<u32> { list.sort_unstable(); let middle = list.len() / 2; list.get(middle).copied() }'],
  symbols: ['Symbols', 'Brackets', 'list[0] call(a, b) { key: [1, 2] } (x + y) * z items[i][j] if (ok) { go() } map[key] = [] f(g(h(1))) <p>text</p> (a || b)'],
  zen: ['Zen', '', 'Type anything here. Nothing is counted, and nothing changes behind the text.'],
};

// The seven kinds of event of the plan. What each one says is in main.js.
const EVENT_KINDS = [['import', 'Import: a fan, sheet by sheet'], ['done', 'Import done: back with a ripple'], ['failed', 'Import failed: coral'], ['rebuild', 'Rebuild: rings spread'], ['error', 'Error: coral'], ['reward', 'Reward: a ripple from its row'], ['start', 'Start: a ripple from the button']];
const PARTS = [['keyboard', 'Sprayed keyboard instead of the contour map'], ['petals', 'Petals instead of rings for tiers'], ['messages', 'Rows under a rule instead of filled cards']];
const ICONS = [['key', 'Key', 'The current character of the typing screen: amber, with its ink mark.'], ['sphere', 'Sphere', 'The figure of Home on dark paper, with the bump of a home key.'], ['letter', 'Letter', 'A K in Piazzolla over lilac spray, as headings stand on the paper.']];
