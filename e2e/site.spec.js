// The public page: chosen, written in a folder, and opened as whoever gets the address would.
const { test, expect } = require('./lib.js');
const AxeBuilder = require('@axe-core/playwright').default;
const fs = require('node:fs'), path = require('node:path'), { pathToFileURL } = require('node:url');
test.describe.configure({ mode: 'serial' });
let out;

test.beforeAll(async ({ lib }) => {
  // beside the data, never inside
  out = fs.mkdtempSync(lib.dir + '-sito-');
  await lib.api('POST', '/books', { titolo: 'Perché no', autori: [{ nome: 'Jane Austen' }], isbn13: '9788806219352', descrizione: 'Una storia.' });
  await lib.api('POST', '/books', { titolo: 'Kind of Blue', tipo_media: 'disco', autori: [{ nome: 'Miles Davis' }] });
  await lib.api('POST', '/books', { titolo: 'Diario mio' });
});
test.afterAll(() => { fs.rmSync(out, { recursive: true, force: true }); });

test('one title is kept out from its own page, and the folder gets the others', async ({ app, lib }) => {
  const { items } = await lib.api('GET', '/books?q=Diario');
  await app.open(`/libro/${items[0].id}/modifica`);
  await app.getByLabel('Fuori dalla pagina pubblica').check();
  await app.getByRole('button', { name: 'Salva', exact: true }).first().click();
  await expect(app.getByText('Pagina pubblica', { exact: true })).toBeVisible();
  await app.open('/scambio');
  await app.getByRole('link', { name: 'Prepara la pagina' }).click();
  await expect(app.locator('#quanti')).toHaveText('Titoli nella pagina: 2 su 3.');
  await app.getByLabel('Testo in cima').fill('Libri da prestare agli amici.');
  await app.getByLabel('Cartella', { exact: true }).fill(lib.dir);
  await app.getByRole('button', { name: 'Scrivi le pagine' }).click();
  await expect(app.locator('form .err')).toBeVisible();
  await app.getByLabel('Cartella', { exact: true }).fill(out);
  await app.getByRole('button', { name: 'Scrivi le pagine' }).click();
  await expect(app.locator('#fatto')).toContainText('Titoli: 2.');
});

test('the page is searched without a server, asks nothing outside, and reads well', async ({ browser }) => {
  for (const colorScheme of ['light', 'dark']) {
    const c = await browser.newContext({ viewport: { width: 420, height: 860 }, locale: 'it-IT', colorScheme }), p = await c.newPage(), asked = [], wrong = [];
    p.on('request', r => r.url().startsWith('file:') || asked.push(r.url()));
    p.on('console', m => m.type() === 'error' && wrong.push(m.text()));
    await p.goto(pathToFileURL(path.join(out, 'index.html')).href);
    const list = p.locator('#titoli li:visible');
    await expect(list).toHaveCount(2);
    await expect(p.getByText('Libri da prestare agli amici.')).toBeVisible();
    await p.getByRole('searchbox').fill('perche austen');
    await expect(list).toHaveCount(1);
    await expect(p.getByRole('status')).toHaveText('Titoli: 1');
    await p.getByRole('searchbox').fill('978-88-06-21935-2');
    await expect(list).toHaveCount(1);
    await p.getByRole('searchbox').fill('');
    await p.getByLabel('Tipo').selectOption({ index: 1 });
    await expect(list).toHaveCount(1);
    await p.getByLabel('Tipo').selectOption('');
    expect((await new AxeBuilder({ page: p }).analyze()).violations.map(v => v.id)).toEqual([]);
    await p.getByRole('link', { name: 'Perché no' }).click();
    await expect(p.getByRole('heading', { name: 'Perché no' })).toBeVisible();
    await expect(p.getByText('Una storia.')).toBeVisible();
    expect(await p.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
    expect((await new AxeBuilder({ page: p }).analyze()).violations.map(v => v.id)).toEqual([]);
    await p.getByRole('navigation').getByRole('link').click();
    await expect(list).toHaveCount(2);
    expect([asked, wrong]).toEqual([[], []]);
    await c.close();
  }
});
