// One field to go anywhere, the last things done taken back with one key, and the keys there are, listed from the table that answers them.
const { AxeBuilder } = require('@axe-core/playwright');
const { test, expect } = require('./lib.js');
test.use({ actionTimeout: 5000 });
test.describe.configure({ mode: 'serial' });

const pal = page => page.locator('#tavolozza'), field = page => pal(page).getByRole('combobox'), options = page => pal(page).getByRole('option');
const group = (page, name) => pal(page).getByRole('group', { name, exact: true });
const first = page => pal(page).locator('[role=option][aria-selected=true]');
// a box just closed is still there for a moment, and the keys are its own
const call = async page => { await expect(page.locator('dialog[open]')).toHaveCount(0); await page.keyboard.press('ControlOrMeta+k'); await expect(field(page)).toBeFocused(); };
const ask = async (page, words) => { await field(page).fill(words); await expect(pal(page).locator('#tv-lista')).toHaveAttribute('aria-busy', 'false'); };
const lastOnes = page => page.locator('#operazioni');
const ids = {};
/** A small library, made once for the file: a worker that starts again after a failure makes it again. */
async function seed(lib) {
  if ((await lib.api('GET', '/books?per=1')).total) return;
  ids.shelf = (await lib.api('POST', '/shelves', { stanza: 'Studio', scaffale: 'Alta', mensola: '2' })).id;
  ids.other = (await lib.api('POST', '/shelves', { stanza: 'Soggiorno', scaffale: 'Bassa', mensola: '1' })).id;
  const book = async (titolo, autore, more = {}) => (await lib.api('POST', '/books', { titolo, autori: [{ nome: autore }], editori: ['Einaudi'], posizione_id: ids.shelf, ...more })).id;
  ids.barone = await book('Il barone rampante', 'Italo Calvino', { collana: 'I nostri antenati', numero_serie: '2', anno_pubblicazione: 1957 });
  ids.citta = await book('Le città invisibili', 'Italo Calvino', { anno_pubblicazione: 1972 });
  ids.lessico = await book('Lessico famigliare', 'Natalia Ginzburg');
  for (const t of ['Il nome della rosa', 'Il deserto dei Tartari', 'Il Gattopardo', 'Il giorno della civetta', 'Il giardino dei Finzi-Contini']) await book(t, 'Autore di ' + t);
  ids.group = (await lib.api('POST', '/collections', { nome: 'Per le vacanze' })).id;
  await lib.api('POST', `/collections/${ids.group}/books`, { ids: [ids.citta] });
  ids.person = (await lib.api('POST', '/people', { nome: 'Ada Lovelace' })).id;
  ids.tag = (await lib.api('POST', '/tags', { nome: 'Regali', colore: 'giallo' })).id;
}
test.beforeEach(async ({ lib }) => { await seed(lib); await lib.api('PUT', '/settings', { lingua: 'it', tema: '', barra: '' }); Object.assign(ids, Object.fromEntries((await lib.api('GET', '/books?per=50')).items.map(b => [b.titolo, b.id]))); });

test('the palette opens from anywhere, also from a field, and gives the keyboard back', async ({ app: page }) => {
  await page.open('/libri');
  const search = page.locator('main .cerca input').first();
  await search.focus();
  await call(page);
  // a combobox with its list, and the first thing of the list already chosen
  await expect(field(page)).toHaveAttribute('aria-expanded', 'true');
  await expect(field(page)).toHaveAttribute('aria-controls', 'tv-lista');
  await expect(pal(page).getByRole('listbox')).toBeVisible();
  expect(await field(page).getAttribute('aria-activedescendant')).toBe(await first(page).getAttribute('id'));
  // the keyboard stays inside
  await page.keyboard.press('Tab');
  await expect(pal(page).getByRole('button', { name: 'Chiudi' })).toBeFocused();
  await page.keyboard.press('Tab');
  await expect(field(page)).toBeFocused();
  await page.keyboard.press('Shift+Tab');
  await expect(pal(page).getByRole('button', { name: 'Chiudi' })).toBeFocused();
  await page.keyboard.press('Escape');
  await expect(pal(page)).toHaveCount(0);
  await expect(search).toBeFocused();
  // the button of the menu says the key, and the key that opens also closes
  await expect(page.locator('#vai')).toContainText('Cerca o vai a…');
  await expect(page.locator('#vai kbd')).toHaveText(/^(⌘|Ctrl\+)K$/);
  await page.locator('#vai').click();
  await expect(field(page)).toBeFocused();
  await page.keyboard.press('ControlOrMeta+k');
  await expect(pal(page)).toHaveCount(0);
  await expect(page.locator('#vai')).toBeFocused();
  // a dialog in front keeps the keys for itself
  await page.locator('main h1').click();
  await page.keyboard.press('?');
  await expect(page.locator('#tasti')).toBeVisible();
  await page.keyboard.press('ControlOrMeta+k');
  await expect(pal(page)).toHaveCount(0);
  await expect(page.locator('#tasti')).toBeVisible();
  await page.keyboard.press('Escape');
  // on a narrow window the button is in the bar, and a press outside closes the palette
  await page.setViewportSize({ width: 390, height: 800 });
  await page.locator('#vai').click();
  await expect(field(page)).toBeFocused();
  const box = await pal(page).boundingBox();
  expect(box.x).toBeGreaterThanOrEqual(0); expect(box.x + box.width).toBeLessThanOrEqual(390);
  await page.mouse.click(195, 780);
  await expect(pal(page)).toHaveCount(0);
});

test('pages are found without accents or capitals, with the words in any order and a letter wrong', async ({ app: page }) => {
  await page.open('/');
  await call(page);
  // with nothing written: what can be done, then every page; nothing is asked of the library
  await expect(group(page, 'Azioni')).toBeVisible();
  for (const n of ['Panoramica', 'Collezione', 'Aggiungi', 'Desideri', 'Raccolte', 'Collane', 'Prestiti', 'Archivi', 'Emeroteca', 'Autori', 'Editori', 'Generi', 'Scaffali', 'Da sistemare', 'Statistiche', 'Importa ed esporta', 'Impostazioni', 'Cestino', 'Tipi e campi', 'Calendario dei prestiti', 'Prossime letture'])
    await expect(group(page, 'Pagine').getByRole('option', { name: n }).first(), n).toBeAttached();
  await expect(pal(page).getByRole('status')).toHaveText(/^Risultati: \d+$/);
  await ask(page, 'impostazoni');
  await expect(first(page)).toContainText('Impostazioni');
  await ask(page, 'ATTIVITA');
  await expect(first(page)).toContainText('Attività');
  for (const words of ['calendario prestiti', 'prest calend']) { await ask(page, words); await expect(first(page), words).toContainText('Calendario dei prestiti'); }
  // by another word for it, and by the page it stands under
  await ask(page, 'backup');
  await expect(group(page, 'Pagine').getByRole('option', { name: 'Importa ed esporta' })).toBeVisible();
  await expect(group(page, 'Azioni').getByRole('option', { name: 'Fai una copia adesso' })).toBeVisible();
  await ask(page, 'cestino');
  await expect(first(page)).toHaveText(/^Cestino\s*Impostazioni$/);
  // the little words that are in every title are not what is looked for: an article alone finds no page and nothing to do
  await ask(page, 'vai a consulta');
  await expect(first(page)).toHaveText('Vai a Consulta');
  await ask(page, 'il');
  await expect(group(page, 'Azioni')).toHaveCount(0);
  await expect(group(page, 'Pagine')).toHaveCount(0);
  await expect(group(page, 'Titoli').getByRole('option').first()).toBeVisible();
  // the arrows, and the ends of the list
  await ask(page, 'st');
  const n = await options(page).count();
  expect(n).toBeGreaterThan(2);
  await expect(pal(page).getByRole('status')).toHaveText(`Risultati: ${n}`);
  const on = () => field(page).getAttribute('aria-activedescendant');
  expect(await on()).toBe('tv-o0');
  await page.keyboard.press('ArrowDown'); expect(await on()).toBe('tv-o1');
  await page.keyboard.press('End'); expect(await on()).toBe(`tv-o${n - 1}`);
  await page.keyboard.press('ArrowDown'); expect(await on()).toBe('tv-o0');
  await page.keyboard.press('ArrowUp'); expect(await on()).toBe(`tv-o${n - 1}`);
  await page.keyboard.press('Home'); expect(await on()).toBe('tv-o0');
  await expect(options(page).nth(0)).toHaveAttribute('aria-selected', 'true');
  await expect(pal(page).locator('[aria-selected=true]')).toHaveCount(1);
  // nothing answers: it is said, and the list is no longer announced as open
  await ask(page, 'zzqqxx');
  await expect(pal(page).getByText('Nessun risultato', { exact: true }).first()).toBeVisible();
  await expect(field(page)).toHaveAttribute('aria-expanded', 'false');
  await expect(pal(page).getByRole('status')).toHaveText('Nessun risultato');
  // Enter goes there, and the keyboard is on the page
  await ask(page, 'statist');
  await page.keyboard.press('Enter');
  await expect(pal(page)).toHaveCount(0);
  await expect(page.locator('main h1')).toHaveText('Statistiche');
  await expect(page).toHaveURL(/#\/statistiche$/);
  // the first field of a page has the keyboard, as when one comes from the menu: the palette that closes does not take it
  await call(page);
  await ask(page, 'inserisci a mano');
  await page.keyboard.press('Enter');
  await expect(page).toHaveURL(/#\/nuovo$/);
  await expect(page.locator('main [data-primo]')).toBeFocused();
  await page.waitForTimeout(200);
  await expect(page.locator('main [data-primo]')).toBeFocused();
});

test('every page that opens without a number has a name in the palette', async ({ app: page }) => {
  await page.open('/');
  // a page added to the routes is listed by itself, under its address: its name goes in PAGES of ui/js/palette.js
  expect(await page.evaluate(async () => (await import('./js/palette.js')).unnamed()), 'pages of the routes without a name in ui/js/palette.js').toEqual([]);
  await call(page);
  expect(await group(page, 'Pagine').getByRole('option').count()).toBeGreaterThan(45);
  // one line each: a list in Consulta and its twin in Gestisci are the same thing seen from two places
  const names = await group(page, 'Pagine').getByRole('option').evaluateAll(l => l.map(o => o.textContent));
  expect(names.filter((n, i) => names.indexOf(n) !== i)).toEqual([]);
});

test('things are done from the palette: a code, the theme, a copy, the other area, the keys', async ({ app: page, lib }) => {
  await page.open('/');
  await call(page);
  await ask(page, '978-88-06-21935-2');
  await expect(first(page)).toHaveText('Aggiungi con il codice 9788806219352');
  await page.keyboard.press('Enter');
  await expect(page).toHaveURL(/#\/aggiungi$/);
  await expect(page.locator('main form.barra input[name=q]')).toHaveValue('9788806219352');
  await expect(page.locator('#ris')).not.toBeEmpty();
  await call(page);
  await ask(page, 'tema scuro');
  await expect(first(page)).toHaveText('Tema: Scuro');
  await page.keyboard.press('Enter');
  await expect(page.locator('html')).toHaveAttribute('data-tema', 'scuro');
  expect((await lib.api('GET', '/settings')).tema).toBe('scuro');
  await call(page);
  await ask(page, 'chiaro');
  await page.keyboard.press('Enter');
  await expect(page.locator('html')).toHaveAttribute('data-tema', 'chiaro');
  await lib.api('PUT', '/settings', { tema: '' });
  await call(page);
  await ask(page, 'copia adesso');
  await expect(first(page)).toContainText('Fai una copia adesso');
  expect((await page.save_(() => page.keyboard.press('Enter'))).length).toBeGreaterThan(1000);
  await page.toast('Copia salvata.');
  expect((await lib.api('GET', '/settings')).ultimo_backup).toMatch(/^\d{4}-\d\d-\d\d$/);
  await call(page);
  await ask(page, 'scorciatoie');
  await expect(first(page)).toContainText('Tasti rapidi');
  await page.keyboard.press('Enter');
  await expect(page.locator('#tasti')).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(page.locator('#tasti')).toHaveCount(0);
  // a kind of item, by its name
  await call(page);
  await ask(page, 'disco');
  await expect(first(page)).toHaveText('Aggiungi un disco');
  await page.keyboard.press('Enter');
  await expect(page).toHaveURL(/#\/aggiungi\?tipo=disco$/);
  // the other area: there, only what is looked at
  await call(page);
  await ask(page, 'consulta');
  await expect(first(page)).toHaveText('Vai a Consulta');
  await page.keyboard.press('Enter');
  await expect(page).toHaveURL(/#\/catalogo/);
  await expect(page.locator('#aree a[aria-current]')).toHaveText('Consulta');
  // the header of Consulta has asked what the library holds: the palette offers the same parts
  await expect(page.locator('a[href="#/catalogo/autori"]').first()).toBeVisible();
  await call(page);
  // also of what was chosen a moment ago in Gestisci: the theme, the copy and the disc are not offered here
  await expect(pal(page).getByRole('group').filter({ hasNot: page.locator('.capo', { hasText: 'Pagine' }) }).locator('[role=option] > span')).toHaveText(['Vai a Gestisci', 'Tasti rapidi']);
  const names = await group(page, 'Pagine').getByRole('option').evaluateAll(l => l.map(o => o.firstElementChild.nextElementSibling.textContent));
  expect(names).toContain('Catalogo'); expect(names).toContain('Autori'); expect(names).toContain('Prossime letture');
  for (const n of ['Impostazioni', 'Collezione', 'Aggiungi', 'Prestiti', 'Cestino', 'Da sistemare']) expect(names, n).not.toContain(n);
  await ask(page, 'impostazioni');
  await expect(pal(page).getByText('Nessun risultato', { exact: true }).first()).toBeVisible();
  await ask(page, 'gestisci');
  await page.keyboard.press('Enter');
  await expect(page.locator('#aree a[aria-current]')).toHaveText('Gestisci');
});

test('what the library holds is found while writing, a few of each kind, each with the way to all', async ({ app: page }) => {
  await page.open('/');
  const asked = [];
  page.on('request', r => /\/api\/(books|authors|publishers|series|collections|shelves|people|tags)\b/.test(r.url()) && asked.push(new URL(r.url()).pathname.slice(5) + new URL(r.url()).search));
  await call(page);
  const size = await pal(page).boundingBox();
  // one letter is not a question
  await field(page).pressSequentially('c');
  await page.waitForTimeout(400);
  expect(asked.filter(a => !a.startsWith('books?'))).toEqual([]);
  // written quickly, it is asked once
  asked.length = 0;
  await field(page).pressSequentially('alvino', { delay: 20 });
  await expect(group(page, 'Titoli').getByRole('option')).toHaveText(['Le città invisibiliItalo Calvino · 1972', 'Il barone rampanteItalo Calvino · 1957']);
  expect(asked.filter(a => a.startsWith('books?q='))).toEqual(['books?q=calvino&desiderata=0&per=4']);
  // the palette has not moved nor grown while the answer came
  expect(await pal(page).boundingBox()).toEqual(size);
  // the number beside a name is what its page shows
  const author = group(page, 'Autori').getByRole('option');
  await expect(author).toHaveText(/^Italo Calvino\s*2 titoli$/);
  await author.click();
  await expect(page).toHaveURL(/#\/libri\?autore=\d+$/);
  await expect(page.locator('main .volume, main tbody tr')).toHaveCount(2);
  // each kind: where its entry leads
  for (const [words, name, text, to] of [['antenati', 'Collane', 'I nostri antenati', /#\/serie\/\d+$/], ['vacanze', 'Raccolte', 'Per le vacanze', new RegExp(`#/raccolta/${ids.group}$`)], ['bassa', 'Scaffali', 'Soggiorno · Bassa', /#\/scaffali\/\d+$/], ['lovelace', 'Persone', 'Ada Lovelace', /#\/persone\/\d+$/], ['regali', 'Tag', 'Regali', /#\/libri\?tag=\d+$/], ['einaudi', 'Editori', 'Einaudi', /#\/libri\?editore=\d+$/]]) {
    await call(page);
    await ask(page, words);
    await expect(group(page, name).getByRole('option').first(), name).toContainText(text);
    await group(page, name).getByRole('option').first().click();
    await expect(page, name).toHaveURL(to);
  }
  // a place is a room, what stands in it and each of its shelves: each by its whole name
  await call(page);
  await ask(page, 'soggiorno');
  await expect(group(page, 'Scaffali').getByRole('option')).toHaveText(['Soggiorno', 'Soggiorno · Bassa', 'Soggiorno · Bassa · 1']);
  // more than fit: the way to all of them is the list with the same words
  await ask(page, 'il');
  await expect(group(page, 'Titoli').getByRole('option')).toHaveCount(5);
  await group(page, 'Titoli').getByRole('option', { name: 'Vedi tutti' }).click();
  await expect(page).toHaveURL(/#\/libri\?q=il$/);
  await expect(page.locator('main .cerca input').first()).toHaveValue('il');
  // an answer that comes late, for words that are no longer there, changes nothing
  await page.route('**/api/books?q=lessi&*', async r => { await new Promise(ok => setTimeout(ok, 900)); await r.fallback(); });
  await call(page);
  await field(page).pressSequentially('lessi');
  await page.waitForTimeout(350);
  await ask(page, 'barone');
  await expect(group(page, 'Titoli').getByRole('option')).toHaveText([/^Il barone rampante/]);
  await page.waitForTimeout(1100);
  await expect(group(page, 'Titoli').getByRole('option')).toHaveText([/^Il barone rampante/]);
  // Enter pressed before the answer waits for it, and opens what was asked for
  await field(page).fill('');
  await field(page).pressSequentially('lessico famigliare', { delay: 5 });
  await page.keyboard.press('Enter');
  await expect(page).toHaveURL(new RegExp(`#/libro/${ids['Lessico famigliare']}$`));
  await page.unroute('**/api/books?q=lessi&*');
});

test('what was chosen lately comes first while nothing is written', async ({ app: page }) => {
  await page.open('/');
  await call(page); await ask(page, 'cestino'); await page.keyboard.press('Enter');
  await expect(page.locator('main h1')).toHaveText('Cestino');
  await call(page); await ask(page, 'gattopardo'); await page.keyboard.press('Enter');
  await expect(page).toHaveURL(/#\/libro\/\d+$/);
  await call(page); await ask(page, 'ultime operazioni'); await page.keyboard.press('Enter');
  await expect(lastOnes(page)).toBeVisible();
  await page.keyboard.press('Escape');
  await call(page);
  await expect(pal(page).getByRole('group').first()).toHaveAccessibleName('Recenti');
  await expect(group(page, 'Recenti').getByRole('option')).toHaveText([/^Ultime operazioni/, /^Il Gattopardo/, /^Cestino/]);
  await expect(first(page)).toContainText('Ultime operazioni');
  // once, not also where it would have been
  await expect(pal(page).getByRole('option', { name: /^Cestino/ })).toHaveCount(1);
  await group(page, 'Recenti').getByRole('option', { name: /Gattopardo/ }).click();
  await expect(page.locator('main h1')).toHaveText('Il Gattopardo');
});

// Who has come in from the home network, as the settings say it: the pages and the things to do are the ones of that role.
const as = (page, rete, persona = 'Ada') => page.route('**/api/settings', async r => { if (r.request().method() !== 'GET') return r.fallback(); const a = await r.fetch(); await r.fulfill({ response: a, json: { ...await a.json(), rete, persona } }); });
test('on the home network the palette lists only what the role may do', async ({ app: page }) => {
  const asked = [];
  page.on('request', r => /\/api\/(shelves|people|tags)\b/.test(r.url()) && asked.push(r.url()));
  await as(page, 'guarda');
  await page.open('/catalogo');
  await call(page);
  await expect(group(page, 'Azioni').getByRole('option')).toHaveText([/^Tasti rapidi/]);
  const seen = () => group(page, 'Pagine').getByRole('option').evaluateAll(l => l.map(o => o.firstElementChild.nextElementSibling.textContent));
  let names = await seen();
  for (const n of ['Catalogo', 'Desideri', 'In tasca', 'Prossime letture']) expect(names, n).toContain(n);
  for (const n of ['Impostazioni', 'Collezione', 'Prestiti', 'Persone', 'Importa ed esporta', 'Cestino']) expect(names, n).not.toContain(n);
  await ask(page, 'calvino');
  await expect(group(page, 'Titoli').getByRole('option')).toHaveText([/^Le città invisibili/, /^Il barone rampante/]);
  await expect(group(page, 'Autori').getByRole('option')).toHaveText(/Italo Calvino\s*2 titoli/);
  await ask(page, 'lovelace');
  await expect(pal(page).getByText('Nessun risultato', { exact: true }).first()).toBeVisible();
  expect(asked).toEqual([]);
  await page.keyboard.press('Escape');
  // nothing to take back for who changes nothing
  await page.keyboard.press('ControlOrMeta+z');
  await page.unroute('**/api/settings');
  // who lends has the loans and the people, and nothing else of Gestisci
  await as(page, 'presta');
  await page.open('/prestiti');
  await call(page);
  names = await seen();
  for (const n of ['Prestiti', 'Persone', 'Presta e riprendi', 'Catalogo', 'Prenotazioni']) expect(names, n).toContain(n);
  for (const n of ['Impostazioni', 'Collezione', 'Aggiungi', 'Importa ed esporta', 'Scaffali', 'Statistiche']) expect(names, n).not.toContain(n);
  await expect(group(page, 'Azioni').getByRole('option')).toHaveText(['Vai a Consulta', /^Tasti rapidi/]);
  await ask(page, 'lovelace');
  await expect(group(page, 'Persone').getByRole('option')).toContainText('Ada Lovelace');
  await page.keyboard.press('Escape');
  await page.unroute('**/api/settings');
  // who manages from another device has no files, keys or copies: they stay with the computer
  await as(page, 'gestisce');
  await page.open('/libri');
  await call(page);
  names = await seen();
  for (const n of ['Collezione', 'Aggiungi', 'Scaffali', 'Statistiche', 'Prestiti']) expect(names, n).toContain(n);
  for (const n of ['Impostazioni', 'Importa ed esporta', 'Cestino', 'Estensioni', 'Lettori e dispositivi', 'Cartelle seguite']) expect(names, n).not.toContain(n);
  const does = await group(page, 'Azioni').getByRole('option').evaluateAll(l => l.map(o => o.textContent));
  expect(does.join('|')).not.toMatch(/Tema|Fai una copia/);
  await page.keyboard.press('Escape');
  await page.unroute('**/api/settings');
});

test('the palette, the last operations and the keys read well: both themes, a narrow window, from right to left', async ({ app: page, lib }) => {
  await page.open('/');
  const sound = async (what, where) => expect((await new AxeBuilder({ page }).include(where).analyze()).violations.map(v => `${v.id}: ${v.nodes.map(n => n.target).join(' ')}`), what).toEqual([]);
  for (const tema of ['chiaro', 'scuro']) {
    await page.evaluate(t => document.documentElement.dataset.tema = t, tema);
    await call(page);
    await sound(`empty, ${tema}`, '#tavolozza');
    await ask(page, 'calvino');
    await sound(`with answers, ${tema}`, '#tavolozza');
    await ask(page, 'zzqqxx');
    await sound(`with none, ${tema}`, '#tavolozza');
    await page.keyboard.press('Escape');
    await page.keyboard.press('?');
    await sound(`keys, ${tema}`, '#tasti');
    await page.keyboard.press('Escape');
    await page.locator('#ultime').click();
    await sound(`last operations, ${tema}`, '#operazioni');
    await page.keyboard.press('Escape');
    await sound(`menu, ${tema}`, '#side');
  }
  await page.evaluate(() => document.documentElement.dataset.tema = 'chiaro');
  // nothing is cut: a long title gives way to three dots, the words beside it too
  await page.setViewportSize({ width: 390, height: 700 });
  await page.locator('#vai').click();
  await ask(page, 'giardino');
  const row = group(page, 'Titoli').getByRole('option').first();
  expect(await row.evaluate(e => e.scrollWidth <= e.clientWidth)).toBe(true);
  expect((await row.boundingBox()).height).toBeGreaterThanOrEqual(40);
  await page.keyboard.press('Escape');
  await page.setViewportSize({ width: 1280, height: 860 });
  // in Arabic the words beside a title are on the other side
  await lib.api('PUT', '/settings', { lingua: 'ar' });
  await page.open('/');
  await expect(page.locator('html')).toHaveAttribute('dir', 'rtl');
  await page.keyboard.press('ControlOrMeta+k');
  await field(page).fill('calvino');
  const title = pal(page).locator('[role=option] span').first(), beside = pal(page).locator('[role=option] small').first();
  await expect(beside).toBeVisible();
  expect((await beside.boundingBox()).x).toBeLessThan((await title.boundingBox()).x);
  await sound('Arabic', '#tavolozza');
  await page.keyboard.press('Escape');
  await lib.api('PUT', '/settings', { lingua: 'it' });
});

// ---- undo

const undoKey = page => page.keyboard.press('ControlOrMeta+z');
test('the key of undo takes back the last thing done, the one before it, and says what', async ({ app: page, lib }) => {
  const id = ids['Il nome della rosa'], at = async () => { const b = await lib.api('GET', `/books/${id}`); return [b.posizione_id, b.rating ?? null, b.preferito]; };
  await lib.api('PUT', `/books/${id}`, { posizione_id: ids.shelf ?? (await lib.api('GET', '/shelves')).items[0].id, rating: null, preferito: 0 });
  const [from] = await at(), to = (await lib.api('GET', '/shelves')).items.find(s => s.id !== from).id;
  await page.open(`/libro/${id}`);
  await page.locator('#posto select').selectOption(String(to));
  await page.toast('Spostato: Il nome della rosa');
  await expect(page.locator('#toasts').getByRole('button', { name: 'Annulla' })).toBeVisible();
  expect(await at()).toEqual([to, null, 0]);
  await page.getByRole('group', { name: 'Valutazione' }).getByRole('button', { name: '4 su 5' }).click();
  await page.toast('Voto cambiato: Il nome della rosa');
  await page.locator('#altro').click();
  await page.locator('#pref').click();
  await page.toast('Aggiunto ai preferiti: Il nome della rosa');
  expect(await at()).toEqual([to, 4, 1]);
  // the panel has them all, the latest first, each with its time
  await page.locator('#ultime').click();
  await expect(lastOnes(page).locator('li b')).toHaveText(['Aggiunto ai preferiti: Il nome della rosa', 'Voto cambiato: Il nome della rosa', 'Spostato: Il nome della rosa']);
  await expect(lastOnes(page).locator('li time').first()).toHaveText(/\d{1,2}[:.]\d\d/);
  await page.keyboard.press('Escape');
  await expect(page.locator('#ultime')).toBeFocused();
  // from a button, not from a field: the key is the program's
  await undoKey(page);
  await page.toast('Annullato: Aggiunto ai preferiti: Il nome della rosa');
  await expect(page.locator('#pref')).toHaveAttribute('aria-pressed', 'false');
  expect(await at()).toEqual([to, 4, 0]);
  await page.locator('main h1').click();
  await undoKey(page);
  await page.toast('Annullato: Voto cambiato: Il nome della rosa');
  expect(await at()).toEqual([to, null, 0]);
  // what is left survives a reload of the page, and is undone from the panel
  await page.waitForLoadState('networkidle'); await page.reload();
  await expect(page.locator('main h1')).toHaveText('Il nome della rosa');
  await page.locator('#ultime').click();
  await expect(lastOnes(page).locator('li')).toHaveCount(1);
  await lastOnes(page).getByRole('button', { name: 'Annulla Spostato: Il nome della rosa' }).click();
  await expect(lastOnes(page)).toHaveCount(0);
  await page.toast('Annullato: Spostato: Il nome della rosa');
  await expect(page.locator('#posto select')).toHaveValue(String(from));
  expect(await at()).toEqual([from, null, 0]);
  // nothing more: it is said, and nothing happens
  await page.locator('main h1').click();
  await undoKey(page);
  await page.toast('Niente da annullare.');
  await page.locator('#ultime').click();
  await expect(lastOnes(page)).toContainText('Niente da annullare.');
  await lastOnes(page).getByRole('button', { name: 'Chiudi' }).click();
  await expect(lastOnes(page)).toHaveCount(0);
});

test('in a field the key of undo is the field’s own', async ({ app: page, lib }) => {
  const id = ids['Il Gattopardo'];
  await lib.api('PUT', `/books/${id}`, { preferito: 0 });
  await page.open(`/libro/${id}`);
  await page.locator('#altro').click();
  await page.locator('#pref').click();
  await page.toast('Aggiunto ai preferiti: Il Gattopardo');
  await page.open('/libri');
  const search = page.locator('main .cerca input').first();
  await search.focus();
  await page.keyboard.type('gatto');
  await expect(search).toHaveValue('gatto');
  await undoKey(page);
  // the browser takes back what was written; the library is not touched
  await expect(search).not.toHaveValue('gatto');
  await page.waitForTimeout(300);
  await expect(page.locator('#toasts')).not.toContainText('Annullato');
  expect((await lib.api('GET', `/books/${id}`)).preferito).toBe(1);
  // so it is in the field of the palette
  await call(page);
  await field(page).pressSequentially('abc');
  await undoKey(page);
  await page.waitForTimeout(200);
  expect((await lib.api('GET', `/books/${id}`)).preferito).toBe(1);
  await page.keyboard.press('Escape');
  await expect(pal(page)).toHaveCount(0);
  await expect(search).toBeFocused();
  await search.blur();
  await undoKey(page);
  await page.toast('Annullato: Aggiunto ai preferiti: Il Gattopardo');
  expect((await lib.api('GET', `/books/${id}`)).preferito).toBe(0);
});

test('what can no longer be undone says so plainly and is dropped; many titles come back from the trash together', async ({ app: page, lib }) => {
  const a = (await lib.api('POST', '/books', { titolo: 'Da buttare uno' })).id, b = (await lib.api('POST', '/books', { titolo: 'Da buttare due' })).id, c = (await lib.api('POST', '/books', { titolo: 'Da buttare tre' })).id;
  await page.open(`/libro/${c}`);
  await page.locator('#altro').click();
  await page.getByRole('button', { name: 'Elimina', exact: true }).click();
  await page.locator('dialog').getByRole('button').last().click();
  await page.toast('Libro nel cestino.');
  // emptied meanwhile: there is nothing to bring back
  await lib.api('DELETE', '/trash');
  await page.locator('main h1').click();
  await undoKey(page);
  await expect(page.locator('#toasts .male')).toContainText('Non si può più annullare: Libro nel cestino.');
  await page.locator('#ultime').click();
  await expect(lastOnes(page)).toContainText('Niente da annullare.');
  await page.keyboard.press('Escape');
  // two at once
  await page.open('/libri?q=buttare');
  await page.getByRole('checkbox', { name: /Seleziona Da buttare uno/ }).check({ force: true });
  await page.getByRole('checkbox', { name: /Seleziona Da buttare due/ }).check({ force: true });
  await page.locator('.scelti').getByRole('button', { name: 'Elimina' }).click();
  await page.getByRole('dialog').getByRole('button', { name: 'Elimina' }).click();
  await page.toast('Libri nel cestino: 2');
  expect((await lib.api('GET', '/books?q=buttare')).total).toBe(0);
  await page.locator('#toasts').getByRole('button', { name: 'Annulla' }).click();
  await page.toast('Annullato: Libri nel cestino: 2');
  await expect(page.getByRole('checkbox', { name: /Seleziona Da buttare/ })).toHaveCount(2);
  expect((await lib.api('GET', '/books?q=buttare')).total).toBe(2);
  for (const i of [a, b]) await lib.api('DELETE', `/books/${i}`);
  await lib.api('DELETE', '/trash');
});

test('in another language undoing has its own word, not the one that leaves a dialog', async ({ app: page, lib }) => {
  const id = ids['Il deserto dei Tartari'];
  await lib.api('PUT', `/books/${id}`, { preferito: 0 });
  await lib.api('PUT', '/settings', { lingua: 'en' });
  await page.open(`/libro/${id}`);
  await page.locator('#altro').click();
  await page.locator('#pref').click();
  const n = page.locator('#toasts > div', { hasText: 'Added to favourites: Il deserto dei Tartari' });
  await expect(n.getByRole('button', { name: 'Undo', exact: true })).toBeVisible();
  await expect(n.getByRole('button', { name: 'Cancel' })).toHaveCount(0);
  await expect(page.locator('#vai')).toContainText('Search or go to…');
  await call(page);
  await ask(page, 'undo');
  await expect(first(page)).toContainText('Undo: Added to favourites: Il deserto dei Tartari');
  await page.keyboard.press('Enter');
  await page.toast('Undone: Added to favourites: Il deserto dei Tartari');
  expect((await lib.api('GET', `/books/${id}`)).preferito).toBe(0);
  // a page is found by the words of the language
  await call(page);
  await ask(page, 'setings');
  await expect(first(page)).toContainText('Settings');
  await page.keyboard.press('Escape');
  // where two signs are a whole word they are looked for as one
  await lib.api('PUT', '/settings', { lingua: 'zh' });
  await page.open('/');
  await call(page);
  await ask(page, '设置');
  await expect(first(page)).toContainText('设置');
  await page.keyboard.press('Enter');
  await expect(page).toHaveURL(/#\/impostazioni$/);
  await lib.api('PUT', '/settings', { lingua: 'it' });
});

test('the last twenty things are kept, with the window and not beyond it', async ({ app: page }) => {
  await page.open('/');
  const kept = await page.evaluate(async () => {
    const { forget, operations, undoable } = await import('./js/lib.js');
    forget();
    for (let i = 1; i <= 23; i++) undoable(`Prova ${i}`, [['GET', '/stats']]);
    return [operations().map(e => e.label), JSON.parse(sessionStorage.getItem('pinakes-annulla')).length, localStorage.getItem('pinakes-annulla')];
  });
  expect(kept[0].length).toBe(20);
  expect(kept[0][0]).toBe('Prova 23'); expect(kept[0][19]).toBe('Prova 4');
  expect(kept.slice(1)).toEqual([20, null]);
  // one notice, the latest: the ones before it have left it their place
  await expect(page.locator('#toasts > div')).toHaveCount(1);
  await page.locator('#ultime').click();
  await expect(lastOnes(page).locator('li')).toHaveCount(20);
  await page.keyboard.press('Escape');
  await page.evaluate(async () => (await import('./js/lib.js')).forget());
});

test('the question mark lists the keys there are, page by page', async ({ app: page }) => {
  await page.open('/libri');
  await page.keyboard.press('?');
  const d = page.locator('#tasti');
  await expect(d.getByRole('heading', { level: 3 })).toHaveText(['Ovunque', 'Gestisci', 'Catalogo', 'Scheda', 'Lettore']);
  const keys = await d.locator('dt').evaluateAll(l => l.map(x => [...x.querySelectorAll('kbd')].map(k => k.textContent).join(' ')));
  for (const k of ['/', 'n', 'm', '?', 'Esc', '← →', 'f', 'b']) expect(keys, k).toContain(k);
  expect(keys.some(k => /^(⌘|Ctrl\+)K$/.test(k)) && keys.some(k => /^(⌘|Ctrl\+)Z$/.test(k))).toBe(true);
  await expect(d.locator('dd').first()).toHaveText('Cerca o vai a…');
  await d.getByRole('button', { name: 'Chiudi' }).click();
  await expect(d).toHaveCount(0);
  // what the table says is what the keys do
  await page.keyboard.press('n');
  await expect(page).toHaveURL(/#\/aggiungi$/);
  await page.locator('main h1').click();
  await page.keyboard.press('/');
  await expect(page.locator('main .cerca input').first()).toBeFocused();
});
