// Generates design/paper/tokens.*, design/paper/screens/*.html. Run: node design/paper/_build/build.mjs
// Part 1 of the redesign restyled every Relief screen; part 2 gave each group of screens its own
// generator in this folder: typing, session, data, progress and settings.
import { writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { contrast, contrastPairs, themes, tokensCss, tokensJson } from './tokens.mjs';
import { typingPages } from './screens-typing.mjs';
import { dataPages } from './screens-data.mjs';
import { progressPages } from './screens-progress.mjs';
import { sessionPages } from './screens-session.mjs';
import { practicePages } from './screens-practice.mjs';
import { componentsPage, galleryPage } from './screens-system.mjs';
import { labPage } from './screens-lab.mjs';

const here = dirname(fileURLToPath(import.meta.url));
const paper = join(here, '..');
const screens = join(paper, 'screens');

writeFileSync(join(paper, 'tokens.css'), tokensCss());
writeFileSync(join(paper, 'tokens.json'), tokensJson());

const pages = { ...typingPages, ...dataPages, ...progressPages, ...sessionPages, ...practicePages, components: componentsPage, 'figure-lab': labPage, index: galleryPage };
for (const [name, html] of Object.entries(pages)) writeFileSync(join(screens, `${name}.html`), html);
console.log(`${Object.keys(pages).length} pages written`);

let failed = 0;
for (const [mode, t] of Object.entries(themes)) {
  for (const [a, b, min] of contrastPairs) {
    const ratio = contrast(t[a], t[b], t.paper);
    if (ratio < min) { failed += 1; console.log(`FAIL ${mode}: ${a} on ${b} = ${ratio.toFixed(2)} (needs ${min})`); }
  }
}
console.log(failed ? `${failed} contrast failures` : `contrast: ${contrastPairs.length * 2} pairs pass`);
process.exitCode = failed ? 1 : 0;
