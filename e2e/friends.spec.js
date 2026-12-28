// The libraries of others: a link to a library of this program, and a public page on another server.
const { test, expect } = require('./lib.js');
const AxeBuilder = require('@axe-core/playwright').default;
const http = require('node:http');
test.describe.configure({ mode: 'serial' });
let link, page, at;

test.beforeAll(async ({ lib }, info) => {
  // the library is a friend of its own: the road is the one of any other
  const porta = 8820 + info.parallelIndex;
  await lib.api('PUT', '/settings', { nome: 'Casa' });
  await lib.api('PUT', '/net', { porta, accesa: true });
  await lib.api('POST', '/books', { titolo: 'Dune', autori: [{ nome: 'Frank Herbert' }] });
  const p = await lib.api('POST', '/people', { nome: 'Lia' });
  const { codici } = await lib.api('POST', `/people/${p.id}/link`, { catalogo: true });
  link = `http://127.0.0.1:${porta}/prestito.html#` + codici[0].url.split('#')[1];
  page = http.createServer((q, r) => { r.writeHead(q.url === '/libri/catalogo.json' ? 200 : 404); r.end(JSON.stringify({ formato: 'pinakes-pagina', nome: 'Libri di Ugo', titoli: [{ id: 3, titolo: 'Dune <b>', autori: 'F. Herbert', anno: 1965 }] })); });
  await new Promise(ok => page.listen(0, '127.0.0.1', ok));
  at = `http://127.0.0.1:${page.address().port}/libri/`;
});
test.afterAll(async ({ lib }) => { page.close(); await lib.api('PUT', '/net', { accesa: false }); });

test('two libraries are added, searched together, and asked for a title', async ({ app, lib }) => {
  await app.open('/prestiti');
  await app.getByRole('link', { name: 'Biblioteche di amici' }).click();
  await expect(app.getByRole('heading', { name: 'Come si aggiunge' })).toBeVisible();
  for (const [a, nome] of [[link, 'Casa'], [at, 'Libri di Ugo']]) {
    await app.getByRole('button', { name: 'Aggiungi una biblioteca' }).click();
    await app.getByLabel('Collegamento o indirizzo della pagina').fill(a);
    await app.getByRole('dialog').getByRole('button', { name: 'Aggiungi', exact: true }).click();
    await expect(app.locator('#amici').getByText(nome, { exact: true })).toBeVisible();
  }
  await app.getByLabel('Titolo, autore o ISBN').last().fill('dune');
  await app.getByRole('button', { name: 'Cerca', exact: true }).last().click();
  const box = app.locator('#esito .blocco');
  await expect(box).toHaveCount(3);
  await expect(box.nth(2)).toContainText('Dune <b>');
  expect((await new AxeBuilder({ page: app }).analyze()).violations.map(v => v.id)).toEqual([]);
  await box.nth(1).getByRole('button', { name: 'Chiedi in prestito' }).click();
  await app.getByLabel('Messaggio (facoltativo)').fill('Fino a maggio?');
  await app.getByRole('button', { name: 'Invia la richiesta' }).click();
  await expect(app.getByText('Richiesta inviata.')).toBeVisible();
  expect((await lib.api('GET', '/requests')).items[0].testo).toBe('Fino a maggio?');
  // a page receives nothing: only the words are prepared
  await box.nth(2).getByRole('button', { name: 'Chiedi in prestito' }).click();
  await expect(app.getByRole('dialog').getByLabel('Messaggio')).toHaveValue(/Dune <b>/);
  await app.getByRole('dialog').getByRole('button', { name: 'Chiudi' }).click();
  await app.getByRole('button', { name: 'Prestiti e richieste' }).click();
  await expect(app.getByRole('dialog')).toContainText('In attesa di risposta');
  await app.getByRole('dialog').getByRole('button', { name: 'Chiudi' }).click();
  await app.getByRole('button', { name: 'Togli: Libri di Ugo' }).click();
  await app.getByRole('dialog').getByRole('button', { name: 'Togli' }).click();
  await expect(app.locator('#amici li')).toHaveCount(1);
});

test('a library that is off says so, and the others answer', async ({ app, lib }) => {
  await lib.api('PUT', '/net', { accesa: false });
  await app.open('/amici?q=dune');
  await expect(app.locator('#esito .blocco').nth(0)).toContainText('Titoli: 1.');
  await expect(app.locator('#esito .blocco').nth(1)).toContainText('La biblioteca non risponde');
});

test('the same words are searched again, the field keeps the focus, and a search that fails does not stay at work', async ({ app }) => {
  let n = 0, broken = false;
  await app.route('**/api/friends/search*', r => { n++; return broken ? r.fulfill({ status: 422, json: { error: 'Errore di prova.', data: { field: 'q' } } }) : r.continue(); });
  await app.open('/amici?q=dune');
  await expect(app.locator('#esito .blocco').nth(1)).toContainText('La biblioteca non risponde');
  const q = app.locator('#cerco [name=q]');
  // the page is drawn again each time: the one before is marked, and what follows waits for it to be gone
  const enter = async () => { await app.locator('#cerco').evaluate(x => { x.dataset.prima = ''; }); await app.keyboard.press('Enter'); await expect(app.locator('#cerco[data-prima]')).toHaveCount(0); };
  // the other library may have come back meanwhile: asking again asks again
  await q.focus(); await enter();
  await expect.poll(() => n).toBe(2);
  await expect(app.locator('#esito .blocco')).toHaveCount(2);
  await expect(q).toBeFocused();
  await q.fill('herbert'); await enter();
  await expect(app).toHaveURL(/q=herbert/);
  await expect(app.locator('#esito .blocco').first()).toContainText('Titoli: 1.');
  await expect(q).toBeFocused();
  broken = true;
  await app.keyboard.press('Enter');
  await app.toast('Errore di prova.');
  await expect(app.locator('#esito')).not.toContainText('Ricerca in corso');
});
