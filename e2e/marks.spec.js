// The filters one sees at a glance, and what is done with an item at one touch while looking at it.
const { AxeBuilder } = require('@axe-core/playwright');
const { test, expect, contrast } = require('./lib.js');
test.use({ actionTimeout: 5000 });
test.describe.configure({ mode: 'serial' });
const id = {};
const wrong = async (page, part = 'html') => (await new AxeBuilder({ page }).include(part).withTags(['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22aa', 'best-practice']).disableRules(['region']).analyze()).violations.map(v => `${v.id} (${v.impact}): ${v.nodes.slice(0, 3).map(n => n.target.join(' ')).join(' | ')}`);
const menu = app => app.locator('#apri-biblioteca'), item = (app, name) => app.locator('#biblioteca a', { hasText: name });
const pressed = (app, name) => expect(app.locator(`[data-gesto=${name}]`)).toHaveAttribute('aria-pressed', 'true');
const off = (app, name) => expect(app.locator(`[data-gesto=${name}]`)).toHaveAttribute('aria-pressed', 'false');

test.beforeAll(async ({ lib }) => {
  const add = async (k, b) => { id[k] = (await lib.api('POST', '/books', { autori: [{ nome: 'Ada Neri' }], ...b })).id; };
  await add('new', { titolo: 'Mai aperto' });
  await add('on', { titolo: 'A metà', stato_lettura: 'in_lettura', date_started: '2024-05-01', pagina_corrente: 40, numero_pagine: 200 });
  await add('done', { titolo: 'Già letto', stato_lettura: 'letto', date_started: '2024-01-01', date_read: '2024-02-01', rating: 4 });
  await add('disc', { titolo: 'Un disco', tipo_media: 'disco', stato_lettura: 'letto' });
  await add('wish', { titolo: 'Un sogno', is_desiderata: 1 });
});

// ---- the lists still empty -------------------------------------------------------
test('a list of favourites still empty says how to fill it, and any other empty choice does not', async ({ app }) => {
  await app.open('/catalogo?preferiti=1');
  await expect(app.locator('.vuoto h2')).toHaveText('Ancora nessun preferito');
  await expect(app.locator('.vuoto')).toContainText('Il tasto «Preferito», nella pagina di ogni libro, lo aggiunge qui.');
  await app.open('/catalogo?preferiti=1&stato=abbandonato');
  await expect(app.locator('.vuoto h2')).toHaveText('Nessun libro corrisponde');
  await app.open('/catalogo/prossimi');
  await expect(app.locator('.vuoto')).toContainText('Prossime letture');
  await app.locator('.vuoto').getByRole('link', { name: 'Da leggere' }).click();
  await expect(app.locator('.volume')).toHaveCount(1);
});

// ---- the page of an item ---------------------------------------------------------
test('the heart is one touch away, and goes back with one more', async ({ app, lib }) => {
  await app.open(`/scheda/${id.new}`);
  await off(app, 'preferito');
  await app.getByRole('button', { name: 'Preferito', exact: true }).focus();
  await app.keyboard.press('Enter');
  await pressed(app, 'preferito');
  await expect(app.locator('[data-gesto=preferito]')).toBeFocused();
  expect((await lib.api('GET', `/books/${id.new}`)).preferito).toBeTruthy();
  await app.locator('#toasts').getByRole('button', { name: 'Annulla' }).click();
  await off(app, 'preferito');
  expect((await lib.api('GET', `/books/${id.new}`)).preferito).toBeFalsy();
  await app.locator('[data-gesto=preferito]').click();
  await pressed(app, 'preferito');
});
test('the state is said with one touch, and taken back with its dates and its row of the diary', async ({ app, lib }) => {
  const now = async () => { const b = await lib.api('GET', `/books/${id.on}`); return [b.stato_lettura, b.date_started, b.date_read, b.pagina_corrente, (await lib.api('GET', `/books/${id.on}/diary`)).letture]; };
  await app.open(`/scheda/${id.on}`);
  const was = await now(), states = app.locator('.stati button');
  await expect(states).toHaveText(['Da leggere', 'In lettura', 'Letto', 'Abbandonato']);
  await expect(app.locator('.stati [aria-pressed=true]')).toHaveText('In lettura');
  await app.locator('[data-stato=letto]').click();
  await expect(app.locator('.stati [aria-pressed=true]')).toHaveText('Letto');
  await expect(app.locator('[data-stato=letto]')).toBeFocused();
  await app.toast('Stato cambiato in «Letto»: A metà');
  expect((await now())[2]).toBeTruthy();
  await app.locator('#toasts').getByRole('button', { name: 'Annulla' }).click();
  await expect(app.locator('.stati [aria-pressed=true]')).toHaveText('In lettura');
  expect(await now()).toEqual(was);
  // the one it already has does nothing
  await app.locator('[data-stato=in_lettura]').click();
  await app.waitForTimeout(300);
  expect(await now()).toEqual(was);
});
test('stars, the queue and the pause: each on the items it is for', async ({ app, lib }) => {
  await app.open(`/scheda/${id.new}`);
  await app.locator('.gesti').getByRole('button', { name: '3 su 5' }).click();
  await expect(app.locator('.gesti [data-voto="3"]')).toHaveAttribute('aria-pressed', 'true');
  expect((await lib.api('GET', `/books/${id.new}`)).rating).toBe(3);
  await expect(app.locator('#in-pausa')).toHaveCount(0);
  await off(app, 'coda');
  await app.locator('#in-coda').click();
  await pressed(app, 'coda');
  expect((await lib.api('GET', '/browse')).queue.map(b => b.id)).toEqual([id.new]);
  await app.locator('#in-coda').click();
  await off(app, 'coda');
  await app.locator('#in-coda').click();
  await pressed(app, 'coda');
  await app.open(`/scheda/${id.on}`);
  await expect(app.locator('#in-coda')).toHaveCount(0);
  await app.getByRole('button', { name: 'Metti in pausa' }).click();
  await expect(app.locator('#in-pausa')).toHaveText('Riprendi');
  await app.locator('#in-pausa').click();
  await expect(app.locator('#in-pausa')).toHaveText('Metti in pausa');
  await app.open(`/scheda/${id.done}`);
  await expect(app.locator('.gesti')).toBeVisible();
  await expect(app.locator('#in-coda, #in-pausa')).toHaveCount(0);
});
test('an item goes in a collection and out to somebody from its page; a wish has none of this', async ({ app, lib }) => {
  const shelf = (await lib.api('POST', '/collections', { nome: 'Per le vacanze' })).id;
  await app.open(`/scheda/${id.done}`);
  await app.getByRole('button', { name: 'Metti in una raccolta' }).click();
  await app.locator('dialog').getByLabel('Per le vacanze').check();
  await app.locator('dialog .azioni .p').click();
  await expect(app.locator('dialog')).toHaveCount(0);
  await expect.poll(async () => (await lib.api('GET', `/books/${id.done}`)).raccolte.map(r => r.id)).toEqual([shelf]);
  await app.getByRole('button', { name: 'Presta', exact: true }).click();
  await expect(app.locator('dialog')).toContainText('Già letto');
  await app.keyboard.press('Escape');
  await app.open(`/scheda/${id.wish}`);
  await expect(app.locator('.gesti, #presta')).toHaveCount(0);
});
test('a record is marked in its own words', async ({ app }) => {
  await app.open(`/scheda/${id.disc}`);
  await expect(app.locator('.stati button')).toHaveText(['Da ascoltare', 'In ascolto', 'Ascoltato', 'Abbandonato']);
});

// ---- the menu --------------------------------------------------------------------
test('the menu says which of its items filter, and its button which filter is on', async ({ app }) => {
  await app.open('/catalogo');
  await expect(menu(app)).toHaveText('Lettura');
  await menu(app).click();
  await expect(app.locator('#biblioteca h2')).toHaveText(['Filtra il catalogo', 'Vai a']);
  await expect(item(app, 'Preferiti').locator('small')).toHaveText('1');
  await item(app, 'Preferiti').click();
  await expect(app.locator('.volume')).toHaveCount(1);
  await expect(menu(app)).toHaveClass(/filtra/);
  await expect(menu(app)).toHaveText('Filtro attivo: Preferiti');
  await expect(app.locator('.attivi')).toHaveText('Filtri attivi');
  await expect(app.locator('.chip.attivo')).toHaveText(['PreferitiRimuovi']);
  // touched again it is taken away
  await menu(app).click();
  await expect(item(app, 'Preferiti')).toHaveAttribute('aria-current', 'true');
  await expect(item(app, 'In lettura')).not.toHaveAttribute('aria-current');
  await item(app, 'Preferiti').click();
  await expect(app).toHaveURL(/#\/catalogo$/);
  await expect(menu(app)).toHaveText('Lettura');
  await expect(app.locator('.attivi')).toHaveCount(0);
});
test('a filter put on elsewhere lights the menu too, and only that one is taken away', async ({ app }) => {
  await app.open('/catalogo?preferiti=1&media=libro');
  await expect(menu(app)).toHaveText('Filtro attivo: Preferiti');
  await menu(app).click();
  await item(app, 'Preferiti').click();
  await expect(app).toHaveURL(/#\/catalogo\?media=libro$/);
  // one that is off starts anew: it gives as many items as the menu says
  await app.open('/catalogo?stato=letto&preferiti=1');
  await menu(app).click();
  await expect(item(app, 'In lettura').locator('small')).toHaveText('1');
  await item(app, 'In lettura').click();
  await expect(app).toHaveURL(/#\/catalogo\?stato=in_lettura$/);
  await expect(app.locator('.volume')).toHaveCount(1);
  await expect(menu(app)).toHaveText('Filtro attivo: In lettura');
});
test('a saved search is recognised whatever the order of its filters, and the button takes its name', async ({ app }) => {
  await app.open('/catalogo?stato=letto&media=libro');
  await app.locator('[data-action=salva]').click();
  await app.locator('dialog [name=nome]').fill('Libri finiti');
  await app.locator('dialog .azioni .p').click();
  await expect(menu(app)).toHaveText('Filtro attivo: Libri finiti');
  await app.open('/catalogo?media=libro&stato=letto');
  await expect(menu(app)).toHaveText('Filtro attivo: Libri finiti');
  await menu(app).click();
  await expect(app.locator('.ricerca-salvata a')).toHaveAttribute('aria-current', 'true');
  await app.locator('.ricerca-salvata a').click();
  await expect(app).toHaveURL(/#\/catalogo$/);
});
test('a page of the menu is a place: the button takes its name, and no tab is underlined', async ({ app }) => {
  await app.open('/catalogo/prossimi');
  await expect(menu(app)).toHaveText('Prossime letture');
  await expect(menu(app)).toHaveAttribute('aria-current', 'page');
  await expect(menu(app)).not.toHaveClass(/filtra/);
  await expect(app.locator('#parti [aria-current]')).toHaveCount(0);
  await expect(app.locator('.taccuino li > a > div > small')).toHaveText('Ada Neri');
  await app.open('/catalogo');
  await expect(app.locator('#parti [aria-current]')).toHaveText('Catalogo');
});

// ---- the boxes of the filters ----------------------------------------------------
test('a box with a choice in it is filled, and says so to who cannot see it', async ({ app }) => {
  await app.open('/catalogo?stato=letto');
  const on = app.locator('.tendina[data-f=stato] summary'), other = app.locator('.tendina[data-f=autore] summary');
  await expect(on).toHaveText('Stato, Filtro attivo');
  await expect(other).toHaveText('Autore');
  const colours = l => l.evaluate(e => { const s = getComputedStyle(e); return [s.backgroundColor, s.color]; });
  await expect.poll(async () => contrast(...await colours(on))).toBeGreaterThan(4.5);
  expect((await colours(on))[0]).not.toBe((await colours(other))[0]);
});
test('on the shelf the boxes stay open from one choice to the next, and the kind is among the filters', async ({ app, lib }) => {
  await lib.api('PUT', '/settings', { vista: 'scaffale' });
  try {
    await app.open('/catalogo?media=libro');
    await expect(app.locator('.tendine')).toBeHidden();
    await expect(app.locator('.chip.attivo')).toHaveText(['LibriRimuovi']);
    await app.getByRole('button', { name: 'Filtri', exact: true }).click();
    await app.locator('.tendina[data-f=stato] summary').click();
    await app.locator('.tendina[data-f=stato]').getByRole('button', { name: /^Letto/ }).click();
    await expect(app.locator('.chip.attivo')).toHaveText(['LibriRimuovi', 'LettoRimuovi']);
    await expect(app.locator('.tendine')).toBeVisible();
    await app.locator('[data-off=media]').click();
    await expect(app.locator('.parete li')).toHaveCount(2);
    await app.getByRole('link', { name: 'Rimuovi tutti i filtri' }).click();
    await expect(app.locator('.parete li')).toHaveCount(4);
  } finally { await lib.api('PUT', '/settings', { vista: 'griglia' }); }
});
test('the panel of the shelf marks an item without moving the shelf', async ({ app, lib }) => {
  await lib.api('PUT', '/settings', { vista: 'scaffale' });
  try {
    await app.open('/catalogo?stato=da_leggere');
    const jacket = app.locator(`.parete [data-libro="${id.new}"]`), panel = app.locator('.ispettore');
    await expect(jacket.locator('.cuore')).toBeVisible();
    await jacket.click();
    await pressed(app, 'coda');
    await app.locator('[data-gesto=preferito]').click();
    await off(app, 'preferito');
    await expect(jacket.locator('.cuore')).toHaveCount(0);
    await expect(app.locator('[data-gesto=preferito]')).toBeFocused();
    // it no longer answers to the filter, and stays until one goes away
    await app.locator('[data-stato=in_lettura]').click();
    await expect(panel.locator('.stati [aria-pressed=true]')).toHaveText('In lettura');
    await expect(jacket.locator('.in_lettura')).toBeVisible();
    await expect(jacket).toHaveAttribute('aria-current', 'true');
    await expect(app.locator('#in-pausa')).toBeVisible();
    await app.locator('#toasts').getByRole('button', { name: 'Annulla' }).last().click();
    await expect.poll(async () => (await lib.api('GET', `/books/${id.new}`)).stato_lettura).toBe('da_leggere');
    expect((await lib.api('GET', '/browse')).queue.map(b => b.id)).toEqual([id.new]);
  } finally { await lib.api('PUT', '/settings', { vista: 'griglia' }); await lib.api('PUT', `/books/${id.new}`, { preferito: 1 }); }
});
test('on a phone the boxes are folded behind one button, and nothing goes off the side', async ({ app }) => {
  await app.setViewportSize({ width: 390, height: 844 });
  await app.open('/catalogo?preferiti=1');
  await expect(app.locator('.tendine')).toBeHidden();
  await expect(app.locator('.chip.attivo')).toBeVisible();
  const folder = app.getByRole('button', { name: 'Filtri', exact: true });
  await expect(folder).toHaveAttribute('aria-expanded', 'false');
  await folder.click();
  await expect(app.locator('.tendine')).toBeVisible();
  for (const to of ['/catalogo?preferiti=1', `/scheda/${id.new}`, `/scheda/${id.on}`]) {
    await app.open(to);
    expect(await app.locator('#main').evaluate(m => m.scrollWidth - m.clientWidth)).toBe(0);
  }
  await app.setViewportSize({ width: 1280, height: 860 });
  await app.open('/catalogo');
  await expect(app.locator('.tendine')).toBeVisible();
  await expect(app.locator('[data-action=filtri]')).toBeHidden();
});

// ---- for everybody ---------------------------------------------------------------
for (const [name, tema, lingua] of [['light', 'chiaro', 'it'], ['dark', 'scuro', 'it'], ['from right to left', 'chiaro', 'ar']]) test(`what is on is read by everybody: ${name}`, async ({ app, lib }) => {
  await lib.api('PUT', '/settings', { tema, lingua });
  try {
    for (const vista of ['griglia', 'scaffale']) {
      await lib.api('PUT', '/settings', { vista });
      await app.open('/catalogo?preferiti=1&stato=da_leggere');
      await expect(app.locator('.chip.attivo')).toHaveCount(2);
      expect(await wrong(app)).toEqual([]);
      await menu(app).click();
      await expect(app.locator('#biblioteca [aria-current=true]')).toHaveCount(1);
      // only the menu: for as long as it is open it lies over what is under it
      expect(await wrong(app, '#area')).toEqual([]);
      await app.keyboard.press('Escape');
    }
    await app.locator('.parete a').first().click();
    await pressed(app, 'preferito');
    expect(await wrong(app)).toEqual([]);
    for (const k of ['new', 'on', 'done']) { await app.open(`/scheda/${id[k]}`); await expect(app.locator('.gesti')).toBeVisible(); expect(await wrong(app)).toEqual([]); }
  } finally { await lib.api('PUT', '/settings', { tema: '', lingua: 'it', vista: 'griglia' }); }
});
