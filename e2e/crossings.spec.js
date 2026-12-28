// What the pages say of the same thing after something was done to it; covers of every shape on one line; and each page on the narrowest window.
const { test, expect } = require('./lib.js');
test.describe.configure({ mode: 'serial' });
const image = Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==', 'base64');
const id = {};
/** How far apart the feet of the covers of the first row are, and the shapes in it. */
const row = shelf => shelf.locator('.volume').evaluateAll(l => {
  const all = l.map(v => { const c = v.querySelector('.cop'), r = c.getBoundingClientRect(); return { top: Math.round(v.getBoundingClientRect().top), foot: r.bottom, tall: Math.round(r.height), above: parseFloat(getComputedStyle(c).marginTop) }; });
  const first = all.filter(x => x.top === all[0].top);
  return { apart: Math.max(...first.map(x => x.foot)) - Math.min(...first.map(x => x.foot)), heights: new Set(first.map(x => x.tall)).size, above: Math.max(...first.map(x => x.above)) };
});
const shelf = app => app.locator('#main .scaffale').first();
const total = async (app, to) => { await app.open(to); return +(await app.locator('main .testa p, main p[role=status]').filter({ hasText: 'Risultati' }).first().textContent()).replace(/\D/g, ''); };

test('a library with things of every shape', async ({ lib }) => {
  const add = async b => (await lib.api('POST', '/books', b)).id;
  id.card = (await lib.api('POST', '/types', { nome: 'Cartolina', forma: 'larga' })).codice;
  id.shelf = (await lib.api('POST', '/shelves', { nome: 'Studio', tipo: 'stanza' })).id;
  id.rose = await add({ titolo: 'Il nome della rosa', autori: [{ nome: 'Umberto Eco' }], editori: ['Bompiani'], posizione_id: id.shelf, prezzo: 12, numero_pagine: 500 });
  id.pendulum = await add({ titolo: 'Il pendolo di Foucault', autori: [{ nome: 'Umberto Eco' }], editori: ['Bompiani'], posizione_id: id.shelf, prezzo: 14 });
  id.blue = await add({ titolo: 'Kind of Blue', tipo_media: 'disco', autori: [{ nome: 'Miles Davis' }] });
  id.wish = await add({ titolo: 'Baudolino', is_desiderata: 1, prezzo: 20 });
  id.sold = await add({ titolo: 'Un titolo molto lungo che esce dalla biblioteca per sempre, con tutto il suo sottotitolo' });
  await lib.api('POST', `/books/${id.sold}/leave`, { motivo: 'venduto', a_chi: 'Libreria dell’usato', prezzo: 5 });
  await lib.api('POST', `/books/${id.rose}/sessions`, { pagine: 20, minuti: 30 });
  await lib.api('PUT', '/settings', { budget_mese: '50' });
  const move = (await lib.api('POST', '/moving', { nome: 'Casa nuova' })).id;
  id.box = (await lib.api('POST', `/moving/${move}/boxes`, { destinazione: 'Libreria grande del corridoio' })).id;
  await lib.api('POST', `/moving/boxes/${id.box}/pack`, { codice: `LIB-${String(id.pendulum).padStart(6, '0')}` });
});

// ---- the shapes ----------------------------------------------------------------
test('a record beside two books stands on their line', async ({ app }) => {
  await app.open('/libri?sort=titolo');
  const r = await row(shelf(app));
  expect(r.heights).toBeGreaterThan(1); expect(r.apart).toBeLessThan(1);
});
test('records alone have nothing above them', async ({ app }) => {
  await app.open('/libri?media=disco');
  const r = await row(shelf(app));
  expect(r).toEqual({ apart: 0, heights: 1, above: 0 });
});
test('a postcard, a record and a book stand on one line', async ({ app, lib }) => {
  id.postcard = (await lib.api('POST', '/books', { titolo: 'Saluti da Trieste', tipo_media: id.card })).id;
  await app.open('/libri');
  const r = await row(shelf(app));
  expect(r.heights).toBe(3); expect(r.apart).toBeLessThan(1);
});
test('they stand on one line also where one reads from the right', async ({ app, lib }) => {
  try {
    await lib.api('PUT', '/settings', { lingua: 'ar' });
    await app.open('/libri');
    await expect(app.locator('html')).toHaveAttribute('dir', 'rtl');
    expect((await row(shelf(app))).apart).toBeLessThan(1);
  } finally { await lib.api('PUT', '/settings', { lingua: 'it' }); }
});
test('the ones that come while going down the page stand on the line too', async ({ app, lib }) => {
  const many = [];
  for (let i = 0; i < 70; i++) many.push((await lib.api('POST', '/books', { titolo: `Volume ${String(i).padStart(2, '0')}`, tipo_media: i === 69 ? 'disco' : 'libro' })).id);
  try {
    await app.open('/catalogo?q=volume&sort=titolo');
    const last = app.locator('#main .scaffale .volume', { hasText: 'Volume 69' });
    await expect.poll(async () => { await app.evaluate(() => { for (const e of [document.scrollingElement, document.querySelector('#main')]) e.scrollTop = e.scrollHeight; }); return last.count(); }).toBe(1);
    const [disc, before] = await app.locator('#main .scaffale .volume').evaluateAll(l => l.slice(-2).reverse().map(v => { const c = v.querySelector('.cop').getBoundingClientRect(); return { top: Math.round(v.getBoundingClientRect().top), foot: c.bottom }; }));
    expect(disc.top).toBe(before.top);
    expect(Math.abs(disc.foot - before.foot)).toBeLessThan(1);
  } finally { for (const i of many) await lib.api('DELETE', '/books/' + i); await lib.api('DELETE', '/trash'); }
});
test('under a picture there is no drawn cover, and the drawn one comes back when the picture does not arrive', async ({ app, lib }) => {
  expect((await fetch(lib.url + `api/books/${id.rose}/cover`, { method: 'POST', body: image })).ok).toBe(true);
  const cover = app.locator('#main .scaffale .volume', { hasText: 'Il nome della rosa' }).locator('.cop');
  await app.open('/catalogo');
  await expect(cover.locator('img')).toHaveCount(1);
  await expect(cover.locator('.senza')).toBeHidden();
  await app.route('**/covers/**', r => r.fulfill({ status: 404, body: '' }));
  await app.open('/catalogo');
  await expect(cover.locator('.senza')).toBeVisible();
  await expect(cover.locator('img')).toHaveCount(0);
});

// ---- the dates -----------------------------------------------------------------
test('no date takes a year of more than four digits', async ({ app }) => {
  for (const to of [`/libro/${id.rose}`, '/nuovo', '/statistiche']) {
    await app.open(to);
    if (to === '/statistiche') await app.getByLabel('Periodo').selectOption('mie');
    const dates = app.locator('input[type=date]');
    await expect(dates.first()).toBeAttached();
    expect(await dates.evaluateAll(l => l.filter(i => i.max !== '9999-12-31').map(i => i.name)), to).toEqual([]);
  }
  expect(await app.evaluate(() => { const i = document.querySelector('input[type=date]'); i.value = '22024-03-11'; return i.value === '' || !i.checkValidity(); })).toBe(true);
});

test('a year written with one digit too many does not become a date', async ({ app, browserName }) => {
  await app.open('/statistiche');
  await app.getByLabel('Periodo').selectOption('mie');
  const from = app.getByLabel('Dal', { exact: true });
  await expect(from).toBeFocused();
  for (const [i, part] of ['12', '12', '22024'].entries()) { if (i && browserName === 'webkit') await app.keyboard.press('Tab'); for (const k of part) await app.keyboard.press(k); }
  expect(await from.inputValue()).toMatch(/^(\d{4}-12-12)?$/);
  expect(app.url()).not.toMatch(/dal=\d{5}/);
});

// ---- one thing, told by every page -----------------------------------------------
test('what is sold is no longer in any count, and comes back in all of them', async ({ app, lib }) => {
  const seen = async () => { const n = []; for (const to of ['/libri', `/libri?posto=${id.shelf}`, '/libri?q=eco']) n.push(await total(app, to)); await app.open('/'); n.push(+(await app.locator('.cifre li b').first().textContent())); return n; };
  const before = await seen();
  await lib.api('POST', `/books/${id.rose}/leave`, { motivo: 'regalato', a_chi: 'Marta' });
  expect(await seen()).toEqual(before.map(x => x - 1));
  await app.open('/usciti');
  await expect(app.locator('main')).toContainText('Il nome della rosa');
  await lib.api('DELETE', `/books/${id.rose}/leave`);
  expect(await seen()).toEqual(before);
});
test('a wish that arrives leaves the wishes and is in the collection', async ({ app, lib }) => {
  await lib.api('PUT', `/books/${id.wish}/order`, { acquisto: 'in_arrivo' });
  await app.open('/desideri');
  await expect(app.locator('main')).toContainText('Baudolino');
  const owned = await total(app, '/libri');
  await lib.api('PUT', `/books/${id.wish}`, { is_desiderata: 0 });
  expect(await total(app, '/libri')).toBe(owned + 1);
  await app.open('/desideri');
  await expect(app.locator('main')).not.toContainText('Baudolino');
});

// ---- the narrowest window --------------------------------------------------------
for (const [side, lingua] of [['left', 'it'], ['right', 'ar']]) test(`at 320 pixels a filter opens inside the window, reading from the ${side}`, async ({ app, lib }) => {
  try {
    await lib.api('PUT', '/settings', { lingua });
    await app.setViewportSize({ width: 320, height: 720 });
    await app.open('/libri');
    const boxes = app.locator('.tendina:visible');
    expect(await boxes.count()).toBeGreaterThan(2);
    for (let i = 0; i < await boxes.count(); i++) {
      await boxes.nth(i).locator('summary').click();
      await expect(boxes.nth(i)).toHaveAttribute('open', '');
      await expect.poll(() => boxes.nth(i).locator('> div').evaluate(d => { const r = d.getBoundingClientRect(); return r.left >= 0 && r.right <= innerWidth; })).toBe(true);
      await app.keyboard.press('Escape');
      await expect(boxes.nth(i)).not.toHaveAttribute('open', '');
    }
  } finally { await lib.api('PUT', '/settings', { lingua: 'it' }); }
});
// 320 pixels are a window of 1280 enlarged four times: nothing may ask to be moved sideways to be read
for (const [name, to] of [['the overview', () => '/'], ['the collection', () => '/libri'], ['the catalogue', () => '/catalogo'], ['a record', () => `/scheda/${id.rose}`], ['the page of an item', () => `/libro/${id.rose}`], ['what left', () => '/usciti'],
  ['the wishes', () => '/desideri'], ['the money spent', () => '/statistiche/spesa'], ['the figures of the reading', () => '/statistiche/letture'], ['the releases', () => '/novita'], ['the notices', () => '/avvisi'], ['a move', () => '/trasloco'],
  ['a box', () => `/trasloco/scatola/${id.box}`], ['the words inside the books', () => '/testo'], ['the settings', () => '/impostazioni']]) test(`at 320 pixels nothing goes off the side: ${name}`, async ({ app }) => {
  await app.setViewportSize({ width: 320, height: 720 });
  await app.open(to());
  await expect(app.locator('main h1').first()).not.toHaveText('');
  const off = await app.evaluate(() => {
    const m = document.querySelector('#main'), scrolls = e => { for (let p = e.parentElement; p && p !== m; p = p.parentElement) if (/auto|scroll|hidden|clip/.test(getComputedStyle(p).overflowX)) return true; return false; };
    // a table or a chart may move inside its own box; the page may not
    return { page: document.documentElement.scrollWidth - innerWidth, main: m.scrollWidth - m.clientWidth, who: [...m.querySelectorAll('*')].filter(e => { const r = e.getBoundingClientRect(); return r.width && (r.right > innerWidth + 1 || r.left < -1) && !e.closest('.sr') && !e.closest('details:not([open])') && !scrolls(e); }).slice(0, 5).map(e => `${e.tagName}.${e.className?.baseVal ?? e.className}`) };
  });
  expect(off.page).toBeLessThanOrEqual(0); expect(off.main).toBeLessThanOrEqual(0); expect(off.who).toEqual([]);
});
