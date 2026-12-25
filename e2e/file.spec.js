const fs = require('node:fs'), os = require('node:os'), path = require('node:path');
const { test, expect, sheet } = require('./lib.js');

test('the title of the item is written into its file, and the original can come back', async ({ app }) => {
  await app.open('/aggiungi/file');
  await app.locator('input[type=file]').setInputFiles(sheet('pinocchio.epub'));
  await app.getByRole('checkbox', { name: 'Completa i dati mancanti dai cataloghi' }).uncheck();
  await app.getByRole('button', { name: /^Aggiungi: Le avventure/ }).click();
  await app.locator('#aggiunte a').click();
  await app.getByRole('link', { name: /^Dati e strumenti/ }).click();
  await expect(app.locator('#confronto')).toContainText('Il file e la scheda contengono gli stessi dati.');
  await app.getByRole('link', { name: 'Le avventure di Pinocchio' }).click();
  await app.getByRole('link', { name: 'Modifica', exact: true }).click();
  await app.getByLabel('Titolo', { exact: true }).fill('Pinocchio');
  await app.getByRole('button', { name: 'Salva', exact: true }).first().click();
  await app.getByRole('link', { name: /^Dati e strumenti/ }).click();
  const title = app.getByRole('group', { name: 'Titolo', exact: true });
  await expect(title).toContainText('Le avventure di Pinocchio');
  await app.getByRole('button', { name: 'Applica' }).click();
  await app.toast('Scegli almeno un dato.');
  await title.getByRole('radio', { name: /^Nella scheda/ }).check();
  await app.getByRole('button', { name: 'Applica' }).click();
  await expect(app.locator('#confronto')).toContainText('Il file e la scheda contengono gli stessi dati.');
  // who takes the file away finds the new title in it
  await expect(app.locator('#originale')).toBeVisible();
  await app.getByRole('button', { name: 'Ripristina l’originale' }).click();
  await app.locator('dialog').getByRole('button', { name: 'Ripristina' }).click();
  await expect(app.locator('#originale')).toHaveCount(0);
  await expect(title).toContainText('Le avventure di Pinocchio');
  // and the file may be the one that is right
  await app.getByRole('button', { name: 'Scegli tutti i dati del file' }).click();
  await app.getByRole('button', { name: 'Applica' }).click();
  await expect(app.locator('#confronto')).toContainText('Il file e la scheda contengono gli stessi dati.');
  await expect(app.locator('.testa p')).toContainText('Le avventure di Pinocchio');
  const got = app.waitForEvent('download');
  await app.getByRole('button', { name: 'Salva i dati della scheda in un file OPF' }).click();
  const to = path.join(fs.mkdtempSync(path.join(os.tmpdir(), 'opf-')), 'x.opf');
  await (await got).saveAs(to);
  expect(fs.readFileSync(to, 'utf8')).toContain('<dc:title>Le avventure di Pinocchio</dc:title>');
});
