// How things are sorted: authors, publishers, genres and classes, to filter by, to look at and to write in the form.
const { test, expect } = require('./lib');
const box = (p, l) => p.getByLabel(l, { exact: true });
const btn = (p, name) => p.getByRole('button', { name, exact: true });
const dlg = p => p.getByRole('dialog');
const row = (p, k) => p.locator('main dl dt', { hasText: new RegExp(`^${k}$`) }).locator('xpath=following-sibling::dd[1]');
const by = (...names) => names.map(nome => ({ nome, ruolo: 'principale' }));
const pick = async (app, k, write, choose) => {
  const d = app.locator(`.tendina[data-f=${k}]`);
  await d.locator('summary').click();
  if (write) await d.locator('input').fill(write);
  await d.getByRole('button', { name: choose }).click();
};
const ids = {};
test.beforeAll(async ({ lib }) => {
  const g = async (nome, parent_id = null) => (await lib.api('POST', '/genres', { nome, parent_id })).id;
  const root = await g('Radice'), mid = await g('Ramo', root), leaf = await g('Foglia', mid);
  const add = o => lib.api('POST', '/books', o);
  const a = await add({ titolo: 'La storia', autori: by('Elsa Morante'), editori: ['Einaudi'], genere_id: leaf });
  await add({ titolo: 'Menzogna e sortilegio', autori: by('Elsa Morante'), editori: ['Mondadori'], genere_id: mid });
  await add({ titolo: 'Agostino', autori: by('Alberto Moravia'), editori: ['Einaudi'] });
  await add({ titolo: 'Aracoeli', autori: by('Elsa Morante'), editori: ['Garzanti'], is_desiderata: 1 });
  const x = await lib.api('GET', `/books/${a.id}`);
  Object.assign(ids, { root, mid, leaf, a: a.id, who: x.autori[0].id, house: x.editori[0].id });
});

test('the collection is narrowed by author, publisher and genre', async ({ app }) => {
  await app.open('/libri');
  const n = app.locator('.volume');
  await expect(n).toHaveCount(3);
  await pick(app, 'autore', 'morante', /Elsa Morante/);
  await expect(n).toHaveCount(2);
  await pick(app, 'editore', '', /Einaudi/);
  await expect(n).toHaveCount(1);
  await expect(app.locator('.chips [data-off=autore]')).toContainText('Elsa Morante');
  await expect(app.locator('.chips [data-off=editore]')).toContainText('Einaudi');
  await btn(app, 'Rimuovi tutti i filtri').click();
  await expect(n).toHaveCount(3);
  await pick(app, 'genere', 'ram', /Ramo 2$/);
  await expect(n).toHaveCount(2);
  await expect(app.locator('.chips [data-off=genere]')).toContainText('Ramo');
  // the other filters stay when one is changed in the panel
  await app.locator('#filt').click();
  await expect(box(app.locator('#filtri'), 'Genere').locator('option:checked')).toHaveText(/Ramo$/);
});
test('the wishes offer their own authors', async ({ app }) => {
  await app.open('/desideri');
  await app.locator('.tendina[data-f=editore] summary').click();
  await expect(app.locator('.tendina[data-f=editore] li')).toHaveText([/Garzanti/]);
  await app.keyboard.press('Escape');
  await pick(app, 'autore', '', /Elsa Morante/);
  await expect(app).toHaveURL(/desideri\?autore=\d+/);
  await expect(app.locator('.volume')).toHaveCount(1);
});

test('authors and publishers are lists, and a click on one narrows the collection', async ({ app }) => {
  await app.open('/');
  await app.locator('#side a.voce', { hasText: 'Editori' }).click();
  await expect(app.locator('tbody a').first()).toBeVisible();
  await expect(app.locator('tbody tr')).toHaveCount(3);
  await app.locator('#side a.voce', { hasText: /^Autori/ }).click();
  await expect(app.locator('main h1')).toHaveText('Autori');
  await app.locator('main [name=sort]').selectOption('libri');
  await expect(app.locator('tbody a').first()).toHaveText('Elsa Morante');
  await app.locator('tbody a').first().click();
  // the collection says by whom it is narrowed, and who that is
  const said = app.locator('.filtrato');
  await expect(app).toHaveURL(new RegExp(`libri\\?autore=${ids.who}$`));
  await expect(said).toContainText('Filtrato per autore');
  await expect(said.locator('h2')).toHaveText('Elsa Morante');
  await expect(app.locator('.volume')).toHaveCount(2);
  await said.locator('.chip', { hasText: 'Einaudi' }).click();
  await expect(app.locator('.volume')).toHaveCount(1);
  await app.locator('.chips [data-off=editore]').click();
  await expect(app.locator('.volume')).toHaveCount(2);
  // what one would like of the same author is a click away, and back
  await said.getByRole('link', { name: 'Desideri 1' }).click();
  await expect(app.locator('main h1')).toHaveText('Desideri');
  await expect(app.locator('.volume')).toHaveCount(1);
  await said.getByRole('link', { name: 'In casa 2' }).click();
  // the other area keeps the same author, and there is nothing to change there
  await app.locator('#aree a[data-area=consulta]').click();
  await expect(app).toHaveURL(new RegExp(`catalogo\\?autore=${ids.who}$`));
  await expect(said.locator('h2')).toHaveText('Elsa Morante');
  await expect(said.getByRole('button')).toHaveText(['Togli il filtro']);
  await btn(app, 'Togli il filtro').click();
  await expect(said).toHaveCount(0);
  await expect(app.locator('#esito .volume')).toHaveCount(3);
});
test('the old address of an author or a publisher still leads there', async ({ app }) => {
  await app.open('/editore/' + ids.house);
  await expect(app).toHaveURL(new RegExp(`libri\\?editore=${ids.house}$`));
  await expect(app.locator('.filtrato')).toContainText('Filtrato per editore');
  await app.open('/catalogo/autore/' + ids.who);
  await expect(app).toHaveURL(new RegExp(`catalogo\\?autore=${ids.who}$`));
});
test('a publisher has its contacts, for who keeps the library', async ({ app }) => {
  await app.open('/libri?editore=' + ids.house);
  await btn(app, 'Modifica').click();
  for (const [k, v] of [['Indirizzo', 'Via Biancamano 2, Torino'], ['Telefono', '011 56561'], ['Email', 'casa@example.org'], ['Referente', 'Ufficio diritti'], ['Codice fiscale', '08367150151']]) await box(dlg(app), k).fill(v);
  await btn(dlg(app), 'Salva').click();
  await app.toast('Salvato.');
  await expect(app.locator('.filtrato')).toContainText('Via Biancamano 2, Torino');
  await expect(app.locator('.filtrato')).toContainText('Referente: Ufficio diritti');
  await app.open('/catalogo?editore=' + ids.house);
  await expect(app.locator('.filtrato h2')).toHaveText('Einaudi');
  await expect(app.locator('.filtrato')).not.toContainText('Biancamano');
});
test('an item with several authors is under each of them', async ({ app, lib }) => {
  const { id } = await lib.api('POST', '/books', { titolo: 'La donna della domenica', autori: by('Carlo Fruttero', 'Franco Lucentini'), editori: ['Einaudi'] });
  for (const n of ['Carlo Fruttero', 'Franco Lucentini']) {
    await app.open('/libro/' + id);
    await app.locator('.firme').getByRole('link', { name: n }).click();
    await expect(app.locator('.filtrato h2')).toHaveText(n);
    await expect(app.locator('.volume')).toHaveCount(1);
    await expect(app.locator('.volume')).toContainText('Carlo Fruttero, Franco Lucentini');
  }
  await lib.api('DELETE', '/books/' + id);
});
test('several names go at once, never one that has books', async ({ app, lib }) => {
  for (const nome of ['Nessuno Uno', 'Nessuno Due']) await lib.api('POST', '/authors', { nome });
  await app.open('/archivio/autori?q=nessuno');
  for (const c of await app.locator('tbody input').all()) await c.check();
  await app.locator('.scelti').getByRole('button', { name: 'Elimina' }).click();
  await btn(dlg(app), 'Elimina').click();
  await app.toast('Eliminato.');
  await expect(app.locator('tbody tr')).toHaveCount(0);
  await app.open('/archivio/autori?q=morante');
  await app.locator('tbody input').check();
  await app.locator('.scelti').getByRole('button', { name: 'Elimina' }).click();
  await app.toast('Ci sono libri collegati');
  await expect(app.locator('tbody tr')).toHaveCount(1);
});
test('who only looks finds names and genres, and nothing to change', async ({ app }) => {
  await app.open('/catalogo');
  await app.locator('#parti').getByRole('link', { name: 'Autori' }).click();
  await expect(app.locator('.lettera h2')).toHaveText(['M']);
  await app.locator('.nomi').getByRole('link', { name: /Moravia/ }).click();
  await expect(app).toHaveURL(/catalogo\?autore=\d+$/);
  await expect(app.locator('.volume')).toHaveCount(1);
  await expect(btn(app, 'Modifica')).toHaveCount(0);
  await app.locator('#parti').getByRole('link', { name: 'Generi' }).click();
  // only what is used: not the whole tree Pinakes brings
  await expect(app.locator('.indice-g a')).toHaveText(['Radice', 'Ramo', 'Foglia']);
  await expect(app.locator('.indice-g button, #n, #gruppi')).toHaveCount(0);
  await app.locator('.indice-g a', { hasText: 'Radice' }).click();
  await expect(app).toHaveURL(new RegExp(`catalogo\\?genere=${ids.root}$`));
  await expect(app.locator('.filtrato')).toContainText('Filtrato per genere');
  await expect(app.locator('.volume')).toHaveCount(2);
  // the other area opens the same thing
  await app.locator('#aree a[data-area=gestione]').click();
  await expect(app).toHaveURL(new RegExp(`#/libri\\?genere=${ids.root}$`));
  await app.getByRole('link', { name: 'Gestisci il genere' }).click();
  await expect(app).toHaveURL(new RegExp(`#/genere/${ids.root}$`));
  await expect(btn(app, 'Modifica')).toBeVisible();
});

test('the page of the genres shows the tree, finds and counts', async ({ app }) => {
  await app.open('/archivio/generi');
  // everything is there without a click, down to the last level
  for (const name of ['Narrativa', 'Fiaba', 'Ramo', 'Foglia']) await expect(app.getByRole('link', { name, exact: true })).toBeVisible();
  await expect(app.getByRole('status').first()).toContainText('184 generi: 4 principali, 180 sottogeneri.');
  // the number stands beside its name, and no row goes over the one after it
  expect(await app.locator('.indice-g li').evaluateAll(l => l.map(x => { const r = x.getBoundingClientRect(), a = x.querySelector('a').getBoundingClientRect(), n = x.querySelector('small')?.getBoundingClientRect(); return a.top >= r.top && a.bottom <= r.bottom && a.right <= r.right + 1 && (!n || n.left - a.right < 12); }))).not.toContain(false);
  // one main genre alone, and the address remembers it
  const tabs = app.locator('.generi-cat a');
  await tabs.filter({ hasText: 'Radice' }).click();
  await expect(app.locator('.indice-g a')).toHaveText(['Radice', 'Ramo', 'Foglia']);
  await expect(app).toHaveURL(new RegExp(`di=${ids.root}$`));
  await app.reload();
  await expect(app.locator('.indice-g a')).toHaveText(['Radice', 'Ramo', 'Foglia']);
  await expect(tabs.filter({ hasText: 'Radice' })).toHaveAttribute('aria-current', 'true');
  await tabs.first().click();
  await expect(app.locator('.sez-g')).toHaveCount(4);
  await box(app, 'Cerca').fill('gotico');
  await expect(app.locator('.indice-g li')).toHaveCount(1);
  await expect(app.locator('.indice-g li')).toContainText('Prosa › Narrativa');
  await box(app, 'Cerca').fill('');
  await app.locator('main [name=usati]').selectOption('1');
  await expect(app.locator('.indice-g a')).toHaveText(['Radice', 'Ramo', 'Foglia']);
});
test('the actions of a genre open beside it, stay on the page and shut again', async ({ app }) => {
  await app.open('/archivio/generi');
  const of = n => btn(app, `Azioni per ${n}`), menu = app.locator('.menu-g');
  for (const n of ['Radice', 'Ramo', 'Foglia']) {
    await of(n).click();
    await expect(menu.getByRole('button')).toHaveText([...n === 'Foglia' ? [] : ['Aggiungi un sottogenere'], 'Modifica', 'Unisci', 'Elimina']);
    await expect(menu).toBeInViewport({ ratio: 1 });
    await app.keyboard.press('Escape');
    await expect(menu).toHaveCount(0);
    await expect(of(n)).toBeFocused();
  }
  await of('Ramo').click();
  await app.locator('main h1').click();
  await expect(menu).toHaveCount(0);
  await expect(of('Ramo')).toHaveAttribute('aria-expanded', 'false');
});
test('a genre has its page: what is under it, its books, and the way to change it', async ({ app, lib }) => {
  await app.open('/genere/' + ids.mid);
  await expect(app.locator('.dove a')).toHaveText(['Generi', 'Radice']);
  await expect(app.locator('.volume')).toHaveCount(2);
  await expect(app.locator('main .chip')).toHaveText([/Foglia 1/, /Elsa Morante 2/]);
  await btn(app, 'Aggiungi un sottogenere').click();
  await expect(box(dlg(app), 'Dentro').locator('option:checked')).toHaveText('Radice › Ramo');
  await box(dlg(app), 'Nome').fill('Germoglio'); await btn(dlg(app), 'Salva').click();
  await app.locator('main .chip', { hasText: 'Germoglio' }).click();
  await expect(app.locator('main h1')).toHaveText('Germoglio');
  await expect(btn(app, 'Aggiungi un sottogenere')).toHaveCount(0);
  const { id } = await lib.api('POST', '/books', { titolo: 'Per poco', genere_id: +app.url().split('/').pop() });
  await app.open('/genere/' + (await lib.api('GET', '/books/' + id)).genere_id);
  await btn(app, 'Elimina').click();
  await expect(dlg(app)).toContainText('Restano senza genere: 1.');
  await btn(dlg(app), 'Elimina').click();
  await expect(app).toHaveURL(new RegExp(`genere/${ids.mid}$`));
  expect(await lib.api('GET', '/books/' + id)).toMatchObject({ titolo: 'Per poco', genere_id: null });
});
test('a genre with dozens of empty subgenres still shows its books', async ({ app, lib }) => {
  const { items } = await lib.api('GET', '/genres'), of = n => items.find(g => g.nome === n).id;
  const { id } = await lib.api('POST', '/books', { titolo: 'C’era una volta', genere_id: of('Fiaba') });
  await app.open('/genere/' + of('Narrativa'));
  await expect(app.locator('main .chip:visible')).toHaveText(['Fiaba 1']);
  await expect(app.locator('.volume')).toBeInViewport();
  await app.locator('.vuoti summary').click();
  await expect(app.locator('.vuoti .chip').first()).toBeVisible();
  await lib.api('DELETE', '/books/' + id);
});
test('the genres that are not literature are a click away', async ({ app, lib }) => {
  await app.open('/archivio/generi');
  await btn(app, 'Aggiungi altri generi').click();
  await expect(dlg(app).getByRole('checkbox')).toHaveCount(5);
  await dlg(app).getByLabel('Film e serie').uncheck();
  await btn(dlg(app), 'Aggiungi').click();
  await app.toast('Generi aggiunti:');
  for (const n of ['Saggistica', 'Fumetti', 'Musica', 'Jazz']) await expect(app.locator('.indice-g').getByRole('link', { name: n, exact: true })).toBeVisible();
  await btn(app, 'Aggiungi altri generi').click();
  await expect(dlg(app).getByRole('checkbox')).toHaveCount(1);
  await btn(dlg(app), 'Annulla').click();
  expect((await lib.api('GET', '/genres')).items.some(g => g.nome === 'Documentari')).toBe(false);
});

test('in the form a genre is chosen a level at a time, or made there', async ({ app, lib }) => {
  await app.open('/nuovo');
  await box(app, 'Titolo').fill('Per rami');
  await box(app, 'Primo livello').selectOption('Radice');
  await expect(box(app, 'Genere')).toHaveValue('Radice');
  await box(app, 'Secondo livello').selectOption('Ramo');
  await box(app, 'Terzo livello').selectOption('Foglia');
  await expect(box(app, 'Genere')).toHaveValue('Radice › Ramo › Foglia');
  const tops = await app.locator('#rami label').evaluateAll(l => l.map(x => x.getBoundingClientRect().top));
  expect(new Set(tops).size, 'the three levels stand side by side').toBe(1);
  await box(app, 'Terzo livello').selectOption('');
  await expect(box(app, 'Genere')).toHaveValue('Radice › Ramo');
  // written in the field, the boxes follow
  await box(app, 'Genere').fill('Prosa › Divulgativa'); await box(app, 'Genere').press('Tab');
  await expect(box(app, 'Secondo livello').locator('option:checked')).toHaveText('Divulgativa');
  await box(app, 'Genere').fill('Giardinaggio');
  await btn(app, 'Nuovo genere').click();
  await expect(box(dlg(app), 'Nome')).toHaveValue('Giardinaggio');
  await btn(dlg(app), 'Salva').click();
  await expect(box(app, 'Genere')).toHaveValue('Giardinaggio');
  await expect(box(app, 'Primo livello').locator('option:checked')).toHaveText('Giardinaggio');
  await btn(app, 'Aggiungi alla biblioteca').click();
  await expect(row(app, 'Genere')).toHaveText('Giardinaggio');
  await lib.api('DELETE', '/books/' + app.url().split('/').pop());
});
test('Dewey is opened from the ten classes down', async ({ app }) => {
  await app.open('/nuovo');
  await box(app, 'Titolo').fill('Per classi');
  await app.getByText('Sfoglia la classificazione Dewey').click();
  await box(app, 'Classe').selectOption('800');
  await box(app, 'Divisione').selectOption('850');
  await box(app, 'Sezione').selectOption('853');
  await expect(box(app, 'Dewey')).toHaveValue('853');
  await expect(app.locator('#dw')).toContainText('›');
  await box(app, 'Sezione').selectOption('');
  await expect(box(app, 'Dewey')).toHaveValue('850');
  await btn(app, 'Aggiungi alla biblioteca').click();
  await expect(row(app, 'Dewey')).toContainText('850');
});
test('the details of a catalogue are written, shown and changed', async ({ app, lib }) => {
  await app.open('/nuovo');
  await box(app, 'Titolo').fill('Con i dettagli');
  await box(app, 'Come è arrivato').fill('Regalo');
  await app.getByText('Altri dati di catalogo').click();
  const V = { 'Data di pubblicazione': '26 agosto 2025', 'Descrizione fisica': '312 p. ; 21 cm', 'Classificazione LC': 'PQ4835', 'Altra segnatura': 'B 7', LCCN: '2011934', OCLC: '99', 'Peso (kg)': '0,4', Fornitore: 'Libreria del corso', 'Commento pubblico': 'Da rileggere', 'Note varie': 'Copertina & <b>dorso</b>' };
  for (const [l, v] of Object.entries(V)) await box(app, l).fill(v);
  await box(app, 'Indirizzo del file digitale').fill('javascript:alert(1)');
  await btn(app, 'Aggiungi alla biblioteca').click();
  await expect(app.locator('form [role=alert], form .male, #toasts').filter({ hasText: 'http' }).first()).toBeVisible();
  await box(app, 'Indirizzo del file digitale').fill('https://esempio.test/libro.pdf');
  await btn(app, 'Aggiungi alla biblioteca').click();
  await expect(app.locator('main h1')).toHaveText('Con i dettagli');
  for (const [l, v] of Object.entries(V).filter(([l]) => l !== 'Peso (kg)')) await expect(row(app, l)).toHaveText(v);
  await expect(row(app, 'Come è arrivato')).toHaveText('Regalo');
  await app.getByRole('link', { name: 'Modifica' }).click();
  await expect(app.locator('#dettagli')).toHaveAttribute('open', '');
  await expect(box(app, 'Descrizione fisica')).toHaveValue('312 p. ; 21 cm');
  await box(app, 'Fornitore').fill('');
  await btn(app, 'Salva').click();
  await expect(app.locator('main h1')).toHaveText('Con i dettagli');
  await expect(app.locator('main dt', { hasText: /^Fornitore$/ })).toHaveCount(0);
  const b = await lib.api('GET', '/books/' + app.url().split('/').pop());
  expect(b).toMatchObject({ peso: 0.4, extra: { lccn: '2011934', note_varie: 'Copertina & <b>dorso</b>' } });
  expect(b.extra.source).toBeUndefined();
});
test('in a narrow window nothing goes out of the page', async ({ app }) => {
  await app.setViewportSize({ width: 390, height: 800 });
  for (const p of ['/libri', '/archivio/autori', '/archivio/editori', '/archivio/generi', '/genere/' + ids.mid, '/autore/' + ids.who, '/catalogo/autori', '/catalogo/generi', '/nuovo', `/libro/${ids.a}/modifica`]) {
    await app.open(p);
    expect(await app.evaluate(() => [document.documentElement.scrollWidth, document.querySelector('#main').scrollWidth - document.querySelector('#main').clientWidth]), p).toEqual([390, 0]);
  }
});

test('who translated is not counted among the authors', async ({ app, lib }) => {
  const { id } = await lib.api('POST', '/books', { titolo: 'Hunger games', autori: [...by('Suzanne Collins'), { nome: 'Simona Brogli', ruolo: 'traduttore' }], editori: ['Mondadori'] });
  await app.open('/archivio/autori');
  await expect(app.getByRole('link', { name: 'Suzanne Collins' })).toBeVisible();
  await expect(app.getByRole('link', { name: 'Simona Brogli' })).toHaveCount(0);
  const n = await app.locator('tbody tr').count();
  await expect(app.locator('main [role=status]').first()).toContainText(`Risultati: ${n}`);
  // Aracoeli is a wish: two at home, and the wish apart
  await expect(app.locator('tbody tr', { hasText: 'Elsa Morante' }).locator('.num')).toHaveText('2Desideri 1');
  await app.locator('main [name=ruolo]').selectOption('altri');
  await expect(app.locator('tbody tr')).toHaveCount(1);
  await expect(app.locator('tbody tr')).toContainText('Traduttore');
  await app.getByRole('link', { name: 'Simona Brogli' }).click();
  await expect(app.locator('.filtrato')).toContainText('Filtrato per collaboratore');
  await expect(app.locator('.volume')).toHaveCount(1);
  await lib.api('DELETE', '/books/' + id);
});
