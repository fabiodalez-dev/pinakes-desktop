// The page of who borrows: made by the owner, opened on a phone, answered on the page of the loans.
const { test, expect } = require('./lib.js');
const AxeBuilder = require('@axe-core/playwright').default;
test.describe.configure({ mode: 'serial' });
let at, door, marta, url, p;

test.beforeAll(async ({ lib }, info) => {
  at = 8740 + info.parallelIndex; door = `http://127.0.0.1:${at}/`;
  await lib.api('PUT', '/net', { porta: at, accesa: true });
  const dune = (await lib.api('POST', '/books', { titolo: 'Dune', autori: [{ nome: 'Frank Herbert' }], private_comment: 'Segreto' })).id;
  await lib.api('POST', '/books', { titolo: 'Emma', autori: [{ nome: 'Jane Austen' }] });
  await lib.api('POST', '/loans', { libro_id: dune, persona: 'Marta', data_prestito: '2025-01-01', data_scadenza: '2025-02-01' });
  marta = (await lib.api('GET', '/people')).items[0].id;
});
test.afterAll(async ({ lib }) => { await lib.api('PUT', '/net', { accesa: false }); });

test('the link is made on the page of the person and opens on their phone', async ({ app, browser }) => {
  await app.open(`/persone/${marta}`);
  await app.getByRole('button', { name: 'La sua pagina' }).click();
  await app.getByRole('button', { name: 'Crea il collegamento' }).click();
  const u = app.locator('dialog .indirizzo');
  await expect(u).toHaveText(/prestito\.html#[0-9a-f]{32}$/);
  url = door + (await u.textContent()).replace(/^.*\/prestito/, 'prestito');
  await app.locator('dialog').getByRole('button', { name: 'Chiudi' }).click();
  p = await (await browser.newContext({ viewport: { width: 390, height: 844 }, locale: 'it-IT' })).newPage();
  await p.goto(url);
  await expect(p.locator('#miei')).toContainText('Dune');
  await expect(p.locator('#miei')).toContainText('Scaduto il');
  await expect(p.locator('body')).not.toContainText('Segreto');
  expect(p.url()).toBe(door + 'prestito.html');
  expect((await new AxeBuilder({ page: p }).analyze()).violations.map(v => v.id)).toEqual([]);
  expect(await p.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
});

test('more time is asked for and given', async ({ app }) => {
  await p.getByRole('button', { name: 'Chiedi più tempo' }).click();
  await p.getByLabel('Fino al').fill('2099-03-01');
  await p.getByLabel('Messaggio (facoltativo)').fill('Mi mancano cento pagine');
  await p.locator('dialog').getByRole('button', { name: 'Invia la richiesta' }).click();
  await expect(p.locator('#richieste')).toContainText('In attesa di risposta');
  await app.open('/prestiti');
  await expect(app.locator('#richieste')).toContainText('Mi mancano cento pagine');
  await app.getByRole('button', { name: 'Rispondi' }).click();
  await app.locator('dialog').getByLabel('Messaggio (facoltativo)').fill('Con calma');
  await app.locator('dialog').getByRole('button', { name: 'Rispondi' }).click();
  await app.toast('Risposta salvata.');
  await expect(app.locator('#richieste')).toHaveCount(0);
  await p.reload();
  await expect(p.locator('#miei')).toContainText('2099');
  await expect(p.locator('#richieste')).toContainText('Accettata');
  await expect(p.locator('#richieste')).toContainText('Con calma');
});

test('a title found is asked for, and another is written and taken back', async ({ app }) => {
  await p.getByPlaceholder('Titolo o autore').fill('austen');
  await p.getByRole('button', { name: 'Cerca', exact: true }).click();
  await p.locator('#esito').getByRole('button', { name: 'Chiedi in prestito' }).click();
  await expect(p.locator('#richieste')).toContainText('Emma');
  await p.getByLabel('Oppure scrivi un messaggio').fill('Qualcosa di Calvino');
  await p.locator('#scrivi').getByRole('button', { name: 'Invia la richiesta' }).click();
  await expect(p.locator('#richieste')).toContainText('Qualcosa di Calvino');
  await p.locator('#richieste li', { hasText: 'Calvino' }).getByRole('button', { name: 'Ritira' }).click();
  await expect(p.locator('#richieste')).not.toContainText('Calvino');
  await app.open('/prestiti');
  await expect(app.locator('#richieste li')).toHaveCount(1);
  await app.getByRole('button', { name: 'Rispondi' }).click();
  await app.locator('dialog').getByRole('button', { name: 'Rispondi' }).click();
  await app.toast('Risposta salvata.');
  await expect(app.locator('table')).toContainText('Emma');
});

test('a request sent twice in a hurry is one request', async () => {
  let sent = 0, free; const held = new Promise(ok => { free = ok; });
  await p.route('**/api/borrower/ask', async r => { sent++; await held; await r.continue(); });
  await p.getByLabel('Oppure scrivi un messaggio').fill('Qualcosa di Morante');
  await p.locator('#scrivi').evaluate(f => { f.requestSubmit(); f.requestSubmit(); });
  await expect(p.locator('#scrivi button')).toBeDisabled();
  free();
  await expect(p.locator('#richieste li', { hasText: 'Morante' })).toHaveCount(1);
  expect(sent).toBe(1);
  await p.unroute('**/api/borrower/ask');
  await p.locator('#richieste li', { hasText: 'Morante' }).getByRole('button', { name: 'Ritira' }).click();
  await expect(p.locator('#richieste')).not.toContainText('Morante');
});

test('a revoked link says so', async ({ app }) => {
  await app.open(`/persone/${marta}`);
  await app.getByRole('button', { name: 'La sua pagina' }).click();
  await expect(app.locator('dialog')).toContainText('Ultima visita');
  await app.getByRole('button', { name: 'Revoca', exact: true }).click();
  await app.locator('dialog').last().getByRole('button', { name: 'Revoca', exact: true }).click();
  await app.toast('Collegamento revocato.');
  await p.reload();
  await expect(p.locator('main')).toContainText('Il collegamento non è più valido.');
});

test('a new link is made only after saying that the one in use stops working', async ({ app, lib }) => {
  await lib.api('POST', `/people/${marta}/link`, { catalogo: true });
  const made = async () => (await lib.api('GET', `/people/${marta}/link`)).collegamento.creato, first = await made();
  await app.open(`/persone/${marta}`);
  await app.getByRole('button', { name: 'La sua pagina' }).click();
  await app.getByRole('button', { name: 'Crea un nuovo collegamento' }).click();
  const ask = app.locator('dialog').last();
  await expect(ask).toContainText('Creare un nuovo collegamento?');
  await expect(ask).toContainText('smette subito di aprirsi');
  await ask.getByRole('button', { name: 'Annulla' }).click();
  await expect(app.locator('dialog .indirizzo')).toBeHidden();
  expect(await made()).toBe(first);
  await app.getByRole('button', { name: 'Crea un nuovo collegamento' }).click();
  await app.locator('dialog').last().getByRole('button', { name: 'Crea', exact: true }).click();
  await expect(app.locator('dialog .indirizzo')).toHaveText(/prestito\.html#[0-9a-f]{32}$/);
});
