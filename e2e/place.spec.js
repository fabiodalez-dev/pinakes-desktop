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
test('the genre of an item is searched in its form and on its page', async ({ app, lib }) => {
  const mk = async (nome, parent_id) => (await lib.api('POST', '/genres', { nome, parent_id })).id;
  const top = await mk('Scaffalatura'), a = await mk('Città', top), twin = await mk('Vicoli', top), other = await mk('Vicoli', a);
  await lib.api('POST', '/shelves', { stanza: 'Atrio', scaffale: 'Urbano', genere_id: a });
  const { id } = await lib.api('POST', '/books', { titolo: 'Da classificare' }), mine = async () => (await lib.api('GET', '/books/' + id)).genere_id;
  await app.open(`/libro/${id}/modifica`);
  const g = app.getByLabel('Genere', { exact: true }), save = () => app.getByRole('button', { name: 'Salva', exact: true }).click();
  await g.pressSequentially('vicoli'); await expect(app.locator('.sugg li')).toHaveCount(2);
  await save();
  await expect(g).toHaveAttribute('aria-invalid', 'true');
  await expect(app).toHaveURL(/modifica$/);
  await g.fill(''); await g.pressSequentially('citta');
  await expect(app.locator('.sugg li').first()).toHaveText('Scaffalatura › Città');
  await app.locator('.sugg li').first().click();
  await expect(g).toHaveValue('Scaffalatura › Città');
  await expect(app.locator('#cons')).toHaveText('Metti in Atrio · Urbano');
  await save(); await expect(app).toHaveURL(new RegExp(`libro/${id}$`));
  expect(await mine()).toBe(a);
  // a form saved without touching it leaves the genre where it is
  await app.open(`/libro/${id}/modifica`); await expect(g).toHaveValue('Scaffalatura › Città'); await save();
  await expect(app).toHaveURL(new RegExp(`libro/${id}$`)); expect(await mine()).toBe(a);
  // from the page, without the form
  const change = app.getByRole('button', { name: 'Cambia genere' }), d = app.getByRole('dialog');
  await change.click(); await d.getByLabel('Genere').pressSequentially('vicoli');
  await d.getByRole('option', { name: 'Scaffalatura › Vicoli' }).click();
  await save(); await expect(d).toHaveCount(0); expect(await mine()).toBe(twin); expect(twin).not.toBe(other);
  await change.click(); await d.getByLabel('Genere').fill(''); await save();
  await expect(d).toHaveCount(0); expect(await mine()).toBeNull();
  await expect(app.getByRole('button', { name: 'Scegli un genere' })).toBeVisible();
});

test('where it fits: the places with room are offered under the choice of the place, once some place has a width', async ({ app, lib }) => {
  const g = (await lib.api('POST', '/genres', { nome: 'Gialli con posto' })).id;
  const b = (await lib.api('POST', '/books', { titolo: 'Da sistemare bene', numero_pagine: 300, genere_id: g })).id;
  // no place has a width: the page is the one it was
  await app.open('/libro/' + b);
  await expect(place(app).locator('select')).toBeVisible();
  await expect(app.locator('[data-dove-ci-sta]')).toHaveCount(0);
  const wide = (await lib.api('POST', '/shelves', { nome: 'Larga', tipo: 'mensola', larghezza_cm: 60 })).id, kept = (await lib.api('POST', '/shelves', { nome: 'Dei gialli', tipo: 'mensola', larghezza_cm: 40, genere_id: g })).id;
  const full = (await lib.api('POST', '/shelves', { nome: 'Piena', tipo: 'mensola', larghezza_cm: 3 })).id;
  await lib.api('POST', '/books', { titolo: 'Ingombro', dimensioni: '20 x 13 x 2 cm', posizione_id: full });
  await app.reload();
  const fits = app.locator('[data-dove-ci-sta]');
  await expect(fits).toContainText('Dove ci sta (circa 1,9 cm):');
  // the one kept for its genre first; the full one is not offered
  await expect(fits.locator('button')).toHaveText(['Dei gialli circa 40 cm liberi · riservato al suo genere', 'Larga circa 60 cm liberi']);
  await fits.getByRole('button', { name: /Dei gialli/ }).click();
  await expect(place(app).locator('p a')).toHaveText('Dei gialli · 1');
  expect((await lib.api('GET', '/books/' + b)).posizione_id).toBe(kept);
  // where it stands already is not offered again
  await expect(fits.locator('button')).toHaveText(['Larga circa 60 cm liberi']);
  // the same in its form; and for a new one, from what is written of it
  await app.open(`/libro/${b}/modifica`);
  await expect(app.locator('[data-dove-ci-sta] button')).toHaveText(['Larga circa 60 cm liberi']);
  await app.locator('[data-dove-ci-sta] button').click();
  await expect(app.getByLabel('Posizione', { exact: true })).toHaveValue(String(wide));
  await app.open('/nuovo');
  await expect(app.locator('[data-dove-ci-sta]')).toContainText('Dove ci sta (circa 2,5 cm):');
  await app.getByLabel('Pagine').fill('900'); await app.getByLabel('Pagine').blur();
  await expect(app.locator('[data-dove-ci-sta]')).toContainText('Dove ci sta (circa 5,5 cm):');
});
