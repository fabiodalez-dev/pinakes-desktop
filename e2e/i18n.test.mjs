// Every sentence of the interface and of the library exists in every language, with its blanks.
import test from 'node:test';
import assert from 'node:assert/strict';
import { check, languages, read } from '../tools/translations.mjs';

for (const l of languages) test(`all sentences are in ${l}`, () => assert.deepEqual(check(JSON.parse(read(`ui/i18n/${l}.json`))), { missing: [], blanks: [], unused: [] }));

test('a language is everywhere, not only in its file', () => {
  const said = [...read('ui/js/lib.js').match(/LANGS = \[(.*)\];/)[1].matchAll(/\['(\w+)'/g)].map(m => m[1]);
  assert.deepEqual([...said].sort(), ['it', ...languages].sort(), 'the choices of the interface');
  assert.deepEqual([...read('core/src/words.rs').match(/LANGS: .*= \[(.*)\];/)[1].matchAll(/"(\w+)"/g)].map(m => m[1]), said, 'the list of the library');
  assert.deepEqual(Object.keys(JSON.parse(read('core/data/genres.json'))).sort(), [...said].sort(), 'the genres of a new library');
  for (const l of Object.values(JSON.parse(read('core/data/genres_more.json'))).flat()) assert.equal(l.length, said.length, l[0]);
  for (const l of said) if (l !== 'en') assert.match(read(`app/lang/${l}.strings`), /NSCameraUsageDescription.*\n.*NSLocalNetworkUsageDescription/, 'what the Mac asks in ' + l);
});

// the program is a tool, not somebody who talks: a text says what happens or what to do, never "I look for", "I keep"
test('no text speaks in the first person', () => {
  const said = /(?<![\p{L}’'])(ho|posso|riesco|trovo|cerco|tengo|metto|aggiungo|aggiorno|mostro|leggo|scrivo|userò|chiedo|scarico|copio|tolgo|lascio|prendo|faccio|controllo la|so quale|provo|riprovo|riprendo|registro solo|conosco|importo|completo i|interrogo|mando|imparo|ti dico|propongo|accetto|assegno io|stampo|salvo la|salvo il)(?![\p{L}])/iu;
  // what the person says: the buttons they press, the reminder they send
  const theirs = ['Ho capito', 'Ho finito', 'Ho finito con {p}', 'L’ho comprato', 'Non ce l’ho ancora: è un desiderio', 'Ciao {p}, ti ricordi di «{t}»? Te l’ho prestato il {d} e lo aspettavo per il {s}. Grazie!', 'Ciao {p}, ti ricordi di queste cose che ti ho prestato?'];
  assert.deepEqual(Object.keys(JSON.parse(read('ui/i18n/en.json'))).filter(k => said.test(k) && !theirs.includes(k)), []);
});
