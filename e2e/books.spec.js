// The life of a book, by the clicks a person makes. Cases from Pinakes' full-test (phases 3-8, 17-19),
// issue-34, 53, 58, 63, 66, 74, 78, 83, genre-*, csrf/xss.
const { test, expect } = require('./lib');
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
  await app.getByRole('button', { name: 'Preferito' }).click();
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
test('genres: open the branch, add below, merge', async ({ app }) => {
  await app.open('/archivio/generi');
  await app.getByRole('button', { name: 'Aggiungi sottogenere a Prova uno' }).click();
  await app.getByRole('dialog').getByLabel('Nome').fill('Prova quattro');
  await app.getByRole('dialog').getByRole('button', { name: 'Salva' }).click();
  // the main branches are open from the start
  await expect(app.getByRole('link', { name: 'Prova quattro' })).toBeVisible();
  await app.getByRole('button', { name: 'Sottogeneri di Prova uno' }).click();
  await expect(app.getByRole('link', { name: 'Prova quattro' })).toBeHidden();
  await app.getByRole('button', { name: 'Sottogeneri di Prova uno' }).click();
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
