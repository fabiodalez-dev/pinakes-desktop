// The whole library as JSON, there and back; the printed catalogue; the folder of notes.
const { test, expect } = require('./lib.js');
const fs = require('node:fs'), path = require('node:path');

test.describe.configure({ mode: 'serial' });
const box = app => app.getByRole('dialog');
const give = (app, v) => app.locator('#imp input').setInputFiles({ name: 'biblioteca.json', mimeType: 'application/json', buffer: Buffer.from(typeof v === 'string' ? v : JSON.stringify(v)) });
const of = tabelle => ({ formato: 'pinakes-desktop', versione: 1, tabelle });
const choose = async (app, format, button = 'Esporta') => { await app.open('/scambio'); await app.getByRole('button', { name: button, exact: true }).click(); if (format) await box(app).getByLabel('Formato').selectOption(format); };
const done = app => box(app).getByRole('button', { name: 'Esporta' }).click();

test('a file that is not of this program changes nothing and says why', async ({ app, lib }) => {
  await app.open('/scambio');
  await give(app, '{"a": 1}');
  await expect(app.locator('#ant')).toContainText('Il file non è un’esportazione JSON di Pinakes Desktop.');
  await give(app, of({ libri: [{ titolo: '' }] }));
  await expect(app.locator('#ant')).toContainText('Il file contiene un dato che la biblioteca non accetta.');
  expect((await lib.api('GET', '/books')).items).toEqual([]);
});

test('an empty library takes everything from the file', async ({ app, lib }) => {
  await app.open('/scambio');
  await give(app, of({ autori: [{ id: 4, nome: 'Umberto Eco' }], libri: [{ id: 7, titolo: 'Il nome della rosa', prezzo: 12.5, value: 300 }, { id: 9, titolo: 'Baudolino' }], libri_autori: [{ libro_id: 7, autore_id: 4, ruolo: 'principale', ordine: 0 }], appunti: [{ libro_id: 7, quando: '2024-05-01', testo: 'Stat rosa pristina nomine', citazione: 1 }], strana: [] }));
  await expect(app.locator('#ant')).toContainText('La tua biblioteca è vuota');
  await expect(app.locator('#ant')).toContainText('Libri: 2');
  await expect(app.locator('#ant')).toContainText('Dati non riconosciuti, esclusi dall’importazione: strana');
  expect((await lib.api('GET', '/books')).items).toEqual([]);
  await app.locator('#ant').getByRole('button', { name: 'Importa' }).click();
  await expect(app.locator('#ant')).toContainText('Importazione finita.');
  await app.locator('#ant').getByRole('link', { name: 'Vedi i libri' }).click();
  await expect(app.locator('main')).toContainText('Il nome della rosa');
  await app.open('/libro/7');
  await expect(app.locator('main')).toContainText('Stat rosa pristina nomine');
});

test('the library goes out as JSON and comes back adding only what is missing', async ({ app, lib }) => {
  await choose(app, 'json');
  await expect(box(app).getByLabel('Includi i desideri')).toBeHidden();
  const file = JSON.parse(await app.save_(() => done(app)));
  expect(file.tabelle.libri.map(b => b.titolo).sort()).toEqual(['Baudolino', 'Il nome della rosa']);
  expect(file.immagini).toEqual({});
  file.tabelle.libri.push({ ...file.tabelle.libri[0], id: 50, titolo: 'Il pendolo di Foucault' });
  await app.open('/scambio');
  await give(app, file);
  await expect(app.locator('#ant')).toContainText('La biblioteca contiene già dei dati');
  await expect(app.locator('#ant')).toContainText('Libri già presenti, non modificati: 2.');
  await expect(app.locator('#ant')).toContainText('Libri: 1');
  await app.locator('#ant').getByRole('button', { name: 'Importa' }).click();
  await expect(app.locator('#ant')).toContainText('Importazione finita.');
  expect((await lib.api('GET', '/books')).items.map(b => b.titolo).sort()).toEqual(['Baudolino', 'Il nome della rosa', 'Il pendolo di Foucault']);
  await give(app, file);
  await expect(app.locator('#ant')).toContainText('Non c’è niente di nuovo.');
  await expect(app.locator('#ant').getByRole('button', { name: 'Importa' })).toBeDisabled();
});

test('the catalogue is printed, whole or only the chosen books', async ({ app }) => {
  await choose(app, null, 'Stampa il catalogo');
  await expect(box(app).getByLabel('Formato')).toHaveValue('pdf');
  await box(app).getByLabel('In ordine di').selectOption('genere');
  await box(app).getByLabel('Con le copertine').check();
  expect((await app.save_(() => done(app))).subarray(0, 5).toString()).toBe('%PDF-');
  await choose(app, 'inventario');
  await expect(box(app).getByLabel('Con le copertine')).toBeHidden();
  expect((await app.save_(() => done(app))).subarray(0, 5).toString()).toBe('%PDF-');
  // two books, with the keyboard
  await app.open('/libri');
  await app.getByRole('checkbox', { name: 'Seleziona Baudolino' }).press('Space');
  await app.locator('.scelti').getByRole('button', { name: 'Esporta' }).press('Enter');
  await expect(box(app).getByLabel('Formato').locator('option[value=json]')).toHaveCount(0);
  await box(app).getByLabel('Formato').selectOption('pagina');
  const page = (await app.save_(() => done(app))).toString();
  expect(page).toContain('Baudolino');
  expect(page).not.toContain('Il nome della rosa');
});

test('the folder of notes is written, and again without losing what was added', async ({ app, lib }) => {
  const dir = fs.mkdtempSync(path.join(path.dirname(lib.dir), 'pinakes-note-'));
  await choose(app, 'markdown');
  await box(app).getByLabel('Cartella').fill('/non/esiste');
  await done(app);
  await expect(box(app)).toContainText('Scegli una cartella che esiste');
  await box(app).getByLabel('Cartella').fill(dir);
  await done(app);
  await app.toast('File nuovi: 3, aggiornati: 0, già a posto: 0.');
  const rose = path.join(dir, 'Il nome della rosa - Umberto Eco.md');
  fs.appendFileSync(rose, '\nLa mia riga.\n');
  await lib.api('PUT', '/books/7', { titolo: 'La rosa' });
  // the folder is remembered
  await choose(app, 'markdown');
  await expect(box(app).getByLabel('Cartella')).toHaveValue(new RegExp(path.basename(dir) + '$'));
  await done(app);
  await app.toast('File nuovi: 0, aggiornati: 1, già a posto: 2.');
  const s = fs.readFileSync(rose, 'utf8');
  expect(s).toContain('# La rosa');
  expect(s).toContain('La mia riga.');
  fs.rmSync(dir, { recursive: true });
});
