const fs = require('node:fs'), os = require('node:os'), path = require('node:path');
const { test, expect, sheet } = require('./lib.js');
let at;
test.beforeAll(() => { at = fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(), 'cartella-'))); fs.mkdirSync(path.join(at, 'Classici')); fs.copyFileSync(sheet('pinocchio.epub'), path.join(at, 'Classici/pinocchio.epub')); fs.copyFileSync(sheet('dante.pdf'), path.join(at, 'dante.pdf')); });
test.afterAll(() => fs.rmSync(at, { recursive: true, force: true }));

test('a folder is followed: what is new is proposed, and left where it is', async ({ app }) => {
  await app.open('/aggiungi/cartelle');
  await app.getByRole('button', { name: 'Segui una cartella' }).click();
  await app.locator('dialog').getByLabel('Cartella').fill(at);
  await app.keyboard.press('Enter');
  await expect(app.locator('#nuovi h2')).toHaveText('File nuovi: 2');
  await app.getByRole('checkbox', { name: 'Completa i dati mancanti dai cataloghi' }).uncheck();
  await app.getByRole('button', { name: /^Aggiungi: Le avventure di Pinocchio/ }).click();
  await expect(app.locator('#nuovi h2')).toHaveText('File nuovi: 1');
  await app.getByRole('button', { name: /^Ignora: / }).click();
  await expect(app.locator('#nuovi')).toBeHidden();
  await app.open('/aggiungi/cartelle');
  await expect(app.locator('main')).toContainText('File ignorati: 1.');
  await app.getByRole('button', { name: 'Proponili di nuovo' }).click();
  await expect(app.locator('#nuovi h2')).toHaveText('File nuovi: 1');
  await app.open('/libri');
  await app.getByRole('link', { name: 'Le avventure di Pinocchio' }).first().click();
  await expect(app.locator('#digitali')).toContainText(path.join('Classici', 'pinocchio.epub'));
  expect(fs.existsSync(path.join(at, 'Classici/pinocchio.epub'))).toBe(true);
});

test('a file moved is found again; one that is gone is said, and its book stays', async ({ app }) => {
  fs.renameSync(path.join(at, 'Classici/pinocchio.epub'), path.join(at, 'Pinocchio.epub'));
  await app.open('/aggiungi/cartelle');
  await app.getByRole('button', { name: 'Controlla adesso' }).click();
  await expect(app.locator('#toasts')).toContainText('File spostati e ricollegati: 1');
  fs.rmSync(path.join(at, 'Pinocchio.epub'));
  await app.open('/sistemare');
  await app.locator('.compito', { hasText: 'File collegati non trovati' }).getByRole('link', { name: 'Vedi quali' }).click();
  await expect(app.locator('#mancanti h2')).toHaveText('File non trovati: 1');
  await app.locator('#mancanti').getByRole('link', { name: 'Le avventure di Pinocchio' }).click();
  await expect(app.locator('#digitali')).toContainText('File non trovato');
  await app.open('/aggiungi/cartelle');
  await app.getByRole('button', { name: /^Non seguire più/ }).click();
  await app.locator('dialog').getByRole('button', { name: 'Non seguire più' }).click();
  await expect(app.locator('main')).toContainText('Nessuna cartella seguita');
});
