// Kinds of items and fields made at home, comics and games: by the clicks a person makes.
const { test, expect } = require('./lib.js');
test.describe.configure({ mode: 'serial' });
const box = (p, l) => p.getByLabel(l, { exact: true });
const row = (p, name) => p.locator('tbody tr', { hasText: name });
let stamp;

test('a kind of its own: made in the settings, then like the others', async ({ app }) => {
  await app.open('/impostazioni?s=strumenti');
  await app.getByRole('link', { name: 'Apri tipi e campi' }).click();
  await expect(app.locator('h1')).toHaveText('Tipi e campi');
  // the ones of the program are not to be touched
  await expect(row(app, 'Libro').getByRole('button')).toHaveCount(0);
  await app.getByRole('button', { name: 'Nuovo tipo' }).click();
  const d = app.locator('dialog');
  await box(d, 'Nome').fill('Francobollo');
  await box(d, 'Disegno').selectOption({ label: 'Francobollo' });
  await box(d, 'Forma della copertina').selectOption('larga');
  await d.getByLabel('Paese').check();
  await d.getByRole('button', { name: 'Salva' }).click();
  await app.toast('Salvato.');
  await expect(row(app, 'Francobollo')).toBeVisible();
  // it is among the things to add, and its form asks what it was told to ask
  await app.open('/aggiungi');
  await app.getByRole('link', { name: 'Francobollo' }).click();
  await expect(app.locator('h1')).toHaveText('Nuovo: Francobollo');
  await expect(box(app, 'Paese')).toBeVisible();
  await expect(box(app, 'ISBN-13')).toBeHidden();
  await expect(box(app, 'Pagine')).toBeHidden();
  await expect(box(app, 'Interpreti')).toBeHidden();
  await box(app, 'Titolo').fill('Gronchi rosa'); await box(app, 'Paese').fill('Italia');
  await app.getByRole('button', { name: 'Aggiungi alla biblioteca' }).click();
  await expect(app.locator('h1')).toContainText('Gronchi rosa');
  stamp = app.url().match(/libro\/(\d+)/)[1];
  await expect(app.locator('main')).toContainText('Francobollo');
  await expect(app.locator('main .cop.larga').first()).toBeVisible();
});
test('the kind filters the list, and has its place in the overview and in the page to read', async ({ app, lib }) => {
  await lib.api('POST', '/books', { titolo: 'Un libro' });
  await app.open('/libri');
  await app.getByRole('button', { name: 'Filtri' }).click();
  await box(app, 'Tipo').selectOption({ label: 'Francobollo' });
  await app.locator('#filtri').getByRole('button', { name: 'Applica' }).click();
  await expect(app.locator('main')).toContainText('Gronchi rosa');
  await expect(app.locator('main')).not.toContainText('Un libro');
  await app.open('/');
  await expect(app.getByRole('navigation', { name: 'Tipo' }).getByRole('link', { name: /Francobollo\s*1/ })).toBeVisible();
  await app.open(`/scheda/${stamp}`);
  await expect(app.locator('main')).toContainText('Francobollo');
});
test('fields of its own: written, shown, filtered, put in order', async ({ app, lib }) => {
  await app.open('/tipi');
  const d = app.locator('dialog'), make = async (name, kind, more) => {
    await app.getByRole('button', { name: 'Nuovo campo' }).click();
    await box(d, 'Nome').fill(name); await box(d, 'Che cosa contiene').selectOption({ label: kind });
    if (more) await more();
    await d.getByRole('button', { name: 'Salva' }).click();
    await expect(row(app, name)).toBeVisible();
  };
  await make('Pagato', 'Numero');
  await make('Conservazione', 'Scelta da un elenco', async () => { await box(d, 'Le scelte').fill('Nuovo\nUsato'); await box(d, 'Per quali elementi').selectOption({ label: 'Francobollo' }); });
  await make('Regalo', 'Sì o no');
  await app.getByRole('button', { name: 'Sposta su: Regalo' }).click();
  await expect(app.locator('#miei tbody tr').nth(1)).toContainText('Regalo');
  await app.open(`/libro/${stamp}/modifica`);
  await box(app, 'Pagato').fill('12,50'); await box(app, 'Conservazione').selectOption('Usato'); await box(app, 'Regalo').selectOption({ label: 'No' });
  await app.getByRole('button', { name: 'Salva', exact: true }).click();
  await expect(app.locator('h1')).toContainText('Gronchi rosa');
  for (const s of ['12,5', 'Usato']) await expect(app.locator('main')).toContainText(s);
  // one for stamps is not asked of a book
  const other = await lib.api('POST', '/books', { titolo: 'Altro libro', campi: { 1: 3 } });
  await app.open(`/libro/${other.id}/modifica`);
  await expect(box(app, 'Pagato')).toHaveValue('3');
  await expect(box(app, 'Conservazione')).toBeHidden();
  await app.open('/libri');
  await app.getByRole('button', { name: 'Filtri' }).click();
  await box(app, 'Pagato, da').fill('10');
  await box(app, 'Pagato, da').press('Enter');
  await expect(app.locator('main')).toContainText('Gronchi rosa');
  await expect(app.locator('main')).not.toContainText('Altro libro');
  await app.open('/libri?sort=campo_1&dir=asc');
  const said = await app.locator('main').innerText();
  expect(said.indexOf('Altro libro')).toBeLessThan(said.indexOf('Gronchi rosa'));
});
test('a kind in use goes only when its items have another one', async ({ app, lib }) => {
  await app.open('/tipi');
  await app.getByRole('button', { name: 'Elimina: Francobollo' }).click();
  const d = app.locator('dialog');
  await d.getByRole('button', { name: 'Elimina' }).click();
  await box(d, 'Nuovo tipo').selectOption({ label: 'Altro' });
  await d.getByRole('button', { name: 'Sposta ed elimina' }).click();
  await app.toast('Salvato.');
  await expect(row(app.locator('#tipi'), 'Francobollo')).toHaveCount(0);
  const b = await lib.api('GET', `/books/${stamp}`);
  expect([b.titolo, b.tipo_media, b.paese]).toEqual(['Gronchi rosa', 'altro', 'Italia']);
});

/** What the library answers of a catalogue: its own tests say how it comes to it. */
const answers = (app, items, libro) => app.route(/\/api\/lookup/, r => r.fulfill({ json: r.request().url().includes('/search') ? { items } : { libro, posseduto: null, fonti: ['wikidata'] } }));
test('a board game, found by its title', async ({ app }) => {
  await answers(app, [{ rif: 'wikidata:Q1', titolo: 'I coloni', autore: 'Ada Neri', anno: 1995 }], { titolo: 'I coloni', tipo_media: 'gioco', giocatori: '3-4', durata_minuti: 75, classificazione_eta: '10+', autori: [{ nome: 'Ada Neri', ruolo: 'principale' }] });
  await app.open('/aggiungi');
  await app.locator('main').getByRole('link', { name: 'Gioco da tavolo' }).click();
  await box(app, 'Titolo del gioco').fill('coloni');
  await app.keyboard.press('Enter');
  await expect(app.locator('#ris thead')).toContainText('Ideatore');
  await app.locator('#ris [data-i]').click();
  await expect(app.locator('.trovato')).toContainText('Giocatori: 3-4');
  await app.getByRole('button', { name: 'Aggiungi alla biblioteca' }).click();
  await app.toast('Aggiunto: I coloni');
  await app.open('/libri?media=gioco');
  await app.locator('main a', { hasText: 'I coloni' }).first().click();
  await expect(app.locator('h1')).toContainText('I coloni');
  await expect(app.locator('main h2', { hasText: /^Partite$/ })).toBeVisible();
  await app.getByRole('button', { name: 'Aggiungi una partita' }).click();
  await app.keyboard.press('Escape');
});
test('a video game by hand has a platform, not pages', async ({ app }) => {
  await app.open('/nuovo?tipo=videogioco');
  await expect(app.locator('h1')).toHaveText('Nuovo videogioco');
  await expect(box(app, 'Pagine')).toBeHidden();
  await box(app, 'Titolo').fill('La torre'); await box(app, 'Piattaforma').fill('Nintendo 64');
  await box(app, 'Stato').selectOption({ label: 'In gioco' });
  await app.getByRole('button', { name: 'Aggiungi alla biblioteca' }).click();
  await expect(app.locator('main')).toContainText('Nintendo 64');
});
test('comics: who did what, the arc, and the issues that are missing', async ({ app, lib }) => {
  await app.open('/nuovo?tipo=fumetto');
  await box(app, 'Titolo').fill('Saga 1');
  await app.locator('#persone [data-nome]').first().fill('Fiona Staples');
  await app.locator('#persone [data-ruolo]').first().selectOption({ label: 'Disegnatore' });
  await box(app, 'Arco narrativo').fill('La fuga'); await box(app, 'Personaggi').fill('Alana, Marko');
  await box(app, 'Collana').fill('Saga'); await box(app, 'Numero nella collana').fill('1');
  await app.getByRole('button', { name: 'Aggiungi alla biblioteca' }).click();
  for (const s of ['Disegnatore', 'Fiona Staples', 'La fuga', 'Alana, Marko']) await expect(app.locator('main')).toContainText(s);
  await lib.api('POST', '/books', { titolo: 'Saga 3', tipo_media: 'fumetto', collana: 'Saga', numero_serie: '3' });
  const s = (await lib.api('GET', '/series')).items.find(x => x.nome === 'Saga');
  await app.open(`/serie/${s.id}`);
  await expect(app.locator('main')).toContainText('Manca il numero 2.');
});
test('without the key, comics are looked for as books, and the page says how to have more', async ({ app }) => {
  await app.open('/aggiungi?tipo=fumetto');
  await expect(app.locator('main')).toContainText('Con una chiave gratuita di Comic Vine');
  await answers(app, [], { titolo: 'Il fu Mattia Pascal a fumetti', tipo_media: 'libro', isbn13: '9788807900389' });
  await box(app, 'ISBN, serie e numero').fill('9788807900389');
  await app.keyboard.press('Enter');
  await app.getByRole('button', { name: 'Controlla prima' }).click();
  await expect(box(app, 'Tipo')).toHaveValue('fumetto');
});

const specific = {
  numero_pagine: 220, numero_catalogo: 'LP 100', paese: 'Italia', durata_minuti: 94, interpreti: 'Elena Bassi',
  tracce: 'Prologo\nEpilogo', sottotitoli: 'Italiano', classificazione_eta: '12+', codice_regione: 'B',
  piattaforma: 'PC', giocatori: '2-4', personaggi: 'Alda, Pio', arco: 'Il viaggio',
};
const isbn = n => {
  const digits = '9781234567' + String(n).padStart(2, '0');
  const sum = [...digits].reduce((s, d, i) => s + d * (i % 2 ? 3 : 1), 0);
  return digits + (10 - sum % 10) % 10;
};

for (const [index, kind] of ['libro', 'disco', 'audiolibro', 'dvd', 'fumetto', 'videogioco', 'gioco', 'altro'].entries()) {
  test(`create, edit and reopen all type-specific fields for ${kind}`, async ({ app, lib }) => {
    const { items, mostra } = await lib.api('GET', '/types');
    const keys = items.find(x => x.codice === kind).mostra;
    const field = k => app.locator(`main form [name="${k}"]`);
    const shelf = (await lib.api('GET', '/shelves')).items[0] || await lib.api('POST', '/shelves', { scaffale: 'Casa' });
    const check = async () => {
      await expect(field('tipo_media')).toHaveValue(kind);
      const visible = await app.locator('main form :is(.carta,#film) [name]:visible').evaluateAll(nodes => nodes.map(n => n.name).sort());
      expect(visible).toEqual(keys.flatMap(k => k === 'isbn' ? ['isbn10', 'isbn13', 'issn'] : [k]).sort());
      expect(mostra.sort()).toEqual(['isbn', ...Object.keys(specific)].sort());
    };
    await app.open('/nuovo?tipo=' + kind);
    await check();
    const special = app.locator('#specifici [name]:visible');
    const names = await special.evaluateAll(fields => fields.map(f => f.name.slice(6)));
    expect(names.length).toBeGreaterThan(0);
    let id;
    for (const edit of [false, true]) {
      const extra = Object.fromEntries(names.map(k => [k, (edit ? 'Modifica ' : 'Primo ') + k]));
      for (const [k, v] of Object.entries(extra)) await field('extra_' + k).fill(v);
      const expected = { titolo: 'Prova ' + kind + (edit ? ' aggiornata' : ''), posizione_progressiva: edit ? 5 : 3, descrizione: edit ? 'Seconda descrizione' : 'Prima descrizione' };
      for (const key of keys) {
        if (key === 'isbn') {
          expected.isbn13 = isbn(index * 2 + Number(edit));
          expected.issn = edit ? '2049-3630' : '0378-5955';
        } else {
          const v = specific[key];
          expected[key] = edit ? typeof v === 'number' ? v + 1 : v + ' bis' : v;
        }
      }
      await field('posizione_id').selectOption(String(shelf.id));
      for (const [k, v] of Object.entries(expected)) await field(k).fill(String(v));
      const ids = { discogs_master: edit ? '98765' : '12345', mb_gruppo: edit ? 'b64ccced-8346-4c62-9eaa-554b7d53772f' : '8a827fa9-2fdc-4a2d-bcb9-536af0c075f3' };
      if (kind === 'disco') for (const [k, v] of Object.entries(ids)) await field('id_' + k).fill(v);
      await field('preferito').setChecked(!edit);
      await field('da_ricontrollare').setChecked(!edit);
      await app.locator('main form .azioni button.p').click();
      await expect(app.locator('h1')).toContainText(expected.titolo);
      id ??= app.url().match(/libro\/(\d+)/)[1];
      const saved = await lib.api('GET', '/books/' + id);
      expect(saved).toMatchObject({ ...expected, extra, tipo_media: kind, posizione_id: shelf.id, preferito: Number(!edit), da_ricontrollare: Number(!edit) });
      await app.open(`/libro/${id}/modifica`);
      await check();
      expect(await special.evaluateAll(fields => Object.fromEntries(fields.map(f => [f.name.slice(6), f.value])))).toEqual(extra);
      if (kind === 'disco') for (const [k, v] of Object.entries(ids)) await expect(field('id_' + k)).toHaveValue(v);
      if (expected.isbn13) await expect(field('isbn10')).toHaveValue(/^[0-9X]{10}$/);
      for (const [k, v] of Object.entries(expected)) await expect(field(k)).toHaveValue(String(v));
    }
    await app.open(`/scheda/${id}`);
    const details = await app.locator('.dati-opera').allTextContents();
    for (const name of names) expect(details.join(' ')).toContain('Modifica ' + name);
  });
}

test('the editor covers the writable API schema and a local cover can be replaced', async ({ app, lib }) => {
  await lib.api('POST', '/readers', { nome: 'Paola' });
  const schema = (await lib.api('GET', '/api/openapi.json')).components.schemas.Item.properties;
  await app.open('/aggiungi');
  await app.locator('.chips a[href*="tipo=audiolibro"]').click();
  await expect(box(app, 'Tipo')).toHaveValue('audiolibro');
  await box(app, 'Titolo').fill('La voce');
  const aliases = { genere_id: 'genere', collana_id: 'collana', editori: 'editore' };
  let path, cover;
  for (const edit of [false, true]) {
    await app.locator('#tutti-campi').check();
    await app.locator('#dettagli summary').click();
    await app.locator('[name=is_desiderata]').check();
    await expect(app.locator('[name=desidera]')).toBeVisible();
    const names = await app.locator('main form [name]:visible').evaluateAll(ns => ns.map(n => n.name));
    const missing = Object.keys(schema).filter(k => !schema[k].readOnly && k !== 'autori' && !names.includes(aliases[k] || k));
    expect(missing).toEqual([]);
    await expect(app.locator('#persone [data-ruolo]').first()).toBeVisible();
    await app.locator('[name=desidera]').setChecked(!edit);
    await app.locator('#immagine-copertina summary').click();
    await box(app, 'Immagine dal computer').setInputFiles('ui/icon.png');
    await expect(app.locator('.prova')).toBeVisible();
    await app.locator('main form .azioni button.p').click();
    await expect(app.locator('h1')).toContainText('La voce');
    path ??= app.url().match(/libro\/(\d+)/)[1];
    const b = await lib.api('GET', '/books/' + path);
    expect(b).toMatchObject({ is_desiderata: 1, desidera: Number(!edit) });
    expect(b.copertina).toBeTruthy();
    expect(b.copertina).not.toBe(cover);
    cover = b.copertina;
    await app.open(`/libro/${path}/modifica`);
  }
});

test('all additional catalogue details and external identifiers survive editing', async ({ app, lib }) => {
  await app.open('/nuovo?tipo=altro');
  await box(app, 'Titolo').fill('Dati estesi');
  let id;
  for (const n of ['1', '2']) {
    await app.locator('#tutti-campi').check();
    if (n === '1') await app.locator('#dettagli summary').click();
    const extra = Object.fromEntries('data_pubblicazione physical_description lc_classification other_call_number lccn oclc barcode bcid work_id source file_url audio_url comment note_varie'.split(' ').map(k => [k, k.endsWith('_url') ? 'https://example.org/' + n : k + n]));
    const ids = {
      imdb: 'tt005377' + n, rotten: 'm/film' + n, metacritic: 'movie/film' + n, letterboxd: 'film' + n, tmdb: 'movie/' + n,
      discogs_release: '100' + n, discogs_master: '200' + n, mb_release: '8a827fa9-2fdc-4a2d-bcb9-536af0c075f' + n, mb_gruppo: 'b64ccced-8346-4c62-9eaa-554b7d53772' + n,
      comicvine: '4000-' + n, bgg: n, ol_opera: 'OL' + n + 'W', goodreads: n, worldcat: n, librarything: n, google_books: 'zyTCAlFPjgY' + n, wikidata: 'Q' + n, jellyfin: n.repeat(32),
    };
    const fields = [['extra_', extra], ['id_', ids]].flatMap(([prefix, obj]) => Object.entries(obj).map(([k, v]) => [app.locator(`main form [name="${prefix}${k}"]`), v]));
    for (const [field, value] of fields) await field.fill(value);
    await app.locator('main form .azioni button.p').click();
    await expect(app.locator('h1')).toContainText('Dati estesi');
    id ??= app.url().match(/libro\/(\d+)/)[1];
    expect(await lib.api('GET', '/books/' + id)).toMatchObject({ extra, identificatori: ids });
    await app.open(`/libro/${id}/modifica`);
    for (const [field, value] of fields) {
      await expect(field).toBeVisible();
      await expect(field).toHaveValue(value);
    }
  }
});

test('specific details can be filled from the ISBN without changing written values', async ({ app, lib }) => {
  await app.open('/impostazioni');
  const option = app.locator('[name=metadati_automatici]');
  await expect(option).not.toBeChecked();
  await lib.api('PUT', '/settings', { metadati_automatici: '1' });
  await app.open('/nuovo?tipo=libro');
  await box(app, 'Titolo').fill('La mia edizione');
  await box(app, 'ISBN-13').fill('9788806219352');
  await app.locator('[name=extra_legatura]').fill('Tela blu');
  const pending = Promise.withResolvers();
  await app.route(/\/books\/\d+\/specific$/, async route => {
    await pending.promise;
    await route.continue();
  });
  const filled = app.waitForResponse(r => r.url().endsWith('/specific') && r.request().method() === 'POST' && r.url().match(/books\/\d+\/specific/));
  await app.locator('main form .azioni button.p').click();
  try {
    await expect(app.locator('h1')).toContainText('La mia edizione');
  } finally {
    pending.resolve();
  }
  expect((await filled).ok()).toBeTruthy();
  const b = await lib.api('GET', '/books/' + app.url().split('/').pop());
  expect(b.extra.legatura).toBe('Tela blu');
  expect(Object.keys(b.extra).length).toBeGreaterThan(1);
  await lib.api('PUT', '/settings', { metadati_automatici: '0' });
});
