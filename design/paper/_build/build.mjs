// Generates design/paper/tokens.*, design/paper/screens/*.html. Run: node design/paper/_build/build.mjs
// Part 1 of the redesign writes every Relief screen with the new stylesheet: the markup is shared, so
// each screen already wears the new look. Part 2 replaces the screens one group at a time with
// generators of their own in this folder.
import { writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { contrast, contrastPairs, themes, tokensCss, tokensJson } from './tokens.mjs';
import { typingPages } from '../../_build/screens-typing.mjs';
import { dataPages } from '../../_build/screens-data.mjs';
import { progressPages } from '../../_build/screens-progress.mjs';
import { sessionPages } from '../../_build/screens-session.mjs';
import { componentsPage, galleryPage } from './screens-system.mjs';

const here = dirname(fileURLToPath(import.meta.url));
const paper = join(here, '..');
const screens = join(paper, 'screens');

writeFileSync(join(paper, 'tokens.css'), tokensCss());
writeFileSync(join(paper, 'tokens.json'), tokensJson());

const pages = { ...typingPages, ...dataPages, ...progressPages, ...sessionPages, components: componentsPage, index: galleryPage };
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
