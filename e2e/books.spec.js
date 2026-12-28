// The life of a book, by the clicks a person makes. Cases from Pinakes' full-test (phases 3-8, 17-19),
// issue-34, 53, 58, 63, 66, 74, 78, 83, genre-*, csrf/xss.
const { test, expect, sheet } = require('./lib');
const fs = require('node:fs');
test.describe.configure({ mode: 'serial' });
const box = (p, l) => p.getByLabel(l, { exact: true });

test('by ISBN: found, looked at, added; the second time it says so', async ({ app }) => {
  await app.open('/aggiungi');
  await box(app, 'ISBN, titolo o autore').fill('88-07-90038-6');
  await app.keyboard.press('Enter');
  await expect(app.locator('.trovato')).toContainText('Il fu Mattia Pascal');
  await expect(app.locator('.trovato')).toContainText('Luigi Pirandello');
  await app.getByRole('button', { name: 'Aggiungi alla biblioteca' }).click();
  await app.toast('Aggiunto: Il fu Mattia Pascal');
  await box(app, 'ISBN, titolo o autore').fill('9788807900389');
  await app.keyboard.press('Enter');
  await expect(app.locator('.trovato')).toContainText('Ce l’hai già');
});
test('an ISBN nobody knows opens the form with the code in it', async ({ app }) => {
  await app.open('/aggiungi');
  await box(app, 'ISBN, titolo o autore').fill('9780306406157');
  await app.keyboard.press('Enter');
  await app.locator('#ris').getByRole('button', { name: 'Inserisci a mano' }).click();
  await expect(box(app, 'ISBN-13')).toHaveValue('9780306406157');
});
test('by title', async ({ app }) => {
  await app.open('/aggiungi');
  await box(app, 'ISBN, titolo o autore').fill('nome della rosa eco');
  await app.keyboard.press('Enter');
  await expect(app.locator('#ris table')).toBeVisible();
  expect(await app.locator('#ris tbody tr').count()).toBeGreaterThan(5);
});
test('by hand: special letters, a new author, three levels of genre, Dewey', async ({ app, lib }) => {
  let g = null;
  for (const nome of ['Prova uno', 'Prova due', 'Prova tre']) g = (await lib.api('POST', '/genres', { nome, parent_id: g })).id;
  await app.open('/nuovo');
  await box(app, 'Titolo').fill('Smørrebrød & <b>Æbler</b> “à la carte”');
  await box(app, 'Sottotitolo').fill('Perché no?');
  await app.getByLabel('Nome', { exact: true }).fill('Søren Ærø');
  await app.getByRole('button', { name: 'Aggiungi una persona' }).click();
  await app.getByLabel('Nome', { exact: true }).last().fill('Anna Traduttrice');
  await app.getByLabel('Ruolo').last().selectOption('traduttore');
  await box(app, 'Editore').fill('Gyldendal');
  await box(app, 'Genere').fill('Prova uno › Prova due › Prova tre');
  await box(app, 'Dewey').fill('641');
  await box(app, 'Pagine').fill('120');
  await box(app, 'Descrizione').fill('Prima riga\nSeconda <script>alert(1)</script>');
  await app.getByRole('button', { name: 'Aggiungi alla biblioteca' }).click();
  await expect(app.locator('h1')).toHaveText('Smørrebrød & <b>Æbler</b> “à la carte”');
  await expect(app.locator('.testo')).toHaveText(/Prima riga\s+Seconda alert\(1\)/);
  await expect(app.locator('main')).toContainText('Prova uno › Prova due › Prova tre');
  await expect(app.locator('.firme')).toHaveText('Søren Ærø');
});
test('the form refuses and says where', async ({ app }) => {
  await app.open('/nuovo');
  await box(app, 'Titolo').fill('Codice sbagliato');
  await box(app, 'ISBN-13').fill('9788807900388');
  await app.getByRole('button', { name: 'Aggiungi alla biblioteca' }).click();
  await expect(box(app, 'ISBN-13')).toHaveAttribute('aria-invalid', 'true');
  await expect(app.locator('.err')).toContainText('ISBN-13 non valido');
});
test('leaving with changes asks first', async ({ app }) => {
  await app.open('/nuovo');
  await box(app, 'Titolo').fill('Perso');
  await app.locator('#side').getByText('Prestiti').click();
  await expect(app.getByRole('dialog')).toContainText('Uscire senza salvare?');
  await app.getByRole('button', { name: 'Annulla' }).click();
  await expect(box(app, 'Titolo')).toHaveValue('Perso');
  await app.locator('#side').getByText('Prestiti').click();
  await app.getByRole('button', { name: 'Esci' }).click();
  await expect(app.locator('h1')).toHaveText('Prestiti');
});
test('edit keeps what is not touched, and suggests known authors', async ({ app }) => {
  await app.open('/libri?q=smorrebrod');
  await app.locator('.volume a').first().click();
  await app.getByRole('link', { name: 'Modifica' }).click();
  await expect(box(app, 'Genere')).toHaveValue('Prova uno › Prova due › Prova tre');
  await app.getByRole('button', { name: 'Aggiungi una persona' }).click();
  const n = app.getByLabel('Nome', { exact: true }).last();
  await n.pressSequentially('pirand');
  await app.getByRole('option', { name: /Luigi Pirandello/ }).click();
  await expect(n).toHaveValue('Luigi Pirandello');
  await box(app, 'Lingua').fill('Dansk');
  await app.getByRole('button', { name: 'Salva', exact: true }).click();
  await expect(app.locator('.firme')).toHaveText('Søren Ærø, Luigi Pirandello');
  await expect(app.locator('dl').first()).toContainText('Dansk');
});
test('search: title, author, keyword, phrase, filter', async ({ app, lib }) => {
  await lib.api('POST', '/books', { titolo: 'Atlante', parole_chiave: 'geografia, carte nautiche', autori: [{ nome: 'Anna Rossi', ruolo: 'principale' }] });
  const q = app.locator('main [name=q]');
  for (const [s, n] of [['atlante', 1], ['rossi anna', 1], ['nautiche', 1], ['"carte nautiche"', 1], ['"nautiche carte"', 0], ['9788807900389', 1], ['LIB-000001', 1]]) {
    await app.open('/libri');
    await q.fill(s); await q.press('Enter');
    await expect(app.locator('.testa p')).toContainText(`Risultati: ${n}`);
  }
  await app.open('/libri');
  await app.getByRole('button', { name: 'Filtri' }).click();
  await app.locator('#filtri').getByLabel('Genere').selectOption({ label: 'Prova uno' });
  await app.getByRole('button', { name: 'Applica' }).click();
  await expect(app.locator('.volume')).toHaveCount(1);
  await app.getByRole('button', { name: /Prova uno/ }).click();
  await expect(app.locator('.volume')).toHaveCount(3);
});
test('reading state, stars and favourite from the page of the book', async ({ app }) => {
  await app.open('/libri?q=atlante');
  await app.locator('.volume a').first().click();
  await expect(app.locator('h1')).toHaveText('Atlante');
  await app.locator('[name=stato_lettura]').selectOption('letto');
  await expect(app.getByLabel('Finito il')).not.toHaveValue('');
  await app.getByRole('button', { name: '4 su 5' }).click();
  await expect(app.getByRole('button', { name: '4 su 5' })).toHaveAttribute('aria-pressed', 'true');
  await app.locator('#altro').click();
  await app.getByRole('button', { name: 'Preferito' }).click();
  await expect(app.locator('.segnali')).toContainText('Nei preferiti');
  await app.locator('#altro').click();
  await expect(app.getByRole('button', { name: 'Nei preferiti' })).toBeVisible();
});
test('several at once: change, then the bin and back', async ({ app }) => {
  await app.open('/libri');
  for (const t of ['Atlante', 'Smørrebrød']) await app.getByRole('checkbox', { name: new RegExp('Seleziona ' + t) }).check({ force: true });
  await expect(app.locator('.scelti')).toContainText('Selezionati: 2');
  await app.locator('.scelti').getByRole('button', { name: 'Modifica' }).click();
  await app.getByRole('dialog').getByLabel('Aggiungi parole chiave').fill('cucina');
  await app.getByRole('dialog').getByRole('button', { name: 'Applica' }).click();
  await app.toast('Libri modificati: 2');
  await app.getByRole('checkbox', { name: /Seleziona Atlante/ }).check({ force: true });
  await app.locator('.scelti').getByRole('button', { name: 'Elimina' }).click();
  await app.getByRole('dialog').getByRole('button', { name: 'Elimina' }).click();
  await expect(app.locator('.volume')).toHaveCount(2);
  await app.open('/cestino');
  await app.getByRole('button', { name: 'Recupera' }).click();
  await app.toast('Libro recuperato.');
  await app.open('/libri');
  await expect(app.locator('.volume')).toHaveCount(3);
});
test('authors and publishers are merged, renamed, removed', async ({ app, lib }) => {
  await lib.api('POST', '/books', { titolo: 'Doppione', autori: [{ nome: 'L. Pirandello', ruolo: 'principale' }], editori: ['Feltrinelli Ed.'] });
  await app.open('/archivio/autori?q=pirandello');
  for (const c of await app.locator('tbody input').all()) await c.check();
  await app.locator('.scelti').getByRole('button', { name: 'Unisci' }).click();
  await app.getByLabel('Voce da tenere').selectOption({ label: /^Luigi/ .test('Luigi') ? await app.getByLabel('Voce da tenere').locator('option', { hasText: 'Luigi' }).textContent() : '' });
  await app.getByRole('dialog').getByRole('button', { name: 'Unisci' }).click();
  await app.toast('Voci unite.');
  await expect(app.locator('tbody tr')).toHaveCount(1);
  await expect(app.locator('tbody .num')).toHaveText('3');
  await app.open('/archivio/editori?q=feltrinelli');
  await app.getByRole('button', { name: 'Modifica Feltrinelli Ed.' }).click();
  await app.getByRole('dialog').getByLabel('Nome').fill('Feltrinelli Tascabili');
  await app.getByRole('dialog').getByRole('button', { name: 'Salva' }).click();
  await expect(app.locator('tbody')).toContainText('Feltrinelli Tascabili');
});
test('genres: add below, merge', async ({ app }) => {
  await app.open('/archivio/generi');
  await app.getByRole('button', { name: 'Azioni per Prova uno' }).click();
  await app.getByRole('button', { name: 'Aggiungi sottogenere a Prova uno' }).click();
  await app.getByRole('dialog').getByLabel('Nome').fill('Prova quattro');
  await app.getByRole('dialog').getByRole('button', { name: 'Salva' }).click();
  await expect(app.getByRole('link', { name: 'Prova quattro' })).toBeVisible();
  await app.getByRole('button', { name: 'Azioni per Prova quattro' }).click();
  await app.getByRole('button', { name: 'Unisci Prova quattro' }).click();
  await app.getByRole('dialog').getByLabel('Voce da tenere').selectOption({ label: 'Prova uno › Prova due' });
  await app.getByRole('dialog').getByRole('button', { name: 'Unisci' }).click();
  await app.toast('Voci unite.');
  await expect(app.getByRole('link', { name: 'Prova quattro' })).toHaveCount(0);
});

test('the cursor is not taken away from who is already writing', async ({ app, lib }) => {
  await lib.api('POST', '/books', { titolo: 'Per passare dal catalogo' });
  await app.open('/catalogo');
  // as quick as it can be: the field is chosen the moment the form is there
  await app.evaluate(() => {
    new MutationObserver((_, o) => { const i = document.querySelector('#main [name=proprietario]'); if (i) { o.disconnect(); i.focus(); } }).observe(document.querySelector('#main'), { childList: true, subtree: true });
    location.hash = '/nuovo';
  });
  await expect(app.locator('[name=proprietario]')).toBeFocused();
  await app.waitForTimeout(700);
  await expect(app.locator('[name=proprietario]')).toBeFocused();
});

// ---- what a page must not take away from who is using it ------------------------
test('the search keeps what is typed, its spaces and its cursor: only the results and the address follow', async ({ app, lib, browserName }) => {
  for (const titolo of ['Una casa in collina', 'Una casa al mare', 'Unacasa']) await lib.api('POST', '/books', { titolo });
  await app.open('/libri');
  const q = app.locator('main [name=q]'), found = app.locator('main .testa').first().locator('p');
  await q.click();
  const field = await q.elementHandle();
  await q.pressSequentially('una ');
  await app.waitForTimeout(600);
  await q.pressSequentially('casa');
  await expect(q).toHaveValue('una casa');
  // the two words are looked for apart: «unacasa», which the field used to become, finds one title only
  await expect(found).toContainText('Risultati: 3');
  await expect(app.locator('#esito')).toContainText('Una casa in collina');
  await expect(app).toHaveURL(/#\/libri\?q=una\+casa$/);
  expect(await field.evaluate(i => i.isConnected && i === document.activeElement), 'the field is the one that was there').toBe(true);
  // in the middle of the words, too
  await q.evaluate(i => i.setSelectionRange(3, 3));
  await q.pressSequentially('x');
  await app.waitForTimeout(600);
  await expect(found).toContainText('Risultati: 0');
  await q.press('Backspace');
  await q.pressSequentially(' ');
  await app.waitForTimeout(600);
  await q.pressSequentially('bella');
  await expect(q).toHaveValue('una bella casa');
  // pasted with spaces around: the field keeps them, the search does without
  await q.fill('');
  await app.keyboard.insertText('  unacasa ');
  await expect(found).toContainText('Risultati: 1');
  await expect(q).toHaveValue('  unacasa ');
  await expect(app).toHaveURL(/#\/libri\?q=unacasa$/);
  // a word that is still being composed is not looked for, and nothing interrupts it
  if (browserName === 'chromium') {
    const keys = await app.context().newCDPSession(app);
    await q.fill('');
    await expect(app).toHaveURL(/#\/libri$/);
    await keys.send('Input.imeSetComposition', { text: 'ie', selectionStart: 2, selectionEnd: 2 });
    await app.waitForTimeout(600);
    await expect(app).toHaveURL(/#\/libri$/);
    await keys.send('Input.insertText', { text: '家' });
    await expect(q).toHaveValue('家');
    await expect(app).toHaveURL(/#\/libri\?q=%E5%AE%B6$/);
    await expect(found).toContainText('Risultati: 0');
  }
  // the other area takes the same search with it
  await q.fill('unacasa');
  await expect(found).toContainText('Risultati: 1');
  await app.locator('#aree').getByRole('link', { name: 'Consulta' }).click();
  await expect(app).toHaveURL(/#\/catalogo\?q=unacasa$/);
  await expect(app.locator('#esito .volume')).toHaveCount(1);
});
test('what is selected and no longer on the page is counted, named before it is deleted, and can be let go', async ({ app, lib }) => {
  for (const titolo of ['Selezione uno', 'Selezione due', 'Altrove tre']) await lib.api('POST', '/books', { titolo });
  await app.open('/libri?q=selezione');
  const bar = app.locator('.scelti'), q = app.locator('main [name=q]');
  for (const n of ['uno', 'due']) await app.getByRole('checkbox', { name: 'Seleziona Selezione ' + n }).check({ force: true });
  await expect(bar).toContainText('Selezionati: 2');
  await expect(bar).not.toContainText('Non in questa pagina');
  await q.fill('altrove'); await q.press('Enter');
  await expect(app.locator('#esito .volume')).toHaveCount(1);
  await expect(bar).toContainText('Non in questa pagina: 2');
  await app.getByRole('checkbox', { name: 'Seleziona Altrove tre' }).check({ force: true });
  await bar.getByRole('button', { name: 'Elimina' }).click();
  const d = app.getByRole('dialog');
  await expect(d).toContainText('Libri da eliminare: 3');
  await expect(d.locator('li')).toHaveText(['Selezione uno', 'Selezione due', 'Altrove tre']);
  await expect(d).toContainText('Non in questa pagina: 2');
  await d.getByRole('button', { name: 'Annulla' }).click();
  await bar.getByRole('button', { name: 'Deseleziona gli altri' }).click();
  await expect(bar).toContainText('Selezionati: 1');
  await expect(bar).not.toContainText('Non in questa pagina');
  // what the library refuses is said, and nothing is lost of the selection
  // (a refusal that names a field is not written in the console, which the tests want clean)
  await app.route('**/api/books/bulk', r => r.fulfill({ status: 422, json: { error: 'Il disco è pieno.', data: { field: 'ids' } } }), { times: 1 });
  await bar.getByRole('button', { name: 'Elimina' }).click();
  await app.getByRole('dialog').getByRole('button', { name: 'Elimina' }).click();
  await app.toast('Il disco è pieno.');
  await expect(bar).toContainText('Selezionati: 1');
  await bar.getByRole('button', { name: 'Annulla' }).click();
  await expect(bar).toBeHidden();
  // so is a list of choices that does not arrive
  await app.route('**/api/overview/autore*', r => r.fulfill({ status: 422, json: { error: 'Elenco non disponibile.', data: { field: 'nome' } } }), { times: 1 });
  await app.locator('[data-f=autore] summary').click();
  await app.toast('Elenco non disponibile.');
});
test('a save that fails leaves the button and the details already written', async ({ app, lib }) => {
  await app.open('/aggiungi');
  await box(app, 'ISBN, titolo o autore').fill('9788806219352');
  await app.keyboard.press('Enter');
  const add = app.getByRole('button', { name: 'Aggiungi alla biblioteca' });
  await app.locator('#subito summary').click();
  await box(app, 'Provenienza').fill('Mercatino');
  await app.route('**/api/books', r => r.fulfill({ status: 422, json: { error: 'Il disco è pieno.', data: { field: 'titolo' } } }), { times: 1 });
  await add.click();
  await app.toast('Il disco è pieno.');
  await expect(add).toBeEnabled();
  await expect(box(app, 'Provenienza')).toHaveValue('Mercatino');
  await add.click();
  await app.toast('Aggiunto: ');
  expect((await lib.api('GET', '/books?q=9788806219352')).items[0].from_where).toBe('Mercatino');
});
test('a cover taken away comes back with Annulla', async ({ app, lib }) => {
  const id = (await lib.api('POST', '/books', { titolo: 'Con la copertina' })).id;
  const name = (await (await fetch(`${lib.url}api/books/${id}/cover`, { method: 'POST', body: fs.readFileSync(sheet('notizie.example_porto.png')) })).json()).copertina;
  expect(name).toBeTruthy();
  await app.open(`/libro/${id}`);
  await app.getByRole('button', { name: 'Cambia copertina' }).click();
  await app.getByRole('dialog').getByRole('button', { name: 'Togli la copertina' }).click();
  await expect(app.getByRole('button', { name: 'Aggiungi copertina' })).toBeVisible();
  await app.toast('Copertina tolta.');
  expect((await lib.api('GET', `/books/${id}`)).copertina).toBeNull();
  await app.locator('#toasts').getByRole('button', { name: 'Annulla' }).click();
  await expect(app.getByRole('button', { name: 'Cambia copertina' })).toBeVisible();
  expect((await lib.api('GET', `/books/${id}`)).copertina).toBe(name);
});
test('a date is saved when its field is left, not at every digit of its year', async ({ app, lib, browserName, headless }) => {
  // the engine Playwright has for Linux without a window leaves the box of a date empty: the one of the program is tried by the CI in a window
  test.skip(browserName === 'webkit' && process.platform === 'linux' && headless, 'no parts of a date to write in');
  const id = (await lib.api('POST', '/books', { titolo: 'Con le date' })).id, saved = async k => (await lib.api('GET', `/books/${id}`))[k];
  await app.open(`/libro/${id}`);
  const from = app.locator('[name=date_started]'), to = app.locator('[name=date_read]');
  // Chromium goes on to the next part of a date by itself, WebKit with Tab
  const write = async s => { for (const [i, part] of s.split('/').entries()) { if (i && browserName === 'webkit') await app.keyboard.press('Tab'); for (const k of part) await app.keyboard.press(k); } };
  // and Chromium stops at the button of the calendar on its way out of the field
  const leave = async () => { const was = await app.evaluate(() => document.activeElement.name); do await app.keyboard.press('Tab'); while (await app.evaluate(n => document.activeElement.name === n, was)); };
  await from.focus();
  await write('03/03/2');
  await app.waitForTimeout(500);
  expect(await saved('date_started'), 'the year 2 is not a date to keep').toBeNull();
  await expect(from).toBeFocused();
  await write('024');
  await expect(from).toHaveValue('2024-03-03');
  await app.waitForTimeout(400);
  expect(await saved('date_started')).toBeNull();
  // leaving the field saves, and the keyboard is in the next one, where writing goes on undisturbed
  await leave();
  await app.toast('Salvato.');
  expect(await saved('date_started')).toBe('2024-03-03');
  await expect(to).toBeFocused();
  await write('04/04/20');
  await app.waitForTimeout(500);
  await expect(to).toBeFocused();
  await expect(to).toHaveValue('0020-04-04');
  // a year left at two digits is asked about, and a no puts back what there was
  await from.focus();
  await expect(app.getByRole('dialog')).toContainText('Salvare una data dell’anno 20?');
  await app.getByRole('dialog').getByRole('button', { name: 'Annulla' }).click();
  await expect(to).toHaveValue('');
  await expect(to).toBeFocused();
  expect(await saved('date_read')).toBeNull();
  // Enter saves too, and the field keeps the keyboard
  await write('05/05/2024');
  const before = await to.elementHandle();
  await app.keyboard.press('Enter');
  await expect.poll(() => saved('date_read')).toBe('2024-05-05');
  // the page is drawn again after the save: what follows begins on the new one
  await expect.poll(() => before.evaluate(i => i.isConnected)).toBe(false);
  await expect(to).toBeFocused();
  // a date that arrives whole, as from the calendar, is saved at once; and a year of two digits that is wanted so is kept after a yes
  const old = await from.elementHandle();
  await from.fill('');
  await expect.poll(() => saved('date_started')).toBeNull();
  await expect.poll(() => old.evaluate(i => i.isConnected)).toBe(false);
  await expect(from).toBeFocused();
  await write('06/06/20');
  await to.focus();
  await app.getByRole('dialog').getByRole('button', { name: 'Salva' }).click();
  await expect.poll(() => saved('date_started')).toBe('0020-06-06');
});
// the answer to the save may be late, and so may the page that is drawn again after it: the keys that arrive in the field meanwhile are of who is writing
for (const [what, kept] of [['its save', 'PUT'], ['the page drawn again after it', 'GET']]) test(`what is written again in a field while ${what} is on its way is not taken away`, async ({ app, lib, browserName }) => {
  const id = (await lib.api('POST', '/books', { titolo: 'Con una data' })).id, saved = async () => (await lib.api('GET', `/books/${id}`)).date_started;
  await lib.api('PUT', `/books/${id}`, { date_started: '2024-03-03' });
  await app.open(`/libro/${id}`);
  const from = app.locator('[name=date_started]');
  await expect(from).toHaveValue('2024-03-03');
  // what is asked of the record is kept back until the keys have arrived: the save itself, or the first reading that follows it
  let held, sent = false;
  await app.route(`**/api/books/${id}`, async r => {
    const m = r.request().method(), hold = !held && m === kept && (kept === 'PUT' || sent);
    if (m === 'PUT') sent = true;
    if (hold) await new Promise(f => { held = f; });
    await r.fallback();
  });
  await from.fill('');
  await expect.poll(() => !!held).toBe(true);
  for (const [i, part] of ['06', '06', '2025'].entries()) { if (i && browserName === 'webkit') await app.keyboard.press('Tab'); for (const k of part) await app.keyboard.press(k); }
  await expect(from).toHaveValue('2025-06-06');
  held();
  await expect.poll(saved).toBeNull();
  await app.toast('Salvato.');
  await app.waitForTimeout(400);
  await expect(from).toHaveValue('2025-06-06');
  await expect(from).toBeFocused();
  // and it is saved when the field is left, as any date; the page that was owed is drawn once nobody is writing in a field of it
  const was = await app.evaluate(() => document.activeElement.name), old = await from.elementHandle();
  do await app.keyboard.press('Tab'); while (await app.evaluate(n => document.activeElement.name === n, was));
  await expect.poll(saved).toBe('2025-06-06');
  await app.locator('main h1').click();
  await expect.poll(() => old.evaluate(i => i.isConnected)).toBe(false);
  await expect(from).toHaveValue('2025-06-06');
});
test('after a choice the keyboard is still on the control that was used', async ({ app, lib }) => {
  const id = (await lib.api('POST', '/books', { titolo: 'Da tastiera' })).id;
  await app.open(`/libro/${id}`);
  const state = app.locator('[name=stato_lettura]');
  await state.focus();
  await state.selectOption('in_lettura');
  await expect(app.getByLabel('Iniziato il')).not.toHaveValue('');
  await expect(state).toBeFocused();
  await app.getByRole('button', { name: '4 su 5' }).focus();
  await app.keyboard.press('Enter');
  await expect(app.getByRole('button', { name: '4 su 5' })).toHaveAttribute('aria-pressed', 'true');
  await expect(app.getByRole('button', { name: '4 su 5' })).toBeFocused();
  // what is done less often is under «Altro»: the keyboard goes in, and after the choice it is on the button that opened it
  await app.locator('#altro').focus();
  await app.keyboard.press('Enter');
  await expect(app.getByRole('button', { name: 'Preferito' })).toBeFocused();
  await app.keyboard.press('Enter');
  await expect(app.locator('.segnali')).toContainText('Nei preferiti');
  await expect(app.locator('#altro')).toBeFocused();
});
test('the headings name the thing, not whose it is', async ({ app, lib }) => {
  const id = (await lib.api('POST', '/books', { titolo: 'Una voce sola', from_where: 'Mercatino' })).id;
  await app.open(`/libro/${id}`);
  await expect(app.locator('main h2').filter({ hasText: /^(Lettura|Copie|Questa copia)$/ })).toHaveText(['Lettura', 'Copie', 'Questa copia']);
  // the heading says «Lettura»: the field under it is not called the same
  await expect(app.getByRole('combobox', { name: 'Stato', exact: true })).toHaveValue('da_leggere');
  await app.getByRole('link', { name: 'Modifica' }).click();
  await expect(box(app, 'Tag')).toBeVisible();
  await expect(app.locator('legend', { hasText: 'Questa copia' })).toBeVisible();
  for (const page of [`/libro/${id}`, `/libro/${id}/modifica`, `/scheda/${id}`]) {
    await app.open(page);
    expect(await app.locator('main').evaluate(m => [...m.querySelectorAll('h2, h3, legend, label, dt')].map(e => e.textContent.trim()).filter(x => /^(Il mio|La mia|I miei|Le mie) /.test(x)))).toEqual([]);
  }
});

// ---- the page of an item and its form, made lighter: an index, sections that close, two things to do in sight
// The other tests keep everything open, as the pages were. Here they are as one meets them: closed, nothing remembered yet.
const fresh = async (app, hash) => { await app.open('/libri'); await app.evaluate(() => { localStorage.setItem('pinakes-tutto-aperto', '0'); localStorage.removeItem('pinakes-sezioni'); }); await app.open(hash); };
const bar = (app, id) => app.locator(`#${id} > .testa > h2 > button, #${id} > legend > button`), under = (app, id) => app.locator(`#${id}-corpo`);
const index = app => app.getByRole('navigation', { name: 'Indice' });
const top = (app, of) => of.evaluate(n => n.getBoundingClientRect().top - document.querySelector('#main').getBoundingClientRect().top);

test('two things to do are in sight, the rest is under «Altro»: with the mouse and with the keyboard', async ({ app, lib }) => {
  const id = (await lib.api('POST', '/books', { titolo: 'Con il menu' })).id;
  await app.open(`/libro/${id}`);
  const more = app.locator('#altro'), menu = app.getByRole('group', { name: 'Altro' }), bin = menu.getByRole('button', { name: 'Elimina' });
  await expect(app.locator('.dati > .azioni').locator('.b:visible')).toHaveText(['Presta', 'Modifica', 'Altro']);
  await expect(more).toHaveAttribute('aria-haspopup', 'true');
  await expect(more).toHaveAttribute('aria-expanded', 'false');
  await expect(menu).toBeHidden();
  // the arrow opens it and goes in; the arrows go round, Home and End to the ends
  await more.focus();
  await app.keyboard.press('ArrowDown');
  await expect(more).toHaveAttribute('aria-expanded', 'true');
  await expect(menu.getByRole('button')).toHaveText(['Preferito', 'Completa i dati', 'Confronta', 'Etichetta', 'È la stessa opera di…', 'Esce dalla biblioteca…', 'Elimina']);
  await expect(menu.getByRole('button', { name: 'Preferito' })).toBeFocused();
  await app.keyboard.press('ArrowDown');
  await expect(menu.getByRole('button', { name: 'Completa i dati' })).toBeFocused();
  await app.keyboard.press('End');
  await expect(bin).toBeFocused();
  await app.keyboard.press('ArrowDown');
  await expect(menu.getByRole('button', { name: 'Preferito' })).toBeFocused();
  await app.keyboard.press('ArrowUp');
  await expect(bin).toBeFocused();
  await app.keyboard.press('Home');
  await expect(menu.getByRole('button', { name: 'Preferito' })).toBeFocused();
  // what cannot be taken back lightly is the last one, apart from the others and in its colour
  expect(await bin.evaluate(b => [b.previousElementSibling.tagName, b === b.parentElement.lastElementChild])).toEqual(['HR', true]);
  expect(await bin.evaluate(b => { const p = document.createElement('i'); p.style.color = 'var(--bad)'; b.after(p); const c = getComputedStyle(p).color; p.remove(); return getComputedStyle(b).color === c && c !== getComputedStyle(b.parentElement.firstElementChild).color; })).toBe(true);
  // Esc closes it, and the keyboard is on the button that opened it
  await app.keyboard.press('Escape');
  await expect(menu).toBeHidden();
  await expect(more).toBeFocused();
  await expect(more).toHaveAttribute('aria-expanded', 'false');
  // so does a click elsewhere
  await more.click();
  await expect(menu).toBeVisible();
  await app.locator('main h1').click();
  await expect(menu).toBeHidden();
  // a choice closes it and does its work; what it opened gives the keyboard back to the button
  await more.click();
  await bin.click();
  await expect(menu).toBeHidden();
  await app.getByRole('dialog').getByRole('button', { name: 'Annulla' }).click();
  await expect(more).toBeFocused();
  expect((await lib.api('GET', `/books/${id}`)).titolo).toBe('Con il menu');
});
test('on a wish what is in sight is buying it; on an item that is out, taking it back', async ({ app, lib }) => {
  const wish = (await lib.api('POST', '/books', { titolo: 'Da comprare un giorno', is_desiderata: 1 })).id, out = (await lib.api('POST', '/books', { titolo: 'Fuori casa' })).id;
  await lib.api('POST', '/loans', { libro_id: out, persona: 'Marta Bianchi', data_prestito: '2025-01-01', data_scadenza: '2025-02-01' });
  await app.open(`/libro/${wish}`);
  await expect(app.locator('.dati > .azioni').locator('.b:visible')).toHaveText(['L’ho comprato', 'Modifica', 'Altro']);
  await app.locator('#altro').click();
  await expect(app.getByRole('group', { name: 'Altro' }).getByRole('button')).toHaveText(['Preferito', 'Completa i dati', 'Confronta', 'È la stessa opera di…', 'Ordinato…', 'Elimina']);
  await app.open(`/libro/${out}`);
  await expect(app.locator('.segnali')).toContainText('In prestito a Marta Bianchi, dal 1 gen 2025');
  await expect(app.locator('#presta')).toHaveCount(0);
  await expect(app.locator('.dati > .azioni').locator('.b:visible')).toHaveText(['Riprendi da Marta Bianchi', 'Modifica', 'Altro']);
  await app.locator('#riprendi').click();
  // it is back: it can be lent again, and the keyboard is there
  await expect(app.locator('#presta')).toBeEnabled();
  await expect(app.locator('#presta')).toBeFocused();
  await expect(app.locator('.segnali')).toHaveCount(0);
  expect((await lib.api('GET', `/loans?libro=${out}`)).items[0].data_restituzione).toBeTruthy();
});
test('the index of the page stays in view, says where the page is, and is walked with the arrows', async ({ app, lib }) => {
  const id = (await lib.api('POST', '/books', { titolo: 'Con indice', descrizione: 'Una storia lunga. '.repeat(40), from_where: 'Mercatino', numero_pagine: 200 })).id;
  await app.open(`/libro/${id}`);
  const nav = index(app), link = n => nav.getByRole('button', { name: n, exact: true });
  await expect(link('Lettura')).toHaveAttribute('aria-current', 'location');
  expect(await top(app, nav)).toBeGreaterThan(300);
  // a click goes there: the section is marked, the keyboard is on its title
  await link('Edizione').click();
  await expect(link('Edizione')).toHaveAttribute('aria-current', 'location');
  await expect(nav.locator('[aria-current]')).toHaveCount(1);
  await expect(bar(app, 'edizione')).toBeFocused();
  await expect(app.locator('#edizione')).toBeInViewport();
  // the page has moved under the index, which has stayed
  expect(await app.locator('#main').evaluate(m => m.scrollTop)).toBeGreaterThan(400);
  expect(Math.abs(await top(app, nav))).toBeLessThan(40);
  // moved by hand, the page says where it is
  await app.locator('#main').evaluate(m => { m.scrollTop = 0; });
  await expect(link('Lettura')).toHaveAttribute('aria-current', 'location');
  await app.locator('#main').evaluate(m => { m.scrollTop = m.scrollHeight; });
  await expect(nav.locator('[data-sezione]').last()).toHaveAttribute('aria-current', 'location');
  expect(Math.abs(await top(app, nav))).toBeLessThan(40);
  // Tab meets the index once, at the place the page is at: the arrows reach the other names
  await app.locator('#main').evaluate(m => { m.scrollTop = 0; });
  await expect(link('Lettura')).toHaveAttribute('tabindex', '0');
  await expect(nav.locator('[data-sezione][tabindex="0"]')).toHaveCount(1);
  await link('Lettura').focus();
  await app.keyboard.press('ArrowDown');
  await expect(link('Dove si trova')).toBeFocused();
  await app.keyboard.press('End');
  await expect(nav.locator('[data-sezione]').last()).toBeFocused();
  await app.keyboard.press('Home');
  await expect(link('Lettura')).toBeFocused();
  await app.keyboard.press('ArrowDown');
  await app.keyboard.press('Enter');
  await expect(bar(app, 'posto')).toBeFocused();
});
test('in a narrow window the index is a chooser at the top of the page', async ({ app, lib }) => {
  const id = (await lib.api('POST', '/books', { titolo: 'In tasca', from_where: 'Mercatino' })).id;
  await app.setViewportSize({ width: 390, height: 844 });
  for (const [page, to, part] of [[`/libro/${id}`, 'Edizione', 'edizione'], [`/libro/${id}/modifica`, 'Questa copia', 'questa-copia']]) {
    await fresh(app, page);
    const nav = index(app), pick = nav.getByRole('combobox', { name: 'Sezioni' });
    await expect(pick).toBeVisible();
    await expect(nav.locator('[data-sezione]').first()).toBeHidden();
    expect(await nav.evaluate(n => n.getBoundingClientRect().top < document.querySelector('#main .dati h1, #main form').getBoundingClientRect().top)).toBe(true);
    // choosing goes there and opens what was closed; the chooser stays at the top
    await expect(bar(app, part)).toHaveAttribute('aria-expanded', 'false');
    await pick.selectOption({ label: to });
    await expect(bar(app, part)).toHaveAttribute('aria-expanded', 'true');
    await expect(bar(app, part)).toBeInViewport();
    await expect(pick).toHaveValue(part);
    await expect(pick).toBeFocused();
    expect(await top(app, nav)).toBeLessThan(40);
    expect(await app.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
  }
  // on the form nothing stands between what every item has and the first group, which is closed
  expect(await app.locator('form > fieldset:visible').evaluateAll(l => [l[0].id, l[1].querySelector('legend button').getAttribute('aria-expanded')])).toEqual(['essenziali', 'false']);
});
test('a section with nothing in it is one line; what is opened and closed is remembered for the items of the same kind', async ({ app, lib }) => {
  const [one, two, disc] = await Promise.all([['Leggero uno'], ['Leggero due'], ['Leggero disco', 'disco']].map(async ([titolo, tipo_media]) => (await lib.api('POST', '/books', { titolo, tipo_media, from_where: 'Mercatino' })).id));
  await fresh(app, `/libro/${one}`);
  // nothing in it: the title and what adds to it, on one line, and a paler name in the index
  for (const [id, add] of [['copie-mie', 'Aggiungi una copia'], ['letture', 'Aggiungi una lettura'], ['appunti', 'Aggiungi una nota'], ['attese', 'Nuova prenotazione']]) {
    await expect(bar(app, id)).toHaveAttribute('aria-expanded', 'false');
    await expect(under(app, id)).toBeHidden();
    await expect(app.locator(`#${id} > .testa`).getByRole('button', { name: add })).toBeVisible();
    expect(await app.locator('#' + id).evaluate(s => s.getBoundingClientRect().height)).toBeLessThan(70);
    await expect(index(app).locator(`[data-sezione="${id}"]`)).toHaveClass(/vuota/);
  }
  // what is used every day is open; what is looked at seldom waits closed with what it holds
  await expect(bar(app, 'lettura')).toHaveAttribute('aria-expanded', 'true');
  await expect(bar(app, 'questa-copia')).toHaveAttribute('aria-expanded', 'false');
  await expect(under(app, 'questa-copia')).toBeHidden();
  expect(await app.locator('#main').evaluate(m => m.scrollHeight)).toBeLessThan(1500);
  await bar(app, 'questa-copia').click();
  await expect(under(app, 'questa-copia')).toContainText('Mercatino');
  await expect(under(app, 'questa-copia')).toBeVisible();
  await bar(app, 'lettura').click();
  await expect(under(app, 'lettura')).toBeHidden();
  // what adds to an empty section opens it, and it stays open once there is something in it
  await app.locator('#appunti > .testa').getByRole('button', { name: 'Aggiungi una nota' }).click();
  await app.getByRole('dialog').getByLabel('Nota', { exact: true }).fill('Prima nota');
  await app.getByRole('dialog').getByRole('button', { name: 'Salva' }).click();
  await expect(under(app, 'appunti')).toContainText('Prima nota');
  await expect(under(app, 'appunti')).toBeVisible();
  // drawn again after the save, the page is as it was left
  await expect(under(app, 'questa-copia')).toBeVisible();
  await expect(under(app, 'lettura')).toBeHidden();
  // the next item of the same kind is found as this one was left; one of another kind is as new
  await app.open(`/libro/${two}`);
  await expect(bar(app, 'questa-copia')).toHaveAttribute('aria-expanded', 'true');
  await expect(bar(app, 'lettura')).toHaveAttribute('aria-expanded', 'false');
  await expect(bar(app, 'appunti')).toHaveAttribute('aria-expanded', 'false');
  await app.open(`/libro/${disc}`);
  await expect(bar(app, 'questa-copia')).toHaveAttribute('aria-expanded', 'false');
  await expect(bar(app, 'lettura')).toHaveAttribute('aria-expanded', 'true');
  // «Tieni tutto aperto» is for who wants the pages as long as they are: it holds on every page, and forgets nothing of what was chosen
  const whole = app.getByRole('button', { name: 'Tieni tutto aperto' });
  await expect(whole).toHaveAttribute('aria-pressed', 'false');
  await whole.click();
  await expect(whole).toHaveAttribute('aria-pressed', 'true');
  await expect(whole).toBeFocused();
  await expect(app.locator('.dati > section > .testa > h2 > button[aria-expanded="false"]')).toHaveCount(0);
  await app.open(`/libro/${two}`);
  await expect(bar(app, 'lettura')).toHaveAttribute('aria-expanded', 'true');
  await whole.click();
  await expect(whole).toHaveAttribute('aria-pressed', 'false');
  await expect(bar(app, 'lettura')).toHaveAttribute('aria-expanded', 'false');
  await expect(bar(app, 'questa-copia')).toHaveAttribute('aria-expanded', 'true');
});
test('another module adds a section to the page of an item', async ({ app, lib }) => {
  const [full, bare, wish] = await Promise.all([{ sottotitolo: 'Con qualcosa dentro' }, {}, { is_desiderata: 1 }].map(async (x, i) => (await lib.api('POST', '/books', { titolo: `Sezione in più ${i}`, ...x })).id));
  await fresh(app, '/libri');
  await app.evaluate(async () => {
    const { recordSection } = await import('./js/sections.js'), { h } = await import('./js/lib.js');
    recordSection({
      id: 'prova', title: b => `Prova di ${b.titolo}`, load: async b => ({ righe: b.sottotitolo ? [b.sottotitolo] : [] }), draw: (b, d) => h`<ul>${d.righe.map(x => h`<li>${x}</li>`)}</ul>`, empty: (b, d) => !d.righe.length,
      add: () => h`<button type="button" class="b" id="prova-piu">Aggiungi una prova</button>`, wire: (box, b, d, redraw) => { box.querySelector('#prova-piu').onclick = () => { window.provato = (window.provato || 0) + 1; redraw(); }; }, when: b => !b.is_desiderata, after: 'posto',
    });
  });
  const go = async id => { await app.evaluate(h => { location.hash = h; }, `#/libro/${id}`); await expect(app.locator('main h1')).toHaveText(new RegExp(`Sezione in più ${[full, bare, wish].indexOf(id)}`)); };
  // drawn with the others: in its place, with a title that opens and closes it, and a name in the index
  await go(full);
  const sec = app.locator('#prova');
  await expect(sec.locator('h2')).toHaveText('Prova di Sezione in più 0');
  expect(await sec.evaluate(s => s.previousElementSibling.id)).toBe('posto');
  await expect(sec.locator('li')).toHaveText(['Con qualcosa dentro']);
  await expect(bar(app, 'prova')).toHaveAttribute('aria-expanded', 'true');
  await index(app).getByRole('button', { name: 'Prova di Sezione in più 0' }).click();
  await expect(bar(app, 'prova')).toBeFocused();
  // with nothing in it, one line with what adds to it, which works
  await go(bare);
  await expect(bar(app, 'prova')).toHaveAttribute('aria-expanded', 'false');
  await expect(under(app, 'prova')).toBeHidden();
  await sec.getByRole('button', { name: 'Aggiungi una prova' }).click();
  await expect.poll(() => app.evaluate(() => window.provato)).toBe(1);
  await expect(sec.locator('h2')).toHaveText('Prova di Sezione in più 1');
  // an item it is not for does not have it
  await go(wish);
  await expect(sec).toHaveCount(0);
});
test('the form: what every item has first, then groups that say how much of them is filled in', async ({ app, lib }) => {
  const one = (await lib.api('POST', '/books', { titolo: 'A gruppi', luogo_pubblicazione: 'Torino', lingua: 'italiano', numero_pagine: 120, from_where: 'Mercatino' })).id, two = (await lib.api('POST', '/books', { titolo: 'A gruppi, il secondo' })).id;
  await fresh(app, `/libro/${one}/modifica`);
  expect(await app.locator('form > fieldset:visible').evaluateAll(l => l.map(f => f.id))).toEqual(['essenziali', 'categorie', 'edizione', 'specifici', 'numeri', 'contenuto', 'questa-copia', 'per-me', 'altri-dati']);
  const first = app.locator('#essenziali');
  for (const l of ['Titolo', 'Tipo', 'Editore', 'Anno', 'Codice a barre (EAN)', 'ISBN-13', 'ISBN-10', 'Posizione']) await expect(first.getByLabel(l, { exact: true })).toBeVisible();
  await expect(first.locator('#persone input').first()).toBeVisible();
  await expect(first.locator('summary', { hasText: 'Copertina' })).toBeVisible();
  // the groups wait closed, each with its count: to who looks, and to who listens
  for (const id of ['categorie', 'edizione', 'specifici', 'numeri', 'contenuto', 'questa-copia', 'per-me']) { await expect(bar(app, id)).toHaveAttribute('aria-expanded', 'false'); await expect(under(app, id)).toBeHidden(); }
  await expect(app.locator('#dettagli')).not.toHaveAttribute('open', '');
  await expect(bar(app, 'edizione')).toContainText('3 di 8');
  await expect(bar(app, 'edizione')).toHaveAccessibleName(/^Edizione\s+Campi compilati: 3 di 8$/);
  await expect(bar(app, 'contenuto')).toContainText('0 di 2');
  await expect(app.locator('#dettagli summary')).toContainText('0 di 15');
  expect(await app.locator('#main').evaluate(m => m.scrollHeight)).toBeLessThan(2200);
  // what is written in a group is counted as it is written
  await bar(app, 'edizione').click();
  await box(app, 'Formato').fill('Tascabile');
  await expect(bar(app, 'edizione')).toContainText('4 di 8');
  await bar(app, 'contenuto').click();
  await box(app, 'Descrizione').fill('Una storia.');
  await bar(app, 'contenuto').click();
  await expect(under(app, 'contenuto')).toBeHidden();
  await expect(bar(app, 'contenuto')).toContainText('1 di 2');
  // the names of the groups are in the index, without the ones this kind of item does not have
  const nav = index(app);
  await expect(nav.locator('[data-sezione]:visible')).toHaveText(['Dati essenziali', 'Classificazione', 'Edizione', 'Dati specifici', 'Su altri siti', 'Contenuto', 'Questa copia', 'Per me', 'Altri dati di catalogo']);
  await nav.getByRole('button', { name: 'Per me' }).click();
  await expect(bar(app, 'per-me')).toHaveAttribute('aria-expanded', 'true');
  await expect(bar(app, 'per-me')).toBeFocused();
  await expect(nav.getByRole('button', { name: 'Per me' })).toHaveAttribute('aria-current', 'location');
  // saving takes what was written in a group that is closed again, and leaves what the closed ones held
  await app.getByRole('button', { name: 'Salva' }).click();
  await expect(app.locator('main h1')).toHaveText('A gruppi');
  const b = await lib.api('GET', `/books/${one}`);
  expect([b.formato, b.descrizione, b.luogo_pubblicazione, b.numero_pagine, b.from_where]).toEqual(['Tascabile', 'Una storia.', 'Torino', 120, 'Mercatino']);
  // the form of the next item of the same kind has the same groups open
  await app.open(`/libro/${two}/modifica`);
  await expect(bar(app, 'edizione')).toHaveAttribute('aria-expanded', 'true');
  await expect(bar(app, 'per-me')).toHaveAttribute('aria-expanded', 'true');
  await expect(bar(app, 'contenuto')).toHaveAttribute('aria-expanded', 'false');
  await expect(bar(app, 'edizione')).toContainText('0 di 8');
  // another kind of item has other groups, and the index follows
  await expect(nav.getByRole('button', { name: 'Film e audio' })).toBeHidden();
  await box(app, 'Tipo').selectOption('disco');
  await expect(nav.getByRole('button', { name: 'Film e audio' })).toBeVisible();
  await expect(bar(app, 'film')).toContainText(/0 di \d+/);
  // what was written and not saved is still asked about
  await app.getByRole('link', { name: 'Annulla' }).click();
  await expect(app.getByRole('dialog')).toBeVisible();
});
test('a field that is refused opens its group, and the keyboard is on it', async ({ app, lib }) => {
  const id = (await lib.api('POST', '/books', { titolo: 'Con un errore' })).id;
  await fresh(app, `/libro/${id}/modifica`);
  // in a group that was closed again
  await bar(app, 'questa-copia').click();
  await box(app, 'Prezzo').fill('dodici');
  await bar(app, 'questa-copia').click();
  await expect(under(app, 'questa-copia')).toBeHidden();
  await app.getByRole('button', { name: 'Salva' }).click();
  await expect(bar(app, 'questa-copia')).toHaveAttribute('aria-expanded', 'true');
  await expect(box(app, 'Prezzo')).toBeFocused();
  await expect(box(app, 'Prezzo')).toHaveAttribute('aria-invalid', 'true');
  await expect(app.locator('#questa-copia .err')).toBeVisible();
  await box(app, 'Prezzo').fill('12');
  // and in the details of a catalogue, which fold in their own way
  await app.locator('#dettagli summary').click();
  await box(app, 'Peso (kg)').fill('tanto');
  await app.locator('#dettagli summary').click();
  await expect(box(app, 'Peso (kg)')).toBeHidden();
  await app.getByRole('button', { name: 'Salva' }).click();
  await expect(box(app, 'Peso (kg)')).toBeFocused();
  await expect(box(app, 'Peso (kg)')).toHaveAttribute('aria-invalid', 'true');
  await box(app, 'Peso (kg)').fill('0,4');
  await app.getByRole('button', { name: 'Salva' }).click();
  await expect(app.locator('main h1')).toHaveText('Con un errore');
  const b = await lib.api('GET', `/books/${id}`);
  expect([b.prezzo, b.peso]).toEqual([12, 0.4]);
});
for (const colorScheme of ['light', 'dark']) test(`the pages as they are met, sections closed and the menu open, ${colorScheme}: nothing in the way`, async ({ app, lib }) => {
  const { AxeBuilder } = require('@axe-core/playwright');
  const wrong = async () => (await new AxeBuilder({ page: app }).withTags(['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22aa', 'best-practice']).disableRules(['region']).analyze()).violations.map(v => `${v.id} (${v.impact}): ${v.nodes.slice(0, 3).map(n => n.target.join(' ')).join(' | ')}`);
  const id = (await lib.api('POST', '/books', { titolo: 'Senza ostacoli', anno_pubblicazione: 1990, descrizione: 'Una storia.', review: 'Si legge bene.', private_comment: 'Da riprendere.', from_where: 'Mercatino' })).id;
  await app.emulateMedia({ colorScheme });
  for (const page of [`/libro/${id}`, `/libro/${id}/modifica`, `/scheda/${id}`]) {
    await fresh(app, page);
    await expect(index(app)).toBeVisible();
    if (page === `/libro/${id}`) { await app.locator('#altro').click(); await expect(app.getByRole('group', { name: 'Altro' })).toBeVisible(); }
    // the entrance fades in: half drawn, the colours are not the real ones
    await app.waitForTimeout(150);
    await app.waitForFunction(() => document.getAnimations().every(a => a.playState !== 'running' || a.effect.getComputedTiming().iterations === Infinity));
    expect(await wrong(), page).toEqual([]);
  }
});
