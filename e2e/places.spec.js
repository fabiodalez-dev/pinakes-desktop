// Places inside places, and putting things on them by reading codes.
const { test, expect } = require('./lib');
test.describe.configure({ mode: 'serial' });
const row = (app, name) => app.locator('#posti tbody tr').filter({ has: app.getByRole('link', { name, exact: true }) });
const names = app => app.locator('#posti tbody a').allTextContents();
const id = {};

test('a box is made on a shelf and moved to another room with what is in it', async ({ app, lib }) => {
  id.shelf = (await lib.api('POST', '/shelves', { stanza: 'Studio', scaffale: 'Alta', mensola: '2' })).id;
  await lib.api('POST', '/shelves', { nome: 'Tavernetta', tipo: 'stanza' });
  await app.open('/scaffali');
  await expect.poll(() => names(app)).toEqual(['Studio', 'Alta', '2', 'Tavernetta']);
  await row(app, '2').getByRole('button', { name: /Aggiungi un posto dentro/ }).click();
  const d = app.getByRole('dialog');
  await expect(d.getByLabel('Tipo')).toHaveValue('scatola');
  await d.getByLabel('Nome').fill('Fumetti');
  await d.getByRole('button', { name: 'Salva' }).click();
  await expect.poll(() => names(app)).toEqual(['Studio', 'Alta', '2', 'Fumetti', 'Tavernetta']);
  const box = (await lib.api('GET', '/shelves')).items.find(s => s.nome === 'Fumetti').id;
  const b = (await lib.api('POST', '/books', { titolo: 'Corto Maltese', posizione_id: box })).id;
  await app.open('/scaffali');
  await expect(row(app, 'Studio').locator('.num')).toHaveText('1');
  await row(app, 'Fumetti').getByRole('button', { name: /Modifica/ }).click();
  await d.getByLabel('Dentro').selectOption({ label: 'Tavernetta' });
  await d.getByRole('button', { name: 'Salva' }).click();
  await expect.poll(() => names(app)).toEqual(['Studio', 'Alta', '2', 'Tavernetta', 'Fumetti']);
  expect((await lib.api('GET', '/books/' + b)).posizione).toBe('Tavernetta · Fumetti');
  // filtering by the room finds what is in the box
  await app.open('/libri?posizione=' + (await lib.api('GET', '/shelves')).items.find(s => s.nome === 'Tavernetta').id);
  await expect(app.locator('main')).toContainText('Corto Maltese');
});
test('a room goes before another with all its own, from the keyboard', async ({ app }) => {
  await app.open('/scaffali');
  const up = row(app, 'Tavernetta').getByRole('button', { name: /Sposta su/ });
  await up.focus(); await app.keyboard.press('Enter');
  await expect.poll(() => names(app)).toEqual(['Tavernetta', 'Fumetti', 'Studio', 'Alta', '2']);
  await expect(up).toBeFocused();
  await app.reload();
  await expect.poll(() => names(app)).toEqual(['Tavernetta', 'Fumetti', 'Studio', 'Alta', '2']);
});
test('three names are still enough, and from there one reaches the other kinds', async ({ app, lib }) => {
  await app.open('/scaffali');
  await app.getByRole('button', { name: 'Nuova posizione' }).click();
  const d = app.getByRole('dialog');
  await d.getByLabel('Stanza').fill('Studio'); await d.getByLabel('Scaffale').fill('Alta'); await d.getByLabel('Mensola').fill('3');
  await d.getByRole('button', { name: 'Salva' }).click();
  await expect(row(app, '3')).toBeVisible();
  await app.getByRole('button', { name: 'Nuova posizione' }).click();
  await d.getByRole('button', { name: /Una casa, una scatola/ }).click();
  await d.getByLabel('Nome').fill('Mare'); await d.getByLabel('Tipo').selectOption('casa');
  await d.getByRole('button', { name: 'Salva' }).click();
  await expect(row(app, 'Mare')).toBeVisible();
  // the room goes in the house, and the shelf in it says so
  await row(app, 'Studio').getByRole('button', { name: /Modifica/ }).click();
  await d.getByLabel('Dentro').selectOption({ label: 'Mare' });
  await d.getByRole('button', { name: 'Salva' }).click();
  await expect(d).toHaveCount(0);
  expect((await lib.api('GET', '/shelves/' + id.shelf)).percorso).toBe('Mare · Studio · Alta · 2');
  await app.open('/scaffali/' + id.shelf);
  await expect(app.locator('h1')).toHaveText('Mare · Studio · Alta · 2');
});
test('the label of a shelf, then the items, then a change of mind', async ({ app, lib }) => {
  const a = (await lib.api('POST', '/books', { titolo: 'Primo', isbn13: '9788807900389' })).id, b = (await lib.api('POST', '/books', { titolo: 'Secondo' })).id;
  const code = n => String(n).padStart(6, '0'), at = async i => { const x = await lib.api('GET', '/books/' + i); return [x.posizione_id, x.posizione_progressiva]; };
  await app.open('/scaffali');
  await app.getByRole('link', { name: 'Sposta leggendo i codici' }).click();
  const f = app.getByRole('textbox', { name: 'Codice dello scaffale o del titolo' }), says = app.locator('main [role=status]');
  await expect(f).toBeFocused();
  // a reader types the code and presses Enter
  const read = async c => { await f.pressSequentially(c); await app.keyboard.press('Enter'); };
  await read('9788807900389');
  await expect(app.locator('#toasts')).toContainText('Leggi prima l’etichetta di uno scaffale.');
  await read(`POS-${code(id.shelf)}`);
  await expect(app.getByLabel('Destinazione')).toHaveValue(String(id.shelf));
  await read(`LIB-${code(b)}`); await read('9788807900389');
  await expect(app.locator('#mosse tbody tr')).toHaveCount(2);
  await expect(app.locator('#mosse tbody tr').first()).toContainText('senza posto');
  await expect(says).toContainText('«Primo» ora è in Mare · Studio · Alta · 2 · 2.');
  expect([await at(b), await at(a)]).toEqual([[id.shelf, 1], [id.shelf, 2]]);
  await read('LIB-999999');
  await expect(says).toContainText('Nessuna scheda ha il codice LIB-999999.');
  // leaving the page does not lose the way back
  await app.getByRole('link', { name: 'Primo' }).click(); await app.goBack();
  await expect(app.locator('#mosse')).toContainText('Spostati: 2');
  await app.getByRole('button', { name: 'Annulla tutto' }).click();
  await expect(says).toContainText('Rimessi dov’erano: 2.');
  expect([(await at(b))[0], (await at(a))[0]]).toEqual([null, null]);
});
test('the code of a shelf opens it, whether written or read as an address', async ({ app }) => {
  for (const c of [`POS-${id.shelf}`, `http://192.168.1.9:8123/#/c/POS-${id.shelf}`]) {
    await app.open('/catalogo');
    await app.locator('#trova input').fill(c); await app.keyboard.press('Enter');
    await expect(app).toHaveURL(new RegExp(`#/scaffali/${id.shelf}$`));
  }
  await app.goto(app.url().split('#')[0] + '#/c/LIB-999999');
  await expect(app.locator('main')).toContainText('Nessuna scheda ha questo codice.');
});
test('labels with a square code, remembered for the next time', async ({ app }) => {
  await app.open('/scaffali/' + id.shelf);
  for (const [label, ends] of [['barre', 'qr'], ['qr', 'qr']]) {
    await app.getByRole('button', { name: 'Etichetta del posto' }).click();
    const d = app.getByRole('dialog');
    await expect(d.getByLabel('Tipo di codice')).toHaveValue(label);
    await d.getByLabel('Tipo di codice').selectOption(ends);
    const pdf = await app.save_(() => d.getByRole('button', { name: 'Crea il PDF' }).click());
    expect(pdf.subarray(0, 4).toString()).toBe('%PDF');
    await expect(d).toHaveCount(0);
  }
});
test('on a narrow screen nothing leaves the page', async ({ app }) => {
  await app.setViewportSize({ width: 420, height: 800 });
  for (const p of ['/scaffali', '/scaffali/' + id.shelf, '/scaffali/sposta', '/persone', '/banco']) {
    await app.open(p);
    expect(await app.evaluate(() => document.documentElement.scrollWidth <= innerWidth && document.querySelector('#main').scrollWidth <= document.querySelector('#main').clientWidth), p).toBe(true);
  }
});

test('a shelf put in another order goes back to the one made by hand', async ({ app, lib }) => {
  const s = (await lib.api('POST', '/shelves', { stanza: 'Soffitta', scaffale: 'Z' })).id, ids = [];
  for (const titolo of ['Terzo per titolo', 'Primo per titolo', 'Secondo per titolo']) ids.push((await lib.api('POST', '/books', { titolo, posizione_id: s })).id);
  await lib.api('PUT', `/shelves/${s}/order`, { ids });
  const order = async () => (await lib.api('GET', `/books?posto=${s}&sort=posizione`)).items.map(b => b.titolo);
  await app.open(`/scaffali/${s}`);
  await app.getByRole('button', { name: 'Titolo', exact: true }).click();
  await app.toast('Scaffale riordinato.');
  expect(await order()).toEqual(['Primo per titolo', 'Secondo per titolo', 'Terzo per titolo']);
  await app.locator('#toasts').getByRole('button', { name: 'Annulla' }).click();
  await expect(app.locator('main tbody tr').first()).toContainText('Terzo per titolo');
  expect(await order()).toEqual(['Terzo per titolo', 'Primo per titolo', 'Secondo per titolo']);
});

// ---- checking a shelf, and the room on it ----------------------------------------
const chk = {};
test('a shelf is checked by reading what stands on it: right, missing, out of place, unknown', async ({ app, lib }) => {
  const add = b => lib.api('POST', '/books', b).then(x => x.id), code = n => 'LIB-' + String(n).padStart(6, '0');
  chk.s = (await lib.api('POST', '/shelves', { nome: 'Riscontri', tipo: 'mensola' })).id; chk.o = (await lib.api('POST', '/shelves', { nome: 'Altrove', tipo: 'mensola' })).id;
  chk.a = await add({ titolo: 'Sta qui', isbn13: '9788845292613', posizione_id: chk.s }); chk.b = await add({ titolo: 'Manca', posizione_id: chk.s });
  chk.c = await add({ titolo: 'In giro', posizione_id: chk.s }); chk.d = await add({ titolo: 'Di un altro posto', isbn13: '9788806219352', posizione_id: chk.o });
  chk.e = await add({ titolo: 'Anche lui altrove', posizione_id: chk.o });
  await lib.api('POST', '/loans', { libro_id: chk.c, persona: 'Marta' });
  await app.open(`/scaffali/${chk.s}`);
  // a place never checked says nothing of it
  await expect(app.locator('#riscontrato')).toHaveCount(0);
  await app.getByRole('link', { name: 'Riscontro' }).click();
  await expect(app.locator('main h1')).toHaveText('Riscontro di Riscontri');
  const f = app.getByRole('textbox', { name: 'Codice letto' }), says = app.locator('#letto'), part = k => app.locator(`#r-${k}`);
  await expect(f).toBeFocused();
  await expect(part('mancanti').locator('h2')).toHaveText('Mancanti: 3');
  await expect(part('mancanti')).toContainText('Di questi, in prestito: 1.');
  await expect(part('giusti').locator('h2')).toHaveText('Al loro posto: 0');
  // a reader types the code and presses Enter: each reading is answered at once, in words
  const read = async c => { await f.pressSequentially(c); await app.keyboard.press('Enter'); };
  await read('978-88-452-9261-3');
  await expect(says).toHaveText('A posto: «Sta qui».');
  await expect(says).not.toHaveClass(/male/);
  await read('9788806219352');
  await expect(says).toHaveText('Fuori posto: «Di un altro posto», il suo posto è Altrove.');
  await expect(says).toHaveClass(/male/);
  await read(code(chk.e)); await read('9788804668237'); await read('boh');
  await expect(says).toHaveText('Nessuna scheda ha il codice boh.');
  await read('9788845292613');
  await expect(says).toHaveText('Già letto: 9788845292613.');
  await expect(part('giusti').locator('h2')).toHaveText('Al loro posto: 1');
  await expect(part('mancanti').locator('li b')).toHaveText(['Manca', 'In giro']);
  await expect(part('fuori').locator('h2')).toHaveText('Fuori posto: 2');
  await expect(part('sconosciuti').locator('h2')).toHaveText('Sconosciuti: 2');
  await expect(part('sconosciuti').locator('li').first()).toContainText('ISBN valido, non in biblioteca');
  await expect(part('doppi')).toContainText('letto 2 volte · 1 copia in biblioteca');
  // nothing was written, and what was read is still there when the page is loaded again
  expect((await lib.api('GET', `/shelves/${chk.s}`)).riscontro_il).toBeUndefined();
  await app.reload();
  await expect(part('fuori').locator('h2')).toHaveText('Fuori posto: 2');
  await expect(app.locator('#letto')).toHaveText('Codici letti finora: 6.');
  // a reading made by mistake is taken off
  await part('sconosciuti').getByRole('button', { name: 'Togli la lettura: boh' }).click();
  await expect(part('sconosciuti').locator('h2')).toHaveText('Sconosciuti: 1');
});

test('what the check finds is put right from its page, and each thing can be taken back', async ({ app, lib }) => {
  const part = k => app.locator(`#r-${k}`), undo = () => app.locator('#toasts').getByRole('button', { name: 'Annulla' }).last().click();
  const at = async i => (await lib.api('GET', '/books/' + i)).posizione_id;
  await app.open(`/scaffali/${chk.s}/riscontro`);
  // another window, another session of reading: the same codes again
  for (const c of ['9788845292613', '9788806219352', 'LIB-' + String(chk.e).padStart(6, '0'), '9788804668237']) { await app.getByRole('textbox', { name: 'Codice letto' }).fill(c); await app.keyboard.press('Enter'); await expect(app.locator('#letto')).toContainText(/«|codice/); }
  await expect(part('fuori').locator('h2')).toHaveText('Fuori posto: 2');
  // one is moved here, and goes back
  await part('fuori').locator('li', { hasText: 'Di un altro posto' }).getByRole('button', { name: 'Sposta qui' }).click();
  await app.toast('«Di un altro posto» ora sta qui.');
  await expect(part('giusti').locator('h2')).toHaveText('Al loro posto: 2');
  expect(await at(chk.d)).toBe(chk.s);
  await undo();
  await expect(part('fuori').locator('h2')).toHaveText('Fuori posto: 2');
  expect(await at(chk.d)).toBe(chk.o);
  // all of them together
  await app.getByRole('button', { name: 'Sposta qui tutti' }).click();
  await app.toast('Spostati qui: 2');
  await expect(part('giusti').locator('h2')).toHaveText('Al loro posto: 3');
  expect([await at(chk.d), await at(chk.e)]).toEqual([chk.s, chk.s]);
  // where a missing one is thought to be: on loan it is not offered as lost
  const d = app.getByRole('dialog');
  await part('mancanti').locator('li', { hasText: 'In giro' }).getByRole('button', { name: 'Cerca' }).click();
  await expect(d).toContainText('Risulta in prestito a Marta.');
  await expect(d.getByRole('button', { name: 'Segna come persa' })).toHaveCount(0);
  await d.getByRole('button', { name: 'Chiudi' }).click();
  // lost only by choosing it, and saying so twice
  await part('mancanti').locator('li', { hasText: 'Manca' }).getByRole('button', { name: 'Cerca' }).click();
  await expect(d).toContainText('Non risulta in prestito e non ce ne sono altre copie');
  await d.getByRole('button', { name: 'Segna come persa' }).click();
  await expect(d).toContainText('Segnare come persa questa copia di «Manca»?');
  await d.getByRole('button', { name: 'Annulla' }).click();
  await expect(d).toHaveCount(0);
  expect((await lib.api('GET', '/books/' + chk.b)).esemplari[0].stato).toBe('');
  await part('mancanti').locator('li', { hasText: 'Manca' }).getByRole('button', { name: 'Cerca' }).click();
  await d.getByRole('button', { name: 'Segna come persa' }).click();
  await d.getByRole('button', { name: 'Segna come persa' }).click();
  await app.toast('Copia segnata come persa.');
  await expect(part('mancanti').locator('li b')).toHaveText(['In giro']);
  expect((await lib.api('GET', '/books/' + chk.b)).esemplari[0].stato).toBe('persa');
  await undo();
  await expect(part('mancanti').locator('li b')).toHaveText(['Manca', 'In giro']);
  expect((await lib.api('GET', '/books/' + chk.b)).esemplari[0].stato).toBe('');
  // a valid ISBN that is not in the library waits to be added, with the other codes read for later
  await part('sconosciuti').getByRole('button', { name: 'Aggiungi' }).click();
  await app.toast('Messo tra i codici da aggiungere.');
  await expect(part('sconosciuti').getByRole('link', { name: 'In attesa di essere aggiunto' })).toBeVisible();
  expect((await lib.api('GET', '/scan/queue')).items).toEqual(['9788804668237']);
});

test('concluding a check writes on the place when it was made and what it found', async ({ app, lib }) => {
  await app.open(`/scaffali/${chk.s}/riscontro`);
  for (const c of ['9788845292613', '9788806219352', 'LIB-' + String(chk.e).padStart(6, '0'), '9788804668237', '9788845292613']) { await app.getByRole('textbox', { name: 'Codice letto' }).fill(c); await app.keyboard.press('Enter'); }
  await expect(app.locator('#r-giusti h2')).toHaveText('Al loro posto: 3');
  await expect(app.locator('#r-doppi h2')).toHaveText('Letti più volte: 1');
  await app.getByRole('button', { name: 'Concludi' }).click();
  await app.toast('Riscontro concluso.');
  await expect(app.locator('main h1')).toHaveText('Riscontri');
  await expect(app.locator('#riscontrato')).toHaveText(/^Riscontrato il \d+ \S+ \d{4}: 3 a posto, 1 mancante, 1 in prestito e 1 codice sconosciuto\.$/);
  const p = await lib.api('GET', `/shelves/${chk.s}`);
  expect(JSON.parse(p.riscontro_esito)).toEqual({ giusti: 3, mancanti: 1, in_prestito: 1, fuori_posto: 0, sconosciuti: 1, doppi: 1 });
  // the readings are over with it
  await app.open(`/scaffali/${chk.s}/riscontro`);
  await expect(app.locator('#letto')).toHaveText('Niente di letto, per ora: tutto quello che sta qui è ancora da trovare.');
  // in the list of places, a date and nothing more; and only where a check was made
  await app.open('/scaffali');
  await expect(row(app, 'Riscontri')).toContainText(/Riscontro: \d+ \S+ \d{4}/);
  await expect(row(app, 'Altrove')).not.toContainText('Riscontro');
  // readings can be thrown away and taken back; concluding too
  await app.open(`/scaffali/${chk.s}/riscontro`);
  const f = app.getByRole('textbox', { name: 'Codice letto' });
  await f.fill('9788845292613'); await app.keyboard.press('Enter');
  await expect(app.locator('#r-giusti h2')).toHaveText('Al loro posto: 1');
  await app.getByRole('button', { name: 'Azzera le letture' }).click();
  await expect(app.locator('#r-giusti h2')).toHaveText('Al loro posto: 0');
  await app.locator('#toasts').getByRole('button', { name: 'Annulla' }).last().click();
  await expect(app.locator('#r-giusti h2')).toHaveText('Al loro posto: 1');
  await lib.api('PUT', `/shelves/${chk.s}/check`, { ripristina: { riscontro_il: '2026-01-03', riscontro_esito: '{"giusti":41,"mancanti":2}' } });
  await app.getByRole('button', { name: 'Concludi' }).click();
  await expect(app.locator('#riscontrato')).toContainText('1 a posto');
  await app.locator('#toasts').getByRole('button', { name: 'Annulla' }).last().click();
  await expect(app.locator('#riscontrato')).toHaveText('Riscontrato il 3 gen 2026: 41 a posto e 2 mancanti.');
});

test('a shelf with a width says about how full it is, and on what the estimate stands', async ({ app, lib }) => {
  const s = (await lib.api('POST', '/shelves', { nome: 'Misurata', tipo: 'mensola' })).id;
  await lib.api('POST', '/books', { titolo: 'Con le misure', dimensioni: '24 x 17 x 3 cm', copie_totali: 2, posizione_id: s });
  await lib.api('POST', '/books', { titolo: 'Con le pagine', numero_pagine: 300, posizione_id: s });
  await lib.api('POST', '/books', { titolo: 'Un disco', tipo_media: 'disco', formato: 'LP', posizione_id: s });
  await app.open(`/scaffali/${s}`);
  // no width, nothing said
  await expect(app.locator('#spazio')).toHaveCount(0);
  await app.getByRole('button', { name: 'Larghezza' }).click();
  const d = app.getByRole('dialog');
  await d.getByLabel('Larghezza utile, in centimetri').fill('0'); await d.getByRole('button', { name: 'Salva' }).click();
  await expect(d.locator('[role=alert]')).toHaveText('Scrivi la larghezza in centimetri, maggiore di zero.');
  await d.getByLabel('Larghezza utile, in centimetri').fill('80'); await d.getByRole('button', { name: 'Salva' }).click();
  const room = app.locator('#spazio');
  await expect(room).toContainText('circa 8 cm occupati su 80 · circa 72 cm liberi');
  await expect(room).toContainText('Stima su 4 copie: 2 con le misure scritte nella scheda, 1 dalle pagine, 1 dal tipo di oggetto.');
  await expect(room.locator('progress')).toHaveAttribute('value', '8.3');
  // too much on it
  await lib.api('PUT', `/shelves/${s}/width`, { larghezza_cm: 6 });
  await app.reload();
  await expect(room).toContainText('circa 8 cm occupati su 6 · circa 2 cm in più del posto');
  // the width is in the dialog of the place too, for what holds spines; a room has none
  await app.open('/scaffali');
  await row(app, 'Misurata').getByRole('button', { name: /^Modifica/ }).click();
  await expect(d.getByLabel('Larghezza utile, in centimetri')).toHaveValue('6');
  await d.getByLabel('Larghezza utile, in centimetri').fill('62.5');
  await d.getByRole('button', { name: 'Salva' }).click();
  await expect(d).toHaveCount(0);
  expect((await lib.api('GET', `/shelves/${s}`)).larghezza_cm).toBe(62.5);
  await row(app, 'Tavernetta').getByRole('button', { name: /^Modifica/ }).click();
  await expect(d.getByLabel('Nome')).toHaveValue('Tavernetta');
  await expect(d.getByLabel('Larghezza utile, in centimetri')).toBeHidden();
  await d.getByLabel('Tipo').selectOption('scatola');
  await expect(d.getByLabel('Larghezza utile, in centimetri')).toBeVisible();
  await d.getByRole('button', { name: 'Annulla' }).click();
});
