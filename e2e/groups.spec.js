// Single copies, collections made by hand and series: put in order in one area, looked at in the other.
const { test, expect } = require('./lib.js');
test.describe.configure({ mode: 'serial' });
const add = (lib, b) => lib.api('POST', '/books', b);
let a, b, c;

test('an item with one copy stays simple; a second one has its place, its state and its loan', async ({ app, lib }) => {
  const s1 = await lib.api('POST', '/shelves', { stanza: 'Studio', scaffale: 'A', mensola: '1' }), s2 = await lib.api('POST', '/shelves', { stanza: 'Salotto', scaffale: 'B', mensola: '2' });
  a = await add(lib, { titolo: 'Il nome della rosa', autori: [{ nome: 'Umberto Eco', ruolo: 'principale' }], posizione_id: s1.id });
  await app.open(`/libro/${a.id}`);
  const box = app.locator('#copie-mie');
  await expect(box).toContainText('Ne hai una sola.');
  await box.getByRole('button', { name: 'Aggiungi una copia' }).click();
  const d = app.locator('dialog');
  await d.getByLabel('Posizione').selectOption(String(s2.id));
  await d.getByLabel('Condizioni').fill('Buone'); await d.getByLabel('Codice scritto sulla copia').fill('CASA-7');
  await d.getByRole('button', { name: 'Salva' }).click();
  await app.toast('Copia aggiunta.');
  await expect(box.locator('li')).toHaveCount(2);
  await expect(box.locator('li').nth(1)).toContainText(/CASA-7 · Salotto · B · 2 · Buone/);
  // lending asks which one, and only then
  await app.locator('#presta').click();
  await d.getByLabel('Quale copia').selectOption({ index: 2 });
  await d.getByLabel('A chi').fill('Giulia');
  await d.getByRole('button', { name: 'Presta', exact: true }).click();
  await expect(box.locator('li').nth(1)).toContainText('Da Giulia');
  await expect(box.locator('li').nth(0)).toContainText('In casa');
  // the shelf where only the second copy is says so apart
  await app.open(`/scaffali/${s2.id}`);
  await expect(app.locator('#altre-copie')).toContainText('Il nome della rosa');
  await app.open('/prestiti');
  await expect(app.locator('main table')).toContainText('Copia 2');
  // the code on the copy finds the item
  await app.open('/libri?q=CASA-7');
  await expect(app.locator('#esito')).toContainText('Il nome della rosa');
  // a lost one cannot be lent any more
  await app.open(`/libro/${a.id}`);
  await app.locator('[data-rit]').click();
  await expect(box.locator('li').nth(1)).toContainText('In casa');
  await box.getByRole('button', { name: 'Modifica: Copia 1' }).click();
  await d.getByLabel('Com’è').selectOption('persa'); await d.getByRole('button', { name: 'Salva' }).click();
  await expect(box.locator('li').nth(0)).toContainText('Persa');
  await box.getByRole('button', { name: 'Presta: Copia 2' }).click();
  await d.getByLabel('A chi').fill('Bruno'); await d.getByRole('button', { name: 'Presta', exact: true }).click();
  await expect(app.locator('#presta')).toBeDisabled();
  await app.open(`/scheda/${a.id}`);
  await expect(app.locator('aside')).toContainText('Copia 2 Da Bruno');
});

test('a collection is made, filled, ordered and looked at', async ({ app, lib }) => {
  b = await add(lib, { titolo: 'La peste', autori: [{ nome: 'Albert Camus', ruolo: 'principale' }] }); c = await add(lib, { titolo: 'Kind of Blue', tipo_media: 'disco' });
  await app.open('/raccolte');
  await app.getByRole('button', { name: 'Nuova raccolta' }).click();
  const d = app.locator('dialog');
  await d.getByLabel('Nome').fill('Estate'); await d.getByRole('button', { name: 'Salva' }).click();
  await expect(app.locator('main h1')).toHaveText('Estate');
  await app.locator('#agg').click();
  for (const [q, n] of [['peste', 'La peste'], ['blue', 'Kind of Blue']]) { await d.getByLabel('Titolo, autore o codice').fill(q); await d.getByRole('option', { name: n }).click(); }
  await expect(d.locator('#presi .chip')).toHaveCount(2);
  await d.getByRole('button', { name: 'Aggiungi', exact: true }).click();
  await app.toast('Aggiunti: 2');
  const rows = app.locator('main tbody tr');
  await expect(rows).toHaveCount(2);
  await rows.nth(1).getByRole('button', { name: /Sposta su/ }).click();
  await expect(rows.nth(0)).toContainText('Kind of Blue');
  await rows.nth(0).getByRole('button', { name: /^Nota/ }).click();
  await d.getByLabel('Perché sta qui').fill('Per le sere calde'); await d.getByRole('button', { name: 'Salva' }).click();
  await expect(rows.nth(0)).toContainText('Per le sere calde');
  // the same page in the area to look at things, where nothing can be changed
  await app.locator('#aree').getByRole('link', { name: 'Consulta' }).click();
  await expect(app.locator('main h1')).toHaveText('Estate');
  await expect(app.locator('main .volume b')).toHaveText(['Kind of Blue', 'La peste']);
  await expect(app.locator('main button, main input, main a[href^="#/libro/"]')).toHaveCount(0);
  await app.locator('#parti').getByRole('link', { name: 'Raccolte' }).click();
  await expect(app.locator('.gruppo')).toContainText(['Estate']);
  // and as a filter of the catalogue
  await app.open('/catalogo');
  await app.locator('[data-f=raccolta] summary').click(); await app.locator('[data-f=raccolta] li button').click();
  await expect(app.locator('#esito .volume')).toHaveCount(2);
});

test('from the page of an item and from many at once', async ({ app }) => {
  await app.open(`/libro/${a.id}`);
  await app.getByRole('button', { name: 'Metti in una raccolta' }).click();
  const d = app.locator('dialog');
  await d.getByLabel('Estate').check(); await d.getByLabel('Oppure in una nuova').fill('Medioevo'); await d.getByRole('button', { name: 'Salva' }).click();
  await expect(app.locator('#gruppi .chip')).toHaveText(['Estate', 'Medioevo']);
  await app.open('/libri');
  await app.getByRole('checkbox', { name: 'Seleziona La peste' }).check({ force: true });
  await app.locator('.scelti [data-a=raccolta]').click();
  await d.getByLabel('Medioevo').check(); await d.getByRole('button', { name: 'Salva' }).click();
  await app.toast('Salvato.');
  await app.open('/raccolte');
  await expect(app.locator('.gruppo', { hasText: 'Medioevo' })).toContainText('2 elementi');
});

test('a series says what is missing and stands inside another', async ({ app }) => {
  await app.open('/raccolte');
  await app.locator('#ns').click();
  const d = app.locator('dialog');
  await d.getByLabel('Nome').fill('Universo Eco'); await d.getByLabel('Che cos’è').selectOption('universo'); await d.getByRole('button', { name: 'Salva' }).click();
  await expect(app.locator('main h1')).toHaveText('Universo Eco');
  await app.locator('#sotto').click();
  await d.getByLabel('Nome').fill('Tascabili'); await d.getByLabel('Quanti volumi ha in tutto').fill('5'); await d.getByRole('button', { name: 'Salva' }).click();
  await app.locator('.gruppo', { hasText: 'Tascabili' }).getByRole('link').click();
  await expect(app.locator('main h1')).toHaveText('Tascabili');
  await app.locator('#agg').click();
  await d.getByLabel('Titolo, autore o codice').fill('rosa'); await d.getByRole('option').first().click(); await d.getByRole('button', { name: 'Aggiungi', exact: true }).click();
  await app.locator('[data-num]').click(); await d.getByLabel('Numero nella collana').fill('2'); await d.getByRole('button', { name: 'Salva' }).click();
  await expect(app.locator('#mancano')).toContainText('Mancano 4 numeri: 1, 3–5');
  await app.locator('#aree').getByRole('link', { name: 'Consulta' }).click();
  await expect(app.locator('.numero')).toHaveText('2');
  await expect(app.locator('.dove')).toContainText('Universo Eco');
  await app.open(`/scheda/${a.id}`);
  await expect(app.locator('aside')).toContainText('Tascabili · 2');
});

test('the reading area finds collections by note, preserves their order and never stacks covers', async ({ app, lib }) => {
  const x = await lib.api('POST', '/collections', { nome: 'Viaggi', nota: 'Tra città e mare' });
  await lib.api('POST', '/collections/' + x.id + '/books', { ids: [b.id, a.id] });
  await app.open('/catalogo/raccolte');
  await app.locator('main .cerca input').fill('citta');
  await expect(app.locator('.vetrina b')).toHaveText(['Viaggi']);
  await app.reload();
  await expect(app.locator('.vetrina b')).toHaveText(['Viaggi']);
  for (const width of [1280, 390]) {
    await app.setViewportSize({ width, height: 820 });
    const covers = app.locator('.ripiano .cop');
    await expect(covers).toHaveCount(2);
    const [left, right] = await covers.evaluateAll(xs => xs.map(x => x.getBoundingClientRect()));
    expect(left.right).toBeLessThan(right.left);
    expect(right.right).toBeLessThanOrEqual(width);
  }
  await app.locator('.vetrina a').click();
  await expect(app.locator('main h1')).toHaveText('Viaggi');
  await expect(app.locator('.volume a')).toHaveCount(2);
  await app.goBack();
  await expect(app.locator('main .cerca input')).toHaveValue('citta');
  await app.open('/catalogo/collane');
  await expect(app.locator('.collane .vetrina').first()).toBeVisible();
  await expect(app.locator('.mazzo')).toHaveCount(0);
});
