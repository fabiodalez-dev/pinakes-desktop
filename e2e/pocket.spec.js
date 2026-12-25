// The list kept on the phone: saved, opened as a file without any network, written in, and brought back home.
const { test, expect } = require('./lib.js');
const AxeBuilder = require('@axe-core/playwright').default;
const fs = require('node:fs'), path = require('node:path'), { pathToFileURL } = require('node:url');
test.describe.configure({ mode: 'serial' });
let file, at;

test.beforeAll(async ({ lib }, info) => {
  at = 8800 + info.parallelIndex; file = path.join(lib.dir, 'in tasca.html');
  await lib.api('PUT', '/net', { porta: at, accesa: true });
  await lib.api('POST', '/books', { titolo: 'Perché no', autori: [{ nome: 'Jane Austen' }], isbn13: '9788806219352' });
  await lib.api('POST', '/books', { titolo: 'Il pendolo', is_desiderata: 1 });
});
test.afterAll(async ({ lib }) => { await lib.api('PUT', '/net', { accesa: false }); });

test('away from home the file says what is there, and keeps what is found', async ({ app, browser }) => {
  await app.open('/desideri');
  await app.getByRole('link', { name: 'In tasca' }).click();
  fs.writeFileSync(file, await app.save_(() => app.getByRole('button', { name: 'Salva il file' }).click()));
  const c = await browser.newContext({ viewport: { width: 390, height: 844 }, locale: 'it-IT' }), p = await c.newPage(), out = [];
  p.on('request', r => r.url().startsWith('file:') || out.push(r.url()));
  await p.goto(pathToFileURL(file).href);
  const box = p.getByRole('searchbox'), list = p.locator('#tutti li:visible');
  await expect(list).toHaveCount(2);
  await box.fill('perche austen');
  await expect(list).toHaveCount(1);
  await expect(list).toContainText('Perché no');
  await box.fill('978-88-06-21935-2');
  await expect(list).toHaveCount(1);
  await box.fill('Emma');
  await expect(p.getByRole('status')).toContainText('non è in questa copia');
  await p.getByRole('button', { name: 'Aggiungi «Emma» all’elenco' }).click();
  await list.filter({ hasText: 'Il pendolo' }).getByRole('button', { name: 'Comprato' }).click();
  await expect(p.locator('#trovati li')).toHaveCount(2);
  expect((await new AxeBuilder({ page: p }).analyze()).violations.map(v => v.id)).toEqual([]);
  expect(await p.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
  await p.reload();
  await expect(p.locator('#trovati li')).toHaveCount(2);
  expect(out).toEqual([]);
  const to = await p.getByRole('link', { name: 'Apri la biblioteca con questo elenco' }).getAttribute('href');
  expect(to).toContain(`:${at}/#/catalogo/tasca?d=`);
  await c.close();
  // at home, on the computer
  await app.open(to.split('#')[1]);
  const back = app.locator('#arrivi');
  await expect(back).toContainText('Entra nei desideri.');
  await expect(back).toContainText('Era un desiderio: passa nella collezione.');
  await back.getByRole('button', { name: 'Aggiungi i titoli scelti' }).click();
  await app.toast('Titoli aggiunti: 2.');
  await app.reload();
  await expect(back).toContainText('È già nei desideri.');
  await expect(back.getByRole('checkbox')).toHaveCount(0);
});

test('without scripts the list is still there to read', async ({ browser }) => {
  const p = await (await browser.newContext({ javaScriptEnabled: false })).newPage();
  await p.goto(pathToFileURL(file).href);
  await expect(p.locator('#tutti li')).toHaveCount(2);
  await expect(p.getByRole('searchbox')).toBeHidden();
});

test('the copied list is pasted, and a code is asked to the catalogues', async ({ app, lib }) => {
  await app.open('/catalogo/tasca');
  await app.getByLabel('Elenco copiato').fill('Orlando | Virginia Woolf |  | Comprato\n |  | 9788806219352 | Da comprare\n | | |');
  await app.getByRole('button', { name: 'Controlla l’elenco' }).click();
  const back = app.locator('#arrivi');
  await expect(back.locator('li')).toHaveCount(2);
  await expect(back).toContainText('È già nella biblioteca.');
  await back.getByRole('button', { name: 'Aggiungi i titoli scelti' }).click();
  await app.toast('Titoli aggiunti: 1.');
  const [b] = (await lib.api('GET', '/books?q=orlando')).items;
  expect([b.is_desiderata, b.autori[0].nome]).toEqual([0, 'Virginia Woolf']);
});

test('an address made by somebody else shows a list and adds nothing by itself', async ({ app, lib }) => {
  const n = (await lib.api('GET', '/books')).total;
  await app.open('/catalogo/tasca?d=' + encodeURIComponent('[{"t":"<img src=x onerror=alert(1)>","p":1,"i":"1"},7,null]'));
  await expect(app.locator('#arrivi li')).toHaveCount(1);
  await expect(app.locator('#arrivi img')).toHaveCount(0);
  await app.open('/catalogo/tasca?d=%7Bnon');
  await app.open('/catalogo/tasca?d=%5B%5D');
  await expect(app.locator('#arrivi')).toContainText('vuoto o non si legge');
  expect((await lib.api('GET', '/books')).total).toBe(n);
});
