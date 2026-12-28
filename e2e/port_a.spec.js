// Tests carried over from Pinakes (docs/TEST-MATRIX.md, "PORT (75 files)"), by a person's clicks.
// Every test names the original file. What does not need the interface is in core/tests/port_a.rs.
const { test, expect, sheet } = require('./lib');
const fs = require('node:fs');
test.describe.configure({ mode: 'default' });
const box = (p, l) => p.getByLabel(l, { exact: true });
const dlg = (p, l) => p.getByRole('dialog').getByLabel(l, { exact: true });
const press = (p, n) => p.getByRole('dialog').getByRole('button', { name: n, exact: true }).click();
const add = p => p.getByRole('button', { name: 'Aggiungi alla biblioteca' }).click();
const saved = async p => { await expect(p).toHaveURL(/#\/libro\/\d+$/); return +p.url().match(/(\d+)$/)[1]; };
const named = async (lib, kind, q) => (await lib.api('GET', `/${kind}?q=${encodeURIComponent(q)}`)).items;
const PNG = Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR4nGP4z8DwHwAFAAH/iZk9HQAAAABJRU5ErkJggg==', 'base64');

// book-create-edit-351.spec.js, book-fields-form.spec.js, scraping-form-25.spec.js
test('a book by hand: refused without a title, reloaded as written, edited without a double', async ({ app, lib }) => {
  await app.open('/nuovo');
  await add(app);
  await expect(box(app, 'Titolo')).toHaveAttribute('aria-invalid', 'true');
  const title = 'Tøyengårdsgata è łatwy ß';
  await box(app, 'Titolo').fill(title);
  await box(app, 'Anno').fill('2024');
  await box(app, 'Lingua').fill('Italiano');
  await box(app, 'ISBN-13').fill('978-0-306-40615-7');
  await box(app, 'Prezzo').fill('12,50');
  await box(app, 'Copie').fill('3');
  await box(app, 'Note').fill('Una nota mia');
  await add(app);
  const id = await saved(app);
  await app.open(`/libro/${id}/modifica`);
  for (const [l, v] of [['Titolo', title], ['Anno', '2024'], ['Lingua', 'Italiano'], ['ISBN-13', '9780306406157'], ['ISBN-10', '0306406152'], ['Prezzo', '12.5'], ['Copie', '3'], ['Note', 'Una nota mia']]) await expect(box(app, l)).toHaveValue(v);
  await box(app, 'Sottotitolo').fill('Un sottotitolo');
  await app.getByRole('button', { name: 'Salva', exact: true }).click();
  await expect(app.locator('.sotto')).toHaveText('Un sottotitolo');
  await app.open('/libri?q=' + encodeURIComponent('toyengardsgata'));
  await expect(app.locator('.volume')).toHaveCount(1);
  await app.locator('.volume a').click();
  await expect(app.locator('h1')).toHaveText(title);
  await expect(app.locator('main')).toContainText('Una nota mia');
});

// scraping-form-25.spec.js: what is written by hand beats the catalogue
test('a looked-up book, corrected before it is saved', async ({ app }) => {
  await app.open('/aggiungi');
  await box(app, 'ISBN, titolo o autore').fill('88-06-21935-9');
  await app.keyboard.press('Enter');
  await expect(app.locator('#ris')).not.toContainText('Chiedo ai cataloghi');
  await box(app, 'ISBN, titolo o autore').fill('978-88-06-21935-2');
  await app.keyboard.press('Enter');
  await expect(app.locator('.trovato')).toContainText('Fonti');
  await app.getByRole('button', { name: 'Controlla prima' }).click();
  await expect(box(app, 'ISBN-13')).toHaveValue('9788806219352');
  await box(app, 'Titolo').fill('Titolo scritto da me');
  const c = app.getByLabel('Salva questa copertina'); if (await c.count()) await c.uncheck();
  await add(app);
  await saved(app);
  await expect(app.locator('h1')).toHaveText('Titolo scritto da me');
});

// issue-164-scan-enter.spec.js
test('Enter with an empty search says what is missing', async ({ app }) => {
  await app.open('/aggiungi');
  await box(app, 'ISBN, titolo o autore').press('Enter');
  await expect(app).toHaveURL(/#\/aggiungi$/);
  await expect(app.locator('#ris .avviso, #toasts > div, .err').first()).toBeVisible({ timeout: 3000 });
});

// issue-74-author-autocomplete.spec.js, issue-74-author-selection.spec.js, contributor-autocomplete-config.unit.php
test('authors: picked by click, typed with Enter, no doubles', async ({ app, lib }) => {
  for (const nome of ['Umberto Eco', 'Umberto Saba']) await lib.api('POST', '/authors', { nome });
  await app.open('/nuovo');
  await box(app, 'Titolo').fill('Due autori');
  const n = i => app.getByLabel('Nome', { exact: true }).nth(i);
  await n(0).pressSequentially('umb');
  await expect(app.locator('.sugg li:visible')).toHaveCount(2);
  await n(0).pressSequentially('erto ec');
  await expect(app.locator('.sugg li:visible')).toHaveCount(1);
  await n(0).pressSequentially('zzz');
  await expect(app.locator('.sugg li:visible')).toHaveCount(0);
  await expect(n(0)).toHaveValue('umberto eczzz');
  await n(0).fill('Eco');
  await app.getByRole('option', { name: /Umberto Eco/ }).click();
  await app.getByRole('button', { name: 'Aggiungi una persona' }).click();
  await n(1).fill('Saba');
  await app.getByRole('option', { name: /Umberto Saba/ }).click();
  await add(app);
  await saved(app);
  await expect(app.locator('.firme')).toHaveText('Umberto Eco, Umberto Saba');
  expect((await named(lib, 'authors', 'Umberto')).length).toBe(2);
  // a new name that looks like one already here
  await app.open('/nuovo');
  await box(app, 'Titolo').fill('Un altro Umberto');
  await n(0).pressSequentially('Umberto Ec');
  await expect(app.locator('.sugg li:visible')).toHaveCount(1);
  await add(app);
  await saved(app);
  await expect(app.locator('.firme')).toHaveText('Umberto Ec');
});
// same files, issue-179-series-autocomplete.spec.js: Enter takes the name typed, and the form stays open
test('Enter in a name does not save a book half written', async ({ app, lib }) => {
  await app.open('/nuovo');
  await box(app, 'Titolo').fill('Scritto a metà');
  await app.getByLabel('Nome', { exact: true }).fill('Autrice Appena Scritta');
  await app.keyboard.press('Enter');
  await app.waitForTimeout(500);
  expect((await lib.api('GET', '/books?q=met%C3%A0')).total).toBe(0);
  await expect(app.getByLabel('Nome', { exact: true })).toHaveValue('Autrice Appena Scritta');
});

// issue-501-quoted-new-author.spec.js
test('quotes add an author who differs by an accent', async ({ app, lib }) => {
  await lib.api('POST', '/authors', { nome: 'Rolf Haffner' });
  const write = async (t, who) => { await app.open('/nuovo'); await box(app, 'Titolo').fill(t); await app.getByLabel('Nome', { exact: true }).fill(who); await add(app); await saved(app); };
  await write('Senza virgolette', 'Rolf Häffner');
  await expect(app.locator('.firme')).toHaveText('Rolf Haffner');
  await write('Con virgolette', '"Rolf Häffner"');
  await expect(app.locator('.firme')).toHaveText('Rolf Häffner');
  await write('Di nuovo', 'Rolf Häffner');
  await expect(app.locator('.firme')).toHaveText('Rolf Häffner');
  await app.open('/libri?q=' + encodeURIComponent('"haffner"'));
  await expect(app.locator('.volume')).toHaveCount(1);
});

// multi-publisher.spec.js, book-form-regression-guards.spec.js
test('publishers: several, one already here, one twice, one taken away', async ({ app, lib }) => {
  const { id } = await lib.api('POST', '/publishers', { nome: 'Gallimard' });
  await app.open('/nuovo');
  await box(app, 'Titolo').fill('Tre editori');
  await box(app, 'Editore').pressSequentially('galli');
  await app.getByRole('option', { name: /Gallimard/ }).click();
  await box(app, 'Editore').press('End');
  await box(app, 'Editore').pressSequentially('; Seuil; seuil; Minuit');
  await box(app, 'Descrizione').fill('Scritta e salvata.');
  await add(app);
  const book = await saved(app);
  const row = app.locator('dl').first().locator('dt', { hasText: /^Editore$/ }).locator('+ dd');
  await expect(row).toHaveText('Gallimard, Seuil, Minuit');
  await expect(app.locator('.testo')).toHaveText('Scritta e salvata.');
  expect((await lib.api('GET', `/books/${book}`)).editori[0].id).toBe(id);
  await app.open(`/libro/${book}/modifica`);
  await expect(box(app, 'Editore')).toHaveValue('Gallimard; Seuil; Minuit');
  await box(app, 'Editore').fill('Gallimard; Minuit');
  await app.getByRole('button', { name: 'Salva', exact: true }).click();
  await expect(row).toHaveText('Gallimard, Minuit');
});

// issue-179-series-autocomplete.spec.js, series-cycles.spec.js, collane-management.spec.js, swal-series-collane.spec.js
test('a series: suggested, invented, described, joined, deleted', async ({ app, lib }) => {
  await app.open('/archivio/collane');
  await app.getByRole('button', { name: 'Aggiungi', exact: true }).click();
  await press(app, 'Salva');
  await expect(app.getByRole('dialog').getByRole('alert')).toContainText('obbligatorio');
  await dlg(app, 'Nome').fill('Saga delle Isole');
  await dlg(app, 'Descrizione').fill('<img src=x onerror=alert(1)> Isole');
  await press(app, 'Salva');
  await expect(app.locator('tbody')).toContainText('<img src=x onerror=alert(1)> Isole');
  await app.open('/nuovo');
  await box(app, 'Titolo').fill('Isola uno');
  await box(app, 'Collana').pressSequentially('isole');
  await app.getByRole('option', { name: /Saga delle Isole/ }).click();
  await box(app, 'Numero nella collana').fill('1');
  await add(app); await saved(app);
  await expect(app.locator('main')).toContainText('Saga delle Isole · 1');
  await app.open('/nuovo');
  await box(app, 'Titolo').fill('Isola due');
  await box(app, 'Collana').pressSequentially('Saga delle Isole minori');
  await add(app); await saved(app);
  await app.open('/archivio/collane?q=isole');
  await expect(app.locator('tbody tr')).toHaveCount(2);
  await expect(app.getByRole('button', { name: 'Unisci' })).toBeDisabled();
  await app.locator('tbody input').first().check();
  await expect(app.getByRole('button', { name: 'Unisci' })).toBeDisabled();
  await app.locator('tbody input').last().check();
  await app.getByRole('button', { name: 'Unisci' }).click();
  await expect(app.locator('tbody tr')).toHaveCount(2);
  await press(app, 'Unisci');
  await app.toast('Voci unite.');
  await expect(app.locator('tbody .num')).toHaveText('2');
  await app.getByRole('button', { name: /^Elimina/ }).click();
  await press(app, 'Annulla');
  await expect(app.locator('tbody tr')).toHaveCount(1);
  await app.getByRole('button', { name: /^Elimina/ }).click();
  await press(app, 'Elimina');
  await app.toast('Eliminato.');
  expect((await lib.api('GET', '/books?q=isola')).items.map(b => b.collana)).toEqual([null, null]);
});

// issue-380-bulk-edit.spec.js, collane-management.spec.js
test('the whole page at once: an author more, a genre, a series', async ({ app, lib }) => {
  await lib.api('POST', '/genres', { nome: 'Genere di massa' });
  for (const n of [1, 2, 3]) await lib.api('POST', '/books', { titolo: `Massa ${n}`, autori: [{ nome: 'Vecchio Autore', ruolo: 'principale' }] });
  await app.open('/libri?q=massa');
  await app.getByRole('checkbox', { name: 'Seleziona Massa 1' }).check({ force: true });
  await app.getByRole('button', { name: 'Tutta la pagina' }).click();
  await expect(app.locator('.scelti')).toContainText('Selezionati: 3');
  for (const n of ['Completa i dati', 'Etichette', 'Esporta', 'Elimina']) await expect(app.locator('.scelti').getByRole('button', { name: n })).toBeVisible();
  await app.locator('.scelti').getByRole('button', { name: 'Modifica' }).click();
  await dlg(app, 'Aggiungi un autore').fill('Nuova Autrice');
  await dlg(app, 'Genere').selectOption({ label: 'Genere di massa' });
  await dlg(app, 'Collana').fill('Collana di massa');
  await press(app, 'Applica');
  await app.toast('Libri modificati: 3');
  expect((await named(lib, 'authors', 'Nuova Autrice')).map(a => a.libri)).toEqual([3]);
  await app.open('/libri?q=nuova%20autrice');
  await expect(app.locator('.volume')).toHaveCount(3);
  await app.locator('.volume a').first().click();
  await expect(app.locator('.firme')).toHaveText('Vecchio Autore, Nuova Autrice');
  await expect(app.locator('main')).toContainText('Collana di massa');
  await expect(app.locator('main')).toContainText('Genere di massa');
});

// genre-bugs.spec.js, genre-merge-rearrange.spec.js, issue-83-90-csv-genre.spec.js
test('genres: renamed, moved, shown as a path of links, filtered by name', async ({ app, lib }) => {
  const g = async (nome, parent_id = null) => (await lib.api('POST', '/genres', { nome, parent_id })).id;
  const a = await g('ParentA'), b = await g('ParentB'), c = await g('ChildX', a);
  const { id } = await lib.api('POST', '/books', { titolo: 'Nel genere', genere_id: c });
  await app.open('/archivio/generi');
  await app.getByRole('button', { name: 'Azioni per ParentA' }).click();
  await app.getByRole('button', { name: 'Elimina ParentA' }).click();
  await expect(app.getByRole('dialog')).toContainText('Vengono eliminati anche i sottogeneri: 1. Restano senza genere: 1.');
  await press(app, 'Annulla');
  await app.getByRole('button', { name: 'Azioni per ChildX' }).click();
  await app.getByRole('button', { name: 'Modifica ChildX' }).click();
  await expect(dlg(app, 'Nome')).toHaveValue('ChildX');
  await expect(dlg(app, 'Dentro').locator('option:checked')).toHaveText('ParentA');
  await press(app, 'Annulla');
  await expect(app.getByRole('link', { name: 'ChildX' })).toBeVisible();
  await app.getByRole('button', { name: 'Azioni per ChildX' }).click();
  await app.getByRole('button', { name: 'Modifica ChildX' }).click();
  await dlg(app, 'Nome').fill('ChildY');
  await dlg(app, 'Dentro').selectOption({ label: 'ParentB' });
  await press(app, 'Salva');
  await app.toast('Salvato.');
  await app.open(`/libro/${id}`);
  const row = app.locator('dl').first().locator('dt', { hasText: /^Genere$/ }).locator('+ dd');
  await expect(row).toHaveText('ParentB › ChildY');
  await expect(row.getByRole('link')).toHaveText(['ParentB', 'ChildY']);
  await row.getByRole('link', { name: 'ParentB' }).click();
  await expect(app).toHaveURL(new RegExp(`genere/${b}$`));
  await expect(app.locator('.volume')).toHaveCount(1);
  await app.getByRole('link', { name: 'Filtra la collezione' }).click();
  await expect(app).toHaveURL(new RegExp(`genere=${b}$`));
  await expect(app.locator('.volume')).toHaveCount(1);
  await expect(app.locator('.chips [data-off=genere]')).toContainText('ParentB');
  await expect(app.locator('.chips [data-off=genere]')).not.toContainText(String(b));
  await app.open(`/libro/${id}/modifica`);
  await expect(box(app, 'Genere')).toHaveValue('ParentB › ChildY');
});

// dewey-cascade-404.spec.js
test('a Dewey code deeper than the tables opens in the form', async ({ app, lib }) => {
  const { id } = await lib.api('POST', '/books', { titolo: 'Dewey profondo', classificazione_dewey: '305.42097' });
  await app.open(`/libro/${id}/modifica`);
  await expect(box(app, 'Dewey')).toHaveValue('305.42097');
  await expect(app.locator('#dw')).toContainText('›');
  await app.getByRole('button', { name: 'Salva', exact: true }).click();
  await saved(app);
  await expect(app.locator('main')).toContainText('305.42097');
});

// issue-165-cover-replace.spec.js, issue-173-cover-save.spec.js, upload-served-url.spec.js
test('a cover: put, shown, replaced, kept, removed', async ({ app, lib }) => {
  const { id } = await lib.api('POST', '/books', { titolo: 'Con copertina' });
  const file = name => ({ name, mimeType: 'image/png', buffer: PNG });
  const pick = async (button, f) => { await app.getByRole('button', { name: button }).click(); await dlg(app, 'Immagine dal computer').setInputFiles(f); await press(app, 'Usa questa'); };
  const img = app.locator('.scheda .cop img');
  await app.open(`/libro/${id}`);
  await pick('Aggiungi copertina', { name: 'finta.png', mimeType: 'image/png', buffer: Buffer.from('non sono una foto') });
  await expect(app.getByRole('dialog').getByRole('alert')).toContainText('non è un');
  await dlg(app, 'Immagine dal computer').setInputFiles(file('a.png'));
  await press(app, 'Usa questa');
  await expect(img).toBeVisible();
  expect(await img.evaluate(async i => { await i.decode(); const r = await fetch(i.src); return [i.naturalWidth, r.headers.get('content-type')]; })).toEqual([1, 'image/png']);
  const first = await img.getAttribute('src');
  await pick('Cambia copertina', file('b.png'));
  await expect(img).not.toHaveAttribute('src', first);
  const second = await img.getAttribute('src');
  await app.getByRole('link', { name: 'Modifica' }).click();
  await box(app, 'Titolo').fill('Solo il titolo');
  await app.getByRole('button', { name: 'Salva', exact: true }).click();
  await expect(app.locator('h1')).toHaveText('Solo il titolo');
  await expect(img).toHaveAttribute('src', second);
  await app.getByRole('button', { name: 'Cambia copertina' }).click();
  await dlg(app, 'Oppure indirizzo di un’immagine').fill('http://127.0.0.1/x.png');
  await press(app, 'Usa questa');
  await expect(app.getByRole('dialog').getByRole('alert')).toBeVisible();
  await app.getByRole('button', { name: 'Togli la copertina' }).click();
  await expect(img).toHaveCount(0);
  await expect(app.getByRole('button', { name: 'Aggiungi copertina' })).toBeVisible();
  // its file waits for who changes their mind, and Annulla puts it back; taken away for good, nothing is left of it
  const files = () => fs.readdirSync(lib.dir + '/copertine').filter(f => f.startsWith(id + '-'));
  expect(files()).toHaveLength(1);
  await app.locator('#toasts').getByRole('button', { name: 'Annulla' }).click();
  await expect(img).toHaveAttribute('src', second);
  await lib.api('DELETE', `/books/${id}/cover`);
  expect(files()).toEqual([]);
});

// swal-authors.spec.js, swal-publishers.spec.js, flows-d3-publisher-form-fields.unit.php
test('cards of people and publishers: errors stay in the form, deleting asks', async ({ app, lib }) => {
  for (const [page, kind, name] of [['editori', 'publishers', 'Editore Cartella'], ['autori', 'authors', 'Autore Cartella']]) {
    await app.open('/archivio/' + page);
    await app.getByRole('button', { name: 'Aggiungi', exact: true }).click();
    await press(app, 'Salva');
    await expect(app.getByRole('dialog').getByRole('alert')).toContainText('obbligatorio');
    await dlg(app, 'Nome').fill(name);
    await dlg(app, 'Sito web').fill('not-a-url');
    await press(app, 'Salva');
    await expect(app.getByRole('dialog').getByRole('alert')).toContainText('http');
    await expect(dlg(app, 'Nome')).toHaveValue(name);
    expect(await named(lib, kind, name)).toEqual([]);
    await dlg(app, 'Sito web').fill('https://example.org');
    await press(app, 'Salva');
    await app.toast('Salvato.');
    await app.getByRole('button', { name: 'Elimina ' + name }).click();
    await expect(app.getByRole('dialog')).toContainText(`Eliminare «${name}»?`);
    await press(app, 'Annulla');
    expect((await named(lib, kind, name)).length).toBe(1);
    await app.getByRole('button', { name: 'Elimina ' + name }).click();
    await press(app, 'Elimina');
    await app.toast('Eliminato.');
    expect(await named(lib, kind, name)).toEqual([]);
  }
});

// issue-153-scaffale-multichar.spec.js
test('two bookcases whose codes begin alike', async ({ app }) => {
  for (const s of ['ZT1', 'ZT2']) {
    await app.open('/scaffali');
    await app.getByRole('button', { name: 'Nuova posizione' }).click();
    await dlg(app, 'Scaffale').fill(s);
    await press(app, 'Salva');
    await expect(app.getByRole('link', { name: s, exact: true })).toBeVisible();
  }
  await app.getByRole('button', { name: 'Elimina ZT1' }).click();
  await press(app, 'Elimina');
  await expect(app.getByRole('link', { name: 'ZT1', exact: true })).toHaveCount(0);
  await expect(app.getByRole('link', { name: 'ZT2', exact: true })).toBeVisible();
});

// import-csv-e2e.spec.js, import-librarything-e2e.spec.js, import-upc-348.spec.js
test('whole files through the page, then only some fields of them', async ({ app, lib }) => {
  const send = async f => { await app.open('/scambio'); await app.locator('#imp input').setInputFiles(f); await expect(app.locator('#ant').getByRole('button', { name: 'Importa' })).toBeVisible(); await app.locator('#ant').getByLabel('Poi cerca copertine').uncheck(); };
  const run = async () => { await app.locator('#ant').getByRole('button', { name: 'Importa' }).click(); await expect(app.locator('#ant')).toContainText('Importazione finita.'); await expect(app.locator('#ant')).not.toContainText('Righe con problemi'); };
  for (const [f, kind] of [['import-csv-20books.csv', 'Elenco CSV'], ['import-librarything-20books.tsv', 'Esportazione di LibraryThing']]) {
    await send(sheet('port_a/' + f));
    await expect(app.locator('#ant')).toContainText(kind);
    await expect(app.locator('#ant')).toContainText('Nuovi: 20');
    await run();
    await expect(app.locator('#ant')).toContainText('Nuovi: 20');
  }
  const csv = (t, who, desc) => ({ name: 'x.csv', mimeType: 'text/csv', buffer: Buffer.from(`titolo;isbn13;ean;autori;descrizione\n${t};9788804671664;036000291452;${who};${desc}\n`) });
  await send(csv('Prima', 'Autore Tenuto', 'Prima descrizione'));
  await run();
  await send(csv('Seconda', 'Autore Mai Nato', 'Seconda descrizione'));
  await app.getByText('Scegli che cosa aggiornare').click();
  await box(app, 'Autori').uncheck();
  await run();
  const b = (await lib.api('GET', '/owned?isbn=9788804671664')).libro.id;
  await app.open(`/libro/${b}`);
  await expect(app.locator('h1')).toHaveText('Seconda');
  await expect(app.locator('.firme')).toHaveText('Autore Tenuto');
  await expect(app.locator('.testo')).toHaveText('Seconda descrizione');
  await expect(app.locator('main')).toContainText('0036000291452');
  expect(await named(lib, 'authors', 'Autore Mai Nato')).toEqual([]);
});

// bookdescription-render-313.unit.php, richtext-nl2br-313.unit.php, html-sanitizer.unit.php
test('a description shows its lines, and markup never runs', async ({ app, lib }) => {
  const { id } = await lib.api('POST', '/books', { titolo: 'Descritto', descrizione: 'Prima riga\r\nSeconda riga\n\n<scr<script>ipt>window.rotto=1</script>Америка' });
  await app.open(`/libro/${id}`);
  const p = app.locator('.testo');
  await expect(p).toContainText('Америка');
  expect((await p.innerText()).split('\n').slice(0, 2)).toEqual(['Prima riga', 'Seconda riga']);
  expect(await app.evaluate(() => [window.rotto, document.querySelectorAll('main script').length])).toEqual([undefined, 0]);
});

// catalog-borrowed-count-empty-copies.spec.js
test('only the lent book is under "In prestito"', async ({ app, lib }) => {
  const { id } = await lib.api('POST', '/books', { titolo: 'Fuori casa' });
  await lib.api('POST', '/books', { titolo: 'In casa' });
  await lib.api('POST', '/loans', { libro_id: id, persona: 'Anna', data_prestito: '2026-01-01' });
  await app.open('/libri?prestati=1&q=casa');
  await expect(app.locator('.volume')).toHaveCount(1);
  await expect(app.locator('.volume')).toContainText('Fuori casa');
  await expect(app.locator('.volume .stato')).toHaveText('In prestito');
});
