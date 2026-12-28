// The small window of the icon beside the clock: one field that says whether something is here and adds it if it is not,
// the timer started from there, and the section of the settings where the icon is turned on.
const { test, expect } = require('./lib.js');
test.use({ actionTimeout: 5000 });
test.describe.configure({ mode: 'serial' });

const field = page => page.locator('main [name=q]'), out = page => page.locator('#rapida-esito'), cards = page => out(page).locator('.trovato');
const ids = {};
async function seed(lib) {
  if ((await lib.api('GET', '/books?per=1')).total) return;
  const shelf = (await lib.api('POST', '/shelves', { stanza: 'Studio', scaffale: 'Alta', mensola: '2' })).id;
  ids.rosa = (await lib.api('POST', '/books', { titolo: 'Il nome della rosa', isbn13: '9788845292613', autori: [{ nome: 'Umberto Eco' }], editori: ['Bompiani'], anno_pubblicazione: 1980, posizione_id: shelf })).id;
  await lib.api('POST', '/books', { titolo: 'Il nome della rosa', autori: [{ nome: 'Umberto Eco' }], editori: ['Fabbri'], anno_pubblicazione: 1986 });
  await lib.api('POST', '/books', { titolo: 'Lessico famigliare', autori: [{ nome: 'Natalia Ginzburg' }], is_desiderata: 1 });
  ids.citta = (await lib.api('POST', '/books', { titolo: 'Le città invisibili', autori: [{ nome: 'Italo Calvino' }], stato_lettura: 'in_lettura' })).id;
  await lib.api('POST', '/loans', { libro_id: ids.rosa, persona: 'Marta', data_prestito: '2025-01-01', data_scadenza: '2025-02-01' });
}
/** The window, as far as the icon goes: it keeps what it was asked, and answers what the test says. */
const window_ = (app, label, platform = 'MacIntel') => app.addInitScript(([label, platform]) => {
  // the words are of the system the page finds: the same wherever the tests run
  Object.defineProperty(navigator, 'platform', { get: () => platform });
  window.asked = []; window.desk = { system: 'macos', icon: false, sight: true, login: false, why: '' };
  window.__TAURI_INTERNALS__ = { metadata: { currentWindow: { label } } };
  window.__TAURI__ = { core: { convertFileSrc: x => x, Channel: class {}, invoke: async (cmd, a) => {
    if (cmd === 'api') { const r = await fetch(a.path, { method: a.method, body: a.body == null ? undefined : JSON.stringify(a.body) }); return { status: r.status, body: await r.json() }; }
    window.asked.push([cmd, a ?? null]);
    if (cmd === 'desk_login') { if (window.desk.refuse) throw { error: 'Operazione non riuscita.', data: { detail: 'no' } }; window.desk.login = a.on; }
    return cmd.startsWith('desk') ? { ...window.desk } : null;
  } } };
}, [label, platform]);
const asked = app => app.evaluate(() => window.asked);

test('the page stands alone, with one field ready, and says what is here: which edition, where, and who has it', async ({ app, lib }) => {
  await seed(lib);
  await app.open('/rapida');
  await expect(app.locator('main h1')).toHaveText('Aggiungi o cerca');
  for (const gone of ['#side', '#area']) await expect(app.locator(gone)).toBeHidden();
  await expect(field(app)).toBeFocused();
  // words are answered while they are written
  await field(app).fill('nome della rosa');
  await expect(cards(app)).toHaveCount(2);
  const mine = cards(app).filter({ hasText: 'Bompiani' });
  await expect(mine).toContainText('Ce l’hai');
  await expect(mine).toContainText('Umberto Eco');
  await expect(mine).toContainText('Bompiani · 1980 · 9788845292613');
  await expect(mine).toContainText('Posizione: Studio · Alta · 2');
  await expect(mine).toContainText('In prestito a Marta, fino al 1 feb 2025');
  const other = cards(app).filter({ hasText: 'Fabbri' });
  await expect(other).toContainText('Fabbri · 1986');
  await expect(other).toContainText('Senza posizione');
  await expect(other).not.toContainText('In prestito');
  // a code is answered when it is whole: Enter, as a reader of barcodes presses it
  await field(app).fill('978-88-452-9261-3');
  await expect(cards(app)).toHaveCount(0);
  await app.keyboard.press('Enter');
  await expect(cards(app)).toHaveCount(1);
  await expect(cards(app)).toContainText('Bompiani');
  await field(app).fill('LIB-00000' + ids.rosa);
  await expect(cards(app)).toHaveCount(1);
  await expect(cards(app).locator('h2 a')).toHaveAttribute('href', `#/libro/${ids.rosa}`);
  // what is wished for is not here yet, and is said so
  await field(app).fill('lessico');
  await expect(cards(app)).toContainText('È nei tuoi desideri');
  await expect(cards(app)).not.toContainText('Posizione');
  // Esc empties the field, where the page is not a window to close
  await app.keyboard.press('Escape');
  await expect(field(app)).toHaveValue('');
  await expect(cards(app)).toHaveCount(0);
});

test('a code that is not here is asked to the catalogues, and added or put among the wishes from there', async ({ app, lib }) => {
  await seed(lib);
  await app.open('/rapida');
  await field(app).fill('9788807900389');
  await app.keyboard.press('Enter');
  await expect(out(app).locator('.manca')).toContainText('Non ce l’hai');
  await expect(out(app).locator('.manca')).toContainText('Nessun titolo della biblioteca ha questo codice.');
  await expect(cards(app)).toContainText('Il fu Mattia Pascal');
  await expect(cards(app)).toContainText('Luigi Pirandello');
  await expect(cards(app)).toContainText('Feltrinelli · 2019');
  await app.getByRole('button', { name: 'Aggiungi', exact: true }).click();
  await app.toast('Aggiunto: Il fu Mattia Pascal');
  // it is here now, and the field is ready for the next one
  await expect(cards(app)).toContainText('Ce l’hai');
  await expect(field(app)).toHaveValue('');
  await expect(field(app)).toBeFocused();
  expect((await lib.api('GET', '/books?q=9788807900389')).items.map(b => [b.titolo, b.is_desiderata])).toEqual([['Il fu Mattia Pascal', 0]]);
  // the same code again: there is nothing to ask anybody
  await field(app).fill('9788807900389');
  await app.keyboard.press('Enter');
  await expect(cards(app)).toContainText('Ce l’hai');
  await expect(out(app).locator('.manca')).toHaveCount(0);
  // another one, for later
  await field(app).fill('9788806219352');
  await app.keyboard.press('Enter');
  await app.getByRole('button', { name: 'Ai desideri' }).click();
  await app.toast('Aggiunto ai desideri: Se questo è un uomo');
  await expect(cards(app)).toContainText('È nei tuoi desideri');
  expect((await lib.api('GET', '/books?q=9788806219352&desiderata=1')).total).toBe(1);
  // a code no catalogue knows is written by hand, starting from the code
  await field(app).fill('9780306406157');
  await app.keyboard.press('Enter');
  await expect(out(app).locator('.avviso')).toContainText('Nessun catalogo conosce questo ISBN.');
  await out(app).getByRole('button', { name: 'Inserisci a mano' }).click();
  await expect(app.getByLabel('ISBN-13', { exact: true })).toHaveValue('9780306406157');
  await expect(app.locator('#side')).toBeVisible();
});

test('words that are not here: the catalogues are asked only by who wants to', async ({ app, lib }) => {
  await seed(lib);
  const outside = [];
  app.on('request', r => { if (new URL(r.url()).pathname.startsWith('/api/lookup')) outside.push(r.url()); });
  await app.open('/rapida');
  await field(app).fill('camus peste');
  await expect(out(app).locator('.manca')).toContainText('Nessun titolo della biblioteca contiene queste parole.');
  // nothing leaves the computer for some words typed
  await expect(out(app).getByRole('button', { name: 'Cerca nei cataloghi' })).toHaveCount(0);
  await app.keyboard.press('Enter');
  await expect(out(app).getByRole('button', { name: 'Cerca nei cataloghi' })).toBeVisible();
  expect(outside).toEqual([]);
  await out(app).getByRole('button', { name: 'Cerca nei cataloghi' }).click();
  const found = out(app).locator('.righe li');
  await expect(found.first()).toContainText('La peste');
  await expect(found.first()).toContainText('Albert Camus · Gallimard · 2010');
  expect(await found.count()).toBeLessThanOrEqual(8);
  expect(outside.length).toBe(1);
});

test('the timer of what one is reading starts from here, and its bar says the rest', async ({ app, lib }) => {
  await seed(lib);
  await app.open('/rapida');
  const reading = app.locator('#rapida-lettura');
  await expect(reading.getByRole('heading', { name: 'In lettura' })).toBeVisible();
  await expect(reading.locator('li')).toHaveCount(1);
  await reading.getByRole('button', { name: 'Avvia il cronometro: Le città invisibili' }).click();
  await expect(app.locator('#crono')).toContainText('Le città invisibili');
  await expect(app.locator('#crono [role=timer]')).toBeVisible();
  // while it goes there is nothing else to start
  await expect(reading.locator('li')).toHaveCount(0);
  expect((await lib.api('GET', '/timer')).cronometro.libro.id).toBe(ids.citta);
  await expect(field(app)).toBeFocused();
  await lib.api('POST', '/timer', { azione: 'butta' });
});

test('in the small window Esc closes it, and what it points to opens in the large one', async ({ app, lib }) => {
  await seed(lib);
  await window_(app, 'rapida');
  await app.open('/rapida');
  await field(app).fill('nome della rosa');
  await cards(app).filter({ hasText: 'Bompiani' }).locator('h2 a').click();
  // the small window stays on its page
  await expect(app.locator('main h1')).toHaveText('Aggiungi o cerca');
  expect(await asked(app)).toContainEqual(['show_main', { page: `/libro/${ids.rosa}` }]);
  await app.keyboard.press('Escape');
  expect(await asked(app)).toContainEqual(['quick_close', null]);
  await expect(field(app)).toHaveValue('nome della rosa');
});

test('the settings turn the icon on, and only then the rest: staying open, opening at login', async ({ app, lib }) => {
  await window_(app, 'main');
  await app.open('/impostazioni?s=icona');
  const here = app.locator('#icona'), chip = here.locator('> h2 .stato');
  const show = here.getByLabel('Mostra l’icona di Pinakes Desktop'), stay = here.getByLabel('Lascia Pinakes Desktop aperto quando chiudi la finestra'), login = here.getByLabel('Apri Pinakes Desktop all’accesso al computer');
  await expect(here.locator('> h2')).toContainText('Barra dei menu');
  await expect(here).toContainText('L’icona sta nella barra dei menu, in alto, accanto all’orologio.');
  await expect(show).not.toBeChecked();
  for (const x of [stay, login]) await expect(x).toBeDisabled();
  await expect(chip).toBeHidden();
  // the icon: the choice is kept, and the window is told at once
  await app.evaluate(() => { window.desk.icon = true; });
  await show.check();
  await expect(chip).toHaveText('Attiva');
  for (const x of [stay, login]) await expect(x).toBeEnabled();
  expect((await lib.api('GET', '/settings')).icona_barra).toBe('1');
  expect((await asked(app)).filter(x => x[0] === 'desk').length).toBeGreaterThan(1);
  await stay.check();
  await expect.poll(async () => (await lib.api('GET', '/settings')).resta_aperto).toBe('1');
  // opening at login is the system's: asked to the window, and shown as the system says it is
  await login.check();
  await expect(login).toBeChecked();
  expect(await asked(app)).toContainEqual(['desk_login', { on: true }]);
  await app.evaluate(() => { window.desk.refuse = true; });
  // a change the system refuses puts the switch back, and says why beside it
  await login.click();
  await expect(here.locator('label:has([name=accesso]) .accanto')).toContainText('Operazione non riuscita.');
  await expect(login).toBeChecked();
  await app.evaluate(() => { window.desk.refuse = false; });
  // a system that does not draw it says so, and nothing depends on an icon that is not there
  await app.evaluate(() => { Object.assign(window.desk, { icon: false, why: 'libreria' }); });
  await show.uncheck(); await show.check();
  await expect(here.locator('#icona-esito')).toContainText('libayatana-appindicator3');
  for (const x of [stay, login]) await expect(x).toBeDisabled();
  await expect(chip).toBeHidden();
  await app.evaluate(() => { Object.assign(window.desk, { icon: true, sight: false, why: '' }); });
  await show.uncheck(); await show.check();
  await expect(here.locator('#icona-esito')).toHaveText('Questo desktop non mostra icone di questo tipo: chiudendo la finestra il programma si chiude, come sempre.');
  await lib.api('PUT', '/settings', { icona_barra: '', resta_aperto: '' });
  // the notices point here
  await app.locator('#avvisi > h2 button').click();
  await app.locator('#avvisi').getByRole('link', { name: 'Per riceverle anche a finestra chiusa, lascialo aperto dietro la sua icona.' }).click();
  await expect(app).toHaveURL(/#\/impostazioni\?s=icona$/);
  await expect(show).toBeVisible();
});

test('outside the installed program the icon cannot be there, and the page says so', async ({ app }) => {
  await app.open('/impostazioni?s=icona');
  const here = app.locator('#icona');
  await expect(here).toContainText('L’icona richiede l’applicazione installata.');
  for (const l of ['Mostra l’icona di Pinakes Desktop', 'Lascia Pinakes Desktop aperto quando chiudi la finestra', 'Apri Pinakes Desktop all’accesso al computer']) await expect(here.getByLabel(l)).toBeDisabled();
});
