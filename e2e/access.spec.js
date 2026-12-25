// Every page, with something in it, as somebody who cannot see it or cannot use a mouse would find it.
const { AxeBuilder } = require('@axe-core/playwright');
const { test, expect } = require('./lib.js');
test.use({ actionTimeout: 5000 });
const ids = {};
test.describe.configure({ mode: 'serial' });

test('the first steps tick themselves, and go away when told', async ({ app, lib }) => {
  await app.open('/');
  const box = app.locator('#passi');
  await expect(box.locator('li')).toHaveCount(4);
  await expect(box.locator('.fatto')).toHaveCount(0);
  expect(await wrong(app)).toEqual([]);
  await fill(lib);
  await app.open('/');
  await expect(box.locator('.fatto')).toHaveCount(2);
  await box.getByRole('button', { name: 'Nascondi' }).click();
  await expect(box).toHaveCount(0);
  await app.open('/');
  await expect(app.locator('.cifre')).toBeVisible();
  await expect(box).toHaveCount(0);
  await lib.api('PUT', '/settings', { primi_passi: '' });
});
const fill = async lib => {
  const g = (await lib.api('POST', '/genres', { nome: 'Romanzo' })).id, s = (await lib.api('POST', '/shelves', { stanza: 'Studio', scaffale: 'Alta', mensola: '2' })).id;
  const b = await lib.api('POST', '/books', { titolo: 'Il nome della rosa', isbn13: '9788845292613', autori: [{ nome: 'Umberto Eco' }], editori: ['Bompiani'], genere_id: g, posizione_id: s, anno_pubblicazione: 1980, stato_lettura: 'in_lettura', numero_pagine: 500, rating: 4, parole_chiave: 'storia, gialli', descrizione: 'Un’abbazia.' });
  await lib.api('POST', '/books', { titolo: 'Kind of Blue', tipo_media: 'disco', autori: [{ nome: 'Miles Davis' }], tracce: 'So What\nBlue in Green' });
  await lib.api('POST', '/books', { titolo: 'Il nome della rosa', autori: [{ nome: 'Umberto Eco' }] });
  await lib.api('POST', '/books', { titolo: 'Da comprare', is_desiderata: 1 });
  await lib.api('POST', `/books/${b.id}/notes`, { testo: 'Stat rosa pristina nomine', citazione: 1, pagina: '503' });
  await lib.api('POST', `/books/${b.id}/readings`, { inizio: '2020-01-01', fine: '2020-02-01', voto: 5 });
  await lib.api('POST', '/loans', { libro_id: b.id, persona: 'Marta', data_prestito: '2025-01-01', data_scadenza: '2025-02-01' });
  const gone = await lib.api('POST', '/books', { titolo: 'Buttato' }); await lib.api('DELETE', `/books/${gone.id}`);
  const a = b.autori[0].id;
  await lib.api('PUT', `/authors/${a}`, await lib.api('GET', `/authors/${a}/people/Q12807`));
  Object.assign(ids, { b: b.id, s, a });
};
/** What a page has wrong, in words short enough to be read. */
const wrong = async page => (await new AxeBuilder({ page }).withTags(['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22aa', 'best-practice']).disableRules(['region']).analyze()).violations.map(v => `${v.id} (${v.impact}): ${v.nodes.slice(0, 3).map(n => n.target.join(' ')).join(' | ')}`);

const PAGES = { panoramica: '/', catalogo: '/catalogo', collezione: '/libri', desideri: '/desideri', aggiungi: '/aggiungi', raffica: '/aggiungi/raffica', 'a mano': '/nuovo', vista: () => `/scheda/${ids.b}`, scheda: () => `/libro/${ids.b}`, modifica: () => `/libro/${ids.b}/modifica`, prestiti: '/prestiti', archivio: '/archivio', generi: '/archivio/generi', scaffali: '/scaffali', scaffale: () => `/scaffali/${ids.s}`, sistemare: '/sistemare', statistiche: '/statistiche', scambio: '/scambio', impostazioni: '/impostazioni', cestino: '/cestino', autore: () => `/autore/${ids.a}`, 'autore da vedere': () => `/catalogo/autore/${ids.a}` };
for (const [name, to] of Object.entries(PAGES)) {
  test(`${name}: nothing in the way`, async ({ app }) => {
    await app.open(typeof to === 'function' ? to() : to);
    // the entrance fades in: half drawn, the colours are not the real ones, and a slow machine takes its time
    await app.waitForTimeout(150);
    await app.waitForFunction(() => document.getAnimations().every(a => a.playState !== 'running' || a.effect.getComputedTiming().iterations === Infinity));
    expect(await wrong(app)).toEqual([]);
  });
}
test('dialogs', async ({ app }) => {
  await app.open(`/libro/${ids.b}`);
  for (const b of ['Aggiungi una lettura', 'Aggiungi una nota']) {
    await app.getByRole('button', { name: b }).click();
    expect(await wrong(app)).toEqual([]);
    await app.keyboard.press('Escape');
  }
  await app.open('/prestiti');
  await app.getByRole('button', { name: 'Modifica' }).click();
  expect(await wrong(app)).toEqual([]);
});
test('dialogs where one chooses what to take', async ({ app }) => {
  const see = async title => { await expect(app.getByRole('dialog').getByRole('heading', { name: title })).toBeVisible(); expect(await wrong(app)).toEqual([]); };
  await app.open(`/autore/${ids.a}`);
  await app.getByRole('button', { name: 'Cerca su Wikipedia' }).click();
  await see('Chi è Umberto Eco?');
  await app.getByRole('button', { name: 'Avanti' }).click();
  await see('Umberto Eco');
  await app.open('/sistemare');
  await app.getByRole('button', { name: 'Trova e sostituisci' }).click();
  await see('Trova e sostituisci');
  await app.getByLabel('Testo da cercare').fill('rosa');
  await app.getByRole('button', { name: 'Mostra le modifiche' }).click();
  await see(/^Modifiche/);
});
test('what is exported, and a library that comes in', async ({ app }) => {
  await app.open('/scambio');
  await app.getByRole('button', { name: 'Stampa il catalogo' }).click();
  for (const f of ['pdf', 'inventario', 'pagina', 'markdown', 'json', 'csv']) { await app.getByRole('dialog').getByLabel('Formato').selectOption(f); expect(await wrong(app)).toEqual([]); }
  await app.keyboard.press('Escape');
  const file = { formato: 'pinakes-desktop', tabelle: { libri: [{ titolo: 'Da fuori', copertina: '9-1.jpg' }], strana: [] } };
  await app.locator('#imp input').setInputFiles({ name: 'a.json', mimeType: 'application/json', buffer: Buffer.from(JSON.stringify(file)) });
  await expect(app.locator('#ant').getByRole('button', { name: 'Importa' })).toBeVisible();
  expect(await wrong(app)).toEqual([]);
});
test('a field can be told from the page', async ({ app }) => {
  await app.open('/nuovo');
  const [r, g, b] = await app.locator('input[name=titolo]').evaluate(i => { i.blur(); return getComputedStyle(i).borderColor.match(/\d+/g).map(Number); });
  const lum = [r, g, b].map(v => v / 255).map(v => v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4), l = 0.2126 * lum[0] + 0.7152 * lum[1] + 0.0722 * lum[2];
  expect(1.05 / (l + 0.05)).toBeGreaterThanOrEqual(3);
});
test('what can be undone waits to be read', async ({ app, lib }) => {
  const b = await lib.api('POST', '/books', { titolo: 'Per sbaglio' });
  await app.clock.install();
  await app.open(`/libro/${b.id}`);
  await app.getByRole('button', { name: 'Elimina', exact: true }).click();
  await app.locator('dialog').getByRole('button').last().click();
  const n = app.locator('#toasts > div', { hasText: 'Libro nel cestino.' });
  await expect(n).toBeVisible();
  await app.clock.fastForward(60_000);
  await expect(n).toBeVisible();
  await n.getByRole('button', { name: 'Chiudi l’avviso' }).click();
  await expect(n).toHaveCount(0);
});
