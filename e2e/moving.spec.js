// Moving house: boxes filled by reading codes, their paper, the day they arrive, and everything back on a shelf.
const { test, expect } = require('./lib');
test.describe.configure({ mode: 'serial' });
const id = {};
const code = b => `LIB-${String(b).padStart(6, '0')}`;
const read = async (app, c) => { const f = app.locator('#lettura input'); await f.fill(c); await f.press('Enter'); };
const said = app => app.locator('main [role=status]');
const figure = (app, name) => app.locator('main .cifre li').filter({ hasText: name }).locator('b');
const where = async (lib, b) => (await lib.api('GET', '/books/' + b)).posizione;
const SENTENCE = 'Nella scatola 1 · trasloco «Casa nuova» · destinazione: studio';
/** The file a button of a dialog gives. */
const paper = async (app, open, what) => {
  await open();
  const d = app.getByRole('dialog');
  await d.getByLabel('Che cosa').selectOption({ label: what });
  const file = await app.save_(() => d.getByRole('button', { name: 'Crea il PDF' }).click());
  await expect(d).toHaveCount(0);
  return file.subarray(0, 5).toString();
};

test('a move begins from the page of the shelves, and a box fills as codes are read', async ({ app, lib }) => {
  const room = (await lib.api('POST', '/shelves', { nome: 'Studio', tipo: 'stanza' })).id;
  id.shelf = (await lib.api('POST', '/shelves', { nome: 'Libreria', tipo: 'scaffale', parent_id: room })).id;
  for (const [k, titolo] of [['a', 'Primo'], ['b', 'Secondo'], ['c', 'Terzo']]) id[k] = (await lib.api('POST', '/books', { titolo, posizione_id: id.shelf, numero_pagine: 300, prezzo: 10, autori: [{ nome: 'Anna Rossi' }] })).id;
  id.out = (await lib.api('POST', '/books', { titolo: 'In giro', posizione_id: id.shelf })).id;
  await lib.api('POST', '/loans', { libro_id: id.out, persona: 'Marta', data_prestito: '2025-01-01' });
  await app.open('/scaffali');
  await app.getByRole('link', { name: 'Trasloco', exact: true }).click();
  await expect(app.locator('main h2').first()).toHaveText('Nessun trasloco in corso');
  // the page belongs to the places, in the menu too
  await expect(app.locator('#side a.voce[aria-current=page]')).toHaveAttribute('href', '#/scaffali');
  await app.getByRole('button', { name: 'Comincia un trasloco' }).click();
  const d = app.getByRole('dialog');
  await d.getByRole('button', { name: 'Comincia' }).click();
  await expect(d.getByRole('alert')).toHaveText('Il nome è obbligatorio.');
  await d.getByLabel('Nome').fill('Casa nuova');
  await d.getByRole('button', { name: 'Comincia' }).click();
  await expect(app.locator('main h1')).toHaveText('Casa nuova');
  // what is out on loan is said apart
  await expect(app.locator('#fuori')).toContainText('In giro');
  await app.getByRole('button', { name: 'Nuova scatola' }).click();
  await expect(app.locator('main h1')).toHaveText('Scatola 1');
  await app.getByLabel('Destinazione', { exact: true }).fill('studio');
  await app.getByLabel('Destinazione', { exact: true }).press('Tab');
  await expect(said(app)).toHaveText('Destinazione salvata.');
  await read(app, code(id.b));
  await expect(said(app)).toHaveText('«Secondo» è nella scatola 1.');
  await expect(app.locator('#voci tbody tr')).toHaveCount(1);
  await expect(app.locator('#voci tbody tr')).toContainText('Studio · Libreria · 2');
  await read(app, code(id.out));
  await expect(said(app)).toHaveText('«In giro» è in prestito a Marta: resta fuori dalle scatole.');
  await read(app, 'LIB-999999');
  await expect(said(app)).toHaveText('Nessuna scheda ha il codice LIB-999999.');
  await read(app, code(id.b));
  await expect(said(app)).toHaveText('«Secondo» è già in questa scatola.');
  await expect(app.locator('#voci tbody tr')).toHaveCount(1);
  // the usual way back, from the notice
  await read(app, code(id.a));
  await expect(app.locator('#voci tbody tr')).toHaveCount(2);
  await app.locator('#toasts > div').filter({ hasText: 'Primo' }).getByRole('button', { name: 'Annulla' }).click();
  await expect(said(app)).toHaveText('Rimessi dov’erano: 1.');
  await expect(app.locator('#voci tbody tr')).toHaveCount(1);
  expect(await where(lib, id.a)).toBe('Studio · Libreria');
});

test('the record, the catalogue and the search say in which box a thing travels', async ({ app, lib }) => {
  await app.open('/libro/' + id.b);
  await expect(app.locator('#posto')).toContainText(SENTENCE);
  await app.open('/scheda/' + id.b);
  await expect(app.locator('main')).toContainText(SENTENCE);
  await app.open('/catalogo?q=Secondo');
  await expect(app.locator('main')).toContainText('Secondo');
  for (const q of ['/books?q=Secondo', '/books?posizione=' + (await lib.api('GET', '/books/' + id.b)).posizione_id]) expect((await lib.api('GET', q)).items.map(b => b.posizione)).toEqual([SENTENCE]);
});

test('a shelf goes into as many boxes as it takes, and comes back with one click', async ({ app, lib }) => {
  await app.open('/scaffali/' + id.shelf);
  await app.getByRole('button', { name: 'Metti in scatole' }).click();
  const d = app.getByRole('dialog');
  await expect(d.locator('.cifre li').first()).toHaveText('2titoli');
  await expect(d).toContainText('In prestito, restano fuori: In giro.');
  await d.getByRole('button', { name: 'Metti in scatole' }).click();
  await app.toast('Messi in scatola: 2. Scatole nuove: 1.');
  await expect.poll(async () => (await lib.api('GET', '/moving')).aperto.scatole.map(s => s.dentro)).toEqual([1, 2]);
  await app.locator('#toasts > div').filter({ hasText: 'Messi in scatola' }).getByRole('button', { name: 'Annulla' }).click();
  await expect.poll(async () => (await lib.api('GET', '/moving')).aperto.scatole.map(s => s.dentro)).toEqual([1]);
  expect([await where(lib, id.a), await where(lib, id.c)]).toEqual(['Studio · Libreria', 'Studio · Libreria']);
  // the boxes of the move are not shelves to empty into boxes
  await app.open('/scaffali/' + (await lib.api('GET', '/moving')).aperto.scatole[0].posizione_id);
  await expect(app.locator('main h1')).toHaveText(SENTENCE);
  await expect(app.getByRole('button', { name: 'Etichetta del posto' })).toBeVisible();
  await app.waitForLoadState('networkidle');
  await expect(app.getByRole('button', { name: 'Metti in scatole' })).toHaveCount(0);
});

test('a closed box is as it was closed, and the paper of the move exists', async ({ app, lib }) => {
  await app.open('/trasloco/scatola/1');
  await read(app, code(id.c));
  await expect(said(app)).toHaveText('«Terzo» è nella scatola 1.');
  await app.getByRole('button', { name: 'Chiudi la scatola' }).click();
  await expect(app.locator('#capo .stato')).toHaveText('Chiusa');
  await expect(app.locator('#lettura')).toBeHidden();
  await expect(app.getByRole('button', { name: /Rimetti dov’era/ })).toHaveCount(0);
  const one = () => app.getByRole('button', { name: 'Etichetta ed elenco' }).click();
  expect(await paper(app, one, 'Etichetta della scatola')).toBe('%PDF-');
  expect(await paper(app, one, 'Elenco del contenuto')).toBe('%PDF-');
  // open again it takes more, and closes again
  await app.getByRole('button', { name: 'Riapri la scatola' }).click();
  await expect(app.locator('#lettura')).toBeVisible();
  await app.getByRole('button', { name: 'Chiudi la scatola' }).click();
  await expect(app.locator('#capo .stato')).toHaveText('Chiusa');
  // a second box, for another room
  id.two = (await lib.api('POST', '/moving/1/boxes', { destinazione: 'cucina' })).id;
  await lib.api('POST', `/moving/boxes/${id.two}/pack`, { codice: code(id.a) });
  await lib.api('PUT', `/moving/boxes/${id.two}`, { chiusa: true });
  await app.open('/trasloco');
  await expect(app.locator('#scatole tbody tr')).toHaveCount(2);
  await expect(figure(app, 'titoli in scatola')).toHaveText('3');
  const all = () => app.getByRole('button', { name: 'Stampa' }).click();
  for (const what of ['Etichette delle scatole', 'Elenco del contenuto di ogni scatola', 'Riepilogo delle scatole', 'Valori per l’assicurazione']) expect(await paper(app, all, what), what).toBe('%PDF-');
});

test('on the day of the arrival each box is ticked or read, and what is missing is said', async ({ app, lib }) => {
  await app.open('/trasloco');
  await app.getByRole('link', { name: 'Giorno dell’arrivo' }).click();
  await expect(app.locator('main h1')).toHaveText('Giorno dell’arrivo');
  await expect(figure(app, 'arrivate')).toHaveText('0 di 2');
  const row = n => app.locator('#scatole > li').nth(n - 1), missing = app.locator('#mancano .chip');
  await expect(missing).toHaveText(['1', '2']);
  // a box that does not come: what was in it
  await row(2).getByRole('button', { name: 'Che cosa contiene' }).click();
  await expect(row(2).locator('.dentro')).toContainText('Primo');
  await expect(row(2).locator('.dentro')).toContainText('Studio · Libreria');
  await row(1).getByRole('checkbox').check();
  await expect(said(app)).toHaveText('Scatola 1: arrivata.');
  await expect(figure(app, 'arrivate')).toHaveText('1 di 2');
  await expect(missing).toHaveText(['2']);
  // by its number, and by the code on its label
  await read(app, '2');
  await expect(said(app)).toHaveText('Scatola 2: arrivata.');
  await expect(row(2).getByRole('checkbox')).toBeChecked();
  await expect(figure(app, 'arrivate')).toHaveText('2 di 2');
  await expect(missing).toHaveCount(0);
  await read(app, (await lib.api('GET', '/moving')).aperto.scatole[1].codice);
  await expect(said(app)).toHaveText('La scatola 2 era già arrivata.');
  await read(app, '9');
  await expect(said(app)).toHaveText('Nessuna scatola di questo trasloco ha il codice 9.');
  // a mistake is taken back while nothing has come out of the box
  await row(2).getByRole('checkbox').uncheck();
  await expect(figure(app, 'arrivate')).toHaveText('1 di 2');
  await row(2).getByRole('checkbox').check();
  await expect(figure(app, 'arrivate')).toHaveText('2 di 2');
  // in a hand, the rows stay inside the screen
  await app.setViewportSize({ width: 390, height: 800 });
  await expect.poll(() => app.evaluate(() => document.documentElement.scrollWidth <= innerWidth && [...document.querySelectorAll('#scatole > li')].every(l => l.getBoundingClientRect().right <= innerWidth))).toBe(true);
  await app.setViewportSize({ width: 1280, height: 860 });
});

test('a box that has arrived is emptied: back where things were, or onto a shelf by reading codes', async ({ app, lib }) => {
  await app.open('/trasloco/scatola/1');
  await expect(app.locator('#capo .stato')).toHaveText('Arrivata');
  await app.getByRole('button', { name: 'Rimetti dov’era: Secondo' }).click();
  await expect(said(app)).toHaveText('Rimessi dov’erano: 1.');
  expect(await where(lib, id.b)).toBe('Studio · Libreria');
  await expect(app.locator('#tolti')).toContainText('Secondo');
  // the other one goes to the shelf of the new house
  const fresh = (await lib.api('POST', '/shelves', { nome: 'Mansarda', tipo: 'stanza' })).id;
  await app.getByRole('link', { name: 'Sistema leggendo i codici' }).click();
  await expect(app.locator('main h1')).toHaveText('Sposta leggendo i codici');
  await app.getByLabel('Destinazione').selectOption(String(fresh));
  await read(app, code(id.c));
  await expect(said(app)).toHaveText('«Terzo» ora è in Mansarda · 1.');
  // with nothing left in it, the box is empty by itself
  await app.open('/trasloco');
  await expect(app.locator('#scatole tbody tr').first().locator('.stato')).toHaveText('Svuotata');
  await expect(figure(app, 'svuotate')).toHaveText('1');
  await app.locator('#scatole').getByRole('link', { name: 'Scatola 1' }).click();
  await expect(said(app)).toHaveText('La scatola è vuota.');
  await expect(app.locator('#tolti li')).toHaveCount(2);
});

test('the move ends with what was not taken out, and stays as history', async ({ app, lib }) => {
  const before = (await lib.api('GET', '/books')).total;
  await app.open('/trasloco');
  await app.getByRole('button', { name: 'Chiudi il trasloco' }).click();
  const d = app.getByRole('dialog');
  await expect(d).toContainText('Titoli ancora in scatola: 1.');
  await d.getByRole('button', { name: 'Chiudi il trasloco' }).click();
  await expect(app.locator('main h1')).toHaveText('Casa nuova');
  await expect(app).toHaveURL(/#\/trasloco\/1$/);
  await expect(figure(app, 'titoli messi in scatola')).toHaveText('3');
  await expect(app.locator('#rimasti')).toContainText('Primo');
  await expect(app.locator('#rimasti')).toContainText('Scatola 2');
  // nothing left the library; the empty box is no longer a place, the other one still is
  expect((await lib.api('GET', '/books')).total).toBe(before);
  expect((await lib.api('GET', '/shelves')).items.filter(s => s.tipo === 'scatola').map(s => s.nome)).toEqual(['Scatola 2']);
  expect((await lib.api('GET', '/copies')).items.some(k => k.motivo === 'trasloco')).toBe(true);
  await app.locator('#scatole').getByRole('link', { name: 'Scatola 2' }).click();
  await expect(app.locator('#lettura')).toBeHidden();
  await expect(app.locator('#voci tbody tr')).toContainText('Primo');
  await app.open('/trasloco');
  await expect(app.locator('main h2').first()).toHaveText('Nessun trasloco in corso');
  await expect(app.locator('#passati')).toContainText('Casa nuova');
  await expect(app.locator('#passati')).toContainText('2 scatole');
  // once its last thing is on a shelf, that box goes too
  await lib.api('POST', '/moves', { codice: code(id.a), posizione_id: id.shelf });
  await lib.api('GET', '/moving');
  expect((await lib.api('GET', '/shelves')).items.filter(s => s.tipo === 'scatola')).toEqual([]);
  await app.open('/trasloco/1');
  await expect(figure(app, 'rimasti in scatola')).toHaveText('0');
});
