// Single copies, collections made by hand and series: put in order in one area, looked at in the other.
const { test, expect } = require('./lib.js');
test.describe.configure({ mode: 'serial' });
const add = (lib, b) => lib.api('POST', '/books', b);
let a, b, c;

test('an item with one copy stays simple; a second one has its place, its state and its loan', async ({ app, lib }) => {
  const s1 = await lib.api('POST', '/shelves', { stanza: 'Studio', scaffale: 'A', mensola: '1' }), s2 = await lib.api('POST', '/shelves', { stanza: 'Salotto', scaffale: 'B', mensola: '2' });
  a = await add(lib, { titolo: 'Il nome della rosa', autori: [{ nome: 'Umberto Eco', ruolo: 'principale' }], posizione_id: s1.id });
  await app.open(`/libro/${a.id}`);
  const box = app.locator('#copie-mie');
  await expect(box).toContainText('Ne hai una sola.');
  await box.getByRole('button', { name: 'Aggiungi una copia' }).click();
  const d = app.locator('dialog');
  await d.getByLabel('Posizione').selectOption(String(s2.id));
  await d.getByLabel('Condizioni').fill('Buone'); await d.getByLabel('Codice scritto sulla copia').fill('CASA-7');
  await d.getByRole('button', { name: 'Salva' }).click();
  await app.toast('Copia aggiunta.');
  await expect(box.locator('li')).toHaveCount(2);
  await expect(box.locator('li').nth(1)).toContainText(/CASA-7 · Salotto · B · 2 · Buone/);
  // lending asks which one, and only then
  await app.locator('#presta').click();
  await d.getByLabel('Quale copia').selectOption({ index: 2 });
  await d.getByLabel('A chi').fill('Giulia');
  await d.getByRole('button', { name: 'Presta', exact: true }).click();
  await expect(box.locator('li').nth(1)).toContainText('Da Giulia');
  await expect(box.locator('li').nth(0)).toContainText('In casa');
  // the shelf where only the second copy is says so apart
  await app.open(`/scaffali/${s2.id}`);
  await expect(app.locator('#altre-copie')).toContainText('Il nome della rosa');
  await app.open('/prestiti');
  await expect(app.locator('main table')).toContainText('Copia 2');
  // the code on the copy finds the item
  await app.open('/libri?q=CASA-7');
  await expect(app.locator('#esito')).toContainText('Il nome della rosa');
  // a lost one cannot be lent any more
  await app.open(`/libro/${a.id}`);
  await app.locator('[data-rit]').click();
  await expect(box.locator('li').nth(1)).toContainText('In casa');
  await box.getByRole('button', { name: 'Modifica: Copia 1' }).click();
  await d.getByLabel('Com’è').selectOption('persa'); await d.getByRole('button', { name: 'Salva' }).click();
  await expect(box.locator('li').nth(0)).toContainText('Persa');
  await box.getByRole('button', { name: 'Presta: Copia 2' }).click();
  await d.getByLabel('A chi').fill('Bruno'); await d.getByRole('button', { name: 'Presta', exact: true }).click();
  // the copy that is left is out: what is in sight is taking it back
  await expect(app.locator('#presta')).toHaveCount(0);
  await expect(app.locator('#riprendi')).toHaveText('Riprendi da Bruno');
  await app.open(`/scheda/${a.id}`);
  await expect(app.locator('aside')).toContainText('Copia 2 Da Bruno');
});

test('a collection is made, filled, ordered and looked at', async ({ app, lib }) => {
  b = await add(lib, { titolo: 'La peste', autori: [{ nome: 'Albert Camus', ruolo: 'principale' }] }); c = await add(lib, { titolo: 'Kind of Blue', tipo_media: 'disco' });
  await app.open('/raccolte');
  await app.getByRole('button', { name: 'Nuova raccolta', exact: true }).click();
  const d = app.locator('dialog');
  await d.getByLabel('Nome').fill('Estate'); await d.getByRole('button', { name: 'Salva' }).click();
  await expect(app.locator('main h1')).toHaveText('Estate');
  await app.locator('#agg').click();
  for (const [q, n] of [['peste', 'La peste'], ['blue', 'Kind of Blue']]) { await d.getByLabel('Titolo, autore o codice').fill(q); await d.getByRole('option', { name: n }).click(); }
  await expect(d.locator('#presi .chip')).toHaveCount(2);
  await d.getByRole('button', { name: 'Aggiungi', exact: true }).click();
  await app.toast('Aggiunti: 2');
  const rows = app.locator('main tbody tr');
  await expect(rows).toHaveCount(2);
  await rows.nth(1).getByRole('button', { name: /Sposta su/ }).click();
  await expect(rows.nth(0)).toContainText('Kind of Blue');
  await rows.nth(0).getByRole('button', { name: /^Nota/ }).click();
  await d.getByLabel('Perché sta qui').fill('Per le sere calde'); await d.getByRole('button', { name: 'Salva' }).click();
  await expect(rows.nth(0)).toContainText('Per le sere calde');
  // the same page in the area to look at things, where nothing can be changed
  await app.locator('#aree').getByRole('link', { name: 'Consulta' }).click();
  await expect(app.locator('main h1')).toHaveText('Estate');
  await expect(app.locator('main .volume b')).toHaveText(['Kind of Blue', 'La peste']);
  await expect(app.locator('main button, main input, main a[href^="#/libro/"]')).toHaveCount(0);
  await app.locator('#parti').getByRole('link', { name: 'Raccolte' }).click();
  await expect(app.locator('.gruppo')).toContainText(['Estate']);
  // and as a filter of the catalogue
  await app.open('/catalogo');
  await app.locator('[data-f=raccolta] summary').click(); await app.locator('[data-f=raccolta] li button').click();
  await expect(app.locator('#esito .volume')).toHaveCount(2);
});

test('from the page of an item and from many at once', async ({ app }) => {
  await app.open(`/libro/${a.id}`);
  await app.getByRole('button', { name: 'Metti in una raccolta' }).click();
  const d = app.locator('dialog');
  await d.getByLabel('Estate').check(); await d.getByLabel('Oppure in una nuova').fill('Medioevo'); await d.getByRole('button', { name: 'Salva' }).click();
  await expect(app.locator('#gruppi .chip')).toHaveText(['Estate', 'Medioevo']);
  await app.open('/libri');
  await app.getByRole('checkbox', { name: 'Seleziona La peste' }).check({ force: true });
  await app.locator('.scelti [data-a=raccolta]').click();
  await d.getByLabel('Medioevo').check(); await d.getByRole('button', { name: 'Salva' }).click();
  await app.toast('Salvato.');
  await app.open('/raccolte');
  await expect(app.locator('.gruppo', { hasText: 'Medioevo' })).toContainText('2 elementi');
});

test('while an order is being saved, Salva cannot be pressed a second time', async ({ app }) => {
  await app.open('/raccolte');
  await app.getByRole('button', { name: 'Riordina' }).click();
  const d = app.locator('dialog'), save = d.getByRole('button', { name: 'Salva' });
  let sent = 0, free;
  const held = new Promise(ok => { free = ok; });
  await app.route('**/api/collections/order', async r => { sent++; await held; await r.continue(); });
  await save.click();
  await expect(save).toBeDisabled();
  // the arrows of the rows are not what is being waited for
  await expect(d.getByRole('button', { name: /^Sposta giù/ }).first()).toBeEnabled();
  await save.click({ force: true });
  free();
  await expect(d).toHaveCount(0);
  expect(sent).toBe(1);
  await app.unroute('**/api/collections/order');
});

test('a series says what is missing and stands inside another', async ({ app }) => {
  await app.open('/raccolte');
  await app.locator('#ns').click();
  const d = app.locator('dialog');
  await d.getByLabel('Nome').fill('Universo Eco'); await d.getByLabel('Che cos’è').selectOption('universo'); await d.getByRole('button', { name: 'Salva' }).click();
  await expect(app.locator('main h1')).toHaveText('Universo Eco');
  await app.locator('#sotto').click();
  await d.getByLabel('Nome').fill('Tascabili'); await d.getByLabel('Quanti volumi ha in tutto').fill('5'); await d.getByRole('button', { name: 'Salva' }).click();
  await app.locator('.gruppo', { hasText: 'Tascabili' }).getByRole('link').click();
  await expect(app.locator('main h1')).toHaveText('Tascabili');
  await app.locator('#agg').click();
  await d.getByLabel('Titolo, autore o codice').fill('rosa'); await d.getByRole('option').first().click(); await d.getByRole('button', { name: 'Aggiungi', exact: true }).click();
  await app.locator('[data-num]').click(); await d.getByLabel('Numero nella collana').fill('2'); await d.getByRole('button', { name: 'Salva' }).click();
  await expect(app.locator('#mancano')).toContainText('Mancano 4 numeri: 1, 3–5');
  await app.locator('#aree').getByRole('link', { name: 'Consulta' }).click();
  await expect(app.locator('.numero')).toHaveText('2');
  await expect(app.locator('.dove')).toContainText('Universo Eco');
  await app.open(`/scheda/${a.id}`);
  await expect(app.locator('aside')).toContainText('Tascabili · 2');
});

test('the reading area finds collections by note, preserves their order and never stacks covers', async ({ app, lib }) => {
  const x = await lib.api('POST', '/collections', { nome: 'Viaggi', nota: 'Tra città e mare' });
  await lib.api('POST', '/collections/' + x.id + '/books', { ids: [b.id, a.id] });
  await app.open('/catalogo/raccolte');
  await app.locator('main .cerca input').fill('citta');
  await expect(app.locator('.vetrina b')).toHaveText(['Viaggi']);
  await app.reload();
  await expect(app.locator('.vetrina b')).toHaveText(['Viaggi']);
  for (const width of [1280, 390]) {
    await app.setViewportSize({ width, height: 820 });
    const covers = app.locator('.ripiano .cop');
    await expect(covers).toHaveCount(2);
    const [left, right] = await covers.evaluateAll(xs => xs.map(x => x.getBoundingClientRect()));
    expect(left.right).toBeLessThan(right.left);
    expect(right.right).toBeLessThanOrEqual(width);
  }
  await app.locator('.vetrina a').click();
  await expect(app.locator('main h1')).toHaveText('Viaggi');
  await expect(app.locator('.volume a')).toHaveCount(2);
  await app.goBack();
  await expect(app.locator('main .cerca input')).toHaveValue('citta');
  await app.open('/catalogo/collane');
  await expect(app.locator('.collane .vetrina').first()).toBeVisible();
  await expect(app.locator('.mazzo')).toHaveCount(0);
});

test('what is taken off a collection comes back in its place, with its note', async ({ app, lib }) => {
  const ids = [];
  for (const titolo of ['Uno in lista', 'Due in lista', 'Tre in lista']) ids.push((await lib.api('POST', '/books', { titolo })).id);
  const { id } = await lib.api('POST', '/collections', { nome: 'Da rileggere presto', libri: ids });
  await lib.api('PUT', `/collections/${id}/books/${ids[1]}`, { nota: 'Consigliato da Ada' });
  await app.open(`/raccolta/${id}`);
  await app.getByRole('button', { name: 'Togli dalla raccolta: Due in lista' }).click();
  await app.toast('Tolto dalla raccolta.');
  await expect(app.locator('main tbody tr')).toHaveCount(2);
  await app.locator('#toasts').getByRole('button', { name: 'Annulla' }).click();
  await expect(app.locator('main tbody tr')).toHaveText([/Uno in lista/, /Due in lista.*Consigliato da Ada/, /Tre in lista/]);
});

test('what is taken off a series comes back with its number', async ({ app, lib }) => {
  const book = async (titolo, numero_serie) => (await lib.api('POST', '/books', { titolo, collana: 'Da non perdere', numero_serie })).id;
  await book('Volume uno', '1'); const two = await book('Volume due', '2'), s = (await lib.api('GET', `/books/${two}`)).collana_id;
  await app.open(`/serie/${s}`);
  await app.getByRole('button', { name: 'Togli dalla collana: Volume due' }).click();
  await app.toast('Tolto dalla collana.');
  await expect(app.locator('main tbody')).not.toContainText('Volume due');
  await app.locator('#toasts').getByRole('button', { name: 'Annulla' }).click();
  await expect(app.locator('main tbody')).toContainText('Volume due');
  expect(await lib.api('GET', `/books/${two}`)).toMatchObject({ collana_id: s, numero_serie: '2' });
});

// ---- dynamic collections -----------------------------------------------------
let sala, uno, tre, dyn;
const named = async (lib, n) => (await lib.api('GET', '/collections')).items.find(x => x.nome === n);

test('what the collection page finds is saved as a dynamic collection, which follows its rules', async ({ app, lib }) => {
  sala = await lib.api('POST', '/shelves', { nome: 'Sala', tipo: 'mensola' });
  [uno, , tre] = await Promise.all([['Dinamo uno', 'da_leggere'], ['Dinamo due', 'da_leggere'], ['Dinamo tre', 'letto']].map(([titolo, stato_lettura]) => add(lib, { titolo, stato_lettura, posizione_id: sala.id })));
  // nothing filtered, nothing to save
  await app.open('/libri');
  await expect(app.locator('#dinamica')).toBeHidden();
  await app.open(`/libri?stato=da_leggere&posizione=${sala.id}&sort=titolo`);
  await expect(app.locator('#esito .volume')).toHaveCount(2);
  await app.getByRole('button', { name: 'Salva come raccolta dinamica' }).click();
  const d = app.locator('dialog');
  await d.getByLabel('Nome').fill('Da leggere in sala'); await d.getByRole('button', { name: 'Salva' }).click();
  await app.toast('Raccolta dinamica salvata.');
  await expect(app.locator('main h1')).toHaveText('Da leggere in sala');
  dyn = await named(lib, 'Da leggere in sala');
  expect(dyn.regole).toBe(`desiderata=0&posizione=${sala.id}&sort=titolo&stato=da_leggere`);
  // in the order of its rules; and nothing to add, take away or move by hand, with the reason said
  await expect(app.locator('main tbody tr td:nth-child(2) a')).toHaveText(['Dinamo due', 'Dinamo uno']);
  await expect(app.locator('.testa')).toContainText('2 elementi');
  await expect(app.locator('#dinamica')).toContainText('i titoli non si aggiungono, non si tolgono e non si riordinano a mano');
  await expect(app.locator('#agg, [data-togli], [data-su], [data-nota]')).toHaveCount(0);
  // it follows the library by itself, and the number beside its name is what opening it shows
  await lib.api('PUT', `/books/${tre.id}`, { stato_lettura: 'da_leggere' });
  await app.open('/raccolte');
  const card = app.locator('.gruppo', { hasText: 'Da leggere in sala' });
  await expect(card).toContainText('Dinamica, 3 elementi');
  await card.getByRole('link').click();
  await expect(app.locator('main tbody tr')).toHaveCount(3);
  // the record names it; the ticks of «Metti in una raccolta» are for the lists made by hand
  await app.open(`/libro/${uno.id}`);
  await expect(app.locator('#gruppi .chip', { hasText: 'Da leggere in sala' })).toBeVisible();
  await app.getByRole('button', { name: 'Metti in una raccolta' }).click();
  await expect(d.getByLabel('Estate')).toBeVisible();
  await expect(d.getByLabel('Da leggere in sala')).toHaveCount(0);
  await expect(d).toContainText('Le raccolte dinamiche non sono in questo elenco');
  await d.getByRole('button', { name: 'Annulla' }).click();
  // the same in the area to look at things, and as a filter of the catalogue
  await app.open(`/catalogo/raccolta/${dyn.id}`);
  await expect(app.locator('main .volume b')).toHaveText(['Dinamo due', 'Dinamo tre', 'Dinamo uno']);
  await expect(app.locator('main button')).toHaveCount(0);
  await app.open(`/catalogo?raccolta=${dyn.id}`);
  await expect(app.locator('#esito .volume')).toHaveCount(3);
});

test('its rules are changed with the filters of the collection page; a search typed there is saved too', async ({ app, lib }) => {
  await lib.api('PUT', `/books/${tre.id}`, { stato_lettura: 'letto' });
  await app.open(`/raccolta/${dyn.id}`);
  await expect(app.locator('main tbody tr')).toHaveCount(2);
  await app.getByRole('button', { name: 'Modifica le regole' }).click();
  const bar = app.locator('#regole');
  await expect(bar).toContainText('Regole di «Da leggere in sala»');
  await expect(app.locator('#dinamica')).toHaveCount(0);
  await expect(app.locator('#esito .volume')).toHaveCount(2);
  // the page is drawn again at every filter, and still knows what it is choosing for
  await app.locator('[data-off=stato]').click();
  await expect(app.locator('#esito .volume')).toHaveCount(3);
  await bar.getByRole('button', { name: 'Salva le regole' }).click();
  await app.toast('Regole salvate.');
  await expect(app.locator('main h1')).toHaveText('Da leggere in sala');
  await expect(app.locator('main tbody tr')).toHaveCount(3);
  expect((await named(lib, 'Da leggere in sala')).regole).toBe(`desiderata=0&posizione=${sala.id}&sort=titolo`);
  // leaving without saving leaves the rules as they were, and the page of the collection as it always is
  await app.getByRole('button', { name: 'Modifica le regole' }).click();
  await app.locator('[data-off=posizione]').click();
  await app.locator('#regole').getByRole('button', { name: 'Annulla' }).click();
  await expect(app.locator('main tbody tr')).toHaveCount(3);
  await app.open('/libri');
  await expect(app.locator('#regole')).toHaveCount(0);
  // a search is typed without drawing the page again: the offer comes with its results
  await expect(app.locator('#dinamica')).toBeHidden();
  await app.getByRole('searchbox', { name: 'Cerca' }).fill('Dinamo');
  await expect(app.locator('#esito .volume')).toHaveCount(3);
  await app.locator('#dinamica').click();
  const d = app.locator('dialog');
  await d.getByLabel('Nome').fill('Da leggere in sala'); await d.getByRole('button', { name: 'Salva' }).click();
  await expect(d.locator('[role=alert]')).toHaveText('Esiste già un elemento con questo nome.');
  await d.getByLabel('Nome').fill('Le dinamo'); await d.getByRole('button', { name: 'Salva' }).click();
  await expect(app.locator('main h1')).toHaveText('Le dinamo');
  await expect(app.locator('main tbody tr')).toHaveCount(3);
});

test('a rule that names a place taken away says so and is put right; then the collection becomes a fixed one', async ({ app, lib }) => {
  await lib.api('PUT', `/collections/${dyn.id}`, { regole: `stato=da_leggere&posizione=${sala.id}&sort=titolo` });
  await lib.api('DELETE', `/shelves/${sala.id}`);
  await app.open(`/raccolta/${dyn.id}`);
  await expect(app.locator('#rotta')).toContainText('non c’è più (Posizione)');
  await expect(app.locator('.vuoto')).toContainText('Nessun titolo corrisponde alle regole');
  await app.getByRole('button', { name: 'Modifica le regole' }).click();
  await expect(app.locator('#regole')).toContainText('Non c’è più: Posizione');
  await app.locator('[data-off=posizione]').click();
  await expect(app.locator('.chip[data-off]')).toHaveCount(1);
  // without a filter there would be no rule
  await app.locator('[data-off=stato]').click();
  await expect(app.locator('.chip[data-off]')).toHaveCount(0);
  await app.locator('#regole').getByRole('button', { name: 'Salva le regole' }).click();
  await app.toast('Scegli almeno un filtro o una ricerca.');
  await app.locator('#filt').click();
  await app.locator('#filtri').getByLabel('Lettura').selectOption('da_leggere');
  await app.locator('#filtri').getByRole('button', { name: 'Applica' }).click();
  await expect(app.locator('.chip[data-off=stato]')).toBeVisible();
  await app.getByRole('searchbox', { name: 'Cerca' }).fill('Dinamo');
  await expect(app.locator('#esito .volume')).toHaveCount(2);
  await app.locator('#regole').getByRole('button', { name: 'Salva le regole' }).click();
  await expect(app.locator('main h1')).toHaveText('Da leggere in sala');
  await expect(app.locator('#rotta')).toHaveCount(0);
  await expect(app.locator('main tbody tr td:nth-child(2) a')).toHaveText(['Dinamo due', 'Dinamo uno']);
  // a fixed one keeps who is in it now, and from then on is changed by hand
  await app.getByRole('button', { name: 'Trasforma in raccolta fissa' }).click();
  const d = app.locator('dialog');
  await expect(d).toContainText('Restano i titoli che contiene adesso, in quest’ordine: 2.');
  await d.getByRole('button', { name: 'Trasforma' }).click();
  await app.toast('Ora è una raccolta fissa.');
  await expect(app.locator('#agg')).toBeVisible();
  await expect(app.locator('#dinamica, #regole')).toHaveCount(0);
  await lib.api('PUT', `/books/${uno.id}`, { stato_lettura: 'letto' });
  await app.reload();
  await expect(app.locator('main tbody tr td:nth-child(2) a')).toHaveText(['Dinamo due', 'Dinamo uno']);
  await expect(app.locator('main tbody tr').first().getByRole('button', { name: /Sposta giù/ })).toBeVisible();
});

test('a new dynamic collection starts from a saved search, or from filters chosen afterwards', async ({ app, lib }) => {
  await lib.api('PUT', '/browse', { action: 'save', name: 'I dischi di casa', query: 'media=disco' });
  await app.open('/raccolte');
  await app.getByRole('button', { name: 'Nuova raccolta dinamica' }).click();
  const d = app.locator('dialog');
  await d.getByLabel('Nome').fill('Dischi'); await d.getByLabel('Regole').selectOption({ label: 'La ricerca salvata «I dischi di casa»' });
  await d.getByRole('button', { name: 'Continua' }).click();
  await expect(app.locator('main h1')).toHaveText('Dischi');
  await expect(app.locator('main tbody tr td:nth-child(2) a')).toHaveText(['Kind of Blue']);
  // a name already taken is said before any filter is chosen
  await app.open('/raccolte');
  await app.getByRole('button', { name: 'Nuova raccolta dinamica' }).click();
  await d.getByLabel('Nome').fill('estate'); await d.getByRole('button', { name: 'Continua' }).click();
  await expect(d.locator('[role=alert]')).toHaveText('Esiste già un elemento con questo nome.');
  await d.getByLabel('Nome').fill('Scelta dopo'); await d.getByRole('button', { name: 'Continua' }).click();
  await expect(app.locator('#regole')).toContainText('Nuova raccolta dinamica «Scelta dopo»');
  await app.getByRole('searchbox', { name: 'Cerca' }).fill('peste');
  await expect(app.locator('#esito .volume')).toHaveCount(1);
  await app.locator('#regole').getByRole('button', { name: 'Salva le regole' }).click();
  await expect(app.locator('main h1')).toHaveText('Scelta dopo');
  await expect(app.locator('main tbody tr td:nth-child(2) a')).toHaveText(['La peste']);
  expect((await named(lib, 'Scelta dopo')).regole).toBe('desiderata=0&q=peste');
});
