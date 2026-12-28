// Records, films, shelves, labels, loans, wishes, files, settings.
const { test, expect, sheet } = require('./lib');
test.describe.configure({ mode: 'serial' });

test('a record by its barcode, with its tracks', async ({ app }) => {
  await app.open('/aggiungi');
  await app.locator('main .chips').getByRole('link', { name: 'Disco' }).click();
  await expect(app.locator('h1')).toHaveText('Aggiungi un disco');
  await app.locator('main [name=q]').fill('0 74646 49352 6');
  await app.keyboard.press('Enter');
  await expect(app.locator('.trovato')).toContainText('Tracce: 6');
  await app.getByRole('button', { name: 'Controlla prima' }).click();
  await expect(app.getByLabel('Etichetta discografica')).toHaveValue('Columbia');
  await expect(app.getByLabel('ISBN-13')).toBeHidden();
  await expect(app.getByLabel('Ruolo').locator('option:checked')).toHaveText('Artista');
  if (await app.getByLabel('Salva questa copertina').count()) await app.getByLabel('Salva questa copertina').uncheck();
  await app.getByRole('button', { name: 'Aggiungi alla biblioteca' }).click();
  await expect(app.locator('.tracce li')).toHaveCount(6);
  await expect(app.locator('.tracce li').first()).toHaveText(/1\s*So What\s*9:25/);
  await expect(app.locator('dl').first()).toContainText('CK 64935');
});
test('a record by artist and title, a film by title', async ({ app }) => {
  await app.open('/aggiungi?tipo=disco');
  await app.locator('main [name=q]').fill('pink floyd animals'); await app.keyboard.press('Enter');
  await expect(app.locator('#ris tbody tr', { hasText: 'Harvest' }).first()).toContainText('Pink Floyd');
  await app.open('/aggiungi?tipo=dvd');
  await app.locator('main [name=q]').fill('la dolce vita'); await app.keyboard.press('Enter');
  await app.getByRole('button', { name: 'La dolce vita', exact: true }).click();
  await expect(app.locator('.trovato')).toContainText('Marcello Mastroianni');
  await expect(app.locator('.trovato')).toContainText('2 h 54 min');
  await app.getByRole('button', { name: 'Controlla prima' }).click();
  await app.getByLabel('Salva questa copertina').uncheck();
  await app.getByLabel('Formato', { exact: true }).fill('Blu-ray');
  await app.getByRole('button', { name: 'Aggiungi alla biblioteca' }).click();
  await expect(app.locator('.firme')).toHaveText('Regia: Federico Fellini');
});
test('shelves: create, put, order by hand, sort', async ({ app, lib }) => {
  await app.open('/scaffali');
  for (const m of ['1', '2']) {
    await app.getByRole('button', { name: 'Nuova posizione' }).click();
    const d = app.getByRole('dialog');
    await d.getByLabel('Stanza').fill('Studio'); await d.getByLabel('Scaffale').fill('Billy'); await d.getByLabel('Mensola').fill(m);
    await d.getByRole('button', { name: 'Salva' }).click();
    await expect(app.locator('tbody tr')).toHaveCount(2 + +m); // the room, the bookcase and its shelves
  }
  await app.getByRole('button', { name: 'Sposta su Studio · Billy · 2' }).click();
  await app.waitForTimeout(200); await app.reload();
  await expect(app.locator('tbody a')).toHaveText(['Studio', 'Billy', '2', '1']);
  const s = (await lib.api('GET', '/shelves')).items.find(x => x.nome === '2').id;
  for (const titolo of ['Zeta', 'Alfa', 'Mu']) await lib.api('POST', '/books', { titolo, posizione_id: s });
  await app.open('/scaffali/' + s);
  const order = () => app.locator('tbody a').allTextContents();
  expect(await order()).toEqual(['Zeta', 'Alfa', 'Mu']);
  await app.getByRole('button', { name: 'Sposta giù Zeta' }).click();
  await app.locator('tbody tr', { hasText: 'Mu' }).dragTo(app.locator('tbody tr', { hasText: 'Alfa' }), { targetPosition: { x: 60, y: 3 } });
  await app.waitForTimeout(200); await app.reload();
  await expect.poll(order).toEqual(['Mu', 'Alfa', 'Zeta']);
  await app.getByRole('button', { name: 'Titolo', exact: true }).click();
  await expect.poll(order).toEqual(['Alfa', 'Mu', 'Zeta']);
  await app.getByRole('link', { name: 'Mu' }).click();
  await expect(app.locator('main')).toContainText('Studio · Billy · 2 · 2');
});
test('labels: one book, a sheet for the shelf, the shelves', async ({ app }) => {
  await app.open('/libri?q=alfa');
  await app.locator('.volume a').first().click();
  await app.locator('#altro').click();
  await app.getByRole('button', { name: 'Etichetta' }).click();
  const make = () => app.save_(() => app.getByRole('dialog').getByRole('button', { name: 'Crea il PDF' }).click());
  await expect(app.getByRole('dialog').getByLabel('Etichette già usate')).toBeHidden();
  expect((await make()).subarray(0, 5).toString()).toBe('%PDF-');
  await app.open('/scaffali');
  await app.locator('tbody a').first().click();
  await app.getByRole('button', { name: 'Etichette' }).click();
  await app.getByRole('dialog').getByLabel('Misura').selectOption('a4-3x7');
  await app.getByRole('dialog').getByLabel('Etichette già usate').fill('4');
  expect((await make()).length).toBeGreaterThan(2000);
  await app.open('/scaffali');
  await app.getByRole('button', { name: 'Etichette' }).click();
  expect((await make()).length).toBeGreaterThan(1000);
});
test('a loan: out, late, back; one copy is lent once', async ({ app }) => {
  await app.open('/libri?q=zeta');
  await app.locator('.volume a').first().click();
  await app.getByRole('button', { name: 'Presta', exact: true }).click();
  const d = app.getByRole('dialog');
  await d.getByLabel('A chi').fill('Marta'); await d.getByLabel('Dal').fill('2024-01-01'); await d.getByLabel('Rientro previsto').fill('2024-02-01');
  await d.getByRole('button', { name: 'Presta' }).click();
  await expect(app.getByRole('dialog')).toHaveCount(0);
  // the only copy is out: what is in sight is taking it back
  await expect(app.locator('#presta')).toHaveCount(0);
  await expect(app.locator('#riprendi')).toHaveText('Riprendi da Marta');
  await expect(app.locator('#late')).toHaveText('1');
  await app.open('/prestiti?stato=scaduti');
  await expect(app.locator('tbody')).toContainText('Marta');
  await app.getByRole('button', { name: 'Restituito' }).click();
  await app.toast('Restituzione registrata.');
  await app.open('/prestiti?stato=chiusi');
  await expect(app.locator('tbody')).toContainText('Restituito il');
});
test('a wish is no book until it is bought', async ({ app }) => {
  await app.open('/nuovo?desiderio=1');
  await app.getByLabel('Titolo', { exact: true }).fill('Da comprare subito');
  await app.getByRole('button', { name: 'Aggiungi alla biblioteca' }).click();
  await expect(app.locator('h1')).toHaveText('Da comprare subito');
  await app.open('/libri?q=subito');
  await expect(app.locator('.vuoto')).toBeVisible();
  await app.open('/desideri');
  await app.locator('.volume a').first().click();
  await app.getByRole('button', { name: 'L’ho comprato' }).click();
  // what it cost and where may be said, or not
  await app.locator('dialog').getByRole('button', { name: 'Aggiungi alla collezione' }).click();
  await expect(app.getByRole('button', { name: 'L’ho comprato' })).toHaveCount(0);
  await app.open('/libri?q=subito');
  await expect(app.locator('.volume')).toHaveCount(1);
});
test('an Excel sheet: preview, import, then the catalogues fill it', async ({ app }) => {
  test.setTimeout(60000);
  await app.open('/scambio');
  await app.locator('#imp input').setInputFiles(sheet('casa.xlsx'));
  const a = app.locator('#ant');
  await expect(a).toContainText('Foglio di calcolo. Nuovi:');
  await expect(a).toContainText('Righe con il solo codice: 1');
  await expect(a).toContainText('ISBN non validi, non importati: 1');
  await expect(a.getByLabel('Poi cerca copertine')).toBeChecked();
  await a.getByRole('button', { name: 'Importa' }).click();
  await expect(a).toContainText('Importazione finita.');
  await expect(app.locator('dialog')).toHaveCount(0, { timeout: 40000 }).catch(() => app.getByRole('button', { name: 'Ho capito' }).click());
  await expect(a).toContainText('Importazione finita. Nuovi:');
  await app.open('/libri?q=9788806219352');
  await expect(app.locator('.volume b')).toHaveText(/uomo/i);
});
test('CSV in and out, and the same book once', async ({ app }) => {
  await app.open('/scambio');
  await app.locator('#imp input').setInputFiles({ name: 'x.csv', mimeType: 'text/csv', buffer: Buffer.from('titolo;autori;isbn13\nCSV uno;Rossi Mario;9780306406157\nCSV due;;\n') });
  await app.locator('#ant').getByLabel('Poi cerca copertine').uncheck();
  await app.locator('#ant').getByRole('button', { name: 'Importa' }).click();
  await expect(app.locator('#ant')).toContainText('Nuovi: 2');
  const out = f => app.save_(async () => { await app.getByRole('button', { name: 'Esporta', exact: true }).click(); await app.getByRole('dialog').getByLabel('Formato').selectOption(f); await app.getByRole('dialog').getByRole('button', { name: 'Esporta' }).click(); });
  const csv = (await out('csv')).toString();
  expect(csv.split('\n')[0]).toContain('id;isbn10;isbn13;ean;titolo');
  expect(csv).toContain('CSV uno');
  expect((await out('librarything')).toString()).toContain('Primary Author');
  expect((await out('completo')).toString()).toContain('scaffale');
  await app.locator('#imp input').setInputFiles({ name: 'x.csv', mimeType: 'text/csv', buffer: Buffer.from(csv) });
  await expect(app.locator('#ant')).toContainText('Nuovi: 0');
});
test('a backup brings everything back', async ({ app, lib }) => {
  await app.open('/scambio');
  const zip = await app.save_(() => app.getByRole('button', { name: 'Salva una copia' }).click());
  const n = (await lib.api('GET', '/books')).total;
  await lib.api('POST', '/books', { titolo: 'Dopo la copia' });
  await app.open('/scambio');
  await app.locator('#rip input').setInputFiles({ name: 'b.zip', mimeType: 'application/zip', buffer: zip });
  await app.getByRole('dialog').getByRole('button', { name: 'Ripristina' }).click();
  await app.toast('Biblioteca ripristinata');
  expect((await lib.api('GET', '/books')).total).toBe(n);
});
test('the Discogs token: where to get it, and whether it is good', async ({ app }) => {
  await app.open('/aggiungi?tipo=disco');
  await app.getByRole('link', { name: 'Aggiungi il token' }).click();
  await app.locator('[data-sezione=servizi]').click();
  await app.evaluate(() => { window.open = u => { window.opened = u; }; });
  await app.getByRole('button', { name: 'Crea il token sul sito di Discogs' }).click();
  expect(await app.evaluate(() => window.opened)).toBe('https://www.discogs.com/settings/developers');
  let stato, asked = 0;
  await app.route('**/api/settings/discogs', r => { asked++; return r.fulfill({ json: { stato } }); });
  const card = app.locator('[data-fonte=discogs]');
  for (const [k, w] of [['rifiutato', 'Chiave rifiutata'], ['muto', 'Non risponde'], ['ok', 'Collegato']]) {
    stato = k;
    await app.getByLabel('Token di Discogs').fill('prova-' + k);
    await card.getByRole('button', { name: 'Salva e prova' }).click();
    // kept in any case; what Discogs says of it is the state of the service
    await expect(card.locator('.stato')).toHaveText(w);
    await expect(card.locator('.azioni .accanto')).toHaveText('Salvato');
    await expect(app.getByLabel('Token di Discogs')).toHaveValue('prova-' + k);
  }
  // a token that did not change is not tried again
  await app.getByLabel('Nome della biblioteca').fill('Casa');
  await app.locator('#generali button.p').click();
  await expect(app.locator('#generali .azioni .accanto')).toHaveText('Salvato');
  expect(asked).toBe(3);
  await app.open('/aggiungi?tipo=disco');
  await expect(app.getByRole('link', { name: 'Aggiungi il token' })).toHaveCount(0);
  await app.open('/impostazioni?s=servizi');
  await app.getByLabel('Token di Discogs').fill('');
  await card.getByRole('button', { name: 'Salva e prova' }).click();
  await expect(card.locator('.azioni .accanto')).toHaveText('Salvato');
});
test('settings and the other languages', async ({ app }) => {
  await app.open('/impostazioni?s=servizi');
  await app.getByLabel('Token di Discogs').fill('abc'); await app.getByLabel('Nome della biblioteca').fill('Casa Rossi');
  // another language draws the whole window again: what was being written stays, still to be saved, and the keyboard is on the choice
  await app.locator('[name=lingua]').selectOption('da');
  await expect(app.locator('html')).toHaveAttribute('lang', 'da');
  await expect(app.locator('[name=lingua]')).toBeFocused();
  await expect(app.locator('[name=discogs_token]')).toHaveValue('abc');
  await expect(app.locator('[name=nome]')).toHaveValue('Casa Rossi');
  await expect(app.locator('.f:has([name=nome]) > label .accanto')).toBeVisible();
  await expect(app.getByRole('dialog')).toHaveCount(0);
  await app.locator('[data-prova=discogs]').click();
  await expect(app.locator('[data-fonte=discogs] .azioni .accanto')).toBeVisible();
  await app.locator('#generali button.p').click();
  await expect(app.locator('#generali .azioni .accanto')).toBeVisible();
  for (const [l, w] of [['de', 'Bibliothek'], ['fr', 'bibliothèque'], ['da', 'bibliotek'], ['es', 'biblioteca'], ['ca', 'biblioteca'], ['en', 'library'], ['it', 'biblioteca']]) {
    await app.locator('[name=lingua]').selectOption(l);
    await expect(app.locator('html')).toHaveAttribute('lang', l);
    await app.open('/');
    await expect(app.locator('h1')).toContainText(new RegExp(w, 'i'));
    await app.open('/impostazioni');
    await expect(app.locator('[name=discogs_token]')).toHaveValue('abc');
  }
});
test('every page stands on a narrow window, with nothing cut off', async ({ app }) => {
  await app.setViewportSize({ width: 390, height: 800 });
  for (const p of ['/', '/libri', '/libro/1', '/libro/1/modifica', '/aggiungi', '/scaffali', '/statistiche', '/scambio', '/impostazioni', '/archivio/generi', '/prestiti']) {
    await app.open(p);
    expect(await app.evaluate(() => document.documentElement.scrollWidth), p).toBeLessThanOrEqual(390);
  }
});

test('the services of import are named, and each says how it stands', async ({ app }) => {
  await app.open('/impostazioni?s=servizi');
  await expect(app.getByRole('heading', { name: 'Servizi di importazione' }).getByRole('button')).toHaveAttribute('aria-expanded', 'true');
  await expect(app.locator('.fonti')).toContainText('MusicBrainz');
  for (const [id, name, field] of [['discogs', 'Discogs', 'Token di Discogs'], ['google', 'Google Books', 'Chiave Google Books']]) {
    const card = app.locator('.servizio', { has: app.getByRole('heading', { name }) });
    for (const [stato, word] of [['rifiutato', 'Chiave rifiutata'], ['muto', 'Non risponde'], ['ok', 'Collegato']]) {
      await app.route(`**/api/settings/${id}`, r => r.fulfill({ json: { stato } }));
      await card.getByLabel(field).fill('prova-' + stato);
      await card.getByRole('button', { name: 'Salva e prova' }).click();
      await expect(card.locator('.stato')).toHaveText(word);
      await app.unroute(`**/api/settings/${id}`);
    }
    await app.open('/impostazioni?s=servizi');
    await expect(card.getByLabel(field)).toHaveValue('prova-ok');
    await expect(card.locator('.stato')).toHaveText('Configurato');
    await card.getByLabel(field).fill('');
    await card.getByRole('button', { name: 'Salva e prova' }).click();
    await expect(card.locator('.stato')).toHaveText('Da collegare');
  }
});

test('a server of one’s own is set, tried, and says what it gave', async ({ app, lib }) => {
  await app.open('/impostazioni?s=servizi');
  const card = app.locator('.servizio', { has: app.getByRole('heading', { name: 'Server API personale' }) }), go = () => card.getByRole('button', { name: 'Salva e prova' }).click();
  await card.getByLabel('Indirizzo del server').fill('https://libri.example.org:8443/{isbn}'); await go();
  await expect(card.locator('.err')).toHaveText('Serve un indirizzo pubblico, senza porta né password.');
  await card.getByLabel('Indirizzo del server').fill('https://libri.example.org/{isbn}'); await card.getByLabel('Chiave del server').fill('segreta'); await card.getByLabel('Attesa massima, in secondi').fill('30');
  const c = '9788807900389';
  for (const [r, word, said] of [[{ stato: 'rifiutato' }, 'Chiave rifiutata', null], [{ stato: 'muto' }, 'Non risponde', null], [{ stato: 'strano' }, 'Risposta non valida', 'A quell’indirizzo c’è qualcosa, ma non risponde in JSON.'], [{ stato: 'sconosciuto' }, 'Collegato', `Il server risponde, ma non trova ${c}, il libro usato per la prova.`], [{ stato: 'ok', titolo: true, copertina: true }, 'Collegato', `Per ${c} ha dato: titolo, copertina.`]]) {
    await app.route('**/api/settings/custom', x => x.fulfill({ json: { codice: c, ...r } }));
    await go(); await expect(card.locator('.stato')).toHaveText(word);
    if (said) await expect(card.locator('.esito')).toHaveText(said); else await expect(card.locator('.esito')).toBeHidden();
    await app.unroute('**/api/settings/custom');
  }
  expect(await lib.api('GET', '/settings')).toMatchObject({ custom_url: 'https://libri.example.org/{isbn}', custom_key: 'segreta', custom_timeout: '30' });
  await lib.api('PUT', '/settings', { custom_url: '', custom_key: '', custom_timeout: '' });
});

test('a book found without its title is completed by hand, not added nameless', async ({ app }) => {
  await app.route('**/api/lookup?*', r => r.fulfill({ json: { libro: { isbn13: '9780306406157', descrizione: 'Solo il testo' }, fonti: ['Fonte personale'], copertine: [], errori: [], posseduto: null } }));
  await app.open('/aggiungi');
  await app.getByLabel('ISBN, titolo o autore').fill('9780306406157'); await app.keyboard.press('Enter');
  await expect(app.locator('#ris')).toContainText('Trovati altri dati, ma non il titolo.');
  await expect(app.getByRole('button', { name: 'Aggiungi alla biblioteca' })).toHaveCount(0);
  await app.getByRole('button', { name: 'Scrivi il titolo' }).click();
  await expect(app.getByLabel('Descrizione', { exact: true })).toHaveValue('Solo il testo');
  await expect(app.getByLabel('ISBN-13')).toHaveValue('9780306406157');
});
