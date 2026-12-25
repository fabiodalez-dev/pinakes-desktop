const fs = require('node:fs'), path = require('node:path');
const { test, expect, sheet } = require('./lib.js');
const kept = lib => fs.readdirSync(path.join(lib.dir, 'digitali'));
const book = async (lib, b) => (await lib.api('POST', '/books', b)).id;
const add = (app, files) => app.locator('#digitali').getByLabel('Aggiungi un file').setInputFiles(files);

test('a paper book takes its files too, more than one at a time', async ({ app, lib }) => {
  const id = await book(lib, { titolo: 'Pinocchio', formato: 'Brossura' });
  const wrong = path.join(lib.dir, 'lista.epub'); fs.writeFileSync(wrong, 'questo non è un libro');
  await app.open(`/libro/${id}`);
  await add(app, [sheet('pinocchio.epub'), sheet('dante.pdf'), wrong]);
  await expect(app.locator('#toasts')).toContainText('lista.epub: ');
  const l = app.locator('#digitali li');
  await expect(l).toHaveCount(2);
  await expect(l.filter({ hasText: 'pinocchio.epub' })).toContainText('EPUB');
  expect(kept(lib).length).toBe(2);
  // what comes out is what went in
  const out = await app.save_(() => l.filter({ hasText: 'pinocchio.epub' }).getByRole('button', { name: /Salva una copia/ }).click());
  expect(out.equals(fs.readFileSync(sheet('pinocchio.epub')))).toBe(true);
  await l.filter({ hasText: 'pinocchio.epub' }).getByRole('button', { name: /Cambia nome/ }).click();
  await app.locator('dialog').getByLabel('Nome').fill('Edizione del 1883');
  await app.keyboard.press('Enter');
  await expect(app.locator('#digitali')).toContainText('Edizione del 1883.epub');
  await app.open(`/scheda/${id}`);
  await expect(app.locator('main')).toContainText('Edizione del 1883.epub');
  await expect(app.locator('main')).toContainText('Brossura');
});

test('a file taken off is gone from the item, after being told what that means', async ({ app, lib }) => {
  const id = await book(lib, { titolo: 'Commedia' });
  await app.open(`/libro/${id}`);
  await add(app, sheet('dante.pdf'));
  const l = app.locator('#digitali li');
  await expect(l).toHaveCount(1);
  await l.getByRole('button', { name: /Togli/ }).click();
  await expect(app.locator('dialog')).toContainText('Il file viene tolto dalla biblioteca');
  await app.locator('dialog').getByRole('button', { name: 'Togli' }).click();
  await expect(l).toHaveCount(0);
  await expect(app.locator('#digitali')).toContainText('Nessun file.');
});

test('a linked file that moved is said, and nothing breaks', async ({ app, lib }) => {
  const id = await book(lib, { titolo: 'Fuori' }), own = path.join(lib.dir, 'mio.pdf');
  fs.copyFileSync(sheet('dante.pdf'), own);
  await lib.api('POST', '/digital', { libro_id: id, percorso: own, collega: true });
  await app.open(`/libro/${id}`);
  const l = app.locator('#digitali li');
  await expect(l).toContainText(own);
  fs.renameSync(own, path.join(lib.dir, 'spostato.pdf'));
  await app.open(`/libro/${id}`);
  await expect(l).toContainText('File non trovato');
  await expect(l.getByRole('button', { name: /Salva una copia/ })).toHaveCount(0);
});

test('the backup says whether it holds the files, and does as it says', async ({ app, lib }) => {
  const id = await book(lib, { titolo: 'Salvato' });
  await app.open(`/libro/${id}`);
  await add(app, sheet('canne.fb2'));
  await expect(app.locator('#digitali li')).toHaveCount(1);
  await app.open('/scambio');
  const box = app.getByLabel(/Includi i file da leggere/);
  await expect(box).toBeChecked();
  const names = async () => { const z = (await app.save_(() => app.getByRole('button', { name: 'Salva una copia', exact: true }).click())).toString('latin1'); return kept(lib).filter(n => z.includes('digitali/' + n)).length; };
  // one taken off is on the disk still, for the older copies, and not in a new one
  expect(await names()).toBe((await lib.api('GET', '/digital')).file);
  await box.uncheck();
  await expect(box).not.toBeChecked();
  await expect.poll(async () => (await lib.api('GET', '/settings')).copia_digitali).toBe('no');
  expect(await names()).toBe(0);
});
