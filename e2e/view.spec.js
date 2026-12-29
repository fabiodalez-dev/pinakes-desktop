// The page to look at an item: everything about it, and nothing that changes what it is.
const { test, expect, sheet } = require('./lib.js');
const fs = require('node:fs');
test.use({ actionTimeout: 5000 });
const ids = [];
test.describe.configure({ mode: 'serial' });
test.beforeAll(async ({ lib }) => {
  for (let i = 1; i <= 4; i++) ids.push((await lib.api('POST', '/books', { titolo: `Opera ${i}`, autori: [{ nome: 'Ada Neri' }], editori: [{ nome: 'Adelphi' }], collana: 'Quaderni', numero_serie: String(i), anno_pubblicazione: 1990 + i, descrizione: i === 2 ? 'Una storia di <b>mare</b>.' : null, parole_chiave: 'mare, isole' })).id);
  ids.push((await lib.api('POST', '/books', { titolo: 'Fuori collana', autori: [{ nome: 'Ada Neri' }] })).id);
  ids.push((await lib.api('POST', '/books', { titolo: 'Un disco', tipo_media: 'disco', autori: [{ nome: 'Trio Neri' }], tracce: 'A1. Alba (3:10)\nA2. Sera' })).id);
  await lib.api('POST', `/books/${ids[1]}/notes`, { testo: 'Il mare non dimentica.', pagina: '12', citazione: 1 });
  await lib.api('POST', `/books/${ids[1]}/notes`, { testo: 'Da rileggere.' });
  await lib.api('POST', `/books/${ids[1]}/readings`, { inizio: '2024-01-02', fine: '2024-02-03', voto: 5, nota: 'In treno' });
  await lib.api('POST', '/loans', { libro_id: ids[1], persona: 'Marta', data_prestito: '2026-10-01', data_scadenza: '2099-01-01' });
});

test('from the catalogue: a click shows the book, and there is nothing to fill in', async ({ app }) => {
  await app.open('/catalogo?sort=titolo');
  await app.locator('.volume a', { hasText: 'Opera 2' }).click();
  await expect(app).toHaveURL(new RegExp(`#/scheda/${ids[1]}$`));
  await expect(app.locator('h1')).toHaveText('Opera 2');
  await expect(app.locator('#side')).toBeHidden();
  const page = app.locator('main');
  for (const w of ['Ada Neri', 'Adelphi', '1992', 'Una storia di mare.', 'Il mare non dimentica.', 'p. 12', 'Da rileggere.', 'In treno', 'Marta']) await expect(page).toContainText(w);
  await expect(page.locator('input, select, textarea, form, a[href^="#/libro/"]')).toHaveCount(0);
  // what is near it: the series first, then the rest of the author, never itself nor twice
  await expect(page.locator('.vicini')).toHaveCount(2);
  await expect(page.locator('.vicini').first().locator('.volume b')).toHaveText(['Opera 1', 'Opera 3', 'Opera 4']);
  await expect(page.locator('.vicini').last().locator('.volume b')).toHaveText(['Fuori collana']);
  // the switch goes to the same book, and back
  await app.locator('#aree').getByRole('link', { name: 'Gestisci' }).click();
  await expect(app).toHaveURL(new RegExp(`#/libro/${ids[1]}$`));
  await expect(app.locator('[name=stato_lettura]')).toBeVisible();
  await expect(app.locator('#side')).toBeVisible();
  await app.locator('#aree').getByRole('link', { name: 'Consulta' }).click();
  await expect(app).toHaveURL(new RegExp(`#/scheda/${ids[1]}$`));
});
test('the pages turn in the order of the catalogue, with the filters it had', async ({ app }) => {
  await app.open('/catalogo?sort=titolo&q=opera');
  await app.locator('.volume a').first().click();
  await expect(app.locator('h1')).toHaveText('Opera 1');
  await expect(app.getByRole('link', { name: 'Precedente' })).toHaveCount(0);
  await app.getByRole('link', { name: 'Successivo' }).click();
  await expect(app.locator('h1')).toHaveText('Opera 2');
  await app.keyboard.press('ArrowRight');
  await expect(app.locator('h1')).toHaveText('Opera 3');
  await app.keyboard.press('ArrowLeft');
  await expect(app.locator('h1')).toHaveText('Opera 2');
  await app.locator('.vista-testa').getByRole('link', { name: 'Catalogo' }).click();
  await expect(app.locator('.volume')).toHaveCount(4);
  await expect(app).toHaveURL(/sort=titolo/);
});
test('author, series and words lead back to the catalogue, filtered', async ({ app }) => {
  await app.open(`/scheda/${ids[0]}`);
  await app.locator('.autori a').click();
  await expect(app.locator('.volume')).toHaveCount(5);
  await app.open(`/scheda/${ids[0]}`);
  await app.locator('.chip', { hasText: 'isole' }).click();
  await expect(app.locator('.volume')).toHaveCount(4);
});
test('a record says it in its own words', async ({ app }) => {
  await app.open(`/scheda/${ids[5]}`);
  await expect(app.locator('.tracce li')).toHaveCount(2);
  await expect(app.locator('.stati [aria-pressed=true]')).toHaveText('Da ascoltare');
});

test('the parts of the page start on one line, with the covers under their title', async ({ app }) => {
  for (const [at, width] of [[4, 1440], [4, 390], [1, 1440]]) {
    await app.setViewportSize({ width, height: 860 });
    await app.open('/scheda/' + ids[at]);
    const boxes = await app.locator('main').evaluate(m => {
      const box = e => { const r = e.getBoundingClientRect(); return { x: Math.round(r.x), y: r.y, end: r.bottom }; };
      return { page: box(m.querySelector('.interno')), rows: [...m.querySelectorAll('.vicini')].map(v => ({ title: box(v.querySelector('h2')), cover: box(v.querySelector('.cop')), at: box(v) })) };
    });
    expect(boxes.rows.length).toBeGreaterThan(0);
    let above = boxes.page.end;
    for (const r of boxes.rows) {
      expect([r.title.x, r.cover.x]).toEqual([boxes.page.x, boxes.page.x]);
      expect(r.cover.y).toBeGreaterThan(r.title.end);
      expect(r.title.y - above).toBeGreaterThan(40);
      above = r.at.end;
    }
  }
});

test('rows of tables and lists are told apart by space, not by rules', async ({ app }) => {
  await app.open('/libri');
  await app.locator('[data-vista=lista]').click();
  await expect(app.locator('.tab tbody tr').first()).toBeVisible();
  expect(await app.locator('.tab :is(th, td)').evaluateAll(l => l.filter(e => parseFloat(getComputedStyle(e).borderBlockEndWidth)).length)).toBe(0);
});

test('the arrows leave alone who is writing or choosing', async ({ app }) => {
  await app.open('/catalogo?sort=titolo&q=opera');
  await app.locator('#esito .volume a', { hasText: 'Opera 2' }).click();
  await expect(app.locator('h1')).toHaveText('Opera 2');
  // on the phone of somebody invited by name this page has a note and a choice of their own; here they are put in by hand
  for (const [tag, real] of [['textarea', true], ['div', true], ['select', false]]) {
    await app.evaluate(tag => {
      const x = document.createElement(tag);
      x.id = 'prova'; x.tabIndex = 0;
      if (tag === 'div') x.contentEditable = 'true';
      if (tag === 'select') x.append(new Option('uno'), new Option('due')); else x.textContent = 'qualche parola';
      document.querySelector('#main .dire').prepend(x); x.focus();
    }, tag);
    await expect(app.locator('#prova')).toBeFocused();
    // a list of choices opens at an arrow, on a Mac: the key is only said to it
    for (const key of ['ArrowRight', 'ArrowLeft']) { if (real) await app.keyboard.press(key); else await app.locator('#prova').dispatchEvent('keydown', { key, bubbles: true }); }
    await app.waitForTimeout(300);
    await expect(app.locator('h1')).toHaveText('Opera 2');
    await app.evaluate(() => document.querySelector('#prova').remove());
  }
  await app.keyboard.press('ArrowRight');
  await expect(app.locator('h1')).toHaveText('Opera 3');
});
test('Esc closes what is open first, then the book: the catalogue is as it was left', async ({ app, lib }) => {
  expect((await fetch(`${lib.url}api/books/${ids[1]}/photos`, { method: 'POST', body: fs.readFileSync(sheet('scaffale.jpg')) })).ok).toBe(true);
  await app.open('/catalogo?sort=titolo&q=opera');
  await app.locator('#esito .volume a', { hasText: 'Opera 2' }).click();
  await expect(app.locator('h1')).toHaveText('Opera 2');
  await app.locator('[data-foto]').first().click();
  await expect(app.locator('dialog.vista')).toBeVisible();
  await app.keyboard.press('Escape');
  await expect(app.locator('dialog.vista')).toHaveCount(0);
  await app.waitForTimeout(300);
  await expect(app).toHaveURL(new RegExp(`#/scheda/${ids[1]}$`));
  // not under who is writing
  await app.evaluate(() => { const x = document.createElement('textarea'); x.id = 'prova'; document.querySelector('#main .dire').prepend(x); x.focus(); });
  await app.keyboard.press('Escape');
  await app.waitForTimeout(300);
  await expect(app).toHaveURL(new RegExp(`#/scheda/${ids[1]}$`));
  await app.evaluate(() => { document.querySelector('#prova').remove(); document.querySelector('#main').focus(); });
  await app.keyboard.press('ArrowRight');
  await expect(app.locator('h1')).toHaveText('Opera 3');
  await app.keyboard.press('Escape');
  await expect(app).toHaveURL(/#\/catalogo\?sort=titolo&q=opera$/);
  await expect(app.locator('#esito .volume')).toHaveCount(4);
});
test('a long page has the names of its parts in a row that stays in view; a short one has none', async ({ app }) => {
  await app.open(`/scheda/${ids[1]}`);
  const nav = app.getByRole('navigation', { name: 'Indice' }), name = n => nav.getByRole('button', { name: n, exact: true });
  await expect(nav.getByRole('button')).toHaveText(['Descrizione', 'Citazioni', 'Note', 'Foto', 'Diario di lettura', 'Edizione', 'Questa copia', 'Nella collana Quaderni', 'Altro di Ada Neri']);
  await expect(name('Descrizione')).toHaveAttribute('aria-current', 'location');
  // it only leads to the parts: nothing here is chosen, opened or closed
  await expect(nav.locator('select, [aria-pressed], [aria-expanded]')).toHaveCount(0);
  await expect(app.locator('main').locator('input, select, textarea, form, a[href^="#/libro/"]')).toHaveCount(0);
  await name('Nella collana Quaderni').click();
  await expect(app.locator('#s-collana')).toBeInViewport();
  await expect(name('Nella collana Quaderni')).toHaveAttribute('aria-current', 'location');
  await expect(nav.locator('[aria-current]')).toHaveCount(1);
  // the page has moved and the row is still at the top of it
  expect(await app.locator('#main').evaluate(m => m.scrollTop)).toBeGreaterThan(200);
  expect(await nav.evaluate(n => Math.abs(n.getBoundingClientRect().top - document.querySelector('#main').getBoundingClientRect().top))).toBeLessThan(40);
  // the arrows to the sides move among the names: here they do not turn the page
  await name('Edizione').focus();
  await app.keyboard.press('ArrowRight');
  await expect(name('Questa copia')).toBeFocused();
  await app.keyboard.press('ArrowLeft');
  await app.keyboard.press('ArrowLeft');
  await expect(name('Diario di lettura')).toBeFocused();
  await expect(app).toHaveURL(new RegExp(`#/scheda/${ids[1]}$`));
  await app.keyboard.press('Enter');
  await expect(name('Diario di lettura')).toHaveAttribute('aria-current', 'location');
  // in a narrow window the row is as wide as the window, and the name of the place is in sight
  await app.setViewportSize({ width: 390, height: 844 });
  await app.open(`/scheda/${ids[1]}`);
  await expect(name('Altro di Ada Neri')).not.toBeInViewport();
  await app.locator('#main').evaluate(m => { m.scrollTop = m.scrollHeight; });
  await expect(name('Altro di Ada Neri')).toHaveAttribute('aria-current', 'location');
  await expect(name('Altro di Ada Neri')).toBeInViewport();
  expect(await app.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
  // an item with little to say has no row
  await app.open(`/scheda/${ids[4]}`);
  await expect(app.locator('h1')).toHaveText('Fuori collana');
  await expect(nav).toBeHidden();
});
