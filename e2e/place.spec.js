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
test('the genre of a shelf is searched by writing', async ({ app, lib }) => {
  const mk = async (nome, parent_id) => (await lib.api('POST', '/genres', { nome, parent_id })).id;
  const top = await mk('Zona prova'), sub = await mk('Perché no', top); await mk('Altro perché', top);
  await app.open('/scaffali');
  await app.getByRole('button', { name: 'Nuova posizione' }).click();
  const d = app.getByRole('dialog'), g = d.getByLabel('Riservato al genere');
  await d.getByLabel('Scaffale').fill('Per genere');
  await g.pressSequentially('zona perche');
  await expect(d.getByRole('option')).toHaveCount(2);
  await d.getByRole('button', { name: 'Salva' }).click();
  await expect(d.getByRole('alert')).toHaveText('Scegli un genere dall’elenco.');
  await g.fill(''); await g.pressSequentially('perche');
  await expect(d.getByRole('option').first()).toHaveText('Zona prova › Perché no');
  await expect(d.getByRole('option').first()).toBeInViewport({ ratio: 1 });
  await g.press('ArrowDown'); await g.press('Enter');
  await expect(g).toHaveValue('Zona prova › Perché no');
  await d.getByRole('button', { name: 'Salva' }).click();
  await expect(d).toHaveCount(0);
  const mine = async () => (await lib.api('GET', '/shelves')).items.find(s => s.scaffale === 'Per genere');
  expect((await mine()).genere_id).toBe(sub);
  // opened again it says the genre, and an empty field takes it away
  const row = app.locator('tr', { hasText: 'Per genere' });
  await row.getByRole('button', { name: /Modifica/ }).click();
  await expect(g).toHaveValue('Zona prova › Perché no');
  await d.getByRole('button', { name: 'Salva' }).click(); await expect(d).toHaveCount(0);
  expect((await mine()).genere_id).toBe(sub);
  await row.getByRole('button', { name: /Modifica/ }).click(); await g.fill('');
  await d.getByRole('button', { name: 'Salva' }).click(); await expect(d).toHaveCount(0);
  expect((await mine()).genere_id).toBeNull();
});
