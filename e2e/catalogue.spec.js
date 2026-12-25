// The catalogue on a page of its own: no menu, every filter with its figures, more covers as one scrolls.
const { test, expect } = require('./lib');
test.describe.configure({ mode: 'serial' });
const box = (app, k) => app.locator(`.tendina[data-f=${k}]`);
const choose = async (app, k, name) => { await box(app, k).locator('summary').click(); await box(app, k).getByRole('button', { name }).click(); };

test.beforeAll(async ({ lib }) => {
  const root = (await lib.api('POST', '/genres', { nome: 'Narrativa di casa' })).id, leaf = (await lib.api('POST', '/genres', { nome: 'Gialli di casa', parent_id: root })).id;
  const s = (await lib.api('POST', '/shelves', { stanza: 'Studio', scaffale: 'A', mensola: '1' })).id;
  const add = b => lib.api('POST', '/books', b), by = nome => [{ nome, ruolo: 'principale' }];
  for (let i = 1; i <= 130; i++) await add({ titolo: `Volume ${String(i).padStart(3, '0')}`, autori: by(i <= 5 ? 'Élise Ährlich' : `Persona Numero${i}`), editori: [i % 2 ? 'Dispari' : 'Pari'], anno_pubblicazione: i <= 70 ? 1995 : 2005, genere_id: i <= 3 ? leaf : i <= 6 ? root : null, posizione_id: i === 1 ? s : null, preferito: i === 2 ? 1 : 0, collana: i < 3 ? 'Collana di casa' : '' });
  await add({ titolo: 'Un disco', tipo_media: 'disco', stato_lettura: 'letto' });
});
test('it opens from the menu and takes the whole window', async ({ app }) => {
  await app.open('/');
  await app.locator('#side a.voce', { hasText: 'Catalogo' }).click();
  await expect(app.locator('h1')).toHaveText('Catalogo');
  await expect(app.locator('#side')).toBeHidden();
  expect((await app.locator('main').boundingBox()).width).toBe(1280);
  await expect(app.locator('.cat-testa')).toContainText('Risultati: 131');
  await app.getByRole('link', { name: 'Menu' }).click();
  await expect(app.locator('#side')).toBeVisible();
  await expect(app.locator('h1')).toHaveText('La tua biblioteca');
});
test('the filters work together, each with its figures', async ({ app }) => {
  await app.open('/catalogo');
  await box(app, 'autore').locator('summary').click();
  await expect(box(app, 'autore').locator('li button').first()).toHaveText('Élise Ährlich5');
  await expect(box(app, 'autore').locator('.nota')).toContainText('scrivi per trovarli');
  await box(app, 'autore').locator('input').fill('elise');
  await expect(box(app, 'autore').locator('li')).toHaveCount(1);
  await box(app, 'autore').locator('li button').click();
  await expect(app.locator('.volume')).toHaveCount(5);
  await expect(box(app, 'autore').locator('summary')).toBeFocused();
  await expect(app.locator('.chips')).toContainText('Élise Ährlich');
  // the other lists follow the choice made
  await box(app, 'editore').locator('summary').click();
  await expect(box(app, 'editore').locator('li')).toHaveText(['Dispari3', 'Pari2']);
  await box(app, 'genere').locator('summary').click();
  await expect(box(app, 'editore')).not.toHaveAttribute('open');
  await expect(box(app, 'genere').locator('li')).toHaveText(['Narrativa di casa5', 'Narrativa di casa › Gialli di casa3']);
  await box(app, 'genere').getByRole('button', { name: 'Gialli di casa' }).click();
  await expect(app.locator('.volume')).toHaveCount(3);
  await choose(app, 'editore', /^Pari/);
  await expect(app.locator('.volume')).toHaveCount(1);
  await expect(app.locator('.volume')).toContainText('Volume 002');
  await app.locator('.chips .chip', { hasText: 'Élise' }).click();
  await expect(app.locator('.chips .chip')).toHaveCount(2);
  await app.getByRole('link', { name: 'Rimuovi tutti i filtri' }).click();
  await expect(app.locator('.cat-testa')).toContainText('Risultati: 131');
});
test('kind, years, favourites and words', async ({ app }) => {
  await app.open('/catalogo');
  await choose(app, 'anno_da', '1990–1999');
  await expect(app.locator('.cat-testa')).toContainText('Risultati: 70');
  await app.locator('.chips .chip', { hasText: '1990–1999' }).click();
  await app.locator('[data-flag=preferiti]').click();
  await expect(app.locator('.volume')).toHaveCount(1);
  await app.locator('[data-flag=preferiti]').click();
  await expect(app.locator('.generi-cat a')).toHaveText(['Tutti131', 'Libri130', 'Dischi1']);
  await app.locator('.generi-cat a', { hasText: 'Dischi' }).click();
  await expect(app.locator('.volume')).toHaveCount(1);
  await expect(app.locator('.volume')).toContainText('Ascoltato');
  // the filters speak of records now, and the other kinds are still there
  await expect(box(app, 'autore').locator('summary')).toHaveText('Artista');
  await expect(box(app, 'editore').locator('summary')).toHaveText('Etichetta discografica');
  await expect(box(app, 'stato').locator('summary')).toHaveText('Ascolto');
  await expect(box(app, 'genere')).toHaveCount(0);
  await expect(app.locator('.generi-cat a')).toHaveCount(3);
  await app.locator('.generi-cat a', { hasText: 'Tutti' }).click();
  await expect(app.locator('.generi-cat a', { hasText: 'Tutti' })).toHaveAttribute('aria-current', 'true');
  await app.locator('.cat-filtri [name=q]').pressSequentially('elise', { delay: 20 });
  await expect(app.locator('.volume')).toHaveCount(5);
  await expect(app.locator('.cat-filtri [name=q]')).toBeFocused();
  await app.locator('.cat-filtri [name=q]').fill('zzzz');
  await expect(app.locator('.vuoto')).toContainText('Nessun libro corrisponde');
  await app.getByRole('link', { name: 'Mostra tutto' }).click();
  await expect(app.locator('.cat-testa')).toContainText('Risultati: 131');
});
test('more covers arrive while scrolling, and coming back finds the same place', async ({ app }) => {
  await app.open('/catalogo?sort=titolo');
  await expect(app.locator('.volume').first()).toContainText('Un disco');
  for (let i = 0; i < 12 && await app.locator('.volume').count() < 131; i++) { await app.locator('#main').evaluate(m => m.scrollTo(0, m.scrollHeight)); await app.waitForTimeout(150); }
  await expect(app.locator('.volume')).toHaveCount(131);
  await expect(app.locator('.altri')).toBeHidden();
  const ids = await app.locator('.volume a').evaluateAll(a => a.map(x => x.hash));
  expect(new Set(ids).size).toBe(131);
  await app.locator('.volume', { hasText: 'Volume 100' }).click();
  await expect(app.locator('h1')).toHaveText('Volume 100');
  await expect(app.locator('#side')).toBeVisible();
  await app.goBack();
  await expect(app.locator('.volume')).toHaveCount(131);
  await expect(app.locator('.volume', { hasText: 'Volume 100' })).toBeInViewport();
});
test('by keyboard: open, move, choose, close', async ({ app }) => {
  await app.open('/catalogo');
  const s = box(app, 'editore').locator('summary');
  await s.focus(); await app.keyboard.press('Enter');
  await expect(box(app, 'editore').locator('input')).toBeFocused();
  await expect(box(app, 'editore').locator('li')).toHaveCount(2);
  await app.keyboard.press('Escape');
  await expect(box(app, 'editore')).not.toHaveAttribute('open');
  await expect(s).toBeFocused();
  await app.keyboard.press('Enter');
  await expect(box(app, 'editore').locator('li')).toHaveCount(2);
  await app.keyboard.press('ArrowDown'); await app.keyboard.press('ArrowDown'); await app.keyboard.press('ArrowUp'); await app.keyboard.press('Enter');
  await expect(app.locator('.chips')).toContainText('Dispari');
  await expect(app.locator('.cat-testa')).toContainText('Risultati: 65');
});
test('as a list, and in a narrow window', async ({ app }) => {
  await app.open('/catalogo?sort=titolo');
  await app.locator('#vista').click();
  await expect(app.locator('#esito tbody tr').first()).toContainText('Un disco');
  await expect(app.locator('#esito input[type=checkbox]')).toHaveCount(0);
  await app.locator('#main').evaluate(m => m.scrollTo(0, m.scrollHeight));
  await expect.poll(() => app.locator('#esito tbody tr').count()).toBeGreaterThan(60);
  await app.locator('#main').evaluate(m => m.scrollTo(0, 0));
  await app.locator('#vista').click();
  await expect(app.locator('.volume').first()).toBeVisible();
  await app.setViewportSize({ width: 420, height: 800 });
  for (const k of ['autore', 'posizione', 'voto']) {
    await box(app, k).locator('summary').click();
    await expect.poll(async () => { const b = await box(app, k).locator('> div').boundingBox(); return b.x >= 0 && b.x + b.width <= 420; }).toBe(true);
    await app.keyboard.press('Escape');
    await expect(box(app, k)).not.toHaveAttribute('open');
  }
});
test('two filters clicked one right after the other are both kept', async ({ app }) => {
  await app.open('/catalogo');
  await choose(app, 'anno_da', '1990–1999');
  await expect(app.locator('.cat-testa')).toContainText('Risultati: 70');
  // the answers are slow: the second click finds the page as it was before the first
  await app.route('**/api/overview*', async r => { await new Promise(f => setTimeout(f, 600)); await r.continue(); });
  await app.locator('.chips .chip', { hasText: '1990–1999' }).click();
  await app.locator('[data-flag=preferiti]').click();
  await expect(app.locator('.chips .chip')).toHaveText([/^Preferiti/]);
  await app.locator('[data-flag=preferiti]').click();
  await app.locator('.generi-cat a', { hasText: 'Dischi' }).click();
  await expect(app.locator('.chips')).toHaveCount(0);
  await expect(app.locator('.volume')).toHaveCount(1);
  await expect(app.locator('.volume')).toContainText('Un disco');
});
