// What is left to put in order, many codes in a row, and lists of thousands.
const { test, expect, sheet } = require('./lib.js');
const fs = require('node:fs');
test.describe.configure({ mode: 'serial' });

test('ten codes read one after the other end up on the shelf, in order', async ({ app: page, lib }) => {
  await lib.api('POST', '/shelves', { scaffale: 'Ingresso' });
  await page.open('/aggiungi');
  await page.getByRole('link', { name: 'Aggiungi molti libri di seguito' }).click();
  await page.getByLabel('Mettili in').selectOption({ label: 'Ingresso' });
  const box = page.getByLabel('Codice', { exact: true });
  await expect(box).toBeFocused();
  // two that the catalogues know, eight that nobody does
  const codes = ['9788807900389', '978-88-06-21935-2', '9780306406157', '9791090636071', '9783161484100', '9780198526636', '9780136091813', '9781861972712', '9780471958697', '9780596520687'];
  for (const c of codes) { await box.fill(c); await box.press('Enter'); await expect(box).toHaveValue(''); }
  await expect(box).toBeFocused();
  await expect(page.locator('.letti li')).toHaveCount(10);
  await expect(page.locator('.letti .cerco')).toHaveCount(0);
  const ok = await page.locator('.letti .ok').count();
  expect(ok).toBeGreaterThanOrEqual(2);
  await expect(page.locator('#conto')).toContainText(`Aggiunti: ${ok}`);
  const { items } = await lib.api('GET', '/books?sort=primi');
  expect(items.slice(0, 2).map(b => b.isbn13)).toEqual(['9788807900389', '9788806219352']);
  expect(items.every(b => b.posizione?.includes('Ingresso'))).toBe(true);
  // the same one again is not added twice
  await box.fill('9788807900389'); await box.press('Enter');
  await page.toast('L’hai già letto in questo giro.');
  // words are not a code
  await box.fill('una parola'); await box.press('Enter');
  await page.toast('Questo non è un codice');
  await expect(page.locator('.letti li')).toHaveCount(10);
  await page.getByRole('button', { name: 'Aggiungili con il solo codice' }).click();
  await expect(page.locator('.letti .ok')).toHaveCount(10);
  expect((await lib.api('GET', '/books')).total).toBe(10);
});

test('what is left to do is counted, and two records become one', async ({ app: page, lib }) => {
  const a = await lib.api('POST', '/books', { titolo: 'Il barone rampante', autori: [{ nome: 'Italo Calvino' }], editori: ['Einaudi'], anno_pubblicazione: 1957, numero_pagine: 300 });
  const b = await lib.api('POST', '/books', { titolo: 'Il barone rampante', autori: [{ nome: 'Calvino, Italo' }], rating: 5 });
  for (const t of ['Poesie', 'Poesie']) await lib.api('POST', '/books', { titolo: t });
  await page.open('/sistemare');
  await expect(page.getByRole('heading', { name: 'Doppioni probabili: 2' })).toBeVisible();
  const barone = page.locator('.doppi').filter({ hasText: 'barone' });
  await barone.getByRole('button', { name: 'Unisci' }).click();
  // the fuller record is the one proposed
  await expect(page.getByLabel('Scheda da tenere')).toHaveValue(String(a.id));
  await page.locator('dialog').getByRole('button', { name: 'Unisci' }).click();
  await page.toast('Schede unite.');
  await expect(page.locator('.doppi')).toHaveCount(1);
  const one = await lib.api('GET', `/books/${a.id}`);
  expect([one.rating, one.numero_pagine]).toEqual([5, 300]);
  await expect(lib.api('GET', `/books/${b.id}`)).rejects.toThrow();
  await page.getByRole('button', { name: 'Sono diversi' }).click();
  await expect(page.locator('.doppi')).toHaveCount(0);
  await page.locator('.compito').filter({ hasText: 'Senza una posizione' }).getByRole('link', { name: 'Vedi quali' }).click();
  await expect(page).toHaveURL(/senza_posizione=1/);
});

test('an edition that was guessed says so until it is confirmed', async ({ app: page, lib }) => {
  const b = await lib.api('POST', '/books', { titolo: 'Forse questa', da_ricontrollare: 1 });
  await page.open('/sistemare');
  await page.locator('.compito').filter({ hasText: 'Edizioni da ricontrollare' }).getByRole('link', { name: 'Vedi quali' }).click();
  await page.getByRole('link', { name: 'Forse questa' }).first().click();
  await page.getByRole('button', { name: 'È la mia edizione' }).click();
  await expect(page.locator('#dubbio')).toHaveCount(0);
  expect((await lib.api('GET', `/books/${b.id}`)).da_ricontrollare).toBe(0);
});

test('every result of a search is selected, not only the page', async ({ app: page, lib }) => {
  for (let i = 0; i < 70; i++) await lib.api('POST', '/books', { titolo: `Fascicolo ${i}` });
  await page.open('/libri?q=fascicolo');
  await page.getByRole('checkbox', { name: 'Seleziona Fascicolo' }).first().check({ force: true });
  await page.getByRole('button', { name: 'Tutti i 70 risultati' }).click();
  await expect(page.locator('.scelti')).toContainText('70');
});

test('an import says what it would change in the items already there', async ({ app: page, lib }) => {
  await lib.api('POST', '/books', { titolo: 'Con altri dati', isbn13: '9780132350884', anno_pubblicazione: 1999 });
  await page.open('/scambio');
  await page.locator('input[type=file]').first().setInputFiles({ name: 'elenco.csv', mimeType: 'text/csv', buffer: Buffer.from('titolo;isbn13;anno\nCon altri dati;9780132350884;2001\n') });
  await page.getByText('Scegli che cosa aggiornare').click();
  await expect(page.locator('#ant details small')).not.toHaveCount(0);
  expect((await lib.api('GET', '/books?q=9780132350884')).items[0].anno_pubblicazione).toBe(1999);
});

test('a small cover without a picture does not cut its words in half', async ({ app: page, lib }) => {
  for (let i = 0; i < 2; i++) await lib.api('POST', '/books', { titolo: 'Il nome della rosa e altre storie', autori: [{ nome: 'Umberto Eco' }], stato_lettura: 'letto', date_read: `${new Date().getFullYear()}-01-02` });
  // the title shows whole lines, with a little room below for the tail of a g, and the author does not run out of the cover
  const clash = () => page.locator('.cop').evaluateAll(all => all.filter(c => {
    const s = c.querySelector('.senza span'), a = c.querySelector('.senza small'), shown = x => x?.getClientRects().length && x.textContent;
    const look = s && getComputedStyle(s), lines = shown(s) ? (s.clientHeight - parseFloat(look.paddingBottom)) / parseFloat(look.lineHeight) : 1;
    return Math.abs(lines - Math.round(lines)) > .12 || (shown(a) && a.scrollWidth > a.clientWidth + 1);
  }).length);
  for (const p of ['/sistemare', '/statistiche/letture', '/libri', '/catalogo']) {
    await page.open(p);
    await expect(page.locator('.cop .senza').first()).toBeAttached();
    expect(await clash(), p).toBe(0);
  }
});

test('codes nobody knows are added once, however many times the button is pressed', async ({ app: page, lib }) => {
  const before = (await lib.api('GET', '/books')).total;
  await page.open('/aggiungi/raffica');
  const box = page.getByLabel('Codice', { exact: true });
  for (const c of ['9780262033848', '9780131103627']) { await box.fill(c); await box.press('Enter'); await expect(box).toHaveValue(''); }
  await expect(page.locator('.letti .ignoto')).toHaveCount(2);
  let free; const held = new Promise(ok => { free = ok; });
  await page.route('**/api/books', async r => { if (r.request().method() === 'POST') await held; await r.continue(); });
  await page.getByRole('button', { name: 'Aggiungili con il solo codice' }).evaluate(b => { b.click(); b.click(); });
  // while they are being added there is nothing left to press
  await expect(page.getByRole('button', { name: 'Aggiungili con il solo codice' })).toHaveCount(0);
  free();
  await expect(page.locator('.letti .ok')).toHaveCount(2);
  expect((await lib.api('GET', '/books')).total).toBe(before + 2);
});
