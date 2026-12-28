const fs = require('node:fs'), path = require('node:path');
const { test, expect, sheet } = require('./lib.js');
const CSP = JSON.parse(fs.readFileSync(path.join(__dirname, '../app/tauri.conf.json'), 'utf8')).app.security.csp;
/** An item with a file, open in the reader from its own page. */
async function open(app, lib, n, b = {}) {
  const id = (await lib.api('POST', '/books', { titolo: 'Da leggere', ...b })).id;
  const f = (await lib.api('POST', '/digital', { libro_id: id, percorso: sheet(n) })).id;
  await app.open(`/libro/${id}`);
  await app.locator('#digitali').getByRole('link', { name: /^Leggi/ }).click();
  await expect(app.locator('.leggio footer')).toContainText('%');
  return { id, f };
}
const page = app => app.frameLocator('.pagina-libro iframe').locator('body');
const next = app => app.getByRole('button', { name: 'Pagina successiva' });
/** Chooses some words of the page, as the mouse does. */
const choose = (app, words) => page(app).evaluate((body, words) => {
  const w = document.createTreeWalker(body, 4);
  while (w.nextNode()) { const i = w.currentNode.data.indexOf(words); if (i >= 0) return getSelection().setBaseAndExtent(w.currentNode, i, w.currentNode, i + words.length); }
  throw new Error('not in the page: ' + words);
}, words);

test('a book is read inside the program, and nothing of it can act', async ({ app, lib }) => {
  // the rules of the window of the program, which the server of the tests does not send
  await app.route(u => ['/', '/index.html'].includes(u.pathname), async r => { const a = await r.fetch(); await r.fulfill({ response: a, headers: { ...a.headers(), 'content-security-policy': CSP } }); });
  await app.reload();
  const asked = []; app.on('request', r => { if (!r.url().startsWith(lib.url)) asked.push(r.url()); });
  const { id } = await open(app, lib, 'pinocchio.epub');
  await expect(page(app)).toContainText('C’era una volta un pezzo di legno');
  const img = page(app).locator('img').first();
  await expect.poll(() => img.evaluate(i => i.naturalWidth)).toBeGreaterThan(0);
  await expect(app.locator('.pagina-libro iframe')).toHaveAttribute('sandbox', 'allow-same-origin');
  // its own link goes to its chapter; one that goes out asks first; a script is not a link
  await expect(page(app).locator('.vai')).toHaveCount(2);
  await page(app).getByText('rete', { exact: true }).click();
  await expect(app.locator('dialog')).toContainText('https://www.example.org/collodi');
  await app.locator('dialog').getByRole('button', { name: 'Annulla' }).click();
  await page(app).getByText('capitolo secondo', { exact: true }).click();
  await expect(app.locator('footer [data-dove]')).toHaveText('La visita');
  await expect(page(app)).toContainText('In quel punto fu bussato alla porta');
  expect(await app.evaluate(() => window.CATTIVO)).toBeUndefined();
  expect(await page(app).evaluate(b => [...b.ownerDocument.querySelectorAll('*')].filter(e => /^(SCRIPT|LINK|IFRAME|FORM|OBJECT|EMBED|A)$/.test(e.tagName) || [...e.attributes].some(a => /^on|^(href|srcset|action)$/.test(a.name))).length)).toBe(0);
  expect(asked).toEqual([]);
  // the way back leads to the item, however many chapters went by
  await app.getByRole('button', { name: 'Indietro' }).click();
  await expect(app).toHaveURL(new RegExp(`#/libro/${id}$`));
  await expect(app.locator('main h1')).toHaveText('Da leggere');
});

test('the place in a chapter stays after the page is closed', async ({ app, lib }) => {
  const { f } = await open(app, lib, 'pinocchio.epub', { stato_lettura: 'in_lettura' });
  const at = async () => { const d = await lib.api('GET', `/digital/${f}`); return [d.punto, d.fatto]; };
  const away = [() => app.getByRole('button', { name: 'Indietro' }).click(), () => app.evaluate(() => { location.hash = '#/libri'; })];
  for (const go of away) {
    if (go !== away[0]) { await app.open(`/leggi/${f}`); await expect(app.locator('.leggio footer')).toContainText('%'); }
    await app.getByRole('slider', { name: 'Posizione nel libro' }).fill('400');
    await expect(app.locator('[data-quanto]')).not.toHaveText('0%');
    await app.waitForTimeout(2500); // long enough for the place to be saved by itself
    const was = await at();
    expect(was[1]).toBeGreaterThan(0.2);
    await go();
    await expect(app.locator('.leggio')).toHaveCount(0);
    await app.waitForTimeout(1000); // what the closed page still had to say has been said
    expect(await at()).toEqual(was);
  }
});
test('the page left is the page found, and the bookmark of the diary follows', async ({ app, lib }) => {
  const { id, f } = await open(app, lib, 'dante.pdf', { numero_pagine: 5, stato_lettura: 'in_lettura' });
  await expect(app.locator('[data-dove]')).toHaveText('Pagina 1 di 5');
  await next(app).click(); await app.keyboard.press('ArrowRight');
  await expect(app.locator('[data-dove]')).toHaveText('Pagina 3 di 5');
  await expect(app.locator('.foglio img')).toHaveAttribute('alt', 'Pagina 3 di 5');
  await app.getByRole('button', { name: 'Indietro' }).click();
  await expect(app.locator('#digitali')).toContainText('60%');
  expect((await lib.api('GET', `/books/${id}`)).pagina_corrente).toBe(3);
  await app.locator('#digitali').getByRole('link', { name: /^Continua a leggere/ }).click();
  await expect(app.locator('[data-dove]')).toHaveText('Pagina 3 di 5');
  // opened by its address, it knows where it belongs
  await app.open(`/leggi/${f}`);
  await app.getByRole('button', { name: 'Indietro' }).click();
  await expect(app).toHaveURL(new RegExp(`#/libro/${id}$`));
});

test('contents, search, size and colours', async ({ app, lib }) => {
  await open(app, lib, 'pinocchio.epub');
  await app.getByRole('button', { name: 'Indice' }).click();
  await app.getByRole('button', { name: 'Capitolo terzo' }).click();
  await expect(page(app)).toContainText('La casa di Geppetto');
  await app.keyboard.press('Control+f');
  await app.getByRole('searchbox', { name: 'Cerca nel libro' }).fill('Polendina');
  await app.keyboard.press('Enter');
  await expect(app.locator('#esito')).toHaveText(/Risultati: \d+/);
  await app.locator('#trovati button').first().click();
  await expect(page(app).locator('mark.qui').first()).toHaveText('Polendina');
  await expect(page(app).locator('mark.qui').first()).toBeInViewport();
  await app.getByRole('button', { name: 'Aspetto' }).click();
  const size = () => page(app).evaluate(b => parseFloat(getComputedStyle(b).fontSize)), was = await size();
  await app.getByRole('button', { name: 'Testo più grande' }).click();
  await expect.poll(size).toBeGreaterThan(was);
  await app.getByRole('button', { name: 'Seppia' }).click();
  await expect(app.locator('.leggio')).toHaveAttribute('data-tema', 'seppia');
  await expect.poll(() => page(app).evaluate(b => getComputedStyle(b.parentElement).backgroundColor)).toBe('rgb(246, 236, 217)');
  await app.keyboard.press('Escape');
  await expect(app.locator('.leggio aside')).toBeHidden();
  // the choices stay for the next time
  await app.reload();
  await expect(app.locator('.leggio')).toHaveAttribute('data-tema', 'seppia');
});

test('what is highlighted becomes a quotation, with its place in the book', async ({ app, lib }) => {
  const { id } = await open(app, lib, 'pinocchio.epub');
  await expect(page(app)).toContainText('C’era una volta');
  await choose(app, 'un semplice pezzo da catasta');
  const bar = app.getByRole('toolbar', { name: 'Testo selezionato' });
  await bar.getByRole('button', { name: 'Evidenzia: Verde' }).click();
  await expect(page(app).locator('mark.verde')).toHaveText('un semplice pezzo da catasta');
  await expect(bar).toBeHidden();
  await choose(app, 'maestro Ciliegia');
  await bar.getByRole('button', { name: 'Nota' }).click();
  await app.locator('dialog').getByLabel('Nota').fill('Il falegname.');
  await app.locator('dialog').getByRole('button', { name: 'Salva' }).click();
  await expect(page(app).locator('mark.giallo')).toHaveText('maestro Ciliegia');
  await app.getByRole('button', { name: 'Aggiungi un segnalibro' }).click();
  await app.getByRole('button', { name: 'Segnalibri ed evidenziazioni' }).click();
  await expect(app.locator('.leggio aside li')).toHaveCount(3);
  await expect(app.locator('.leggio aside')).toContainText('Il falegname.');
  await app.getByRole('button', { name: 'Indietro' }).click();
  const q = app.locator('main li, main blockquote').filter({ hasText: 'un semplice pezzo da catasta' }).last();
  await expect(q).toBeVisible();
  await app.getByRole('link', { name: 'Apri nel libro' }).last().click();
  await expect(app).toHaveURL(/segno=\d+/);
  await expect(page(app).locator('mark.verde')).toBeInViewport();
  // taken off here, it leaves the diary
  await app.getByRole('button', { name: 'Segnalibri ed evidenziazioni' }).click();
  await app.getByRole('button', { name: /Elimina: un semplice/ }).click();
  await app.locator('dialog').getByRole('button', { name: 'Elimina' }).click();
  await expect(page(app).locator('mark.verde')).toHaveCount(0);
  const d = await lib.api('GET', `/books/${id}/diary`);
  expect(d.appunti.filter(a => a.citazione).map(a => a.testo)).toEqual(['maestro Ciliegia']);
});

test('the words of a PDF are chosen on its page', async ({ app, lib }) => {
  const { id } = await open(app, lib, 'dante.pdf');
  await next(app).click();
  await expect(app.locator('[data-dove]')).toHaveText('Pagina 2 di 5');
  const w = app.locator('.lettere .w');
  await expect(w.first()).toHaveText('Nel');
  const a = await w.nth(0).boundingBox(), z = await w.nth(3).boundingBox();
  await app.mouse.move(a.x + 1, a.y + a.height / 2); await app.mouse.down(); await app.mouse.move(z.x + z.width - 1, z.y + z.height / 2, { steps: 8 }); await app.mouse.up();
  await app.getByRole('button', { name: 'Evidenzia: Giallo' }).click();
  await expect(app.locator('.tinte .giallo')).toHaveCount(1);
  const q = (await lib.api('GET', `/books/${id}/diary`)).appunti[0];
  expect(q.testo).toMatch(/^Nel mezzo del camm/);
  expect(q.pagina).toBe('2');
});

test('read aloud, sentence by sentence, into the next chapter', async ({ app, lib }) => {
  await app.addInitScript(() => {
    window.said = [];
    Object.defineProperty(window, 'speechSynthesis', { value: { getVoices: () => [{ name: 'Prova', lang: 'it-IT', localService: true }], cancel() {}, speak(u) { window.said.push(u.text); setTimeout(() => u.onend?.(), 20); } } });
    window.SpeechSynthesisUtterance = class { constructor(s) { this.text = s; } };
  });
  await app.reload();
  await open(app, lib, 'pinocchio.epub');
  await app.getByRole('button', { name: 'Indice' }).click();
  await app.getByRole('button', { name: 'Capitolo secondo' }).click();
  await app.getByRole('button', { name: 'Leggi ad alta voce' }).click();
  await app.getByRole('button', { name: 'Leggi da qui' }).click();
  await expect(page(app).locator('mark.qui').first()).toBeVisible();
  await expect.poll(() => app.evaluate(() => window.said.join(' ')), { timeout: 20_000 }).toContain('La casa di Geppetto era una stanzina terrena');
  expect(await app.evaluate(() => window.said.indexOf('In quel punto fu bussato alla porta.'))).toBeGreaterThanOrEqual(0);
  await expect.poll(() => app.getByRole('button', { name: /Leggi da qui|Ferma/ }).textContent(), { timeout: 20_000 }).toBe('Leggi da qui');
});

test('without voices it says what to do', async ({ app, lib }) => {
  await app.addInitScript(() => Object.defineProperty(window, 'speechSynthesis', { value: { getVoices: () => [], cancel() {} } }));
  await app.reload();
  await open(app, lib, 'pinocchio.epub');
  await app.getByRole('button', { name: 'Leggi ad alta voce' }).click();
  await app.getByRole('button', { name: 'Leggi da qui' }).click();
  await expect(app.locator('#toasts')).toContainText('Nessuna voce installata');
});

test('a comic goes by its plates', async ({ app, lib }) => {
  await open(app, lib, 'fumetto.cbz');
  await expect(app.locator('[data-dove]')).toHaveText('Pagina 1 di 4');
  await app.keyboard.press('End');
  await expect(app.locator('[data-dove]')).toHaveText('Pagina 4 di 4');
  await expect.poll(() => app.locator('.foglio img').evaluate(i => i.naturalWidth)).toBeGreaterThan(0);
  await app.keyboard.press('ArrowLeft');
  await expect(app.locator('[data-dove]')).toHaveText('Pagina 3 di 4');
});

test('a panel drawn again leaves the focus on what was used', async ({ app, lib }) => {
  await app.addInitScript(() => {
    Object.defineProperty(window, 'speechSynthesis', { value: { getVoices: () => [{ name: 'Prova', lang: 'it-IT', localService: true }], cancel() {}, speak() {} } });
    window.SpeechSynthesisUtterance = class { constructor(s) { this.text = s; } };
  });
  await app.reload();
  const { f } = await open(app, lib, 'pinocchio.epub');
  const side = app.locator('.leggio aside');
  // two bookmarks, taken away one after the other from the keyboard
  for (const n of [1, 2]) { await app.getByRole('button', { name: 'Aggiungi un segnalibro' }).click(); await expect.poll(async () => (await lib.api('GET', `/digital/${f}/marks`)).segni.length).toBe(n); await next(app).click(); }
  await app.getByRole('button', { name: 'Segnalibri ed evidenziazioni' }).click();
  await expect(side.locator('[data-togli]')).toHaveCount(2);
  await side.locator('[data-togli]').first().focus();
  await app.keyboard.press('Enter');
  await expect(side.locator('[data-togli]')).toHaveCount(1);
  await expect(side.locator('[data-togli]')).toBeFocused();
  await app.keyboard.press('Enter');
  await expect(side).toContainText('Nessun segno');
  await expect(side.getByRole('button', { name: 'Chiudi' })).toBeFocused();
  // the button that starts the voice becomes the one that stops it
  await app.getByRole('button', { name: 'Leggi ad alta voce' }).click();
  await side.getByRole('button', { name: 'Leggi da qui' }).focus();
  await app.keyboard.press('Enter');
  await expect(side.getByRole('button', { name: 'Ferma' })).toBeFocused();
  await app.keyboard.press('Enter');
  await expect(side.getByRole('button', { name: 'Leggi da qui' })).toBeFocused();
  // asked for again, the search takes the focus again
  await app.getByRole('button', { name: 'Cerca nel libro' }).click();
  await side.getByRole('button', { name: 'Chiudi' }).focus();
  await app.keyboard.press('ControlOrMeta+f');
  await expect(side.getByRole('searchbox')).toBeFocused();
});
