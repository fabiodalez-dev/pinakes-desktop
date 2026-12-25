// Places inside places, and putting things on them by reading codes.
const { test, expect } = require('./lib');
test.describe.configure({ mode: 'serial' });
const row = (app, name) => app.locator('#posti tbody tr').filter({ has: app.getByRole('link', { name, exact: true }) });
const names = app => app.locator('#posti tbody a').allTextContents();
const id = {};

test('a box is made on a shelf and moved to another room with what is in it', async ({ app, lib }) => {
  id.shelf = (await lib.api('POST', '/shelves', { stanza: 'Studio', scaffale: 'Alta', mensola: '2' })).id;
  await lib.api('POST', '/shelves', { nome: 'Tavernetta', tipo: 'stanza' });
  await app.open('/scaffali');
  await expect.poll(() => names(app)).toEqual(['Studio', 'Alta', '2', 'Tavernetta']);
  await row(app, '2').getByRole('button', { name: /Aggiungi un posto dentro/ }).click();
  const d = app.getByRole('dialog');
  await expect(d.getByLabel('Tipo')).toHaveValue('scatola');
  await d.getByLabel('Nome').fill('Fumetti');
  await d.getByRole('button', { name: 'Salva' }).click();
  await expect.poll(() => names(app)).toEqual(['Studio', 'Alta', '2', 'Fumetti', 'Tavernetta']);
  const box = (await lib.api('GET', '/shelves')).items.find(s => s.nome === 'Fumetti').id;
  const b = (await lib.api('POST', '/books', { titolo: 'Corto Maltese', posizione_id: box })).id;
  await app.open('/scaffali');
  await expect(row(app, 'Studio').locator('.num')).toHaveText('1');
  await row(app, 'Fumetti').getByRole('button', { name: /Modifica/ }).click();
  await d.getByLabel('Dentro').selectOption({ label: 'Tavernetta' });
  await d.getByRole('button', { name: 'Salva' }).click();
  await expect.poll(() => names(app)).toEqual(['Studio', 'Alta', '2', 'Tavernetta', 'Fumetti']);
  expect((await lib.api('GET', '/books/' + b)).posizione).toBe('Tavernetta · Fumetti');
  // filtering by the room finds what is in the box
  await app.open('/libri?posizione=' + (await lib.api('GET', '/shelves')).items.find(s => s.nome === 'Tavernetta').id);
  await expect(app.locator('main')).toContainText('Corto Maltese');
});
test('a room goes before another with all its own, from the keyboard', async ({ app }) => {
  await app.open('/scaffali');
  const up = row(app, 'Tavernetta').getByRole('button', { name: /Sposta su/ });
  await up.focus(); await app.keyboard.press('Enter');
  await expect.poll(() => names(app)).toEqual(['Tavernetta', 'Fumetti', 'Studio', 'Alta', '2']);
  await expect(up).toBeFocused();
  await app.reload();
  await expect.poll(() => names(app)).toEqual(['Tavernetta', 'Fumetti', 'Studio', 'Alta', '2']);
});
test('three names are still enough, and from there one reaches the other kinds', async ({ app, lib }) => {
  await app.open('/scaffali');
  await app.getByRole('button', { name: 'Nuova posizione' }).click();
  const d = app.getByRole('dialog');
  await d.getByLabel('Stanza').fill('Studio'); await d.getByLabel('Scaffale').fill('Alta'); await d.getByLabel('Mensola').fill('3');
  await d.getByRole('button', { name: 'Salva' }).click();
  await expect(row(app, '3')).toBeVisible();
  await app.getByRole('button', { name: 'Nuova posizione' }).click();
  await d.getByRole('button', { name: /Una casa, una scatola/ }).click();
  await d.getByLabel('Nome').fill('Mare'); await d.getByLabel('Tipo').selectOption('casa');
  await d.getByRole('button', { name: 'Salva' }).click();
  await expect(row(app, 'Mare')).toBeVisible();
  // the room goes in the house, and the shelf in it says so
  await row(app, 'Studio').getByRole('button', { name: /Modifica/ }).click();
  await d.getByLabel('Dentro').selectOption({ label: 'Mare' });
  await d.getByRole('button', { name: 'Salva' }).click();
  await expect(d).toHaveCount(0);
  expect((await lib.api('GET', '/shelves/' + id.shelf)).percorso).toBe('Mare · Studio · Alta · 2');
  await app.open('/scaffali/' + id.shelf);
  await expect(app.locator('h1')).toHaveText('Mare · Studio · Alta · 2');
});
test('the label of a shelf, then the items, then a change of mind', async ({ app, lib }) => {
  const a = (await lib.api('POST', '/books', { titolo: 'Primo', isbn13: '9788807900389' })).id, b = (await lib.api('POST', '/books', { titolo: 'Secondo' })).id;
  const code = n => String(n).padStart(6, '0'), at = async i => { const x = await lib.api('GET', '/books/' + i); return [x.posizione_id, x.posizione_progressiva]; };
  await app.open('/scaffali');
  await app.getByRole('link', { name: 'Sposta leggendo i codici' }).click();
  const f = app.getByRole('textbox', { name: 'Codice dello scaffale o del titolo' }), says = app.locator('main [role=status]');
  await expect(f).toBeFocused();
  // a reader types the code and presses Enter
  const read = async c => { await f.pressSequentially(c); await app.keyboard.press('Enter'); };
  await read('9788807900389');
  await expect(app.locator('#toasts')).toContainText('Leggi prima l’etichetta di uno scaffale.');
  await read(`POS-${code(id.shelf)}`);
  await expect(app.getByLabel('Destinazione')).toHaveValue(String(id.shelf));
  await read(`LIB-${code(b)}`); await read('9788807900389');
  await expect(app.locator('#mosse tbody tr')).toHaveCount(2);
  await expect(app.locator('#mosse tbody tr').first()).toContainText('senza posto');
  await expect(says).toContainText('«Primo» ora è in Mare · Studio · Alta · 2 · 2.');
  expect([await at(b), await at(a)]).toEqual([[id.shelf, 1], [id.shelf, 2]]);
  await read('LIB-999999');
  await expect(says).toContainText('Nessuna scheda ha il codice LIB-999999.');
  // leaving the page does not lose the way back
  await app.getByRole('link', { name: 'Primo' }).click(); await app.goBack();
  await expect(app.locator('#mosse')).toContainText('Spostati: 2');
  await app.getByRole('button', { name: 'Annulla tutto' }).click();
  await expect(says).toContainText('Rimessi dov’erano: 2.');
  expect([(await at(b))[0], (await at(a))[0]]).toEqual([null, null]);
});
test('the code of a shelf opens it, whether written or read as an address', async ({ app }) => {
  for (const c of [`POS-${id.shelf}`, `http://192.168.1.9:8123/#/c/POS-${id.shelf}`]) {
    await app.open('/catalogo');
    await app.locator('#trova input').fill(c); await app.keyboard.press('Enter');
    await expect(app).toHaveURL(new RegExp(`#/scaffali/${id.shelf}$`));
  }
  await app.goto(app.url().split('#')[0] + '#/c/LIB-999999');
  await expect(app.locator('main')).toContainText('Nessuna scheda ha questo codice.');
});
test('labels with a square code, remembered for the next time', async ({ app }) => {
  await app.open('/scaffali/' + id.shelf);
  for (const [label, ends] of [['barre', 'qr'], ['qr', 'qr']]) {
    await app.getByRole('button', { name: 'Etichetta del posto' }).click();
    const d = app.getByRole('dialog');
    await expect(d.getByLabel('Tipo di codice')).toHaveValue(label);
    await d.getByLabel('Tipo di codice').selectOption(ends);
    const pdf = await app.save_(() => d.getByRole('button', { name: 'Crea il PDF' }).click());
    expect(pdf.subarray(0, 4).toString()).toBe('%PDF');
    await expect(d).toHaveCount(0);
  }
});
test('on a narrow screen nothing leaves the page', async ({ app }) => {
  await app.setViewportSize({ width: 420, height: 800 });
  for (const p of ['/scaffali', '/scaffali/' + id.shelf, '/scaffali/sposta', '/persone', '/banco']) {
    await app.open(p);
    expect(await app.evaluate(() => document.documentElement.scrollWidth <= innerWidth && document.querySelector('#main').scrollWidth <= document.querySelector('#main').clientWidth), p).toBe(true);
  }
});
