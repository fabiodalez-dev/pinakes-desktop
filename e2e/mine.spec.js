// Tags and files kept with an item.
const fs = require('node:fs'), path = require('node:path');
const { test, expect } = require('./lib.js');
test.describe.configure({ mode: 'serial' });
const box = (p, l) => p.getByLabel(l, { exact: true });
let a, b;

test('a tag is put from the page of the item, and leads to its likes', async ({ app, lib }) => {
  a = (await lib.api('POST', '/books', { titolo: 'Primo' })).id; b = (await lib.api('POST', '/books', { titolo: 'Secondo' })).id;
  await app.open(`/libro/${a}`);
  await app.getByRole('button', { name: 'Metti un tag' }).click();
  await box(app.locator('dialog'), 'Un tag nuovo').fill('Da regalare');
  await app.keyboard.press('Enter');
  await app.toast('Salvato.');
  await app.locator('#tag').getByRole('link', { name: 'Da regalare' }).click();
  await expect(app.locator('main')).toContainText('Primo');
  await expect(app.locator('main')).not.toContainText('Secondo');
});
test('many at once: put and taken away', async ({ app, lib }) => {
  const pick = async () => { await app.open('/libri'); for (const n of ['Primo', 'Secondo']) await app.getByRole('checkbox', { name: 'Seleziona ' + n }).check({ force: true }); await app.getByRole('button', { name: 'Tag', exact: true }).click(); };
  const d = app.locator('dialog'), of = async id => (await lib.api('GET', `/books/${id}`)).tag.map(x => x.nome).sort();
  await pick();
  await d.getByLabel('Da regalare').check(); await box(d, 'Un tag nuovo').fill('Estate');
  await d.getByRole('button', { name: 'Salva' }).click();
  await expect.poll(() => of(b)).toEqual(['Da regalare', 'Estate']);
  await pick();
  await box(d, 'Che cosa faccio').selectOption('togli'); await d.getByLabel('Estate').check();
  await d.getByRole('button', { name: 'Salva' }).click();
  await expect.poll(() => of(a)).toEqual(['Da regalare']);
  expect(await of(b)).toEqual(['Da regalare']);
});
test('in the form they are written, and in their page they have a colour and become one', async ({ app, lib }) => {
  await app.open(`/libro/${b}/modifica`);
  await expect(box(app, 'I miei tag')).toHaveValue('Da regalare');
  await box(app, 'I miei tag').fill('Da regalare; Regali');
  await app.getByRole('button', { name: 'Salva', exact: true }).click();
  await expect(app.locator('#tag')).toContainText('Regali');
  await app.open('/archivio/tag');
  const row = n => app.locator('tbody tr', { has: app.getByRole('link', { name: n, exact: true }) });
  await expect(row('Da regalare')).toContainText('2');
  await row('Regali').getByRole('button', { name: /Modifica/ }).click();
  await box(app.locator('dialog'), 'Colore').selectOption({ label: 'Verde' });
  await app.locator('dialog').getByRole('button', { name: 'Salva' }).click();
  await expect(app.locator('tbody .tag.verde')).toHaveText('Regali');
  await row('Da regalare').getByRole('checkbox').check(); await row('Regali').getByRole('checkbox').check();
  await app.getByRole('button', { name: /Unisci/ }).first().click();
  await app.locator('dialog').getByRole('button').last().click();
  await expect.poll(async () => (await lib.api('GET', '/tags')).items.map(x => x.libri)).toEqual([2, 0]);
});
test('a file goes in, is saved as it was, changes name, and goes away', async ({ app, lib }) => {
  const f = path.join(lib.dir, 'scontrino.pdf'); fs.writeFileSync(f, '%PDF-1.4 prova');
  const g = path.join(lib.dir, 'vuoto.txt'); fs.writeFileSync(g, '');
  await app.open(`/libro/${a}`);
  await box(app.locator('#allegati'), 'Aggiungi un file').setInputFiles([f, g]);
  // the good one stays, the other says why it does not
  await expect(app.locator('#toasts')).toContainText('vuoto.txt: Il file è vuoto.');
  const l = app.locator('#allegati li');
  await expect(l).toHaveCount(1);
  await expect(l).toContainText('scontrino.pdf');
  expect(String(await app.save_(() => l.getByRole('button', { name: /Salva una copia/ }).click()))).toBe('%PDF-1.4 prova');
  await l.getByRole('button', { name: /Cambia nome/ }).click();
  await box(app.locator('dialog'), 'Nome').fill('Ricevuta');
  await app.keyboard.press('Enter');
  await expect(l).toContainText('Ricevuta.pdf');
  await app.open(`/scheda/${a}`);
  await expect(app.locator('main')).toContainText('Ricevuta.pdf');
  await app.open(`/libro/${a}`);
  await l.getByRole('button', { name: /Elimina/ }).click();
  await app.locator('dialog').getByRole('button', { name: 'Elimina' }).click();
  await expect(l).toHaveCount(0);
  await expect.poll(() => fs.readdirSync(path.join(lib.dir, 'copertine')).filter(n => n.endsWith('.dat'))).toEqual([]);
});
test('in the two reading areas too, tags lead somewhere', async ({ app }) => {
  await app.open(`/scheda/${a}`);
  await app.locator('main .chip', { has: app.locator('.tag') }).click();
  await expect(app.locator('main')).toContainText('Secondo');
});
