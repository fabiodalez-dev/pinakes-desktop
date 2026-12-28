const { test, expect } = require('./lib.js');

test('a source is followed, an issue is made, read where it was left, and thrown away', async ({ app, lib }) => {
  await app.open('/impostazioni?s=strumenti');
  await app.getByRole('link', { name: 'Apri le notizie' }).click();
  await expect(app.locator('main h1')).toHaveText('Notizie');
  await expect(app.getByRole('button', { name: 'Crea un numero' })).toHaveCount(0);
  await app.getByLabel('Indirizzo del sito o del feed').fill('http://192.168.1.1/feed');
  await app.getByRole('button', { name: 'Aggiungi', exact: true }).click();
  await app.toast('Serve un indirizzo Internet pubblico che inizia con https:// o http://.');
  await app.getByLabel('Indirizzo del sito o del feed').fill('notizie.example/feed.xml');
  await app.keyboard.press('Enter');
  await expect(app.locator('#fonti li')).toContainText('Il Molo quotidiano');
  await app.getByRole('button', { name: 'Crea un numero' }).click();
  await expect(app.locator('#stato')).toHaveText('Numero creato. Articoli: 3.');
  await expect(app.locator('#numeri li')).toContainText('Articoli: 3');
  await app.getByRole('button', { name: 'Crea un numero' }).click();
  await expect(app.locator('#stato')).toHaveText('Nessun articolo nuovo.');
  await expect(app.locator('#numeri li')).toHaveCount(1);
  // the same reader as for the books, without the marks
  await app.locator('#numeri').getByRole('link', { name: /^Leggi/ }).click();
  const page = app.frameLocator('.leggio iframe');
  await expect(page.locator('h1')).toContainText('Notizie del');
  await expect(app.getByRole('button', { name: 'Aggiungi un segnalibro' })).toHaveCount(0);
  await app.getByRole('button', { name: 'Indice' }).click();
  await app.locator('.leggio aside').getByText('Riapre la biblioteca del porto').click();
  await expect(page.locator('h1')).toHaveText('Riapre la biblioteca del porto');
  expect(await page.locator('img').evaluate(i => i.decode().then(() => i.naturalWidth))).toBe(320);
  await expect(page.locator('body')).toContainText('nuovi orari');
  await app.locator('.leggio header').getByRole('button', { name: 'Indietro' }).click();
  await expect(app.locator('#numeri li')).toContainText(/Letto al \d+%/);
  await app.locator('#numeri').getByRole('link', { name: /^Leggi/ }).click();
  await expect(page.locator('h1')).toHaveText('Riapre la biblioteca del porto');
  // it is not among the books
  expect((await lib.api('GET', '/books')).total).toBe(0);
  await app.open('/notizie');
  await app.getByRole('button', { name: /^Elimina: Notizie/ }).click();
  await app.locator('dialog').getByRole('button', { name: 'Elimina' }).click();
  await expect(app.locator('#numeri')).toContainText('Nessun numero.');
});

test('the days and the duration are chosen; a source is renamed, paused and taken away', async ({ app, lib }) => {
  if (!(await lib.api('GET', '/news')).fonti.length) await lib.api('POST', '/news/sources', { indirizzo: 'https://notizie.example/feed.xml' });
  await app.open('/notizie');
  await app.getByRole('checkbox', { name: 'lunedì' }).check();
  await app.getByRole('checkbox', { name: 'domenica' }).check();
  await app.getByLabel('Elimina i numeri dopo').selectOption('7 giorni');
  await app.locator('#quando').getByRole('button', { name: 'Salva' }).click();
  await app.toast('Salvato.');
  await app.reload();
  await expect(app.getByRole('checkbox', { name: 'domenica' })).toBeChecked();
  await expect(app.getByLabel('Elimina i numeri dopo')).toHaveValue('7');
  expect((await lib.api('GET', '/news')).giorni).toEqual([1, 7]);
  await app.getByRole('button', { name: /^Rinomina/ }).click();
  await app.locator('dialog').getByLabel('Nome').fill('Il Molo');
  await app.locator('dialog').getByRole('button', { name: 'Salva' }).click();
  await app.getByRole('button', { name: 'Sospendi: Il Molo' }).click();
  await expect(app.locator('#fonti li')).toContainText('Sospesa');
  await expect(app.getByRole('button', { name: 'Crea un numero' })).toHaveCount(0);
  await app.getByRole('button', { name: 'Togli: Il Molo' }).click();
  await app.locator('dialog').getByRole('button', { name: 'Togli' }).click();
  await expect(app.locator('#fonti li')).toHaveCount(0);
});
