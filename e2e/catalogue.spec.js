// The front page of the area to look at things: no menu, the covers in front, every filter with its figures, more covers as one scrolls.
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
test('the switch in the corner leads there and back, and the page takes the whole window', async ({ app }) => {
  await app.open('/');
  await expect(app.locator('#side a.voce', { hasText: 'Catalogo' })).toHaveCount(0);
  const where = async () => { const b = await app.locator('#aree').boundingBox(); return [Math.round(b.x), Math.round(b.y)]; }, corner = await where();
  await app.locator('#aree').getByRole('link', { name: 'Consulta' }).click();
  await expect(app.locator('h1')).toHaveText('Catalogo');
  expect(await where()).toEqual(corner);
  await expect(app.locator('#side')).toBeHidden();
  expect((await app.locator('main').boundingBox()).width).toBe(1280);
  await expect(app.locator('.esiti')).toContainText('Risultati: 131');
  await app.locator('#aree').getByRole('link', { name: 'Gestisci' }).click();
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
  await expect(app.locator('.esiti')).toContainText('Risultati: 131');
});
test('kind, years, favourites and words', async ({ app }) => {
  await app.open('/catalogo');
  await choose(app, 'anno_da', '1990–1999');
  await expect(app.locator('.esiti')).toContainText('Risultati: 70');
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
  await app.locator('#trova [name=q]').pressSequentially('elise', { delay: 20 });
  await expect(app.locator('.volume')).toHaveCount(5);
  await expect(app.locator('#trova [name=q]')).toBeFocused();
  await app.locator('#trova [name=q]').fill('zzzz');
  await expect(app.locator('.vuoto')).toContainText('Nessun libro corrisponde');
  await app.getByRole('link', { name: 'Mostra tutto' }).click();
  await expect(app.locator('.esiti')).toContainText('Risultati: 131');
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
  await expect(app.locator('#side')).toBeHidden();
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
  await expect(app.locator('.esiti')).toContainText('Risultati: 65');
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
  await expect(app.locator('.esiti')).toContainText('Risultati: 70');
  // the answers are slow: the second click finds the page as it was before the first
  await app.route('**/api/overview*', async r => { await new Promise(f => setTimeout(f, 600)); await r.continue(); });
  await app.locator('.chips .chip', { hasText: '1990–1999' }).click();
  await app.locator('[data-flag=preferiti]').click();
  await expect(app.locator('.chips .chip')).toHaveText([/^Preferiti/]);
  await app.locator('[data-flag=preferiti]').click();
  await app.locator('.generi-cat a', { hasText: 'Dischi' }).click();
  await expect(app.locator('.chips .chip')).toHaveCount(0);
  await expect(app.locator('.volume')).toHaveCount(1);
  await expect(app.locator('.volume')).toContainText('Un disco');
});
test('an ISBN, with its dashes or not, leads to its book; words to what they find', async ({ app, lib }) => {
  const id = (await lib.api('POST', '/books', { titolo: 'Il libro col codice', isbn13: '9788845292613' })).id;
  const box = app.locator('#trova [name=q]');
  for (const code of ['978-88-452-9261-3', '9788845292613', '88-452-9261-4']) {
    await app.open('/catalogo');
    await box.fill(code); await box.press('Enter');
    await expect(app).toHaveURL(new RegExp(`#/scheda/${id}$`));
    await expect(app.locator('h1')).toHaveText('Il libro col codice');
  }
  // from the page of an item, without Enter
  await box.pressSequentially('col codice', { delay: 30 });
  await expect(app.locator('.volume')).toHaveCount(1);
  await expect(box).toBeFocused();
  await expect(box).toHaveValue('col codice');
  await expect(app.locator('.palco')).toHaveCount(0);
  await box.fill('978-88-452-9261-3');
  await expect(app.locator('.volume')).toHaveCount(1);
  await expect(app.locator('.volume')).toContainText('Il libro col codice');
});
test('the covers in front: arrows, a click at the side, a click on the one in front', async ({ app }) => {
  await app.open('/catalogo');
  const title = app.locator('.insegna h2'), names = await app.locator('.giostra a').evaluateAll(a => a.map(x => x.querySelector('.senza span').textContent));
  expect(names.length).toBe(11);
  await expect(title).toHaveText(names[2]);
  await app.keyboard.press('ArrowRight');
  await expect(title).toHaveText(names[3]);
  await app.getByRole('button', { name: 'Precedente' }).click();
  await expect(title).toHaveText(names[2]);
  await expect(app.getByRole('button', { name: 'Precedente' })).toBeFocused();
  await app.locator('.giostra a').nth(4).evaluate(a => a.click());
  await expect(title).toHaveText(names[4]);
  await expect(app).toHaveURL(/#\/catalogo$/);
  await app.locator('.giostra a').nth(4).click();
  await expect(app.locator('h1')).toHaveText(names[4]);
  await app.goBack();
  await expect(title).toHaveText(names[4]);
});
test('nothing here adds or changes: the keys of the other area are silent', async ({ app }) => {
  await app.open('/catalogo');
  await app.keyboard.press('n');
  await app.keyboard.press('/');
  await expect(app.locator('#trova [name=q]')).toBeFocused();
  await expect(app).toHaveURL(/#\/catalogo$/);
  await expect(app.locator('main input[type=checkbox], main a[href*="modifica"], main a[href^="#/libro/"], main a[href="#/aggiungi"]')).toHaveCount(0);
});
test('the app opens on the library, or where one was working', async ({ app, lib }) => {
  await lib.api('PUT', '/settings', { area: '' });
  await app.goto(lib.url);
  await expect(app.locator('.giostra')).toBeVisible();
  const saved = app.waitForResponse(r => r.url().endsWith('/settings') && r.request().method() === 'PUT');
  await app.locator('#aree').getByRole('link', { name: 'Gestisci' }).click();
  await saved;
  await expect(app.locator('h1')).toHaveText('La tua biblioteca');
  await app.goto('about:blank'); await app.goto(lib.url);
  await expect(app.locator('h1')).toHaveText('La tua biblioteca');
  await expect(app.locator('#side')).toBeVisible();
});

test('the first shelf is visible, and the same search follows a change of area', async ({ app }) => {
  await app.open('/catalogo');
  await expect(app.locator('.volume').first()).toBeInViewport();
  await app.locator('[data-flag=disponibili]').click();
  await app.locator('#trova [name=q]').fill('elise');
  await expect(app.locator('.volume')).toHaveCount(5);
  await app.locator('.cat-filtri [name=sort]').selectOption('titolo');
  await app.locator('#dir').click();
  await expect(app.locator('.volume').first()).toContainText('Volume 005');
  for (const area of ['gestione', 'consulta']) {
    await app.locator('#aree [data-area=' + area + ']').click();
    await expect(app.locator('.volume')).toHaveCount(5);
    await expect(app.locator('.volume').first()).toContainText('Volume 005');
    await expect(app).toHaveURL(/disponibili=1/);
    await expect(app).toHaveURL(/dir=desc/);
  }
});

test('a late answer must not replace the neighbours of a newer search', async ({ app }) => {
  await app.open('/catalogo');
  const late = Promise.withResolvers(), started = Promise.withResolvers();
  await app.route('**/api/overview?*q=Disco*', async r => { started.resolve(); await late.promise; await r.continue(); });
  await app.evaluate(() => { location.hash = '/catalogo?q=Disco'; });
  await started.promise;
  await app.evaluate(() => { location.hash = '/catalogo?q=elise&sort=titolo'; });
  await expect(app.locator('.volume')).toHaveCount(5);
  const done = app.waitForResponse('**/api/overview?*q=Disco*');
  late.resolve(); await done;
  await app.waitForTimeout(300);
  await app.locator('.volume a').first().click();
  await expect(app.locator('h1')).toHaveText('Volume 001');
  await expect(app.locator('.vista-testa a[href="#/scheda/2"]')).toBeVisible();
});

test('the covers in the showcase are front-facing and never overlap', async ({ app }) => {
  await app.open('/catalogo');
  await app.emulateMedia({ reducedMotion: 'reduce' });
  for (const width of [1280, 960, 390]) {
    await app.setViewportSize({ width, height: 860 });
    const covers = app.locator('.giostra a:visible .cop');
    await expect(covers).toHaveCount(width === 390 ? 1 : 3);
    const boxes = await covers.evaluateAll(list => list.map(el => {
      const r = el.getBoundingClientRect();
      return { x: r.x, end: r.right, ratio: r.width / r.height, shape: el.offsetWidth / el.offsetHeight };
    }));
    for (const [i, b] of boxes.entries()) {
      expect(b.x).toBeGreaterThanOrEqual(boxes[i - 1]?.end ?? 0);
      expect(b.end).toBeLessThanOrEqual(width);
      expect(Math.abs(b.ratio - b.shape)).toBeLessThan(0.01);
    }
  }
});
