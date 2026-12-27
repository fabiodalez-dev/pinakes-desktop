// Every page, with something in it, as somebody who cannot see it or cannot use a mouse would find it.
const { AxeBuilder } = require('@axe-core/playwright');
const { test, expect, contrast, sheet } = require('./lib.js');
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
  for (const [giorno, pagine] of [['2025-01-02', 30], ['2025-01-09', 44]]) await lib.api('POST', `/books/${b.id}/sessions`, { giorno, pagine, minuti: 40 });
  await lib.api('POST', '/timer', { azione: 'avvia', libro_id: b.id });
  await lib.api('POST', '/loans', { libro_id: b.id, persona: 'Marta', data_prestito: '2025-01-01', data_scadenza: '2025-02-01' });
  const c = await lib.api('POST', '/books', { titolo: 'Terzo volume', collana: 'Saga', numero_serie: '3', prezzo: 12, stato_lettura: 'letto' });
  await lib.api('PUT', '/series/1', { nome: 'Saga', volumi: 5, gruppo: 'Mondi', ciclo: 'Primo', ordine_ciclo: 1 }); await lib.api('POST', '/series', { nome: 'Saga nuova', gruppo: 'Mondi' });
  ids.l = (await lib.api('GET', '/loans')).items[0].id;
  await lib.api('POST', '/loans/renew', { ids: [ids.l], scadenza: '2025-02-10' }); await lib.api('POST', '/bookings', { libro_id: b.id, persona: 'Bruno' }); await lib.api('POST', '/bookings', { libro_id: c.id, persona: 'Bruno' });
  await lib.api('POST', '/borrowed', { titolo: 'Suo', persona: 'Bruno', dal: '2025-01-02', entro: '2025-01-20' });
  await lib.api('POST', '/types', { nome: 'Francobollo', icona: 'bollo', forma: 'larga', mostra: ['paese'] });
  const own = await lib.api('POST', '/fields', { nome: 'Pagato', tipo: 'numero' });
  await lib.api('PUT', `/books/${b.id}`, { tag: ['Estate'], campi: { [own.id]: 12 } });
  await lib.api('POST', '/tags', { nome: 'Regali', colore: 'giallo' });
  await fetch(`${lib.url}api/books/${b.id}/attachments?nome=scontrino.pdf`, { method: 'POST', body: '%PDF-1.4' });
  for (const n of ['pinocchio.epub', 'dante.pdf']) ids[n] = (await lib.api('POST', '/digital', { libro_id: b.id, percorso: sheet(n) })).id;
  await lib.api('POST', '/readers', { nome: 'Anna', eta: 12, livello: 'presta' });
  await lib.api('POST', '/extensions', { file: require('node:fs').readFileSync(require('node:path').join(__dirname, '../docs/extensions/catalogue.json'), 'utf8'), permessi: ['rete:0', 'importa:1'] });
  const m = (await lib.api('POST', '/periodicals', { titolo: 'La Lanterna', periodicita: 'mensile', editori: [{ nome: 'Edizioni del Molo' }], parole_chiave: 'porti', descrizione: 'Racconti di mare.', sito_web: 'https://lanterna.example' })).id;
  await lib.api('POST', `/periodicals/${m}/generate`, { anno: 2020 });
  const n = (await lib.api('GET', `/periodicals/issues?testata=${m}`)).items.map(f => f.id);
  await lib.api('PUT', '/periodicals/issues/state', { ids: n.slice(0, 8), stato: 'posseduto' }); await lib.api('PUT', '/periodicals/issues/state', { ids: [n[8]], stato: 'reclamato' });
  await lib.api('POST', '/periodicals/subscriptions', { testata_id: m, fornitore: 'L’edicola', scadenza: '2020-12-31', costo: 40 });
  const art = (await lib.api('POST', '/periodicals/articles', { titolo: 'Il guardiano', fascicolo_id: n[0], pagine: '3-9', autori: [{ nome: 'Umberto Eco' }], abstract: 'Un faro.', parole_chiave: 'fari', url: 'https://lanterna.example/1' })).id;
  Object.assign(ids, { m, n: n[0], late: n[9], art });
  const gone = await lib.api('POST', '/books', { titolo: 'Buttato' }); await lib.api('DELETE', `/books/${gone.id}`);
  const { autori: [a], editori: [e] } = await lib.api('GET', `/books/${b.id}`);
  await lib.api('PUT', `/authors/${a.id}`, await lib.api('GET', `/authors/${a.id}/people/Q12807`));
  await lib.api('POST', '/news/sources', { indirizzo: 'https://notizie.example/feed.xml' });
  ids.news = (await lib.api('POST', '/news/issues')).numero;
  Object.assign(ids, { b: b.id, s, a: a.id, e: e.id, p: (await lib.api('GET', '/people')).items[0].id });
};
/** What a page has wrong, in words short enough to be read. */
const wrong = async page => (await new AxeBuilder({ page }).withTags(['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22aa', 'best-practice']).disableRules(['region']).analyze()).violations.map(v => `${v.id} (${v.impact}): ${v.nodes.slice(0, 3).map(n => n.target.join(' ')).join(' | ')}`);

const PAGES = { 'importa da Calibre': '/aggiungi/calibre', 'cartelle seguite': '/aggiungi/cartelle', 'lettori e dispositivi': '/dispositivi', notizie: '/notizie', 'un numero di notizie': () => `/leggi/-${ids.news}`, 'dati di un file': () => `/libro/${ids.b}/file/${ids['pinocchio.epub']}`, 'modifica di un EPUB': () => `/libro/${ids.b}/file/${ids['pinocchio.epub']}/modifica`, 'dati di un PDF': () => `/libro/${ids.b}/file/${ids['dante.pdf']}`, 'un libro da leggere': () => `/leggi/${ids['pinocchio.epub']}`, 'un PDF da leggere': () => `/leggi/${ids['dante.pdf']}`, 'pagina pubblica': '/pagina', amici: '/amici', collegati: '/collegati', estensioni: '/estensioni', 'foto dello scaffale': '/aggiungi/scaffale', 'in tasca': '/catalogo/tasca?d=' + encodeURIComponent('[{"t":"Emma","p":1},{"c":"9788845292613"}]'), serie: '/serie/1', 'serie da vedere': '/catalogo/serie/1', prestito: () => `/prestiti/${ids.l}`, prenotazioni: '/prestiti/attese', 'calendario dei prestiti': '/prestiti/calendario?mese=2025-01', 'presi in prestito': '/prestiti/presi', 'numeri delle letture': '/statistiche/letture', 'arrivi e spese': '/statistiche/arrivi', 'prestiti in cifre': '/statistiche/prestiti', 'schede da completare': '/statistiche/schede', 'collane in cifre': '/statistiche/collane', emeroteca: '/emeroteca', testata: () => `/emeroteca/${ids.m}`, fascicolo: () => `/emeroteca/fascicolo/${ids.n}`, 'fascicolo in ritardo': () => `/emeroteca/fascicolo/${ids.late}`, mancano: '/emeroteca/mancano', abbonamenti: '/emeroteca/abbonamenti', articoli: '/emeroteca/articoli', articolo: () => `/emeroteca/articolo/${ids.art}`, 'nuova testata': '/emeroteca/nuova', 'modifica fascicolo': () => `/emeroteca/fascicolo/${ids.n}/modifica`, 'modifica articolo': () => `/emeroteca/articolo/${ids.art}/modifica`, 'emeroteca da guardare': '/catalogo/emeroteca', 'testata da guardare': () => `/catalogo/emeroteca/${ids.m}`, 'fascicolo da guardare': () => `/catalogo/emeroteca/fascicolo/${ids.n}`, 'articolo da guardare': () => `/catalogo/emeroteca/articolo/${ids.art}`, panoramica: '/', persone: '/persone', persona: () => `/persone/${ids.p}`, banco: () => `/banco?persona=${ids.p}`, sposta: () => `/scaffali/sposta?posto=${ids.s}`, 'tipi e campi': '/tipi', tag: '/archivio/tag', 'nuovo gioco': '/nuovo?tipo=gioco', 'fumetti da cercare': '/aggiungi?tipo=fumetto', catalogo: '/catalogo', editori: '/archivio/editori', collane: '/archivio/collane', 'collane con le copertine': '/collane', 'collane da vedere': '/catalogo/collane', 'autori da vedere': '/catalogo/autori', 'editori da vedere': '/catalogo/editori', 'generi da vedere': '/catalogo/generi', autore: () => `/autore/${ids.a}`, editore: () => `/editore/${ids.e}`, genere: '/genere/1', 'autore da vedere': () => `/catalogo/autore/${ids.a}`, collezione: '/libri', 'quasi trovato': '/libri?q=nome+dela+rossa', desideri: '/desideri', aggiungi: '/aggiungi', raffica: '/aggiungi/raffica', 'a mano': '/nuovo', vista: () => `/scheda/${ids.b}`, scheda: () => `/libro/${ids.b}`, modifica: () => `/libro/${ids.b}/modifica`, prestiti: '/prestiti', archivio: '/archivio', generi: '/archivio/generi', scaffali: '/scaffali', scaffale: () => `/scaffali/${ids.s}`, sistemare: '/sistemare', statistiche: '/statistiche', 'statistiche di un anno': '/statistiche?anno=2025', scambio: '/scambio', impostazioni: '/impostazioni', cestino: '/cestino' };
for (const colorScheme of ['light', 'dark']) for (const [name, to] of Object.entries(PAGES)) {
  test(`${name}, ${colorScheme}: nothing in the way`, async ({ app }) => {
    await app.emulateMedia({ colorScheme });
    await app.open(typeof to === 'function' ? to() : to);
    // the entrance fades in: half drawn, the colours are not the real ones, and a slow machine takes its time
    await app.waitForTimeout(150);
    await app.waitForFunction(() => document.getAnimations().every(a => a.playState !== 'running' || a.effect.getComputedTiming().iterations === Infinity));
    expect(await wrong(app)).toEqual([]);
  });
}
for (const colorScheme of ['light', 'dark']) test(`the panels of a book open, ${colorScheme}`, async ({ app }) => {
  await app.emulateMedia({ colorScheme });
  await app.open(`/leggi/${ids['pinocchio.epub']}`);
  for (const b of ['Indice', 'Cerca nel libro', 'Segnalibri ed evidenziazioni', 'Leggi ad alta voce', 'Aspetto']) {
    await app.getByRole('button', { name: b, exact: true }).click();
    await expect(app.locator('.leggio aside')).toBeVisible();
    expect(await wrong(app), b).toEqual([]);
  }
});
for (const colorScheme of ['light', 'dark']) test(`what is being listened to, ${colorScheme}`, async ({ app, lib }) => {
  const f = await lib.api('POST', '/digital', { libro_id: ids.b, percorso: sheet('zeno.m4b') });
  await app.emulateMedia({ colorScheme });
  await app.open(`/libro/${ids.b}`);
  await app.locator('#digitali').getByRole('button', { name: /^Ascolta/ }).first().click();
  await app.getByRole('button', { name: 'Capitoli e opzioni' }).click();
  await expect(app.locator('#ascolto')).toContainText('Il fumo');
  await app.locator('#ascolto').getByRole('button', { name: 'Pausa' }).click();
  expect(await wrong(app)).toEqual([]);
  await app.locator('#ascolto').getByRole('button', { name: 'Chiudi' }).click();
  await lib.api('DELETE', `/digital/${f.id}`);
});
for (const colorScheme of ['light', 'dark']) test(`dialogs, ${colorScheme}`, async ({ app }) => {
  await app.emulateMedia({ colorScheme });
  await app.open(`/libro/${ids.b}`);
  for (const b of ['Aggiungi una lettura', 'Aggiungi una sessione', 'Aggiungi una nota']) {
    await app.getByRole('button', { name: b }).click();
    expect(await wrong(app)).toEqual([]);
    await app.keyboard.press('Escape');
  }
  await app.getByRole('button', { name: 'Cambia i tag' }).click();
  expect(await wrong(app)).toEqual([]);
  await app.open('/tipi');
  for (const b of ['Nuovo tipo', 'Nuovo campo']) {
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
for (const colorScheme of ['light', 'dark']) test(`a field can be told from the page, ${colorScheme}`, async ({ app }) => {
  await app.emulateMedia({ colorScheme });
  await app.open('/nuovo');
  const [edge, page] = await app.locator('input[name=titolo]').evaluate(i => { i.blur(); return [getComputedStyle(i).borderColor, getComputedStyle(document.body).backgroundColor]; });
  expect(contrast(edge, page)).toBeGreaterThanOrEqual(3);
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

test('reading cards and personal collections in both themes', async ({ app, lib }) => {
  const x = await lib.api('POST', '/collections', { nome: 'Per le vacanze', nota: 'Da portare in viaggio.' });
  await lib.api('POST', '/collections/' + x.id + '/books', { ids: [ids.b] });
  await app.emulateMedia({ reducedMotion: 'reduce' });
  for (const colorScheme of ['light', 'dark']) {
    await app.emulateMedia({ colorScheme });
    await app.open('/catalogo');
    const cards = app.getByRole('button', { name: 'Mostra schede' });
    if (await cards.getAttribute('aria-pressed') !== 'true') await cards.click();
    await expect(app.locator('.schede-lettura h2').first()).toBeVisible();
    expect(await wrong(app)).toEqual([]);
    await app.open('/catalogo/raccolte');
    await expect(app.locator('main .vetrina').first()).toBeVisible();
    expect(await wrong(app)).toEqual([]);
    await app.locator('main .vetrina a', { hasText: 'Per le vacanze' }).click();
    await expect(app.locator('main h1')).toHaveText('Per le vacanze');
    expect(await wrong(app)).toEqual([]);
  }
});

test('the shelf, inspector and personal pages are accessible', async ({ app, lib }) => {
  await lib.api('POST', '/books', { titolo: 'Scaffale di prova', autori: [{ nome: 'Ada' }] });
  await lib.api('PUT', '/settings', { vista: 'scaffale' });
  await app.open('/catalogo');
  await app.locator('#apri-biblioteca').click();
  await expect(app.locator('#biblioteca')).toBeVisible();
  expect(await wrong(app)).toEqual([]);
  await app.keyboard.press('Escape');
  await app.locator('.parete a').first().click();
  await expect(app.locator('.ispettore')).toBeVisible();
  expect(await wrong(app)).toEqual([]);
  for (const path of ['prossimi', 'citazioni', 'scopri', 'pausa']) {
    await app.open('/catalogo/' + path);
    await expect(app.locator('.taccuino')).toBeVisible();
    expect(await wrong(app)).toEqual([]);
  }
});
