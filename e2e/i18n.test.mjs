// Every sentence of the interface and of the library exists in every language, with its blanks.
import { readdirSync, readFileSync } from 'node:fs';
import test from 'node:test';
import assert from 'node:assert/strict';

const root = new URL('..', import.meta.url).pathname, read = p => readFileSync(root + p, 'utf8');
const all = (re, s) => [...s.matchAll(re)].map(m => m[1].replace(/\\'/g, "'"));
const keys = new Set();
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
  all(/\.say\("([^"]+)"/g, s).forEach(k => keys.add(k));
  // messages are the capitalised sentences given to the two error makers, also through an if
  for (const m of s.matchAll(/(?:Error::new\(\d+,|\(\d{3},|\bbad\(|"avviso":)([^;]{0,400})/g)) all(/"([A-Z][^"\\]*[ ][^"\\]*)"/g, m[1]).filter(k => !/^(SELECT|INSERT|UPDATE|DELETE) /.test(k)).forEach(k => keys.add(k));
}
// the messages shown by the window itself, before the interface
all(/\bt\("([^"]*)"\)/g, read('app/src/main.rs')).forEach(k => keys.add(k));
const blanks = s => (s.match(/\{\w+\}/g) || []).sort().join();

for (const l of ['en', 'fr', 'de', 'da']) test(`all sentences are in ${l}`, () => {
  const w = JSON.parse(read(`ui/i18n/${l}.json`));
  assert.deepEqual([...keys].filter(k => !w[k]), [], 'missing');
  assert.deepEqual(Object.keys(w).filter(k => blanks(k) !== blanks(w[k])), [], 'blanks');
  assert.deepEqual(Object.keys(w).filter(k => !keys.has(k)), [], 'no longer used');
});

// the program is a tool, not somebody who talks: a text says what happens or what to do, never "I look for", "I keep"
test('no text speaks in the first person', () => {
  const said = /(?<![\p{L}’'])(ho|posso|riesco|trovo|cerco|tengo|metto|aggiungo|aggiorno|mostro|leggo|scrivo|userò|chiedo|scarico|copio|tolgo|lascio|prendo|faccio|controllo la|so quale|provo|riprovo|riprendo|registro solo|conosco|importo|completo i|interrogo|mando|imparo|ti dico|propongo|accetto|assegno io|stampo|salvo la|salvo il)(?![\p{L}])/iu;
  // what the person says: the buttons they press, the reminder they send
  const theirs = ['Ho capito', 'Ho finito', 'Ho finito con {p}', 'L’ho comprato', 'Non ce l’ho ancora: è un desiderio', 'Ciao {p}, ti ricordi di «{t}»? Te l’ho prestato il {d} e lo aspettavo per il {s}. Grazie!', 'Ciao {p}, ti ricordi di queste cose che ti ho prestato?'];
  assert.deepEqual(Object.keys(JSON.parse(read('ui/i18n/en.json'))).filter(k => said.test(k) && !theirs.includes(k)), []);
});
