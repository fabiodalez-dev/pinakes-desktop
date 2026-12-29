// Every sentence of the interface and of the library exists in every language, with its blanks.
import test from 'node:test';
import assert from 'node:assert/strict';
import { readdirSync } from 'node:fs';
import { check, languages, read } from '../tools/translations.mjs';

for (const l of languages) test(`all sentences are in ${l}`, () => assert.deepEqual(check(JSON.parse(read(`ui/i18n/${l}.json`)), l), { missing: [], blanks: [], unused: [] }));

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

// «3 giorni» is said in one way, «11 giorni» in another where a language tells them apart: only `plural` knows which
test('what is counted goes through plural', () => {
  // beside these the number is always the same
  const still = ['Avanti di {n} secondi', 'Indietro di {n} secondi', 'Vale per un solo dispositivo e per {n} minuti. Il telefono deve essere sulla stessa rete.', 'Stima basata su {n} pagine l’ora. Dopo mezz’ora di lettura registrata viene calcolata sul tuo ritmo.'];
  const said = readdirSync(new URL('../ui/js', import.meta.url)).flatMap(f => [...read('ui/js/' + f).matchAll(/\bt\('([^']*)'/g)].map(m => m[1]));
  assert.deepEqual([...new Set(said)].filter(k => /\{n\} (secondi|minuti|ore|giorni|settimane|mesi|anni|pagine|stelle)(?!\p{L})/u.test(k) && !still.includes(k)), []);
});

test('Arabic and Simplified Chinese keep the same genre tree and macOS resources', () => {
  const genres = JSON.parse(read('core/data/genres.json'));
  const files = JSON.parse(read('app/tauri.conf.json')).bundle.macOS.files;
  const ids = rows => rows.map(([id, , parent]) => [id, parent]);
  for (const [language, resource, script] of [['ar', 'ar', /\p{Script=Arabic}/u], ['zh', 'zh-Hans', /\p{Script=Han}/u]]) {
    assert.equal(files[`Resources/${resource}.lproj/InfoPlist.strings`], `lang/${language}.strings`);
    assert.deepEqual(ids(genres[language]), ids(genres.it));
    for (const [, name] of genres[language]) assert.match(name, script);
    const ui = JSON.parse(read(`ui/i18n/${language}.json`));
    for (const text of ['Consulta', 'Gestisci', 'Catalogo', 'Impostazioni', 'Scegli la lingua. I dati restano in questo computer.']) assert.match(ui[text], script);
  }
});

test('Dewey tables cover the same notation and use the selected script', () => {
  const dewey = l => JSON.parse(read(`core/data/dewey_${l}.json`));
  const codes = Object.keys(dewey('it')).sort();
  for (const l of languages) {
    const table = dewey(l);
    assert.deepEqual(Object.keys(table).sort(), codes, l);
    for (const [code, label] of Object.entries(table)) {
      assert.ok(label.trim(), `${l} ${code}${label}`);
      // Product names Windows, UNIX / Linux and macOS retain their spelling.
      if (['005.432', '005.434', '005.435'].includes(code)) continue;
      if (l === 'ar') assert.match(label, /\p{Script=Arabic}/u, code);
      if (l === 'zh') assert.match(label, /\p{Script=Han}/u, code);
    }
  }
});
