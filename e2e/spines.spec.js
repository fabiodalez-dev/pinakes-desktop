// The books of a shelf from a photograph of it, or from its titles typed or pasted.
const { test, expect } = require('./lib.js');
const path = require('node:path');

const PHOTO = path.join(__dirname, '../core/tests/fixtures/scaffale.jpg');
const row = (app, text) => app.locator('#dorsi li').filter({ hasText: text });

test('each title is looked up, and only what is confirmed is added, on the shelf of the picture', async ({ app, lib }) => {
  const s = (await lib.api('POST', '/shelves', { stanza: 'Studio', scaffale: 'A' })).id;
  const here = (await lib.api('POST', '/books', { titolo: 'La peste', autori: [{ nome: 'Albert Camus' }] })).id;
  await app.open('/aggiungi');
  await app.getByRole('link', { name: 'Da una foto dello scaffale' }).click();
  await app.getByLabel('Scaffale della foto').selectOption(String(s));
  await app.getByLabel('Titoli e autori, un libro per riga').fill('nome della rosa eco\n\nAlbert Camus La peste\nfrisch homo faber\n');
  await app.getByRole('button', { name: 'Cerca i libri' }).click();
  await expect(app.locator('#conto')).toHaveText('Righe: 3 · confermati: 0');
  const rose = row(app, 'nome della rosa eco'), plague = row(app, 'La peste'), faber = row(app, 'frisch homo faber');
  await expect(rose).toContainText('Corrispondenza sicura');
  await expect(plague).toContainText('Ce l’hai già.');
  expect((await lib.api('GET', '/books')).total, 'nothing is added by looking').toBe(1);

  await rose.getByRole('button', { name: /^Aggiungi:/ }).click();
  await expect(rose).toContainText('Aggiunto');
  await plague.getByRole('button', { name: 'Sposta su questo scaffale' }).click();
  await expect(plague).toContainText('Spostato.');
  await faber.getByRole('button', { name: /^Togli dall’elenco/ }).click();
  await expect(app.locator('#conto')).toHaveText('Righe: 2 · confermati: 2');

  const l = await lib.api('GET', `/books?posizione=${s}`);
  expect(l.total).toBe(2);
  expect(l.items.map(b => b.id)).toContain(here);
  expect(l.items.some(b => /nome della rosa/i.test(b.titolo))).toBe(true);
});

test('a line read badly is corrected in its place, and one nobody knows says so', async ({ app }) => {
  await app.open('/aggiungi/scaffale');
  await app.getByRole('button', { name: 'Cerca i libri' }).click();
  await app.toast('Scrivi almeno un titolo.');
  await app.getByLabel('Titoli e autori, un libro per riga').fill('..');
  await app.getByRole('button', { name: 'Cerca i libri' }).click();
  await expect(app.locator('#dorsi li')).toContainText('Scrivi almeno tre lettere.');
  await app.getByRole('button', { name: /^Correggi la riga/ }).click();
  await app.getByLabel('Titolo e autore', { exact: true }).fill('frisch homo faber');
  await app.keyboard.press('Enter');
  await expect(app.locator('#dorsi li')).toContainText('Corrispondenza');
  await expect(app.locator('#dorsi [data-si]')).toBeFocused();
});

test('the photograph is read where the system can, and elsewhere the page says it cannot', async ({ app, lib }) => {
  const { legge } = await lib.api('GET', '/spines');
  await app.open('/aggiungi/scaffale');
  if (!legge) {
    await expect(app.getByText('La lettura delle foto è disponibile solo su macOS')).toBeVisible();
    return expect(app.locator('#foto')).toHaveCount(0);
  }
  await app.locator('#foto input').setInputFiles(PHOTO);
  await expect(app.locator('#letta')).toHaveText('Righe lette: 11. Controllale, poi avvia la ricerca.', { timeout: 30000 });
  const said = await app.getByLabel('Titoli e autori, un libro per riga').inputValue();
  expect(said.split('\n')[0]).toBe('Umberto Eco Il nome della rosa Bompiani');
  expect((await lib.api('GET', '/books')).total).toBe(1 + 1);
});

test('a line skipped while the others arrive leaves none of them waiting', async ({ app }) => {
  let free; const held = new Promise(ok => { free = ok; });
  // the second answer comes only after the first line has been skipped
  await app.route('**/api/spines/match*', async r => { if (r.request().url().includes('faber')) await held; await r.continue(); });
  await app.open('/aggiungi/scaffale');
  await app.getByLabel('Titoli e autori, un libro per riga').fill('nome della rosa eco\nfrisch homo faber\nAlbert Camus La peste');
  await app.getByRole('button', { name: 'Cerca i libri' }).click();
  await row(app, 'nome della rosa eco').getByRole('button', { name: /^Togli dall’elenco/ }).click();
  free();
  await expect(row(app, 'frisch homo faber')).not.toContainText('Ricerca in corso…');
  await expect(row(app, 'La peste')).not.toContainText('Ricerca in corso…');
  await expect(app.locator('#conto')).toHaveText('Righe: 2 · confermati: 0');
});
