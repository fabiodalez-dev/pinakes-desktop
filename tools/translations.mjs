#!/usr/bin/env node
// What is missing in each translation of the interface; docs/TRANSLATING.md says how to use it.
//   node tools/translations.mjs            every language, and how many sentences it lacks
//   node tools/translations.mjs pt         the sentences Portuguese lacks, with the English beside
//   node tools/translations.mjs pt --fill  puts them in ui/i18n/pt.json, empty, and takes out the ones no longer used
import { existsSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

const root = fileURLToPath(new URL('..', import.meta.url));
export const read = p => readFileSync(root + p, 'utf8');
const all = (re, s) => [...s.matchAll(re)].map(m => m[1].replace(/\\'/g, "'"));
/** Every sentence written in the code. */
export const keys = new Set();
for (const f of readdirSync(root + 'ui/js')) {
  const s = read('ui/js/' + f);
  all(/\bt\('((?:[^'\\]|\\.)*)'/g, s).forEach(k => keys.add(k));
  for (const m of s.matchAll(/const (?:STATES|WORDS|MEDIA|MAKER|HOUSE|ROLES|FAM|KIND|SAID|WHY|WEAR|SERIES|LEVELS|ENTITY|AGENT|FORMATS|RELS|ROWS|GAPS|EVENT|SEEN|SURE) = \{(.*?)\};/gs)) all(/'([A-ZÈ][^']*)'/g, m[1]).forEach(k => keys.add(k));
  for (const m of s.matchAll(/fixed\(\[(.*?)\]/g)) all(/'([^']*)'/g, m[1]).forEach(k => keys.add(k));
  all(/\|\| '([A-Z]\w+)'/g, s).forEach(k => keys.add(k));
}
for (const f of readdirSync(root + 'core/src').filter(f => f.endsWith('.rs'))) {
  const s = read('core/src/' + f);
  // the words written in what is printed or exported
  all(/\.(?:say|file)\("([^"]+)"/g, s).forEach(k => keys.add(k));
  // messages are the capitalised sentences given to the two error makers, also through an if
  for (const m of s.matchAll(/(?:Error::new\(\d+,|\(\d{3},|\bbad\(|"avviso":)([^;]{0,400})/g)) all(/"([A-Z][^"\\]*[ ][^"\\]*)"/g, m[1]).filter(k => !/^(SELECT|INSERT|UPDATE|DELETE) /.test(k)).forEach(k => keys.add(k));
}
// the messages shown by the window itself, before the interface
all(/\bt\("([^"]*)"\)/g, read('app/src/main.rs')).forEach(k => keys.add(k));
export const blanks = s => (s.match(/\{\w+\}/g) || []).sort().join();

const file = l => `ui/i18n/${l}.json`;
export const languages = readdirSync(root + 'ui/i18n').map(f => f.replace('.json', '')).sort();
export const words = l => existsSync(root + file(l)) ? JSON.parse(read(file(l))) : {};
/** What a language lacks, what it has with the wrong blanks, and what nobody says any more. */
export const check = w => ({ missing: [...keys].filter(k => !w[k]).sort(), blanks: Object.keys(w).filter(k => w[k] && blanks(k) !== blanks(w[k])), unused: Object.keys(w).filter(k => !keys.has(k)) });

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const [l, fill] = process.argv.slice(2);
  if (!l) for (const l of languages) { const c = check(words(l)); console.log(`${l}  ${keys.size - c.missing.length} of ${keys.size}` + (c.missing.length ? `, ${c.missing.length} missing` : '') + (c.blanks.length ? `, ${c.blanks.length} with other blanks` : '') + (c.unused.length ? `, ${c.unused.length} no longer used` : '')); }
  else if (!/^[a-z]{2,3}$/.test(l) || l === 'it') { console.error('A language is its code of two or three letters: pt, nl, ar. Italian is the one in the code.'); process.exitCode = 2; }
  else {
    const w = words(l), en = words('en'), c = check(w);
    if (fill === '--fill') {
      const by = (a, b) => a < b ? -1 : 1;
      writeFileSync(root + file(l), '{\n' + [...keys].sort(by).map(k => `${JSON.stringify(k)}: ${JSON.stringify(w[k] ?? '')}`).join(',\n') + '\n}\n');
      console.log(`${file(l)}: ${c.missing.length} sentences to translate.`);
    } else for (const [title, list] of [['Missing', c.missing], ['With other blanks', c.blanks], ['No longer used', c.unused]]) if (list.length) console.log(`${title}: ${list.length}\n` + list.map(k => `  ${k}\n    ${en[k] ?? ''}`).join('\n'));
    process.exitCode = c.missing.length + c.blanks.length ? 1 : 0;
  }
}
