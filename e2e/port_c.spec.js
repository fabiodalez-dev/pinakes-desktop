// Interface cases carried over from Pinakes on the web: second half of the PARTIAL files of docs/TEST-MATRIX.md
// and full-test.spec.js by number. Every test makes its own data, so one that fails stops no other.
const { test, expect } = require('./lib');
const fs = require('node:fs'), path = require('node:path');
const box = (p, l) => p.getByLabel(l, { exact: true });
const btn = (p, name) => p.getByRole('button', { name, exact: true });
const dlg = p => p.getByRole('dialog');
const add = p => btn(p, 'Aggiungi alla biblioteca').click();
const people = (names, ruolo = 'principale') => names.map(nome => ({ nome, ruolo }));
const only = async (lib, q) => { const r = await lib.api('GET', '/books?q=' + encodeURIComponent(q)); expect(r.total, q).toBe(1); return lib.api('GET', '/books/' + r.items[0].id); };
const row = (p, k) => p.locator('main dl dt', { hasText: new RegExp(`^${k}$`) }).locator('xpath=following-sibling::dd[1]');
const csv = t => ({ name: 'elenco.csv', mimeType: 'text/csv', buffer: Buffer.from(t) });
// the smallest picture a browser draws
const PNG = Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==', 'base64');
const HOSTILE = '<img src=x onerror="window.xss=1"> "Tom" & <b class=xss>Jerry</b>';
const clean = async app => { expect(await app.evaluate(() => [window.xss, document.querySelectorAll('.xss, img[src="x"]').length])).toEqual([undefined, 0]); };
/** The person never sees a dialog of the browser itself. */
const noNative = app => app.on('dialog', d => { throw new Error('native dialog: ' + d.message()); });

test('2.2 the overview counts the books', async ({ app, lib }) => {
  const { total } = await lib.api('GET', '/books?desiderata=0');
  for (const titolo of ['Conta uno', 'Conta due', 'Conta tre']) await lib.api('POST', '/books', { titolo });
  await app.open('/');
  await expect(app.locator('.cifre li').first()).toHaveText(`${total + 3}titoli`);
  for (const x of await app.locator('.cifre li b').allTextContents()) expect(x).toMatch(/^\d+$/);
  await expect(app.locator('main').getByRole('link', { name: 'Aggiungi un libro' })).toBeVisible();
});
test('2.3 the side menu opens every page', async ({ app, lib }) => {
  await lib.api('POST', '/books', { titolo: 'Per il menu', autori: people(['Autore Menu']) });
  await app.open('/');
  for (const [voice, h1] of [['Collezione', 'Collezione'], ['Aggiungi', 'Aggiungi un libro'], ['Desideri', 'Desideri'], ['Prestiti', 'Prestiti'], ['Autori', 'Autori'], ['Editori', 'Editori'], ['Come si divide la collezione', 'Generi'], ['Collane', 'Collane'], ['Scaffali', 'Scaffali'], ['Statistiche', 'Statistiche'], ['Importa ed esporta', 'Importa ed esporta'], ['Impostazioni', 'Impostazioni'], ['Panoramica', 'La tua biblioteca']]) {
    await app.locator('#side a.voce', { hasText: voice }).first().click();
    await expect(app.locator('main h1')).toHaveText(h1);
  }
  await app.locator('#side a.voce', { hasText: /^Autori/ }).click();
  await expect(app.locator('tbody')).toContainText('Autore Menu');
  await app.locator('#side a.voce', { hasText: 'Come si divide la collezione' }).click();
  await expect(app.locator('.indice-g li').first()).toBeVisible();
});

test('3.1-3.5 6.1-6.4 a book by hand, kept to the letter, then changed', async ({ app, lib }) => {
  const g = async (nome, parent_id = null) => (await lib.api('POST', '/genres', { nome, parent_id })).id;
  const one = await g('Radice A'), two = await g('Ramo A', one), three = await g('Foglia A', two), other = await g('Radice B');
  await app.open('/aggiungi');
  await app.getByRole('link', { name: 'Inserisci a mano' }).click();
  await expect(box(app, 'Titolo')).toHaveValue('');
  const F = { Titolo: 'E2E Manual Book', Sottotitolo: 'Undertitel: Ærø & Ødegård — "Spëcîal" Chars', Edizione: 'Prima edizione', Anno: '2024', Lingua: 'Italiano', Editore: 'Publisher E2E', Collana: 'TestSeries E2E', 'Parole chiave': 'e2e, test, playwright', Pagine: '350', Copie: '2', Descrizione: '<p>E2E test book description with <strong>formatting</strong>.</p>', Note: 'E2E test notes' };
  for (const [l, v] of Object.entries(F)) await box(app, l).fill(v);
  await box(app, 'Nome').fill('Author E2E');
  await box(app, 'Genere').fill('Radice A › Ramo A › Foglia A');
  await add(app);
  await expect(app.locator('main h1')).toHaveText('E2E Manual Book');
  const b = await only(lib, 'E2E Manual Book');
  expect(b).toMatchObject({ sottotitolo: F.Sottotitolo, edizione: 'Prima edizione', anno_pubblicazione: 2024, lingua: 'Italiano', collana: 'TestSeries E2E', parole_chiave: F['Parole chiave'], numero_pagine: 350, copie_totali: 2, genere_id: three, private_comment: 'E2E test notes', descrizione: 'E2E test book description with formatting.', isbn13: null, ean: null });
  expect([b.autori.length, b.autori[0].nome, b.editori.map(e => e.nome)]).toEqual([1, 'Author E2E', ['Publisher E2E']]);
  // 6: every field comes back in the form, the whole branch of the genre changes at once
  await app.getByRole('link', { name: 'Modifica' }).click();
  for (const l of ['Titolo', 'Sottotitolo', 'Edizione', 'Anno', 'Lingua', 'Editore', 'Collana', 'Parole chiave', 'Pagine', 'Copie', 'Note']) await expect(box(app, l), l).toHaveValue(F[l]);
  await expect(box(app, 'Genere')).toHaveValue('Radice A › Ramo A › Foglia A');
  await box(app, 'Titolo').fill('E2E Edited Book'); await box(app, 'Lingua').fill('English');
  await box(app, 'Genere').fill('Radice B');
  await box(app, 'Descrizione').fill('Updated description for E2E test.'); await box(app, 'Parole chiave').fill('updated, keywords, e2e');
  await btn(app, 'Salva').click();
  await expect(app.locator('main h1')).toHaveText('E2E Edited Book');
  await expect(app.locator('section', { hasText: 'Descrizione' }).locator('.testo')).toHaveText('Updated description for E2E test.');
  expect(await lib.api('GET', '/books/' + b.id)).toMatchObject({ lingua: 'English', genere_id: other, parole_chiave: 'updated, keywords, e2e', sottotitolo: F.Sottotitolo, copie_totali: 2 });
  // 17.3 18.13: a keyword finds it, also from its chip; a word that is nowhere does not
  await app.locator('main .chips a.chip', { hasText: 'updated' }).click();
  await expect(app.locator('.volume')).toHaveCount(1);
  await app.locator('main [name=q]').fill('zzqqxx'); await app.keyboard.press('Enter');
  await expect(app.locator('.vuoto')).toContainText('Nessun libro corrisponde');
});

// reicat-sbn, multisource-scraping 8, full-test 4.2 5.3 24.26
test('what the catalogues say fills the form, each person in their part', async ({ app, lib }) => {
  await app.open('/aggiungi');
  await box(app, 'ISBN, titolo o autore').fill('9788807900389'); await app.keyboard.press('Enter');
  await btn(app, 'Controlla prima').click();
  for (const [l, v] of [['Titolo', 'Il fu Mattia Pascal'], ['ISBN-13', '9788807900389'], ['Anno', '2019'], ['Luogo di pubblicazione', 'Milano'], ['Editore', 'Feltrinelli']]) await expect(box(app, l), l).toHaveValue(v);
  const got = await app.locator('.persona').evaluateAll(l => l.map(r => [r.querySelector('input').value, r.querySelector('select').value]));
  expect(got).toContainEqual(['Luigi Pirandello', 'principale']);
  expect(got).toContainEqual(['Antonio Gagliardi', 'curatore']);
  expect(got).not.toContainEqual(['Antonio Gagliardi', 'principale']);
  if (await box(app, 'Salva questa copertina').count()) await box(app, 'Salva questa copertina').uncheck();
  await add(app);
  await expect(app.locator('.firme')).toHaveText('Luigi Pirandello');
  await expect(row(app, 'Curatore')).toHaveText('Antonio Gagliardi');
  await expect(row(app, 'ISBN-13')).toHaveText('9788807900389');
  await lib.api('DELETE', '/books/' + (await only(lib, '9788807900389')).id);
});
test('24.26 completing a book leaves the note as it was typed', async ({ app, lib }) => {
  const note = 'Riga del bibliotecario\n\nRiga del bibliotecario';
  await app.open('/nuovo');
  await box(app, 'Titolo').fill('Il mio Pascal'); await box(app, 'ISBN-13').fill('9788807900389'); await box(app, 'Note').fill(note);
  await add(app);
  await expect(app.locator('main h1')).toHaveText('Il mio Pascal');
  await app.locator('#altro').click(); await app.locator('#compl').click();
  await app.toast('Campi completati');
  const b = await only(lib, 'Il mio Pascal');
  expect([b.private_comment, b.titolo, b.luogo_pubblicazione, b.autori.find(a => a.ruolo === 'curatore')?.nome]).toEqual([note, 'Il mio Pascal', 'Milano', 'Antonio Gagliardi']);
  await lib.api('DELETE', '/books/' + b.id);
});
// pr166-167-coverage: one lookup, whatever the hurry; nothing typed asks for something
test('a double Enter asks the catalogues once', async ({ app }) => {
  await app.open('/aggiungi');
  const asked = []; app.on('request', r => /\/api\/lookup\?/.test(r.url()) && asked.push(r.url()));
  await box(app, 'ISBN, titolo o autore').fill('9788807900389');
  await Promise.all([app.keyboard.press('Enter'), app.keyboard.press('Enter')]);
  await expect(app.locator('.trovato')).toHaveCount(1);
  expect(asked.length).toBe(1);
});
test('an Enter that was meant for the search does not add the book', async ({ app, lib }) => {
  const before = (await lib.api('GET', '/books')).total;
  await app.open('/aggiungi');
  // the second Enter arrives as soon as the button has the focus: nobody has read what was found
  await app.evaluate(() => { new MutationObserver((_, o) => { if (document.activeElement?.id === 'ok') { o.disconnect(); document.activeElement.click(); } }).observe(document.querySelector('#ris'), { childList: true, subtree: true }); });
  await box(app, 'ISBN, titolo o autore').fill('9788807900389');
  await app.keyboard.press('Enter');
  await expect(app.locator('.trovato #ok')).toBeEnabled();
  await app.waitForTimeout(700);
  expect((await lib.api('GET', '/books')).total).toBe(before);
  await app.keyboard.press('Enter');
  await app.toast('Aggiunto');
  expect((await lib.api('GET', '/books')).total).toBe(before + 1);
});
test('an empty code says what to write', async ({ app }) => {
  await app.open('/aggiungi');
  await btn(app, 'Cerca').click();
  await expect(app.locator('#ris, #toasts').filter({ hasText: /\S/ })).toHaveCount(1);
});
// swal-books, full-test 4.3
test('the form: no title, a code already there, a way out', async ({ app, lib }) => {
  const { id } = await lib.api('POST', '/books', { titolo: 'Il primo con il codice', isbn13: '9780306406157' });
  await app.open('/nuovo');
  await add(app);
  await expect(box(app, 'Titolo')).toHaveAttribute('aria-invalid', 'true');
  await box(app, 'Titolo').fill('Il secondo'); await box(app, 'ISBN-13').fill('9780306406157');
  await add(app);
  await expect(app.locator('.err')).toContainText('Hai già un libro con questo codice.');
  await app.toast('Il primo con il codice');
  await expect(box(app, 'Titolo')).toHaveValue('Il secondo');
  expect((await lib.api('GET', '/books?q=9780306406157')).total).toBe(1);
  await app.locator('#toasts').getByRole('button', { name: 'Apri' }).click();
  await btn(dlg(app), 'Esci').click();
  await expect(app.locator('main h1')).toHaveText('Il primo con il codice');
  await lib.api('DELETE', '/books/' + id);
});

test('7.1-7.6 authors: made, joined, changed, suggested', async ({ app, lib }) => {
  await app.open('/archivio/autori');
  for (const x of ['A', 'B', 'C']) {
    await btn(app, 'Aggiungi').click();
    await box(dlg(app), 'Nome').fill('Author' + x + ' Settimo');
    await btn(dlg(app), 'Salva').click();
    await expect(app.locator('tbody')).toContainText('Author' + x + ' Settimo');
  }
  const { id } = await lib.api('POST', '/books', { titolo: 'Di B', autori: people(['AuthorB Settimo']) });
  await app.open('/archivio/autori?q=settimo');
  for (const x of ['A', 'B']) await app.getByRole('checkbox', { name: `Seleziona Author${x} Settimo` }).check();
  await btn(app, 'Unisci').click();
  await dlg(app).getByLabel('Voce da tenere').selectOption({ label: 'AuthorA Settimo (0)' });
  await btn(dlg(app), 'Unisci').click();
  await app.toast('Voci unite.');
  await expect(app.locator('tbody tr')).toHaveCount(2);
  await btn(app, 'Modifica AuthorA Settimo').click();
  await box(dlg(app), 'Nome').fill('AuthorMerged Settimo'); await box(dlg(app), 'Biografia').fill('E2E merged author biography.');
  await btn(dlg(app), 'Salva').click();
  await expect(app.locator('tbody')).toContainText('AuthorMerged Settimo');
  await btn(app, 'Modifica AuthorMerged Settimo').click();
  await expect(box(dlg(app), 'Biografia')).toHaveValue('E2E merged author biography.');
  await btn(dlg(app), 'Annulla').click();
  await app.locator('tbody a', { hasText: 'AuthorMerged' }).click();
  await expect(app.locator('.volume b')).toHaveText('Di B');
  await app.open('/nuovo');
  await box(app, 'Nome').pressSequentially('authormerg');
  await app.getByRole('option', { name: /AuthorMerged Settimo/ }).click();
  await box(app, 'Titolo').fill('Con autore noto'); await add(app);
  await expect(app.locator('.firme')).toHaveText('AuthorMerged Settimo');
  expect((await lib.api('GET', '/books?q=settimo')).total).toBe(2); // 17.2
  expect(id).toBeGreaterThan(0);
});
test('8.1-8.4 publishers: made, joined, changed', async ({ app, lib }) => {
  await app.open('/archivio/editori');
  for (const x of ['A', 'B']) {
    await btn(app, 'Aggiungi').click();
    await box(dlg(app), 'Nome').fill('Pub' + x + ' Ottavo'); await btn(dlg(app), 'Salva').click();
    await expect(app.locator('tbody')).toContainText('Pub' + x + ' Ottavo');
  }
  await lib.api('POST', '/books', { titolo: 'Di PubB', editori: ['PubB Ottavo'] });
  await app.locator('main [name=q]').fill('ottavo'); await app.keyboard.press('Enter');
  await expect(app.locator('tbody tr')).toHaveCount(2);
  for (const c of await app.locator('tbody input').all()) await c.check();
  await btn(app, 'Unisci').click();
  await dlg(app).getByLabel('Voce da tenere').selectOption({ label: 'PubA Ottavo (0)' });
  await btn(dlg(app), 'Unisci').click();
  await expect(app.locator('tbody tr')).toHaveCount(1);
  await btn(app, 'Modifica PubA Ottavo').click();
  await box(dlg(app), 'Nome').fill('PubEdited Ottavo'); await btn(dlg(app), 'Salva').click();
  await expect(app.locator('tbody')).toContainText('PubEdited Ottavo');
  expect((await only(lib, 'Di PubB')).editori.map(e => e.nome)).toEqual(['PubEdited Ottavo']);
});
test('23.1-23.8 more publishers, more authors, in their order', async ({ app, lib }) => {
  const make = async (t, a, e) => {
    await app.open('/nuovo');
    await box(app, 'Titolo').fill(t);
    for (const [i, n] of a.entries()) { if (i) await btn(app, 'Aggiungi una persona').click(); await box(app, 'Nome').last().fill(n); await app.keyboard.press('Tab'); }
    await box(app, 'Editore').fill(e); await add(app);
    await expect(app.locator('main h1')).toHaveText(t);
  };
  const names = async t => { const b = await only(lib, `"${t}"`); return [b.autori.map(a => a.nome + '/' + a.ruolo), b.editori.map(e => e.nome)]; };
  await make('MR Libro due editori', ['A Uno'], 'P Uno; P Due');
  expect(await names('MR Libro due editori')).toEqual([['A Uno/principale'], ['P Uno', 'P Due']]);
  await make('MR Libro tre autori', ['A Uno', 'A Due', 'A Tre'], 'P Uno');
  expect(await names('MR Libro tre autori')).toEqual([['A Uno/principale', 'A Due/principale', 'A Tre/principale'], ['P Uno']]);
  await make('MR Libro misto', ['A Uno', 'A Due'], 'P Uno; P Due');
  expect(await names('MR Libro misto')).toEqual([['A Uno/principale', 'A Due/principale'], ['P Uno', 'P Due']]);
  const { id } = await only(lib, '"MR Libro due editori"');
  const change = async (from, to) => { await app.open(`/libro/${id}/modifica`); await expect(box(app, 'Editore')).toHaveValue(from); await box(app, 'Editore').fill(to); await btn(app, 'Salva').click(); await expect(row(app, 'Editore')).toHaveText(to.replaceAll(';', ',')); };
  await change('P Uno; P Due', 'P Uno; P Due; P Tre');
  await change('P Uno; P Due; P Tre', 'P Due; P Tre');
  expect((await names('MR Libro due editori'))[1]).toEqual(['P Due', 'P Tre']);
  await app.open('/archivio/editori?q=' + encodeURIComponent('P Tre'));
  await app.locator('tbody a').click();
  await expect(app.locator('.volume b')).toHaveText('MR Libro due editori');
});

// full-test 9.1 9.2, swal-books: completing says what it did, also for a book nothing can be found for
test('9.1 9.2 several books are completed at once', async ({ app, lib }) => {
  const a = await lib.api('POST', '/books', { titolo: 'Completami uno', isbn13: '9788806219352' }), b = await lib.api('POST', '/books', { titolo: 'Completami due', isbn13: '9780141439518' });
  await app.open('/libri?q=completami');
  await expect(app.locator('.volume input[type=checkbox]')).toHaveCount(2);
  for (const c of await app.locator('.volume input').all()) await c.check({ force: true });
  await app.locator('.scelti').getByRole('button', { name: 'Completa i dati' }).click();
  await app.toast('Completati: 2');
  for (const x of [a, b]) expect((await lib.api('GET', '/books/' + x.id)).editori.length).toBeGreaterThan(0);
});
// swal-books, security-hardening B1: a series for many; the bin asks, and Cancel means no
test('many books: a series, then the bin only after a yes', async ({ app, lib }) => {
  noNative(app);
  for (const titolo of ['Tanti uno', 'Tanti due']) await lib.api('POST', '/books', { titolo });
  await app.open('/libri?q=tanti');
  const pick = async () => { for (const c of await app.locator('.volume input').all()) await c.check({ force: true }); };
  await pick();
  await app.locator('.scelti').getByRole('button', { name: 'Modifica' }).click();
  await dlg(app).getByLabel('Collana').fill('Serie in blocco'); await btn(dlg(app), 'Applica').click();
  await app.toast('Libri modificati: 2');
  expect((await lib.api('GET', '/series?q=blocco')).items[0].libri).toBe(2);
  await pick();
  const bin = app.locator('.scelti').getByRole('button', { name: 'Elimina' });
  await bin.click();
  await expect(btn(dlg(app), 'Elimina')).toHaveClass(/\bd\b/);
  await btn(dlg(app), 'Annulla').click();
  await expect(app.locator('.volume')).toHaveCount(2);
  await bin.click(); await btn(dlg(app), 'Elimina').click();
  await expect(app.locator('.volume')).toHaveCount(0);
});

test('10.1-10.3 a CSV with semicolons, one with tabs', async ({ app, lib }) => {
  await app.open('/scambio');
  await expect(app.locator('#imp')).toBeVisible();
  const go = async (text, n) => {
    await app.locator('#imp input').setInputFiles(csv(text));
    await app.locator('#ant').getByLabel('Poi cerca copertine').uncheck();
    await btn(app.locator('#ant'), 'Importa').click();
    await expect(app.locator('#ant')).toContainText(`Importazione finita. Nuovi: ${n}`);
    await expect(app.locator('#ant .male')).toHaveCount(0);
  };
  await go('titolo;autore;editore;isbn13;anno_pubblicazione\nCSV_Book1;CSV Author;CSV Publisher;9781234567897;2024\nCSV_Book2;CSV Author2;CSV Publisher2;9781234567903;2023\n', 2);
  await go('titolo\tautore\teditore\tanno_pubblicazione\nTSV_Book1\tTSV Author\tTSV Publisher\t2024\n', 1);
  for (const [t, a, e, i, y] of [['CSV_Book1', 'CSV Author', 'CSV Publisher', '9781234567897', 2024], ['CSV_Book2', 'CSV Author2', 'CSV Publisher2', '9781234567903', 2023], ['TSV_Book1', 'TSV Author', 'TSV Publisher', null, 2024]]) {
    const b = await only(lib, t);
    expect([b.autori[0].nome, b.editori[0].nome, b.isbn13, b.anno_pubblicazione]).toEqual([a, e, i, y]);
  }
});
// mobile-api-imports, security-hardening: a row without a title says its line; hostile text stays text
test('a wrong row is told by its line, in the page', async ({ app }) => {
  await app.open('/scambio');
  await app.locator('#imp input').setInputFiles(csv(`titolo;autori;descrizione\n"${HOSTILE.replaceAll('"', '""')}";X;"due\nrighe"\n;Senza Titolo;\n`));
  await app.locator('#ant summary').first().click();
  await expect(app.locator('#ant details').first()).toContainText('Riga 4');
  await expect(app.locator('#ant tbody')).toContainText(HOSTILE);
  await clean(app);
  await app.locator('#imp input').setInputFiles({ name: 'foto.png', mimeType: 'image/png', buffer: PNG });
  await expect(app.locator('#ant .male')).toBeVisible();
});
test('18.6 the export holds the books that are ticked', async ({ app, lib }) => {
  for (const titolo of ['Scelto uno', 'Scelto due', 'Scelto tre']) await lib.api('POST', '/books', { titolo });
  await app.open('/libri?q=scelto');
  for (const t of ['uno', 'due']) await app.getByRole('checkbox', { name: 'Seleziona Scelto ' + t }).check({ force: true });
  await app.locator('.scelti').getByRole('button', { name: 'Esporta' }).click();
  const out = (await app.save_(() => btn(dlg(app), 'Esporta').click())).toString().trim().split('\n').slice(1);
  expect(out.length).toBe(2);
  expect(out.map(r => /Scelto \w+/.exec(r)[0]).sort()).toEqual(['Scelto due', 'Scelto uno']);
});

test('13.1-13.5 a bookcase, a shelf, a book on it', async ({ app, lib }) => {
  noNative(app);
  const { id } = await lib.api('POST', '/books', { titolo: 'Da mettere a posto' });
  await app.open('/scaffali');
  await btn(app, 'Nuova posizione').click();
  await dlg(app).getByLabel('Scaffale').fill('E2ESCAFFALE'); await dlg(app).getByLabel('Mensola').fill('1');
  await btn(dlg(app), 'Salva').click();
  await expect(app.locator('tbody')).toContainText('E2ESCAFFALE');
  await app.open(`/libro/${id}/modifica`);
  await box(app, 'Posizione').selectOption({ label: 'E2ESCAFFALE · 1' });
  await btn(app, 'Salva').click();
  await expect(app.locator('#posto p a')).toHaveText('E2ESCAFFALE · 1 · 1');
  await app.getByRole('link', { name: 'Modifica' }).click();
  await expect(box(app, 'Posizione').locator('option:checked')).toHaveText('E2ESCAFFALE · 1');
  // swal-settings-admin-tools, sweetalert2-comprehensive: a shelf goes only after a yes, its books stay
  await app.open('/scaffali');
  const del = app.getByRole('button', { name: 'Elimina E2ESCAFFALE · 1' });
  await del.click(); await btn(dlg(app), 'Annulla').click();
  await expect(app.locator('tbody')).toContainText('E2ESCAFFALE');
  await del.click(); await btn(dlg(app), 'Elimina').click();
  await expect(del).toHaveCount(0);
  expect((await lib.api('GET', '/books/' + id)).posizione_id).toBeNull();
});

// the list closes a moment after the field is left: that must not stop the search of who came back
test('suggestions come for a field left and taken again at once', async ({ app, lib }) => {
  for (const titolo of ['Ritrovabile', 'Un altro']) await lib.api('POST', '/books', { titolo });
  await app.open('/prestiti');
  await btn(app, 'Nuovo prestito').click();
  await dlg(app).getByRole('combobox', { name: 'Libro' }).evaluate(i => {
    i.focus(); i.blur(); i.focus();
    i.value = 'ritrov'; i.dispatchEvent(new Event('input', { bubbles: true }));
  });
  // only the book that was asked for: the empty field had shown them all
  await expect(dlg(app).getByRole('option')).toHaveText([/Ritrovabile/]);
});

// full-test 14.2-14.4, loan-reservation, nikola-loan-workflow, loans-120-boundaries B01 B28, multiple-copy-loans-238
test('14.2-14.5 a loan from the page of the loans', async ({ app, lib }) => {
  const { id } = await lib.api('POST', '/books', { titolo: 'Prestabile', sottotitolo: 'Con il sottotitolo', copie_totali: 2 });
  await app.clock.setFixedTime(new Date(2026, 11, 15, 0, 30)); // half past midnight: still the 14th in Greenwich
  await app.open('/prestiti');
  await btn(app, 'Nuovo prestito').click();
  await expect(box(dlg(app), 'Dal')).toHaveValue('2026-12-15');
  await expect(box(dlg(app), 'Rientro previsto')).toHaveValue('2027-01-14');
  await btn(dlg(app), 'Presta').click();
  await expect(dlg(app).getByRole('alert')).toHaveText('Scegli un libro.');
  await dlg(app).getByRole('combobox', { name: 'Libro' }).pressSequentially('prestab');
  await dlg(app).getByRole('option', { name: /Prestabile\. Con il sottotitolo/ }).click();
  await box(dlg(app), 'A chi').fill('E2E User');
  await btn(dlg(app), 'Presta').click();
  await app.toast('Prestito registrato.');
  const line = app.locator('tbody tr', { hasText: 'Prestabile' });
  await expect(line).toContainText('E2E User');
  await expect(line).toContainText('14 gen 2027');
  // the other copy goes to the same person, then there is none
  await app.open('/libro/' + id);
  await btn(app, 'Presta').click(); await box(dlg(app), 'A chi').fill('E2E User'); await btn(dlg(app), 'Presta').click();
  await expect(app.locator('#presta')).toBeDisabled();
  await app.open('/prestiti');
  await expect(line).toHaveCount(2);
  await line.first().getByRole('button', { name: 'Restituito' }).click();
  await app.toast('Restituzione registrata.');
  await expect(line).toHaveCount(1);
  await app.open('/libro/' + id);
  await expect(app.locator('#presta')).toBeEnabled();
  await expect(app.locator('main tbody tr')).toHaveCount(2);
  await expect(app.locator('main tbody')).toContainText('Restituito il');
});
// loan-review-0764.spec
test('the due date of a loan: refused before the start, kept when good', async ({ app, lib }) => {
  const { id } = await lib.api('POST', '/books', { titolo: 'Da spostare' });
  await lib.api('POST', '/loans', { libro_id: id, persona: 'Anna', contatto: '333 1', note: 'fragile', data_prestito: '2026-01-10', data_scadenza: '2026-01-20' });
  await app.open('/libro/' + id);
  await expect(app.locator('main tbody')).toContainText('Scaduto');
  await app.locator('main tbody').getByRole('button', { name: /^Azioni per/ }).click();
  await app.getByRole('group', { name: /^Azioni per/ }).getByRole('button', { name: 'Modifica' }).click();
  await box(dlg(app), 'Rientro previsto').fill('2026-01-09'); await btn(dlg(app), 'Salva').click();
  await expect(dlg(app).getByRole('alert')).toHaveText('La data di rientro precede quella del prestito.');
  await box(dlg(app), 'Rientro previsto').fill('2099-01-31'); await btn(dlg(app), 'Salva').click();
  await expect(app.locator('main tbody')).toContainText('31 gen 2099');
  await expect(app.locator('main tbody')).not.toContainText('Scaduto');
  expect((await lib.api('GET', '/loans?libro=' + id)).items[0]).toMatchObject({ data_scadenza: '2099-01-31', contatto: '333 1', note: 'fragile' });
});

test('17.4 18.14 the genres of a book open their books', async ({ app, lib }) => {
  const r = (await lib.api('POST', '/genres', { nome: 'Genere padre' })).id, k = (await lib.api('POST', '/genres', { nome: 'Genere figlio', parent_id: r })).id;
  const { id } = await lib.api('POST', '/books', { titolo: 'Dentro il genere', genere_id: k });
  await lib.api('POST', '/books', { titolo: 'Dentro il padre', genere_id: r }); await lib.api('POST', '/books', { titolo: 'Dentro niente' });
  await app.open('/libro/' + id);
  await expect(row(app, 'Genere').getByRole('link')).toHaveText(['Genere padre', 'Genere figlio']);
  await row(app, 'Genere').getByRole('link', { name: 'Genere figlio' }).click();
  await expect(app.locator('.volume b')).toHaveText(['Dentro il genere']);
  await app.open('/libro/' + id);
  await row(app, 'Genere').getByRole('link', { name: 'Genere padre' }).click();
  await expect(app.locator('.volume')).toHaveCount(2);
});
test('18.1 24.3 24.4 24.6-24.9 18.9 uwe-412: places, letters and conditions stay as typed', async ({ app, lib }) => {
  await app.open('/nuovo');
  await box(app, 'Titolo').fill('Ærø Ødegård'); await box(app, 'Luogo di pubblicazione').fill('Lund'); await box(app, 'Editore').fill('Studentlitteratur'); await box(app, 'Anno').fill('2013'); await box(app, 'Condizioni').fill('Very Good');
  await add(app);
  await expect(app.locator('main h1')).toHaveText('Ærø Ødegård');
  await expect(app.locator('main dt', { hasText: 'Luogo di pubblicazione' })).toHaveCount(1);
  await expect(row(app, 'Luogo di pubblicazione')).toHaveText('Lund');
  const edit = async v => { await app.getByRole('link', { name: 'Modifica' }).click(); await box(app, 'Luogo di pubblicazione').fill(v); await btn(app, 'Salva').click(); await expect(app.locator('main h1')).toHaveText('Ærø Ødegård'); };
  await edit("København & 's-Hertogenbosch");
  await app.getByRole('link', { name: 'Modifica' }).click();
  await expect(box(app, 'Luogo di pubblicazione')).toHaveValue("København & 's-Hertogenbosch");
  await expect(box(app, 'Condizioni')).toHaveValue('Very Good');
  await app.getByRole('link', { name: 'Annulla' }).click();
  await edit('<b id="pl-xss">Lund</b>');
  await expect(row(app, 'Luogo di pubblicazione')).toHaveText('<b id="pl-xss">Lund</b>');
  await expect(app.locator('#pl-xss')).toHaveCount(0);
  await edit('   ');
  await expect(app.locator('main dt', { hasText: 'Luogo di pubblicazione' })).toHaveCount(0);
  expect((await lib.api('GET', '/books/' + app.url().split('/').pop())).luogo_pubblicazione).toBeNull();
});
test('24.4 the place takes 255 letters and no more', async ({ app }) => {
  await app.open('/nuovo');
  await expect(box(app, 'Luogo di pubblicazione')).toHaveAttribute('maxlength', '255');
});
// full-test 18.2, mobile-admin-books-layout: no cover, or a file that went away: the drawn one
test('18.2 a book without a cover has a drawn one, also when the file is lost', async ({ app, lib }) => {
  const { id } = await lib.api('POST', '/books', { titolo: 'Senza figura', autori: people(['Nessuna Foto']) });
  await app.open('/libro/' + id);
  await expect(app.locator('.cop .senza')).toBeVisible();
  await expect(app.locator('.cop .senza')).toContainText('Senza figura');
  await expect(app.locator('.cop img')).toHaveCount(0);
  // swal-books, pr166-167: a cover from this computer, then the file is lost
  await app.locator('#cop').click();
  await dlg(app).getByLabel('Immagine dal computer').setInputFiles({ name: 'c.png', mimeType: 'image/png', buffer: PNG });
  await btn(dlg(app), 'Usa questa').click();
  await expect.poll(() => app.locator('.cop img').evaluate(i => i.naturalWidth)).toBeGreaterThan(0);
  const dir = path.join(lib.dir, 'copertine');
  for (const f of fs.readdirSync(dir)) fs.rmSync(path.join(dir, f));
  await app.open('/libri?q=' + encodeURIComponent('senza figura'));
  await expect(app.locator('.volume .cop img')).toHaveCount(0);
  await expect(app.locator('.volume .senza')).toBeVisible();
  await app.open('/libro/' + id);
  await app.locator('#cop').click();
  await dlg(app).getByRole('button', { name: 'Togli la copertina' }).click();
  await expect(btn(app, 'Aggiungi copertina')).toBeVisible();
});
test('uppy-image-preview: a picture chosen is seen before it is used', async ({ app, lib }) => {
  const { id } = await lib.api('POST', '/books', { titolo: 'Anteprima' });
  await app.open('/libro/' + id);
  await app.locator('#cop').click();
  await dlg(app).getByLabel('Immagine dal computer').setInputFiles({ name: 'c.png', mimeType: 'image/png', buffer: PNG });
  await expect(dlg(app).locator('img[src^="blob:"], img[src^="data:"]')).toBeVisible({ timeout: 3000 });
});
test('18.4 a long list goes back to its top with one click', async ({ app, lib }) => {
  for (let i = 0; i < 48; i++) await lib.api('POST', '/books', { titolo: 'Lungo elenco ' + i });
  await app.open('/libri?q=' + encodeURIComponent('lungo elenco'));
  const y = () => app.evaluate(() => Math.max(window.scrollY, document.querySelector('#main').scrollTop));
  await app.locator('.volume').last().scrollIntoViewIfNeeded();
  expect(await y()).toBeGreaterThan(500);
  await app.getByRole('button', { name: /inizio|in cima|torna su/i }).click({ timeout: 3000 });
  await expect.poll(y).toBeLessThan(100);
});
test('18.5 the question mark shows the keys', async ({ app }) => {
  await app.open('/libri');
  await app.keyboard.press('?');
  await expect(dlg(app)).toBeVisible({ timeout: 3000 });
  expect(await dlg(app).locator('kbd').count()).toBeGreaterThan(1);
  await app.keyboard.press('Escape');
  await expect(dlg(app)).toHaveCount(0);
});
test('18.5 the keys that are there: slash searches, n adds, not while writing', async ({ app }) => {
  await app.open('/libri');
  await app.keyboard.press('/');
  await expect(app.locator('main [name=q]')).toBeFocused();
  await app.keyboard.type('n/n');
  await expect(app.locator('main [name=q]')).toHaveValue('n/n');
  await app.open('/statistiche');
  await app.keyboard.press('n');
  await expect(app.locator('main h1')).toHaveText('Aggiungi un libro');
});

// full-test 19.2, security-audit-swal-title-escaping, security-hardening B12-B18, pr132-fix-regressions
test('19.2 hostile names are only text, everywhere', async ({ app, lib }) => {
  noNative(app);
  const t = '<script>alert("xss")</script>' + HOSTILE, who = 'A < B "Jerry" & Figli'; // the name of a person loses its tags, as on the web
  const s = await lib.api('POST', '/shelves', { stanza: HOSTILE, scaffale: HOSTILE });
  const g = await lib.api('POST', '/genres', { nome: HOSTILE });
  const b = await lib.api('POST', '/books', { titolo: t, sottotitolo: HOSTILE, autori: [...people([HOSTILE]), ...people([who], 'traduttore')], editori: [HOSTILE], collana: HOSTILE, genere_id: g.id, posizione_id: s.id, parole_chiave: HOSTILE, luogo_pubblicazione: HOSTILE, private_comment: HOSTILE });
  await lib.api('POST', '/loans', { libro_id: b.id, persona: HOSTILE, contatto: HOSTILE });
  await app.open('/libro/' + b.id);
  await expect(app.locator('main h1')).toHaveText(t);
  await expect(row(app, 'Traduttore')).toHaveText(who);
  await clean(app);
  for (const p of ['/', '/libri', '/libri?sort=titolo&genere=' + g.id, '/prestiti', '/archivio/autori', '/archivio/editori', '/archivio/generi', '/archivio/collane', '/scaffali', '/scaffali/' + s.id, '/statistiche', `/libro/${b.id}/modifica`]) {
    await app.open(p); await app.waitForTimeout(60); await clean(app);
  }
  // a name with books is not even asked about: these two have none
  await lib.api('POST', '/authors', { nome: 'C < D "Libera" & Figli' }); await lib.api('POST', '/publishers', { nome: '<b class=xss>Libero</b>' });
  for (const [p, name] of [['/archivio/autori', 'C < D "Libera" & Figli'], ['/archivio/editori', '<b class=xss>Libero</b>'], ['/archivio/collane', '<b class=xss>Jerry</b>'], ['/scaffali', '<b class=xss>Jerry</b>']]) {
    await app.open(p);
    await app.locator('tr', { hasText: name }).getByRole('button', { name: /^Elimina/ }).last().click();
    await expect(dlg(app)).toContainText(name);
    await clean(app);
    await btn(dlg(app), 'Annulla').click();
  }
  await app.open('/prestiti'); await btn(app, 'Nuovo prestito').click();
  await dlg(app).getByRole('combobox', { name: 'Libro' }).pressSequentially('jerry');
  await expect(dlg(app).getByRole('option').first()).toContainText('<b class=xss>Jerry</b>');
  await clean(app);
});
// full-test 19.4, sweetalert2-popups, swal-books
test('19.4 a deleted book is gone from search and from its page', async ({ app, lib }) => {
  noNative(app);
  const { id } = await lib.api('POST', '/books', { titolo: 'SoftDelTest' });
  await app.open('/libro/' + id);
  await app.locator('#altro').click(); await app.locator('#canc').click();
  await expect(btn(dlg(app), 'Annulla')).toBeFocused();
  await btn(dlg(app), 'Annulla').click();
  expect((await lib.api('GET', '/books/' + id)).titolo).toBe('SoftDelTest');
  await app.locator('#altro').click(); await app.locator('#canc').click(); await btn(dlg(app), 'Elimina').click();
  await app.toast('Libro nel cestino.');
  await expect(app.locator('main h1')).toHaveText('Collezione'); // leaving while the list loads is an aborted request, not a defect
  await app.goto('about:blank'); await app.goto(lib.url + '#/libro/' + id);
  await expect(app.locator('main .vuoto')).toBeVisible();
  await expect(app.locator('main')).not.toContainText('SoftDelTest');
  await app.open('/libri?q=softdeltest');
  await expect(app.locator('.volume')).toHaveCount(0);
});
// sweetalert2-comprehensive: author, publisher, genre, series ask first; pressing twice deletes once
test('nothing in the archive goes without a yes', async ({ app, lib }) => {
  noNative(app);
  for (const [k, page] of [['authors', 'autori'], ['publishers', 'editori'], ['series', 'collane'], ['genres', 'generi']]) {
    const nome = 'Da togliere ' + page, { id } = await lib.api('POST', '/' + k, { nome });
    await app.open('/archivio/' + page);
    const del = btn(app, 'Elimina ' + nome), sent = [];
    app.on('request', r => (r.method() === 'DELETE' && r.url().endsWith(`/${k}/${id}`) || r.url().endsWith(`/${k}/delete`) && r.postData() === JSON.stringify({ ids: [id] })) && sent.push(1));
    // the genres keep their actions behind a button
    const menu = async () => { if (k === 'genres') await btn(app, 'Azioni per ' + nome).click(); };
    await menu(); await del.click(); await app.keyboard.press('Escape');
    await expect(dlg(app)).toHaveCount(0);
    await menu(); await expect(del).toBeVisible();
    await del.click(); await expect(dlg(app)).toContainText(nome);
    await btn(dlg(app), 'Elimina').click();
    await app.toast('Eliminato.');
    await expect(app.getByRole('link', { name: nome })).toHaveCount(0);
    expect(sent.length, page).toBe(1);
  }
});
// pr166-167-coverage: replacing the whole library rests on Cancel
test('the dialog that replaces the library rests on Cancel', async ({ app, lib }) => {
  noNative(app);
  await lib.api('POST', '/books', { titolo: 'Resta dov’è' });
  await app.open('/scambio');
  const n = (await lib.api('GET', '/books')).total;
  await app.locator('#rip input').setInputFiles({ name: 'x.zip', mimeType: 'application/zip', buffer: Buffer.from('non uno zip') });
  await expect(btn(dlg(app), 'Annulla')).toBeFocused();
  await app.keyboard.press('Enter');
  await expect(dlg(app)).toHaveCount(0);
  await app.locator('#rip input').setInputFiles({ name: 'x.zip', mimeType: 'application/zip', buffer: Buffer.from('non uno zip') });
  await btn(dlg(app), 'Ripristina').click();
  await expect(app.locator('#toasts .male')).toBeVisible();
  expect((await lib.api('GET', '/books')).total).toBe(n);
});

// security-hardening B7 B8, smoke-install
test('a genre without a name is refused, one with a name is there for the books', async ({ app, lib }) => {
  await app.open('/archivio/generi');
  await btn(app, 'Aggiungi').click(); await btn(dlg(app), 'Salva').click();
  await expect(dlg(app).getByRole('alert')).toBeVisible();
  await expect(dlg(app).getByRole('alert')).not.toContainText(/sql|constraint|panic/i);
  await box(dlg(app), 'Nome').fill('Narrativa di prova'); await btn(dlg(app), 'Salva').click();
  await expect(app.locator('.indice-g').getByRole('link', { name: 'Narrativa di prova' })).toBeVisible();
  await app.open('/nuovo');
  await box(app, 'Titolo').fill('Con il genere nuovo'); await box(app, 'Genere').fill('Narrativa di prova'); await add(app);
  await expect(row(app, 'Genere')).toHaveText('Narrativa di prova');
});
// pr100-media-types, pr100-review-fixes, multisource-scraping: the kinds of things and their words
test('a record has the words of a record', async ({ app, lib }) => {
  await app.open('/nuovo');
  await expect(box(app, 'Tipo').locator('option')).toHaveText(['Libro', 'Disco', 'Audiolibro', 'Film', 'Fumetto', 'Videogioco', 'Gioco da tavolo', 'Altro']);
  await box(app, 'Titolo').fill('Nevermind'); await box(app, 'Tipo').selectOption('disco');
  await box(app, 'Codice a barre (EAN)').fill('0720642442524'); await box(app, 'Etichetta discografica').fill('DGC'); await box(app, 'Tracce').fill('A1. Smells (5:01)'); await box(app, 'Anno').fill('1991'); await box(app, 'Parole chiave').fill('grunge, rock');
  await add(app);
  await expect(row(app, 'Etichetta discografica')).toHaveText('DGC');
  await expect(row(app, 'Tipo')).toHaveText('Disco');
  await expect(app.locator('main dt', { hasText: /^Editore$/ })).toHaveCount(0);
  expect(await only(lib, 'Nevermind')).toMatchObject({ tipo_media: 'disco', ean: '0720642442524', isbn13: null, isbn10: null });
  await app.getByRole('link', { name: 'Modifica' }).click();
  await expect(box(app, 'Tipo')).toHaveValue('disco');
  await expect(box(app, 'Anno')).toHaveValue('1991'); await expect(box(app, 'Parole chiave')).toHaveValue('grunge, rock');
  await lib.api('POST', '/books', { titolo: 'Un libro e basta', editori: ['Casa'] });
  await app.open('/libri?media=disco');
  await expect(app.locator('.volume b')).toHaveText(['Nevermind']);
});

// mobile-admin-books-layout
test('a narrow window: a word without end wraps, nothing is lost', async ({ app, lib }) => {
  const long = 'Donaudampfschifffahrtsgesellschaftskapitänswitwenrentenauszahlungsstelle'.repeat(2);
  const { id } = await lib.api('POST', '/books', { titolo: long, autori: people(['Autore' + 'x'.repeat(70)]), editori: ['Casa' + 'y'.repeat(70)] });
  await lib.api('POST', '/loans', { libro_id: id, persona: 'Anna', data_prestito: '2026-01-01', data_scadenza: '2026-02-01' });
  await app.setViewportSize({ width: 390, height: 800 });
  for (const p of ['/libri', '/libro/' + id, `/libro/${id}/modifica`, '/prestiti', '/archivio/autori', '/']) {
    await app.open(p);
    expect(await app.evaluate(() => [document.documentElement.scrollWidth, document.querySelector('#main').scrollWidth - document.querySelector('#main').clientWidth]), p).toEqual([390, 0]);
  }
  await app.open('/libro/' + id);
  const cut = await app.locator('main h1').evaluate(e => e.scrollWidth - e.clientWidth);
  expect(cut).toBeLessThanOrEqual(0);
  await expect(app.locator('main tbody')).toContainText('1 feb 2026');
  await app.locator('#altro').click();
  await expect(app.locator('#canc')).toBeVisible();
});

// full-test 11.1 21.1-21.4, multilang-install-i18n: each language whole, no sentence of another in it
test('21.1-21.4 every language, none mixed', async ({ app, lib }) => {
  test.setTimeout(150000);
  const { id } = await lib.api('POST', '/books', { titolo: 'Zzz', isbn13: '9780306406157', copie_totali: 2, review: 'Zzz', rating: 3 });
  await lib.api('POST', '/loans', { libro_id: id, persona: 'Zzz', data_prestito: '2026-01-01', data_scadenza: '2026-02-01' });
  const LABEL = { en: ['Language', 'Condition'], fr: ['Langue', 'État'], de: ['Sprache', 'Zustand'], da: ['Sprog', 'Stand'], es: ['Idioma', 'Estado'], ca: ['Llengua', 'Estat'], ar: ['اللغة', 'الحالة'], zh: ['语言', '品相'] };
  for (const l of Object.keys(LABEL)) {
    await app.open('/impostazioni');
    await app.locator('[name=lingua]').selectOption(l);
    await expect(app.locator('html')).toHaveAttribute('lang', l);
    const words = await (await fetch(`${lib.url}i18n/${l}.json`)).json(), foreign = Object.keys(words).filter(k => words[k] !== k && k.length > 3), own = new Set(Object.values(words));
    for (const p of ['/', '/libri', '/libro/' + id, `/libro/${id}/modifica`, '/nuovo', '/aggiungi', '/prestiti', '/archivio/autori', '/scaffali', '/statistiche', '/scambio', '/impostazioni', '/cestino']) {
      await app.open(p);
      const seen = await app.evaluate(() => { const w = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT), o = []; while (w.nextNode()) if (!w.currentNode.parentElement.closest('[name=genere_id],[name=genere],script,.barre')) o.push(w.currentNode.data.trim()); document.querySelectorAll('[aria-label],[placeholder],[title]').forEach(e => o.push(e.getAttribute('aria-label'), e.getAttribute('placeholder'), e.getAttribute('title'))); return o.filter(Boolean); });
      expect(seen.filter(s => foreign.includes(s) && !own.has(s)), `${l} ${p}`).toEqual([]);
    }
    await app.open('/nuovo');
    for (const w of LABEL[l]) expect((await app.locator('main label').allTextContents()).some(x => x.startsWith(w)), `${l}: ${w}`).toBe(true);
  }
  await app.open('/impostazioni');
  await app.locator('[name=lingua]').selectOption('it');
  await expect(app.locator('main h1')).toHaveText('Impostazioni');
  expect((await lib.api('GET', '/settings')).lingua).toBe('it');
});
// swal-settings-admin-tools, settings-themes-hardening: a key is kept, a bad address is refused beside its field
test('11.1 settings are kept, or refused where they are wrong', async ({ app, lib }) => {
  await app.open('/impostazioni?s=servizi');
  const save = id => app.locator(`[data-prova=${id}]`).click(), kept = id => expect(app.locator(`[data-fonte=${id}] .azioni .accanto`)).toHaveText('Salvato');
  // by its role: the name of a field does not take in the word that says it waits to be saved
  const url = app.getByRole('textbox', { name: 'Indirizzo del server', exact: true });
  await box(app, 'Chiave Google Books').fill('AIza-prova'); await url.fill('http://example.org');
  await save('custom');
  await expect(url).toHaveAttribute('aria-invalid', 'true');
  await expect(app.locator('[data-fonte=custom] .err')).toBeVisible();
  // each service is kept by its own button: the key written beside still waits for its own
  expect((await lib.api('GET', '/settings')).google_key ?? '').toBe('');
  await url.fill('https://example.org/{isbn}'); await save('custom'); await kept('custom');
  await save('google'); await kept('google');
  await app.open('/impostazioni?s=servizi');
  await expect(box(app, 'Chiave Google Books')).toHaveValue('AIza-prova');
  await expect(box(app, 'Indirizzo del server')).toHaveValue('https://example.org/{isbn}');
  await lib.api('PUT', '/settings', { google_key: '', custom_url: '' });
});
// tinymce-url-prefix-299: an address in the description stays as it was written
test('an address in a description stays as it was written', async ({ app, lib }) => {
  const d = 'Vedi https://example.org/a?b=1&c=2 e /catalogo/libro.\n\nFine.';
  await app.open('/nuovo');
  await box(app, 'Titolo').fill('Con indirizzo'); await box(app, 'Descrizione').fill(d); await add(app);
  await expect(app.locator('main h1')).toHaveText('Con indirizzo');
  await app.getByRole('link', { name: 'Modifica' }).click();
  await expect(box(app, 'Descrizione')).toHaveValue(d);
  await btn(app, 'Salva').click();
  await expect(app.locator('main h1')).toHaveText('Con indirizzo');
  expect((await only(lib, 'Con indirizzo')).descrizione).toBe(d);
});
