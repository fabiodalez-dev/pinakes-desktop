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
  // Esc on the book is the same way back
  await app.locator('.volume', { hasText: 'Volume 100' }).click();
  await expect(app.locator('h1')).toHaveText('Volume 100');
  await app.keyboard.press('Escape');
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
  await app.getByRole('button', { name: 'Mostra elenco' }).click();
  await expect(app.locator('#esito tbody tr').first()).toContainText('Un disco');
  await expect(app.locator('#esito input[type=checkbox]')).toHaveCount(0);
  await app.locator('#main').evaluate(m => m.scrollTo(0, m.scrollHeight));
  await expect.poll(() => app.locator('#esito tbody tr').count()).toBeGreaterThan(60);
  await app.locator('#main').evaluate(m => m.scrollTo(0, 0));
  await app.getByRole('button', { name: 'Mostra copertine' }).click();
  await expect(app.locator('.volume').first()).toBeVisible();
  await app.setViewportSize({ width: 420, height: 800 });
  await app.locator('[data-action=filtri]').click();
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

test('the keyboard stays in the search at the top for who went there after a choice, however late the page gives it back', async ({ app }) => {
  await app.clock.install();
  await app.open('/catalogo');
  const flag = app.locator('[data-flag=disponibili]'), old = await flag.elementHandle(), box = app.locator('#trova [name=q]');
  // the clock of the page stands still: the page is drawn again, and what gives the keyboard back to the choice just made has not run yet
  await app.clock.pauseAt(new Date(Date.now() + 60000));
  await flag.click();
  await expect.poll(() => old.evaluate(e => e.isConnected)).toBe(false);
  await box.focus();
  await app.clock.runFor(2000);
  await expect(box).toBeFocused();
  // and what is written there is searched, with the choice still made
  await app.keyboard.insertText('elise');
  await app.clock.runFor(1000);
  await expect(app).toHaveURL(/disponibili=1&q=elise|q=elise&disponibili=1/);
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

test('reading cards keep the query, order and place, including the following pages', async ({ app, lib }) => {
  await app.open('/catalogo?sort=titolo');
  const mode = name => app.getByRole('button', { name });
  await mode('Mostra schede').click();
  await expect(mode('Mostra schede')).toHaveAttribute('aria-pressed', 'true');
  await expect(app.locator('.giostra')).toHaveCount(0);
  const items = app.locator('#esito .schede-lettura a');
  await expect(items.first().locator('h2')).toHaveText('Un disco');
  await expect(items.filter({ has: app.getByRole('heading', { name: 'Volume 001' }) })).toContainText('Studio');
  await expect(app).toHaveURL(/sort=titolo$/);
  expect((await lib.api('GET', '/settings')).vista).toBe('schede');
  await app.reload();
  await expect(items.first()).toBeVisible();
  await app.locator('main').evaluate(el => el.scrollTo(0, el.scrollHeight));
  await expect.poll(() => items.count()).toBeGreaterThan(60);
  await items.nth(61).click();
  await expect(app).toHaveURL(/#\/scheda\/\d+$/);
  // the page of the item is drawn before one comes back from it
  await expect(items).toHaveCount(0);
  await app.goBack();
  await expect(items.nth(61)).toBeInViewport();
  await app.setViewportSize({ width: 390, height: 800 });
  await app.locator('main').evaluate(el => el.scrollTo(0, 0));
  await expect(mode('Mostra schede')).toBeInViewport();
  expect(await app.locator('main').evaluate(el => el.scrollWidth - el.clientWidth)).toBe(0);
  await mode('Mostra copertine').click();
  await expect(app.locator('#esito .scaffale')).toBeVisible();
});

test('who comes back before the page of an item was drawn finds the list where it is now, not where it was', async ({ app }) => {
  await app.open('/catalogo?sort=titolo');
  const main = app.locator('main'), links = app.locator('#esito a[href^="#/scheda/"]'), top = () => main.evaluate(el => el.scrollTop);
  await expect(links.first()).toBeVisible();
  await main.evaluate(el => el.scrollTo(0, 400));
  await expect.poll(top).toBe(400);
  const old = await links.first().elementHandle(), to = await links.first().getAttribute('href');
  // what the library is asked waits: the page of the item is never drawn, and the list takes its time on the way back
  const held = [];
  let hold = true;
  await app.route('**/api/**', async r => { if (hold) await new Promise(f => held.push(f)); await r.fallback(); });
  await app.evaluate(h => { location.hash = h; }, to);
  await expect.poll(() => held.length).toBeGreaterThan(0);
  const asked = held.length;
  await app.goBack();
  await expect(app).toHaveURL(/#\/catalogo\?sort=titolo$/);
  await expect.poll(() => held.length).toBeGreaterThan(asked);
  // on a busy computer the frame that tells the list of a scroll may not have come yet: here it never comes
  await app.evaluate(() => addEventListener('scroll', e => e.stopImmediatePropagation(), true));
  await main.evaluate(el => el.scrollTo(0, 0));
  hold = false; held.forEach(f => f());
  await expect.poll(() => old.evaluate(e => e.isConnected)).toBe(false);
  await expect(links.first()).toBeVisible();
  expect(await top()).toBe(0);
});

test('the initial is the one used for filing, and a new search clears it', async ({ app }) => {
  await app.open('/catalogo/autori');
  const letter = l => app.locator('.alfabeto').getByRole('button', { name: l, exact: true });
  await letter('A').click();
  await expect(app.locator('.nomi strong')).toHaveText(['Élise Ährlich']);
  await expect(letter('A')).toHaveAttribute('aria-pressed', 'true');
  await app.reload();
  await expect(app.locator('.nomi strong')).toHaveText(['Élise Ährlich']);
  await app.locator('main .cerca input').fill('Numero6');
  await expect(app.locator('.nomi strong').first()).toContainText('Numero6');
  await expect(app).not.toHaveURL(/lettera=/);
  await app.open('/catalogo/editori');
  await letter('D').click();
  await expect(app.locator('.nomi strong')).toHaveText(['Dispari']);
  await app.locator('.nomi a').click();
  await expect(app.locator('.profilo h2')).toHaveText('Dispari');
  await app.locator('.profilo .ritorno-indice').click();
  await expect(app.locator('.nomi strong')).toHaveCount(2);
});

test('the list uses the illustrated cover even without a file', async ({ app }) => {
  await app.open('/catalogo?sort=titolo');
  await app.locator('[data-vista=lista]').click();
  const cover = app.locator('#esito .cop-elenco .cop').first();
  await expect(cover).toBeVisible();
  await expect(cover.locator('.senza svg')).toBeVisible();
  expect((await cover.boundingBox()).width).toBeGreaterThan(40);
});

test('shelf, side panel, saved searches and personal queue', async ({ app, lib }) => {
  await app.open('/catalogo?sort=titolo&q=Volume');
  await app.locator('[data-vista=scaffale]').click();
  await expect(app.locator('#biblioteca')).toBeHidden();
  await expect(app.locator('#side')).toBeHidden();
  await expect(app.locator('#parti')).toBeVisible();
  const first = app.locator('.parete a').first();
  await first.click();
  const panel = app.locator('.ispettore');
  await expect(panel.locator('h2')).toHaveText('Volume 001');
  await app.keyboard.press('ArrowRight');
  await expect(panel.locator('h2')).toHaveText('Volume 002');
  await app.locator('#in-coda').click();
  await expect(app.locator('#in-coda')).toHaveAttribute('aria-pressed', 'true');
  await app.keyboard.press('Escape');
  await expect(panel).toBeHidden();
  await app.locator('[data-action=salva]').click();
  await app.locator('dialog [name=nome]').fill('Ordinati');
  await app.locator('dialog .azioni .p').click();
  await app.locator('#apri-biblioteca').click();
  await expect(app.locator('.ricerca-salvata a')).toHaveText('Ordinati, Togli il filtro');
  await app.locator('#biblioteca a[href="#/catalogo/prossimi"]').click();
  await expect(app.locator('.taccuino li b')).toHaveText('Volume 002');
  await app.locator('#apri-biblioteca').click();
  await app.locator('.ricerca-salvata a').click();
  await expect(first).toHaveAttribute('title', /Volume 001/);
  await app.setViewportSize({ width: 390, height: 800 });
  await expect(app.locator('#biblioteca')).toBeHidden();
  await first.click();
  await panel.locator('[data-action=chiudi]').click();
  await expect(panel).toBeHidden();
  expect(await app.locator('main').evaluate(el => el.scrollWidth - el.clientWidth)).toBe(0);
  expect((await lib.api('GET', '/settings')).vista).toBe('scaffale');
});

test('discover, start and pause the same book without losing the current page', async ({ app, lib }) => {
  await lib.api('PUT', '/settings', { vista: 'scaffale' });
  await app.open('/catalogo/scopri');
  const first = app.locator('.taccuino ol .azioni').first();
  const id = await first.getAttribute('data-id');
  await first.locator('[data-action=hide]').click();
  await app.locator('.taccuino summary').click();
  await app.locator('.taccuino [data-action=show]').first().click();
  await expect(first).toHaveAttribute('data-id', id);
  await first.locator('[data-action=add]').click();
  await expect(app.locator('.taccuino [data-id="' + id + '"]')).toHaveCount(0);
  await app.locator('#apri-biblioteca').click();
  await app.locator('#biblioteca a[href="#/catalogo/prossimi"]').click();
  await app.locator('[data-id="' + id + '"] [data-action=start]').click();
  await expect(app).toHaveURL(new RegExp('#/scheda/' + id + '$'));
  expect((await lib.api('GET', '/books/' + id)).stato_lettura).toBe('in_lettura');
  await lib.api('PUT', '/books/' + id, { pagina_corrente: 14 });
  await app.open('/catalogo?stato=in_lettura');
  await app.locator('.parete [data-libro="' + id + '"]').click();
  await app.locator('#in-pausa').click();
  await app.locator('#apri-biblioteca').click();
  await app.locator('#biblioteca a[href="#/catalogo/pausa"]').click();
  await app.locator('[data-action=resume]').click();
  await expect(app).toHaveURL(new RegExp('#/scheda/' + id + '$'));
  expect((await lib.api('GET', '/books/' + id)).pagina_corrente).toBe(14);
});

test('a square image in the home list is loaded without cropping and has a fallback', async ({ app, lib }) => {
  const b = await lib.api('POST', '/books', { titolo: 'Quadrato di prova' });
  const image = require('node:fs').readFileSync('ui/icon.png');
  expect((await fetch(lib.url + 'api/books/' + b.id + '/cover', { method: 'POST', body: image })).ok).toBe(true);
  await lib.api('PUT', '/settings', { vista: 'lista' });
  await app.open('/catalogo');
  const cover = app.locator('tr', { hasText: b.titolo }).locator('.cop-elenco');
  await cover.scrollIntoViewIfNeeded();
  await expect.poll(() => cover.locator('img').evaluate(i => i.naturalWidth)).toBeGreaterThan(0);
  await expect(cover.locator('img')).toHaveCSS('object-fit', 'contain');
  await app.setViewportSize({ width: 390, height: 800 });
  await expect(cover).toBeVisible();
  expect(await app.locator('#esito .tabw').evaluate(e => e.scrollWidth - e.clientWidth)).toBe(0);
  await cover.locator('img').evaluate(i => i.dispatchEvent(new Event('error')));
  await expect(cover.locator('.senza')).toBeVisible();
});

test('Consulta keeps its header and Gestisci remembers its own view with visible thumbnails', async ({ app, lib }) => {
  const b = await lib.api('POST', '/books', { titolo: 'Copertina nella collezione' });
  const image = require('node:fs').readFileSync('ui/icon.png');
  expect((await fetch(lib.url + 'api/books/' + b.id + '/cover', { method: 'POST', body: image })).ok).toBe(true);
  await lib.api('PUT', '/settings', { vista: 'scaffale' });
  await app.open('/catalogo?q=Copertina+nella+collezione');
  const menu = app.locator('#biblioteca');
  await expect(app.locator('.parete a')).toBeVisible();
  await expect(app.locator('#parti')).toBeVisible();
  await expect(app.locator('#side')).toBeHidden();
  await app.locator('#apri-biblioteca').click();
  await expect(menu).toBeVisible();
  await expect(menu.locator('a:not([href^="#/catalogo"])')).toHaveCount(0);
  await app.keyboard.press('Escape');
  await expect(menu).toBeHidden();
  await expect(app.locator('#apri-biblioteca')).toBeFocused();
  await app.locator('[data-area=gestione]').click();
  await expect(app.locator('#side')).toBeVisible();
  await expect(app.locator('#sezioni')).toBeHidden();
  await app.locator('[data-vista=lista]').click();
  const pic = app.locator('#esito .cop-elenco img').first();
  await expect.poll(() => pic.evaluate(i => i.naturalWidth)).toBeGreaterThan(0);
  expect(await pic.evaluate(i => i.offsetHeight === i.parentElement.offsetHeight && i.offsetHeight > 0)).toBe(true);
  await expect(pic).toHaveCSS('object-fit', 'contain');
  await app.reload();
  await expect(app.locator('[data-vista=lista]')).toHaveAttribute('aria-pressed', 'true');
  await app.locator('[data-area=consulta]').click();
  await expect(app.locator('[data-vista=scaffale]')).toHaveAttribute('aria-pressed', 'true');
  await expect(app.locator('#biblioteca')).toBeHidden();
  await expect(app.locator('#parti')).toBeVisible();
});

test('proposed filters keep a literal alternative and use a whole room, not just one shelf', async ({ app, lib }) => {
  await lib.api('PUT', '/settings', { vista: 'lista' });
  const shelf = (await lib.api('GET', '/shelves')).items.find(p => p.percorso.startsWith('Studio') && p.tipo === 'mensola');
  await lib.api('POST', '/books', { titolo: 'Atlante botanico', anno_pubblicazione: 1995, posizione_id: shelf.id, stato_lettura: 'da_leggere' });
  const q = 'libri da leggere nello Studio del 1995 Atlante';
  await app.open('/catalogo?q=' + encodeURIComponent(q));
  await expect(app.locator('#trova input')).toHaveValue(q);
  const link = app.locator('.frase-catalogo .chips a');
  await expect(link).toContainText('Studio');
  await expect(app.locator('.frase-catalogo li')).toContainText('Atlante botanico');
  await expect(app.locator('.esiti')).toContainText('Risultati suggeriti: 1');
  await link.click();
  await expect(app.locator('#esito tbody tr')).toHaveCount(1);
  await expect(app.locator('#esito tbody tr')).toContainText('Atlante botanico');
  await expect(app.locator('[data-off=anno_da]')).toHaveText(/^1995Rimuovi$/);
  await expect(app.locator('#trova input')).toHaveValue('Atlante');
  await app.locator('[data-action=salva]').click();
  await app.locator('dialog [name=nome]').fill('In studio');
  await app.locator('dialog .azioni .p').click();
  await app.locator('#apri-biblioteca').click();
  await expect(app.locator('.ricerca-salvata a', { hasText: 'In studio' })).toBeVisible();
  await app.open('/catalogo?q=' + encodeURIComponent('"libri da leggere nello Studio"'));
  await expect(app.locator('.esiti')).toBeVisible();
  await expect(link).toHaveCount(0);
});
test('rooms sharing a shelf name stay separate in a phrase', async ({ app, lib }) => {
  await lib.api('PUT', '/settings', { vista: 'lista' });
  const pos = await lib.api('POST', '/shelves', { stanza: 'Camera', scaffale: 'A', mensola: '2' });
  await lib.api('POST', '/books', { titolo: 'Due luoghi', posizione_id: pos.id, rating: 5 });
  await app.open('/catalogo?q=libri+disponibili+in+A+con+almeno+4+stelle');
  const links = app.locator('.frase-catalogo .chips a');
  await expect(links).toHaveCount(2);
  await links.filter({ hasText: 'Camera' }).click();
  await expect(app.locator('#esito tbody tr')).toContainText('Due luoghi');
  await expect(app.locator('[data-off=voto]')).toContainText('4');
});

test('shelf selection and inspector survive a detail and an index, not a different search', async ({ app, lib }) => {
  await lib.api('PUT', '/settings', { vista: 'scaffale' });
  await app.open('/catalogo?sort=titolo&q=Volume');
  const selected = app.locator('.parete [aria-current]');
  const cover = app.locator('.parete a').nth(3);
  await cover.click();
  const id = await selected.getAttribute('data-libro');
  await app.locator('.ispettore .b.p').click();
  await expect(app).toHaveURL(new RegExp('/scheda/' + id + '$'));
  await app.goBack();
  await expect(selected).toHaveAttribute('data-libro', id);
  await expect(app.locator('.ispettore')).toBeVisible();
  await app.locator('#parti a[href="#/catalogo/autori"]').click();
  await expect(app.locator('.nomi')).toBeVisible();
  await app.locator('#parti a').first().click();
  await expect(selected).toHaveAttribute('data-libro', id);
  await expect(app.locator('.ispettore')).toBeVisible();
  await app.locator('#trova input').fill('Un disco');
  await expect(app).toHaveURL(/q=Un\+disco/);
  await expect(app.locator('.parete a')).toHaveCount(1);
  await expect(app.locator('.ispettore')).toBeHidden();
  await expect(selected).toHaveCount(0);
});

test('the catalogue finds quotations separately from private notes and filters by origin and year', async ({ app, lib }) => {
  const b = await lib.api('POST', '/books', { titolo: 'Il lago', autori: [{ nome: 'Ada Neri' }] });
  for (const [citazione, quando] of [[1, '2024-01-02'], [1, '2023-08-03'], [0, '2024-01-04']]) {
    await lib.api('POST', '/books/' + b.id + '/notes', { citazione, quando, testo: 'Papaveri ' + quando });
  }
  await app.open('/catalogo?q=Papaveri');
  await expect(app.locator('.rimando-frasi')).toContainText('Citazioni · 2');
  await app.locator('.rimando-frasi a').click();
  await expect(app.locator('.taccuino li')).toHaveCount(2);
  await app.locator('.taccuino [name=anno]').selectOption('2024');
  await app.locator('.taccuino [name=fonte]').selectOption('0');
  await app.locator('.taccuino form button').click();
  await expect(app.locator('.taccuino li')).toHaveCount(1);
  await expect(app.locator('.taccuino li')).toContainText('Ada Neri');
  await expect(app.locator('.taccuino li')).toContainText('Papaveri 2024-01-02');
});

test('six columns in Consulta, with room for smaller windows and custom sizes', async ({ app, lib }) => {
  await lib.api('PUT', '/settings', { vista: 'scaffale' });
  await app.open('/catalogo?q=Volume');
  const columns = () => app.locator('#esito > ul').evaluate(el => getComputedStyle(el).gridTemplateColumns.split(' ').length);
  for (const width of [1024, 1280, 1600]) {
    await app.setViewportSize({ width, height: 800 });
    await expect.poll(columns).toBe(6);
  }
  const slider = app.locator('.comandi-parete input');
  await slider.press('ArrowUp');
  await expect.poll(columns).toBe(7);
  await app.reload();
  await expect.poll(columns).toBe(7);
  await app.setViewportSize({ width: 390, height: 800 });
  await expect.poll(columns).toBeLessThan(6);
  await app.setViewportSize({ width: 1280, height: 800 });
  await app.locator('[data-vista=griglia]').click();
  await expect(app.locator('#esito > .scaffale')).toBeVisible();
  expect(await columns()).toBe(6);
});

test('a previous pixel size is retained until a different column count is chosen', async ({ app, lib }) => {
  await lib.api('PUT', '/settings', { vista: 'scaffale' });
  await app.open('/catalogo?q=Volume');
  await app.evaluate(() => localStorage.setItem('pinakes-formato', '112'));
  await app.reload();
  const wall = app.locator('.parete');
  const columns = () => wall.evaluate(el => getComputedStyle(el).gridTemplateColumns.split(' ').length);
  const old = await columns();
  expect(old).toBeGreaterThan(6);
  const slider = app.locator('.comandi-parete input');
  await expect(slider).toHaveValue(String(old));
  await slider.press('ArrowDown');
  await app.reload();
  await expect.poll(columns).toBe(old - 1);
});
