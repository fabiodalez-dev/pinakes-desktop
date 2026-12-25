const fs = require('node:fs'), path = require('node:path');
const { test, expect, sheet } = require('./lib.js');
/** A small library of Calibre in a folder of its own. */
const shelf = lib => {
  const at = path.join(lib.dir, 'Libri di Calibre'), put = (dir, n, from) => { fs.mkdirSync(path.join(at, dir), { recursive: true }); fs.copyFileSync(sheet(from), path.join(at, dir, n)); };
  if (fs.existsSync(at)) return at;
  put('Carlo Collodi/Pinocchio (1)', 'Pinocchio - Carlo Collodi.epub', 'pinocchio.epub');
  put('Carlo Collodi/Pinocchio (1)', 'Pinocchio - Carlo Collodi.pdf', 'dante.pdf');
  put('Italo Svevo/La coscienza di Zeno (2)', 'La coscienza di Zeno - Italo Svevo.m4b', 'zeno.m4b');
  fs.copyFileSync(sheet('calibre.db'), path.join(at, 'metadata.db'));
  return at;
};

test('a library of Calibre is looked at, then it comes in with its files', async ({ app, lib }) => {
  const at = shelf(lib), before = fs.readdirSync(at, { recursive: true }).sort();
  await app.open('/scambio');
  await app.getByRole('link', { name: 'Importa da Calibre' }).click();
  await app.getByLabel('Cartella della biblioteca di Calibre').fill(at);
  await app.getByRole('button', { name: 'Leggi la biblioteca' }).click();
  await expect(app.locator('.cifre')).toContainText('3nuovi');
  await expect(app.locator('#esito')).toContainText('DOCX (1)');
  await expect(app.locator('#esito')).toContainText('assenti dalla cartella: 1');
  await expect(app.getByRole('radio', { name: /Copia i file nella biblioteca/ })).toBeChecked();
  await app.getByRole('checkbox', { name: 'Regalato (Data)' }).uncheck();
  await app.getByRole('button', { name: 'Importa', exact: true }).click();
  await expect(app.locator('#esito')).toContainText('Nuovi: 3');
  await expect(app.locator('#esito')).toContainText('file aggiunti: 3');
  await app.locator('#esito summary').click();
  await expect(app.locator('#esito details')).toContainText('Furbo (EPUB)');
  await app.getByRole('link', { name: 'Vedi i libri' }).click();
  await app.getByRole('link', { name: 'Pinocchio' }).first().click();
  await expect(app.locator('main')).toContainText('Classici per ragazzi');
  await expect(app.locator('main')).toContainText('Allegro');
  await expect(app.locator('main')).not.toContainText('Regalato');
  await expect(app.locator('#digitali li')).toHaveCount(2);
  expect(fs.readdirSync(at, { recursive: true }).sort()).toEqual(before);
});

test('once more it adds nothing, and a folder without a library is said', async ({ app, lib }) => {
  await app.open('/aggiungi/calibre');
  const folder = app.getByLabel('Cartella della biblioteca di Calibre');
  await folder.fill(lib.dir);
  await folder.press('Enter');
  await expect(app.locator('#esito')).toContainText('non c’è una biblioteca di Calibre');
  await folder.fill(shelf(lib));
  await folder.press('Enter');
  await expect(app.locator('.cifre')).toContainText('0nuovi');
  await app.getByRole('radio', { name: /Lascia i file/ }).check();
  await app.getByRole('button', { name: 'Importa', exact: true }).click();
  await expect(app.locator('#esito')).toContainText('Nuovi: 0');
  await expect(app.locator('#esito')).toContainText('file aggiunti: 0');
});
