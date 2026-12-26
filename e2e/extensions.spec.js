// Extensions: installed from a file, with nothing allowed until it is ticked.
const { test, expect } = require('./lib.js');
const fs = require('node:fs'), path = require('node:path');

const model = n => fs.readFileSync(path.join(__dirname, '../docs/extensions', n + '.json'), 'utf8');
const give = (app, text) => app.locator('#nuova input').setInputFiles({ name: 'estensione.json', mimeType: 'application/json', buffer: Buffer.from(text) });
const box = app => app.getByRole('dialog');
const page = app => app.evaluate(() => getComputedStyle(document.documentElement).getPropertyValue('--page').trim());

test('a file that is not an extension is refused, and says where', async ({ app }) => {
  await app.open('/estensioni');
  await expect(app.getByRole('heading', { name: 'Nessuna estensione' })).toBeVisible();
  await give(app, model('bibtex').replace('"estensione": "bib"', '"estensione": "exe"'));
  await app.toast('Il file non è un’estensione valida. Punto del file: parti[0].estensione');
  await expect(box(app)).toHaveCount(0);
});

test('a theme changes the colours only when it is allowed', async ({ app, lib }) => {
  await app.emulateMedia({ colorScheme: 'light' });
  await app.open('/estensioni');
  await give(app, model('sepia'));
  await expect(box(app).getByRole('checkbox')).not.toBeChecked();
  await box(app).getByRole('button', { name: 'Installa' }).click();
  await app.toast('Estensione installata.');
  expect(await page(app)).toBe('#fff');
  await app.locator('[data-id=sepia]').getByRole('checkbox').check();
  await expect.poll(() => page(app)).toBe('#fbf6ec');
  // it is there from the first moment of the next opening, and at night
  await app.reload();
  await expect.poll(() => page(app)).toBe('#fbf6ec');
  await app.emulateMedia({ colorScheme: 'dark' });
  await expect.poll(() => page(app)).toBe('#1b1611');
  // an accent of one's own is made readable on the grounds of the theme, and the box of the looks does not lose it
  await app.open('/impostazioni');
  await app.getByLabel('Colore di accento').selectOption('#1f5fc4');
  await expect.poll(async () => (await lib.api('GET', '/settings')).accento).toBe('#1f5fc4');
  expect(await page(app)).toBe('#1b1611');
  await app.open('/estensioni');
  await app.locator('[data-id=sepia]').getByRole('button', { name: 'Elimina' }).click();
  await box(app).getByRole('button', { name: 'Elimina' }).click();
  await expect.poll(() => page(app)).toBe('#17141a');
});

test('a way out and a way in appear where files are chosen', async ({ app, lib }) => {
  await lib.api('POST', '/books', { titolo: 'Emma', autori: [{ nome: 'Jane Austen' }] });
  for (const [n, may] of [['bibtex', ['BibTeX']], ['catalogue', ['Importazione']]]) {
    await app.open('/estensioni');
    await give(app, model(n));
    for (const m of may) await box(app).getByLabel(new RegExp(m)).check();
    await box(app).getByRole('button', { name: 'Installa' }).click();
    await expect(app.locator(`[data-id=${n === 'bibtex' ? n : 'my-catalogue'}]`)).toBeVisible();
  }
  await app.open('/scambio');
  await app.getByRole('button', { name: 'Esporta', exact: true }).click();
  await box(app).getByLabel('Formato').selectOption({ label: 'BibTeX (.bib)' });
  expect((await app.save_(() => box(app).getByRole('button', { name: 'Esporta' }).click())).toString()).toContain('title = {Emma}');
  await app.getByLabel('Come leggere il file').selectOption({ label: 'List of my old program' });
  await app.locator('#imp input').setInputFiles({ name: 'vecchio.csv', mimeType: 'text/csv', buffer: Buffer.from('Book;Written by;Finished\nDune;Frank Herbert;Y\n') });
  await expect(app.locator('#ant')).toContainText('Frank Herbert');
  await app.locator('#ant').getByRole('button', { name: 'Importa', exact: true }).click();
  await expect(app.locator('#ant')).toContainText('Importazione finita.');
  expect((await lib.api('GET', '/books?q=Dune')).items[0].stato_lettura).toBe('letto');
  await lib.api('DELETE', '/extensions/my-catalogue');
});

test('a catalogue asks for the machine and for the covers one at a time', async ({ app, lib }) => {
  await app.open('/estensioni');
  await give(app, model('catalogue'));
  await expect(box(app)).toContainText('Inviare a catalogue.example.org il codice dei libri cercati.');
  await expect(box(app)).toContainText('Scaricare le copertine da catalogue.example.org, images.example.org.');
  await box(app).getByLabel(/Catalogo/).check();
  await box(app).getByRole('button', { name: 'Installa' }).click();
  const card = app.locator('[data-id=my-catalogue]');
  await card.getByLabel('Chiave di My catalogue').fill('segreta');
  await card.getByRole('button', { name: 'Salva e prova' }).click();
  await expect(card.getByRole('status')).toHaveText('Il catalogo risponde, ma non ha questo codice.');
  const e = (await lib.api('GET', '/extensions')).items.find(x => x.id === 'my-catalogue');
  expect(e.permessi.map(p => p.dato)).toEqual([true, false, false]);
  expect(e.permessi[0].chiave_data).toBe(true);
});

test('a language from a file is chosen like the others, and what it lacks is in English', async ({ app, lib }) => {
  await app.open('/estensioni');
  await give(app, JSON.stringify({ formato: 'pinakes-estensione', versione: 1, id: 'arabo', nome: 'العربية', parti: [{ tipo: 'lingua', nome: 'العربية', codice: 'ar', frasi: { Impostazioni: 'الإعدادات' } }] }));
  await box(app).getByRole('checkbox').check();
  await box(app).getByRole('button', { name: 'Installa' }).click();
  await app.toast('Estensione installata.');
  await app.open('/impostazioni');
  await app.getByLabel('Lingua dell’interfaccia').selectOption('ar');
  await app.locator('main form').getByRole('button', { name: 'Salva', exact: true }).click();
  await expect(app.getByRole('heading', { name: 'الإعدادات', level: 1 })).toBeVisible();
  await expect(app.getByRole('heading', { name: 'Extensions' })).toBeVisible();
  expect(await app.evaluate(() => [document.documentElement.lang, document.documentElement.dir])).toEqual(['ar', 'rtl']);
  await lib.api('DELETE', '/extensions/arabo');
  await app.reload();
  await expect(app.getByRole('heading', { name: 'Settings', level: 1 })).toBeVisible();
});
