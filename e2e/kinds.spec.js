// Kinds of items and fields made at home, comics and games: by the clicks a person makes.
const { test, expect } = require('./lib.js');
test.describe.configure({ mode: 'serial' });
const box = (p, l) => p.getByLabel(l, { exact: true });
const row = (p, name) => p.locator('tbody tr', { hasText: name });
let stamp;

test('a kind of its own: made in the settings, then like the others', async ({ app }) => {
  await app.open('/impostazioni');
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
  await expect(app.locator('main')).toContainText('Le mie partite');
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
