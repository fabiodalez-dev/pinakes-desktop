// The overview: kinds, filters, and figures that follow them.
const { test, expect } = require('./lib');
test.describe.configure({ mode: 'serial' });
const tab = (app, n) => app.locator('.tipi a', { hasText: n });
const pick = (app, n) => app.locator(`.scegli-casa [name=${n}]`);

test.beforeAll(async ({ lib }) => {
  const g = (await lib.api('POST', '/genres', { nome: 'Genere panoramica' })).id;
  const s = (await lib.api('POST', '/shelves', { stanza: 'Studio', scaffale: 'P', mensola: '1' })).id;
  const add = b => lib.api('POST', '/books', b);
  for (let i = 1; i <= 13; i++) await add({ titolo: `Romanzo ${String(i).padStart(2, '0')}`, anno_pubblicazione: 1980 + i, genere_id: i < 4 ? g : null, posizione_id: i === 1 ? s : null, preferito: i === 2 ? 1 : 0 });
  await add({ titolo: 'Città letta', stato_lettura: 'letto', genere_id: g });
  await add({ titolo: 'Un disco ascoltato', tipo_media: 'disco', stato_lettura: 'letto' });
  await add({ titolo: 'Un disco in ascolto', tipo_media: 'disco', stato_lettura: 'in_lettura' });
});
test('the kinds show what there is, each in its own words', async ({ app }) => {
  await app.open('/');
  await expect(tab(app, 'Tutto')).toHaveAttribute('aria-current', 'true');
  await expect(tab(app, 'Tutto').locator('b')).toHaveText('16');
  await expect(tab(app, 'Libri').locator('b')).toHaveText('14');
  await expect(app.locator('#attesa .volume')).toHaveCount(6);
  await expect(app.locator('#attesa .volume').first()).toContainText('Romanzo 01');
  await tab(app, 'Dischi').click();
  await expect(tab(app, 'Dischi')).toHaveAttribute('aria-current', 'true');
  await expect(app.locator('.cifre')).toContainText('1ascoltato');
  await expect(app.locator('.volume')).toHaveCount(2);
  await expect(app.locator('.lettura article')).toHaveCount(1);
  await expect(app.locator('main h2', { hasText: 'In ascolto' })).toBeVisible();
  await expect(app.locator('main .testa a.p')).toHaveAttribute('href', '#/aggiungi?tipo=disco');
  await tab(app, 'Film').click();
  await expect(app.locator('.vuoto')).toContainText('Qui non c’è ancora niente');
  await app.locator('.vuoto a').click();
  await expect(app.locator('h1')).toHaveText('Aggiungi un film');
});
test('one of a thing is said in the singular', async ({ app, lib }) => {
  await lib.api('POST', '/books', { titolo: 'Un desiderio solo', is_desiderata: 1 });
  await app.open('/');
  await expect(app.locator('.cifre li').last()).toHaveText('1desiderio');
  await expect(app.locator('.cifre li').nth(1)).toHaveText('2letti');
  await app.open('/?preferiti=1');
  await expect(app.locator('.cifre li').first()).toHaveText('1titolo');
  await expect(app.locator('.cifre li').nth(1)).toHaveText('0letti');
});
test('a filter acts at once, and the others offer only what is left', async ({ app }) => {
  await app.open('/');
  await pick(app, 'genere').selectOption({ label: 'Genere panoramica (4)' });
  await expect(app.locator('#trovati .volume')).toHaveCount(4);
  await expect(app.locator('.cifre li').first()).toHaveText('4titoli');
  await expect(pick(app, 'genere')).toBeFocused();
  await expect(pick(app, 'stato').locator('option')).toHaveText(['Lettura', 'Da leggere (3)', 'Letto (1)']);
  await pick(app, 'anno_da').selectOption('1980');
  await expect(app.locator('#trovati .volume')).toHaveCount(3);
  await app.locator('[data-flag=preferiti]').click();
  await expect(app.locator('#trovati .volume')).toHaveCount(1);
  await expect(app.locator('[data-flag=preferiti]')).toHaveAttribute('aria-pressed', 'true');
  await expect(app.locator('#trovati .volume')).toContainText('Romanzo 02');
  // the collection opens on the same choice, and back comes back here
  await app.locator('#trovati .testa a').click();
  await expect(app.locator('h1')).toHaveText('Collezione');
  await expect(app.locator('.volume')).toHaveCount(1);
  await app.goBack();
  await expect(app.locator('#trovati .volume')).toHaveCount(1);
  await app.getByRole('link', { name: 'Rimuovi tutti i filtri' }).click();
  await expect(app.locator('#attesa')).toBeVisible();
});
test('searching from the overview, whatever the accents', async ({ app }) => {
  await app.open('/');
  const s = app.locator('.scegli-casa .cerca input');
  await s.pressSequentially('citta', { delay: 30 });
  await expect(app.locator('#trovati .volume')).toHaveCount(1);
  await expect(s).toBeFocused();
  await expect(s).toHaveValue('citta');
  await s.fill('niente di simile');
  await expect(app.locator('#trovati .vuoto')).toContainText('Nessun libro corrisponde');
  await s.fill('');
  await expect(app.locator('#attesa')).toBeVisible();
});
test('the search keeps what is being written, spaces too, while the results change', async ({ app }) => {
  await app.open('/');
  const s = app.locator('.scegli-casa .cerca input');
  await s.pressSequentially('una ', { delay: 30 });
  await expect(app).toHaveURL(/q=una$/);
  await app.waitForTimeout(500);
  await s.pressSequentially('casa', { delay: 30 });
  await expect(s).toHaveValue('una casa');
  await expect(app).toHaveURL(/q=una\+casa$/);
  await expect(s).toBeFocused();
  // in the middle of a word too: the caret stays where it was
  await s.fill('romanzo 3');
  await expect(app.locator('#trovati .testa h2')).toHaveText('Risultati: 0');
  for (let i = 0; i < 2; i++) await s.press('ArrowLeft');
  await s.pressSequentially('1', { delay: 30 });
  await app.waitForTimeout(500);
  await s.pressSequentially('0', { delay: 30 });
  await expect(s).toHaveValue('romanzo10 3');
});
test('the bars of genres and shelves are choices too', async ({ app }) => {
  await app.open('/');
  await app.locator('.barre a', { hasText: 'Studio' }).click();
  await expect(app.locator('#trovati .volume')).toHaveCount(1);
  await expect(pick(app, 'posizione').locator('option:checked')).toContainText('Studio');
});
test('kinds and filters fit a narrow window', async ({ app }) => {
  await app.setViewportSize({ width: 390, height: 800 });
  for (const p of ['/', '/?media=disco', '/?stato=da_leggere&media=libro']) {
    await app.open(p);
    expect(await app.evaluate(() => document.documentElement.scrollWidth), p).toBeLessThanOrEqual(390);
  }
});
test('the cards of the day are of the whole library: a kind or a filter puts them away', async ({ app, lib }) => {
  const b = (await lib.api('GET', '/books?q=' + encodeURIComponent('Un disco in ascolto'))).items[0].id, { id } = await lib.api('POST', `/books/${b}/sessions`, { minuti: 12 });
  try {
    await app.open('/');
    // what was heard is said in minutes, and the card stands before what is being read
    await expect(app.locator('#abitudine .oggi')).toHaveText('Oggi: 12 minuti · 1 giorno di fila');
    await expect(app.locator('.giornata + section h2')).toHaveText('In lettura');
    await expect(app.locator('#abitudine form')).toContainText('Un disco in ascolto');
    await expect(app.locator('#abitudine [name=unita]')).toHaveValue('minuti');
    for (const p of ['/?media=disco', '/?stato=da_leggere', '/?sort=titolo']) { await app.open(p); await expect(app.locator('.cifre')).toBeVisible(); await expect(app.locator('.giornata')).toHaveCount(0); }
  } finally { await lib.api('DELETE', `/sessions/${id}`); }
  await app.open('/');
  await expect(app.locator('.lettura article')).toHaveCount(1);
  await expect(app.locator('.giornata')).toHaveCount(0);
});
