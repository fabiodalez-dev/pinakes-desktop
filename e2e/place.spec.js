// Where a book stands, from its own page.
const { test, expect } = require('./lib');
test.describe.configure({ mode: 'serial' });
let id;
test.beforeAll(async ({ lib }) => { id = (await lib.api('POST', '/books', { titolo: 'Senza posto' })).id; });
const place = app => app.locator('#posto');

test('with no shelves yet, the first one is made from the book', async ({ app, lib }) => {
  await app.open('/libro/' + id);
  await expect(place(app)).toContainText('Crea il primo posto');
  await place(app).getByRole('button', { name: 'Nuova posizione' }).click();
  const d = app.getByRole('dialog');
  await d.getByLabel('Stanza').fill('Studio');
  await d.getByLabel('Scaffale').fill('Libreria');
  await d.getByLabel('Mensola').fill('2');
  await d.getByRole('button', { name: 'Salva' }).click();
  await expect(place(app).locator('p a')).toHaveText('Studio · Libreria · 2 · 1');
  expect((await lib.api('GET', '/books/' + id)).posizione).toBe('Studio · Libreria · 2');
});
test('it can be corrected, changed and taken away', async ({ app, lib }) => {
  await lib.api('POST', '/shelves', { stanza: 'Camera', scaffale: 'Comodino' });
  await app.open('/libro/' + id);
  await place(app).getByRole('button', { name: 'Modifica posizione' }).click();
  await app.getByRole('dialog').getByLabel('Mensola').fill('3');
  await app.getByRole('dialog').getByRole('button', { name: 'Salva' }).click();
  await expect(place(app).locator('p a')).toHaveText('Studio · Libreria · 3 · 1');
  await place(app).locator('select').selectOption({ label: 'Camera · Comodino' });
  await expect(place(app).locator('p a')).toHaveText('Camera · Comodino · 1');
  await expect(place(app).locator('select')).toBeFocused();
  await place(app).locator('p a').click();
  await expect(app.locator('h1')).toHaveText('Camera · Comodino');
  await expect(app.locator('main')).toContainText('Senza posto');
  await app.goBack();
  await place(app).locator('select').selectOption('');
  await expect(place(app)).toContainText('Scegli la mensola dove lo tieni.');
  expect((await lib.api('GET', '/books/' + id)).posizione_id).toBeNull();
});
test('a wish has no place', async ({ app, lib }) => {
  const w = await lib.api('POST', '/books', { titolo: 'Solo un desiderio', is_desiderata: 1 });
  await app.open('/libro/' + w.id);
  await expect(app.locator('h1')).toHaveText('Solo un desiderio');
  await expect(place(app)).toHaveCount(0);
});
