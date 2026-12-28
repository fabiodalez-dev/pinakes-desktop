// Cases carried over from the browser tests of Pinakes, second part (docs/TEST-MATRIX.md, PARTIAL, first 75 files).
const { test, expect } = require('./lib');
const box = (p, l) => p.getByLabel(l, { exact: true });
const hits = (p, n) => expect(p.locator('.testa p')).toContainText(new RegExp(`Risultati: ${n}(\\D|$)`));
const PNG = Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==', 'base64');
/** What a screen reader would find nameless, and a page without its one title or its landmarks. */
const nameless = p => p.evaluate(() => {
  const seen = e => e.checkVisibility(), name = e => (e.getAttribute('aria-label') || [...(e.labels || [])].map(l => l.textContent).join('') || e.textContent.trim() || [...e.querySelectorAll('img')].map(i => i.alt).join('')).trim();
  const bad = [...document.querySelectorAll('button,a[href],input:not([type=hidden]),select,textarea')].filter(e => seen(e) && (e.tagName === 'SELECT' ? ![...e.labels].some(l => l.textContent.trim()) && !e.ariaLabel : !name(e))).map(e => e.outerHTML.slice(0, 120));
  const ids = [...document.querySelectorAll('[id]')].map(e => e.id);
  return [...bad, ...[...document.images].filter(i => !i.hasAttribute('alt')).map(i => 'no alt: ' + i.src), ...ids.filter((x, i) => ids.indexOf(x) !== i).map(x => 'id twice: ' + x),
    ...(document.querySelectorAll('h1').length === 1 ? [] : ['h1: ' + document.querySelectorAll('h1').length]), ...(document.querySelector('main') && document.querySelector('nav,[role=navigation]') ? [] : ['landmarks']), ...(document.title ? [] : ['title'])];
});

// after a failure the rest runs on a new library: what more than one test needs is written here
test.beforeAll(async ({ lib }) => {
  for (const n of ['Haffner', 'Häffner']) await lib.api('POST', '/books', { titolo: `Libro di ${n}`, autori: [{ nome: `"Rolf ${n}"`, ruolo: 'principale' }], collana: `Serie ${n}` });
  const g = (await lib.api('POST', '/genres', { nome: 'Faro' })).id, id = {};
  for (const [i, [t, l]] of [['Faro uno', 'Italiano'], ['Faro due', 'Italiano'], ['Faro tre', 'Dansk']].entries()) id[t] = (await lib.api('POST', '/books', { titolo: t, lingua: l, genere_id: g, anno_pubblicazione: 2000 + i })).id;
  await lib.api('POST', '/loans', { libro_id: id['Faro due'], persona: 'Marta', contatto: 'marta@example.org', note: 'Con cura', data_prestito: '2026-01-01', data_scadenza: '2026-01-10' });
});

// issue-501-exact-quoted-search.spec.js, issue-501-admin-lists.spec.js, issue-501-name-pages.spec.js
test('quotes keep the accents: books, people, series; a name opens its own books', async ({ app }) => {
  for (const [s, n] of [['haffner', 2], ['Häffner', 2], ['"Häffner"', 1], ['"haffner"', 1], ['libro "häffner"', 1], ['„Häffner“', 1], ['"', 5]]) {
    await app.open('/libri?q=zzz'); // from nothing found, so that the answer seen is the new one
    await hits(app, 0);
    await box(app, 'Cerca').fill(s); await box(app, 'Cerca').press('Enter');
    await hits(app, n);
    await expect(box(app, 'Cerca')).toHaveValue(s);
  }
  for (const k of ['autori', 'collane']) for (const [s, n] of [['haffner', 2], ['"häffner"', 1], ['"haffner"', 1]]) {
    await app.open(`/archivio/${k}?q=zzz`);
    await expect(app.locator('tbody tr')).toHaveCount(0);
    await box(app, 'Cerca').fill(s); await box(app, 'Cerca').press('Enter');
    await expect(app.locator('tbody tr'), k + s).toHaveCount(n);
  }
  await app.open('/archivio/autori');
  await app.getByRole('link', { name: 'Rolf Häffner', exact: true }).click();
  await expect(app.locator('.filtrato h2')).toHaveText('Rolf Häffner');
  await expect(app.locator('.volume')).toHaveCount(1);
  await expect(app.locator('.volume')).toContainText('Libro di Häffner');
  await app.locator('.volume a').click();
  await app.locator('.firme').getByRole('link', { name: 'Rolf Häffner' }).click();
  await expect(app.locator('.volume')).toHaveCount(1);
});
// issue-501-search-hint.spec.js, issue-501-quoted-hint.spec.js
test('the search says that quotes ask for the exact words', async ({ app }) => {
  await app.open('/libri');
  await expect(app.locator('main')).toContainText(/virgolette/i);
});
// catalog-facets.spec.js, books-list-wanted-columns-558.spec.js, catalog-reserved-category.spec.js
test('filters add up, show as chips and go away one by one', async ({ app }) => {
  await app.open('/libri');
  const f = app.locator('#filtri');
  const filter = async do_ => { await app.locator('#filt').click(); await do_(); await f.getByRole('button', { name: 'Applica' }).click(); };
  await filter(() => f.getByLabel('Genere').selectOption({ label: 'Faro' }));
  await hits(app, 3);
  await filter(() => f.getByLabel('Lingua').selectOption('Italiano'));
  await hits(app, 2);
  await filter(() => f.getByLabel('Anno, dal').fill('2001'));
  await hits(app, 1);
  await expect(app.locator('.chips [data-off]')).toHaveCount(3);
  await expect(app.locator('#filt')).toContainText('(3)');
  await app.getByRole('button', { name: /^Italiano/ }).click();
  await hits(app, 2);
  await app.reload();
  await expect(app.locator('.chips [data-off]')).toHaveCount(2);
  await app.getByRole('button', { name: 'Rimuovi tutti i filtri' }).click();
  await expect(app.locator('.chips [data-off]')).toHaveCount(0);
  await hits(app, 5);
  await app.goBack();
  await hits(app, 2);
});
// catalog-facets.spec.js: the answer that comes late is not shown
test('the newer search wins over a slower one', async ({ app }) => {
  await app.open('/libri');
  await app.route(/q=faro(&|$)/, async r => { await new Promise(k => setTimeout(k, 1200)); await r.continue(); });
  const q = box(app, 'Cerca');
  await q.fill('faro'); await q.press('Enter');
  await app.waitForTimeout(100);
  await q.fill('faro uno'); await q.press('Enter');
  await hits(app, 1);
  await app.waitForTimeout(1500);
  await hits(app, 1);
  await expect(box(app, 'Cerca')).toHaveValue('faro uno');
});
// books-list-wanted-columns-558.spec.js: covers and list, loan state in both
test('the list shows what is out and what is at home', async ({ app }) => {
  await app.open('/libri?q=faro');
  await expect(app.locator('.volume', { hasText: 'Faro due' })).toContainText('In prestito');
  await expect(app.locator('.volume', { hasText: 'Faro uno' })).not.toContainText('In prestito');
  await app.getByRole('button', { name: 'Mostra elenco' }).click();
  await expect(app.locator('tr', { hasText: 'Faro due' })).toContainText('In prestito');
  await app.getByRole('button', { name: 'Mostra copertine' }).click();
  await expect(app.locator('.volume')).toHaveCount(3);
});
// loan-bulk-extend-ui-281.spec.js, loan-picker-locale-de-281.spec.js
test('a late loan with a new date is late no more', async ({ app, lib }) => {
  await app.open('/prestiti?stato=scaduti');
  await expect(app.locator('tbody')).toContainText('Scaduto');
  await expect(app.locator('#late')).toHaveText('1');
  const d = app.getByRole('dialog');
  await app.locator('[data-menu]').click(); await app.locator('[data-mod]').click();
  await expect(d.getByLabel('Rientro previsto')).toHaveValue('2026-01-10');
  await expect(d.getByLabel('Rientro previsto')).toHaveAttribute('type', 'date');
  await d.getByLabel('Rientro previsto').fill('2999-01-01');
  await d.getByRole('button', { name: 'Salva' }).click();
  await expect(app.locator('main')).toContainText('Nessun prestito');
  await expect(app.locator('#late')).toHaveText('');
  const y = (await lib.api('GET', '/loans?stato=aperti')).items[0];
  expect([y.contatto, y.note, y.data_scadenza]).toEqual(['marta@example.org', 'Con cura', '2999-01-01']);
});
// book-form-comprehensive.spec.js, issue-75-issn-series-volumes.spec.js
test('the form: a title is needed, an ISSN is checked, both are kept', async ({ app }) => {
  await app.open('/nuovo');
  const add = app.getByRole('button', { name: 'Aggiungi alla biblioteca' });
  await add.click();
  await expect(box(app, 'Titolo')).toHaveAttribute('aria-invalid', 'true');
  await box(app, 'Titolo').fill('Rivista "E2E" & <i>altro</i>');
  await box(app, 'ISSN').fill('1234-56789');
  await add.click();
  await expect(box(app, 'ISSN')).toHaveAttribute('aria-invalid', 'true');
  await expect(box(app, 'Titolo')).toHaveValue('Rivista "E2E" & <i>altro</i>');
  await box(app, 'ISSN').fill('1234-567x');
  await box(app, 'Anno').fill('2024');
  await box(app, 'Editore').fill('Casa Uno; Casa Due');
  await add.click();
  await expect(app.locator('h1')).toHaveText('Rivista "E2E" & <i>altro</i>');
  await expect(app.locator('dl').first()).toContainText('1234-567X');
  await expect(app.locator('dl').first()).toContainText('Casa Uno, Casa Due');
  await app.locator('#cop').click();
  await app.getByLabel('Immagine dal computer').setInputFiles({ name: 'c.png', mimeType: 'image/png', buffer: PNG });
  await app.getByRole('button', { name: 'Usa questa' }).click();
  await expect(app.locator('.scheda img').first()).toBeVisible();
  await expect(app.locator('main i')).toHaveCount(0);
  await app.getByRole('link', { name: 'Modifica' }).click();
  for (const [l, v] of [['Titolo', 'Rivista "E2E" & <i>altro</i>'], ['ISSN', '1234-567X'], ['Anno', '2024'], ['Editore', 'Casa Uno; Casa Due'], ['Copie', '1']]) await expect(box(app, l)).toHaveValue(v);
  await app.getByRole('link', { name: 'Annulla' }).click();
  await app.locator('#cop').click();
  await app.getByRole('button', { name: 'Togli la copertina' }).click();
  await expect(app.locator('#cop')).toContainText('Aggiungi copertina');
});
// extra-features.spec.js: copies from 1 to 3; atomic-book-create-356.spec.js
test('more copies from the form', async ({ app }) => {
  await app.open('/libri?q=faro+uno');
  await app.locator('.volume a').click();
  await app.getByRole('link', { name: 'Modifica' }).click();
  await box(app, 'Copie').fill('3');
  await app.getByRole('button', { name: 'Salva', exact: true }).click();
  await expect(app.locator('dt', { hasText: 'Copie' }).locator('+ dd')).toHaveText('3');
});
// issue-237-contributors.spec.js
test('a person is found by pen name; every role stays in its place', async ({ app, lib }) => {
  await lib.api('POST', '/authors', { nome: 'Charles Dodgson', pseudonimo: 'Lewis Carroll' });
  await app.open('/nuovo');
  await box(app, 'Titolo').fill('Alice');
  const n = box(app, 'Nome');
  await n.first().pressSequentially('carroll');
  await app.getByRole('option', { name: /Lewis Carroll/ }).click();
  for (const [who, role] of [['John Tenniel', 'illustratore'], ['Anna Curatrice', 'curatore']]) {
    await app.getByRole('button', { name: 'Aggiungi una persona' }).click();
    await n.last().fill(who);
    await box(app, 'Ruolo').last().selectOption(role);
  }
  await app.getByRole('button', { name: 'Aggiungi alla biblioteca' }).click();
  await expect(app.locator('.firme')).toHaveText('Lewis Carroll (Charles Dodgson)');
  const dl = app.locator('dl').first();
  await expect(dl).toContainText('John Tenniel');
  await expect(dl).toContainText('Anna Curatrice');
  await app.getByRole('link', { name: 'Modifica' }).click();
  await app.getByRole('button', { name: 'Salva', exact: true }).click();
  await expect(app.locator('.firme')).toHaveText('Lewis Carroll (Charles Dodgson)');
  const b = (await lib.api('GET', '/books?q=alice')).items[0];
  expect((await lib.api('GET', '/books/' + b.id)).autori.map(a => a.nome + ':' + a.ruolo)).toEqual(['Charles Dodgson:principale', 'John Tenniel:illustratore', 'Anna Curatrice:curatore']);
});
// film-cataloguing-539.spec.js
test('a film has its card, a book does not', async ({ app }) => {
  await app.open('/nuovo');
  await expect(app.locator('#film')).toBeHidden();
  await box(app, 'Tipo').selectOption('dvd');
  await expect(app.locator('#film')).toBeVisible();
  await box(app, 'Titolo').fill('Knives Out');
  await box(app, 'Nome').fill('Rian Johnson');
  for (const [l, v] of [['Durata (minuti)', '95'], ['Interpreti', 'Ana de Armas, Daniel Craig'], ['Sottotitoli', 'danese, inglese'], ['Età consigliata', '15'], ['Codice regione', 'B']]) await box(app, l).fill(v);
  await app.getByRole('button', { name: 'Aggiungi alla biblioteca' }).click();
  await expect(app.locator('.firme')).toHaveText('Regia: Rian Johnson');
  const dl = app.locator('dl').first();
  for (const x of ['1 h 35 min', 'Ana de Armas, Daniel Craig', 'danese, inglese', '15', 'B']) await expect(dl.locator('dd').filter({ hasText: x }).first()).toBeVisible();
  await app.getByRole('link', { name: 'Modifica' }).click();
  await box(app, 'Tipo').selectOption('libro');
  await expect(box(app, 'Interpreti')).toBeVisible();
  await expect(box(app, 'Tracce')).toBeHidden();
  await app.getByRole('button', { name: 'Salva', exact: true }).click();
  await app.getByRole('link', { name: 'Modifica' }).click();
  await box(app, 'Tipo').selectOption('dvd');
  await expect(box(app, 'Interpreti')).toHaveValue('Ana de Armas, Daniel Craig');
});
// discogs-advanced.spec.js
test('only the records', async ({ app, lib }) => {
  await lib.api('POST', '/books', { titolo: 'Kind of Blue', tipo_media: 'disco' });
  await app.open('/libri');
  await app.locator('#filt').click();
  await app.locator('#filtri').getByLabel('Tipo').selectOption('disco');
  await app.getByRole('button', { name: 'Applica' }).click();
  await hits(app, 1);
  await app.locator('.volume a').click();
  await app.getByRole('link', { name: 'Modifica' }).click();
  await box(app, 'Titolo').fill('Kind of Blue bis');
  await app.getByRole('button', { name: 'Salva', exact: true }).click();
  await expect(app.locator('dt', { hasText: 'Tipo' }).locator('+ dd')).toHaveText('Disco');
});
// flows-d3-import-rules-and-routes.unit.php: an error is written once, as it is
test('an import says which title went wrong, letter by letter', async ({ app }) => {
  await app.open('/scambio');
  await app.locator('input[type=file]').first().setInputFiles({ name: 'x.csv', mimeType: 'text/csv', buffer: Buffer.from("titolo;autori;prezzo\nO'Brien & Sons <b>;A;-3\n") });
  await expect(app.locator('main')).toContainText('Prezzo non valido');
  await expect(app.locator('main')).toContainText("O'Brien & Sons <b>");
});
// admin-list-pagination-544.spec.js, catalog-facets.spec.js
test('page after page: no book twice, and the new page starts from its top', async ({ app, lib }) => {
  for (let i = 0; i < 60; i++) await lib.api('POST', '/books', { titolo: `Pagina ${String(i).padStart(2, '0')}` });
  await app.open('/libri?q=pagina&sort=titolo');
  const nav = app.getByRole('navigation', { name: 'Pagine' }), all = [];
  await expect(nav).toContainText('Pagina 1 di 2');
  await expect(nav.getByRole('button', { name: 'Pagina precedente' })).toBeDisabled();
  all.push(...await app.locator('.volume b').allTextContents());
  await nav.getByRole('button', { name: 'Pagina successiva' }).click();
  await expect(nav).toContainText('Pagina 2 di 2');
  await expect(nav.getByRole('button', { name: 'Pagina successiva' })).toBeDisabled();
  all.push(...await app.locator('.volume b').allTextContents());
  expect(new Set(all).size).toBe(60);
  expect(all).toEqual([...all].sort());
  expect(await app.locator('#main').evaluate(e => e.scrollTop)).toBe(0);
  await expect(app.locator('.volume').first()).toBeInViewport();
  // a new search goes back to the first page
  await box(app, 'Cerca').fill('pagina 05'); await box(app, 'Cerca').press('Enter');
  await hits(app, 1);
});
// extra-features.spec.js: wish list
test('from the wish list to the shelf', async ({ app, lib }) => {
  await lib.api('POST', '/books', { titolo: 'Desiderato', is_desiderata: 1 });
  await app.open('/libri?q=desiderato');
  await hits(app, 0);
  await app.open('/desideri');
  await app.locator('.volume a', { hasText: 'Desiderato' }).click();
  await app.getByRole('button', { name: 'L’ho comprato' }).click();
  await app.locator('dialog').getByRole('button', { name: 'Aggiungi alla collezione' }).click();
  await app.toast('Ora è nella tua collezione.');
  await app.open('/libri?q=desiderato');
  await hits(app, 1);
});
// admin-features.spec.js
test('settings stay after a reload', async ({ app }) => {
  await app.open('/impostazioni');
  await app.locator('[name=giorni_prestito]').fill('21');
  await app.locator('[name=nome]').fill('Casa "Rossi" & <b>figli</b>');
  await app.locator('#generali button.p').click();
  await expect(app.locator('#generali .azioni .accanto')).toHaveText('Salvato');
  await app.open('/impostazioni');
  await expect(app.locator('[name=giorni_prestito]')).toHaveValue('21');
  await expect(app.locator('[name=nome]')).toHaveValue('Casa "Rossi" & <b>figli</b>');
});
// loan-picker-locale-de-281.spec.js, install-french.spec.js, danish-locale-279.unit.php
test('dates and page language follow the interface', async ({ app, lib }) => {
  for (const l of ['de', 'fr', 'da', 'es', 'ca', 'en', 'it']) {
    await lib.api('PUT', '/settings', { lingua: l });
    await app.open('/prestiti');
    await expect(app.locator('html')).toHaveAttribute('lang', l);
    // the day the loan went out, written as that language writes it
    const d = await app.evaluate(l => ['short', 'medium', 'long'].map(dateStyle => new Intl.DateTimeFormat(l, { dateStyle }).format(new Date(2026, 0, 1))).concat(new Intl.DateTimeFormat(l).format(new Date(2026, 0, 1)), new Intl.DateTimeFormat(l, { day: 'numeric', month: 'short', year: 'numeric' }).format(new Date(2026, 0, 1))), l);
    const cell = await app.locator('tbody tr td').nth(3).innerText();
    expect(d, l).toContain(cell);
  }
});
// accessibility-cross-browser.spec.js
test('every page: one title, landmarks, a name for every control', async ({ app, lib }) => {
  const id = (await lib.api('GET', '/books?q=faro+due')).items[0].id, s = (await lib.api('POST', '/shelves', { scaffale: 'A' })).id, bad = {};
  await lib.api('PUT', `/books/${id}`, { posizione_id: s });
  for (const p of ['/', '/libri', '/desideri', '/aggiungi', '/nuovo', '/nuovo?tipo=dvd', `/libro/${id}`, `/libro/${id}/modifica`, '/prestiti', '/archivio/autori', '/archivio/editori', '/archivio/generi', '/archivio/collane', '/scaffali', `/scaffali/${s}`, '/statistiche', '/scambio', '/impostazioni', '/cestino']) {
    await app.open(p);
    if (p === '/libri') await app.locator('#filt').click();
    const x = await nameless(app);
    if (x.length) bad[p] = x;
  }
  expect(bad).toEqual({});
});
// accessibility-cross-browser.spec.js: by keyboard
test('a dialog is reached, closed and left by keyboard', async ({ app }) => {
  await app.open('/prestiti');
  const b = app.getByRole('button', { name: 'Nuovo prestito' });
  await b.focus(); await app.keyboard.press('Enter');
  await expect(app.getByRole('dialog')).toBeVisible();
  expect(await app.evaluate(() => !!document.activeElement.closest('dialog'))).toBe(true);
  await app.keyboard.press('Escape');
  await expect(app.getByRole('dialog')).toHaveCount(0);
  await expect(b).toBeFocused();
});
