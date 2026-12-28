const fs = require('node:fs'), path = require('node:path');
const { test, expect } = require('./lib.js');

/** An entry as a Kindle writes it. */
const entry = (title, meta, words) => `${title}\r\n- ${meta}\r\n\r\n${words}\r\n==========\r\n`;
const DUNE = 'Dune (Dune Chronicles Book 1) (Herbert, Frank)';
const clippings = (dir, entries) => { fs.mkdirSync(dir, { recursive: true }); const p = path.join(dir, 'My Clippings.txt'); fs.writeFileSync(p, '\ufeff' + entries.join('')); return p; };
const quotes = async lib => (await lib.api('GET', '/browse/quotes')).items.map(x => x.testo).sort();

test('the highlights of a Kindle are shown book by book, come into the diary and can be taken back', async ({ app, lib }) => {
  const dune = (await lib.api('POST', '/books', { titolo: 'Dune', autori: [{ nome: 'Frank Herbert' }] })).id;
  const file = clippings(path.join(lib.dir, 'da-kindle'), [
    entry(DUNE, 'Your Highlight on page 12 | Location 150-152 | Added on Monday, March 3, 2014 10:15:22 AM', 'Fear is the mind-killer.'),
    entry(DUNE, 'Your Note on page 12 | Location 152 | Added on Monday, March 3, 2014 10:16:00 AM', 'Da rileggere.'),
    entry(DUNE, 'La tua evidenziazione a pagina 40 | posizione 610-612 | Aggiunto in data lunedì 14 aprile 2025 21:03:11', 'I must not fear.'),
    entry(DUNE, 'Your Bookmark on page 90 | Location 1400 | Added on Tuesday, March 4, 2014 8:00:00 AM', ''),
    entry('Un libro che qui non c’è (Autrice, Ignota)', 'Your Highlight on Location 5-6 | Added on a day nobody can read', 'Una frase sola.'),
  ]);
  await app.open('/scambio');
  await expect(app.locator('#evidenziazioni h2')).toHaveText('Evidenziazioni da Kindle o Kobo');
  await app.getByRole('link', { name: 'Importa le evidenziazioni' }).click();
  await expect(app.locator('h1')).toHaveText('Evidenziazioni da Kindle o Kobo');
  await expect(app.getByRole('button', { name: /lettore collegato/ })).toHaveCount(0);
  await app.locator('#fonte input[type=file]').setInputFiles(file);
  // nothing is written before it is shown
  await expect(app.locator('.cifre')).toContainText('2libri');
  await expect(app.locator('.cifre')).toContainText('3evidenziazioni');
  await expect(app.locator('.cifre')).toContainText('1note');
  await expect(app.locator('.cifre')).toContainText('4da importare');
  await expect(app.locator('#esito')).toContainText('Date non riconosciute: 1.');
  await expect(app.locator('#esito')).toContainText('Segnalibri, non importati: 1.');
  expect(await quotes(lib)).toEqual([]);
  const known = app.locator('.evidenze li').filter({ hasText: 'Dune Chronicles' }), other = app.locator('.evidenze li').filter({ hasText: 'Un libro che qui non c’è' });
  await expect(known).toContainText('Stesso titolo e autore');
  await expect(known.getByLabel('Scheda', { exact: true })).toHaveValue(String(dune));
  await expect(known).toContainText('Evidenziazioni: 2 · Note: 1 · Da importare: 3');
  await expect(other).toContainText('Nessuna scheda trovata');
  await expect(other.getByLabel('Scheda', { exact: true })).toHaveValue('salta');
  await expect(other).toContainText('Senza data leggibile: 1');
  // the book the library does not have becomes a record, asked for with one button
  await app.getByRole('button', { name: 'Nuova scheda per i libri senza scheda: 1' }).click();
  await expect(other.getByLabel('Scheda', { exact: true })).toHaveValue('nuova');
  await app.getByRole('button', { name: 'Importa nel diario' }).click();
  await expect(app.locator('#esito')).toContainText('Citazioni e note aggiunte al diario: 4. Schede create: 1.');
  expect(await quotes(lib)).toEqual(['Fear is the mind-killer.', 'I must not fear.', 'Una frase sola.']);
  const made = (await lib.api('GET', '/books?q=' + encodeURIComponent('Un libro che qui'))).items;
  expect(made.map(b => b.titolo)).toEqual(['Un libro che qui non c’è']);
  // each one with its page, its day and its note
  const diary = (await lib.api('GET', `/books/${dune}/diary`)).appunti;
  expect(diary.map(n => [n.testo, n.pagina, n.quando, n.citazione]).sort()).toEqual([['Da rileggere.', '12', '2014-03-03', 0], ['Fear is the mind-killer.', '12', '2014-03-03', 1], ['I must not fear.', '40', '2025-04-14', 1]]);
  // the notice offers to take it all back, and so does the page
  await expect(app.locator('#toasts')).toContainText('Citazioni e note aggiunte al diario: 4.');
  await expect(app.locator('#toasts').getByRole('button', { name: 'Annulla', exact: true })).toBeVisible();
  await app.getByRole('link', { name: 'Vedi le citazioni' }).click();
  await expect(app.locator('.taccuino blockquote')).toHaveCount(3);
  // the same file again brings nothing
  await app.getByRole('link', { name: 'Importa le evidenziazioni da Kindle o Kobo' }).click();
  await app.locator('#fonte input[type=file]').setInputFiles(file);
  await expect(app.locator('#esito')).toContainText('Non c’è niente di nuovo');
  expect((await quotes(lib)).length).toBe(3);
  // and what was sent for nothing does not stay beside the library
  await expect.poll(() => fs.readdirSync(path.join(lib.dir, 'digitali')).filter(n => n.startsWith('arrivo-'))).toEqual([]);
});

test('an import is taken back whole: the highlights and the records it made', async ({ app, lib }) => {
  const before = await quotes(lib), books = (await lib.api('GET', '/books')).total;
  const file = clippings(path.join(lib.dir, 'da-annullare'), [
    entry('Il barone rampante (Calvino, Italo)', 'La tua evidenziazione a pagina 7 | posizione 80-81 | Aggiunto in data martedì 2 gennaio 2024 08:10:00', 'Cosimo salì sull’elce.'),
    entry('Il barone rampante (Calvino, Italo)', 'La tua evidenziazione a pagina 9 | posizione 95-96 | Aggiunto in data martedì 2 gennaio 2024 08:20:00', 'E non scese più.'),
  ]);
  await app.open('/aggiungi/evidenziazioni');
  await app.locator('#fonte input[type=file]').setInputFiles(file);
  const row = app.locator('.evidenze li').filter({ hasText: 'Il barone rampante' });
  await expect(app.getByRole('button', { name: 'Importa nel diario' })).toBeDisabled();
  await row.getByLabel('Scheda', { exact: true }).selectOption('nuova');
  await app.getByRole('button', { name: 'Importa nel diario' }).click();
  await expect(app.locator('#esito')).toContainText('Citazioni e note aggiunte al diario: 2. Schede create: 1.');
  expect((await quotes(lib)).length).toBe(before.length + 2);
  await app.getByRole('button', { name: 'Annulla l’importazione' }).click();
  await expect(app.locator('#esito')).toContainText('Importazione annullata. Voci tolte dal diario: 2.');
  expect(await quotes(lib)).toEqual(before);
  expect((await lib.api('GET', '/books')).total).toBe(books);
});

test('the notice of an import takes it back too', async ({ app, lib }) => {
  const before = await quotes(lib);
  const file = clippings(path.join(lib.dir, 'da-avviso'), [entry('Lessico famigliare (Ginzburg, Natalia)', 'La tua evidenziazione a pagina 3 | posizione 20-21 | Aggiunto in data sabato 6 gennaio 2024 10:00:00', 'Noi siamo cinque fratelli.')]);
  await app.open('/aggiungi/evidenziazioni');
  await app.locator('#fonte input[type=file]').setInputFiles(file);
  await app.getByRole('button', { name: 'Nuova scheda per i libri senza scheda: 1' }).click();
  await app.getByRole('button', { name: 'Importa nel diario' }).click();
  await app.locator('#toasts').getByRole('button', { name: 'Annulla', exact: true }).click();
  await expect(app.locator('#esito')).toContainText('Importazione annullata. Voci tolte dal diario: 1.');
  expect(await quotes(lib)).toEqual(before);
});

test('a reader on the cable is read where it is, and a book is matched by hand', async ({ app, lib }) => {
  const emma = (await lib.api('POST', '/books', { titolo: 'Emma', autori: [{ nome: 'Jane Austen' }] })).id;
  await lib.api('POST', '/books', { titolo: 'Emma', sottotitolo: 'Edizione annotata', autori: [{ nome: 'Jane Austen' }] });
  const disk = path.join(lib.dir, 'dischi', 'Kindle');
  fs.mkdirSync(path.join(disk, 'system'), { recursive: true });
  clippings(path.join(disk, 'documents'), [entry('Emma (Austen, Jane)', 'Your Highlight on page 3 | Location 30-31 | Added on Friday, May 5, 2023 7:00:00 PM', 'Handsome, clever, and rich.')]);
  await app.open('/aggiungi/evidenziazioni');
  await app.getByRole('button', { name: /Leggi le evidenziazioni dal lettore collegato/ }).click();
  const row = app.locator('.evidenze li').filter({ hasText: 'Handsome, clever, and rich.' });
  // two records fit: none is chosen for the person
  await expect(row).toContainText('Più schede possibili');
  await expect(row.getByLabel('Scheda', { exact: true })).toHaveValue('salta');
  await expect(row.getByLabel('Scheda', { exact: true }).locator('option')).toHaveCount(4);
  await expect(app.getByRole('button', { name: 'Importa nel diario' })).toBeDisabled();
  await row.getByLabel('Scheda', { exact: true }).selectOption(String(emma));
  await app.getByRole('button', { name: 'Importa nel diario' }).click();
  await expect(app.locator('#esito')).toContainText('Citazioni e note aggiunte al diario: 1.');
  expect((await lib.api('GET', `/books/${emma}/diary`)).appunti.map(n => n.testo)).toEqual(['Handsome, clever, and rich.']);
  // another record is looked for by its title
  const moby = (await lib.api('POST', '/books', { titolo: 'Moby Dick' })).id;
  clippings(path.join(disk, 'documents'), [entry('The Whale (Melville, Herman)', 'Your Highlight on page 1 | Location 1-2 | Added on Friday, May 5, 2023 7:00:00 PM', 'Call me Ishmael.')]);
  await app.open('/aggiungi/evidenziazioni');
  await app.getByRole('button', { name: /Leggi le evidenziazioni dal lettore collegato/ }).click();
  const whale = app.locator('.evidenze li').filter({ hasText: 'The Whale' });
  await whale.getByRole('combobox', { name: /Cerca un’altra scheda/ }).fill('Moby');
  await whale.getByRole('option', { name: /Moby Dick/ }).click();
  await expect(whale.getByLabel('Scheda', { exact: true })).toHaveValue(String(moby));
  await app.getByRole('button', { name: 'Importa nel diario' }).click();
  await expect(app.locator('#esito')).toContainText('Citazioni e note aggiunte al diario: 1.');
  expect((await lib.api('GET', `/books/${moby}/diary`)).appunti.map(n => n.testo)).toEqual(['Call me Ishmael.']);
  expect(fs.readdirSync(path.join(disk, 'documents'))).toEqual(['My Clippings.txt']);
});

test('a file that is not of a reader is refused, and another one can be chosen', async ({ app, lib }) => {
  const p = path.join(lib.dir, 'lista.txt');
  fs.writeFileSync(p, 'pane\nlatte\n');
  await app.open('/aggiungi/evidenziazioni');
  await app.locator('#fonte input[type=file]').setInputFiles(p);
  await expect(app.locator('#esito .avviso.male')).toContainText('Nel file non ci sono evidenziazioni');
  await expect(app.locator('#fonte')).toBeVisible();
  expect(fs.readdirSync(path.join(lib.dir, 'digitali')).filter(n => n.startsWith('arrivo-'))).toEqual([]);
});
