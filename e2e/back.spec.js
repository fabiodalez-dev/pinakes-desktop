const { test, expect } = require('./lib.js');
const back = p => p.getByRole('button', { name: 'Indietro' });
let G, N, R, S;
test.beforeAll(async ({ lib }) => {
  G = (await lib.api('GET', '/genres')).items;
  N = G.find(g => g.nome === 'Prosa');
  const genere_id = (R = G.find(g => g.parent_id === N.id)).id;
  for (const n of [1, 2, 4]) await lib.api('POST', '/books', { titolo: `Fondazione ${n}`, autori: [{ nome: 'Isaac Asimov', ruolo: 'principale' }], editori: ['Mondadori'], genere_id, collana: 'Ciclo delle Fondazioni', numero_serie: String(n) });
  await lib.api('POST', '/books', { titolo: 'Maigret', collana: 'Le inchieste', numero_serie: '1' });
  S = (await lib.api('GET', '/series/tree')).items.find(s => s.nome === 'Ciclo delle Fondazioni');
  await lib.api('PUT', `/series/${S.id}`, { nome: S.nome, tipo: 'ciclo', volumi: 7 });
});

test('from a genre one goes back to the genres, one step at a time', async ({ app }) => {
  await app.open('/archivio/generi');
  await expect(back(app)).toBeHidden();
  await app.getByRole('link', { name: 'Prosa', exact: true }).first().click();
  await expect(app.locator('.filtrato')).toContainText('Prosa');
  await app.locator('.vicini a', { hasText: R.nome }).first().click();
  await expect(app.locator('.filtrato h2')).toContainText(R.nome);
  await back(app).click();
  await expect(app.locator('.filtrato h2')).toContainText('Prosa');
  await back(app).click();
  await expect(app.locator('main h1')).toHaveText('Generi');
  await expect(back(app)).toBeHidden();
});

test('sorting and searching inside a page are not steps of the way back', async ({ app, lib }) => {
  const a = (await lib.api('GET', '/authors?q=asimov')).items[0].id;
  await app.open('/archivio/autori');
  await app.getByRole('link', { name: 'Isaac Asimov' }).click();
  await expect(app.locator('.filtrato')).toBeVisible();
  await app.locator('main [name=sort]').first().selectOption('titolo');
  await expect(app).toHaveURL(/sort=titolo/);
  expect(app.url()).toContain(`autore=${a}`);
  await app.locator('.volume a, tbody a').filter({ hasText: 'Fondazione 1' }).first().click();
  await expect(app.locator('main h1')).toContainText('Fondazione 1');
  await back(app).click();
  await expect(app).toHaveURL(/sort=titolo/);
  await back(app).click();
  await expect(app.locator('main h1')).toHaveText('Autori');
});

test('a page opened directly goes up to where it belongs, in both areas', async ({ app, lib }) => {
  const b = (await lib.api('GET', '/books?q=maigret')).items[0].id, g = R.id;
  for (const [from, to] of [[`/genere/${g}`, 'Generi'], [`/libri?genere=${g}`, 'Generi'], [`/catalogo?genere=${g}`, 'Generi'], [`/libro/${b}`, 'Collezione'], ['/catalogo/tasca', 'Catalogo'], ['/pagina', 'Importa ed esporta'], ['/amici', 'Prestiti'], ['/collegati', 'Impostazioni'], ['/estensioni', 'Impostazioni'], ['/aggiungi/scaffale', 'Aggiungi un libro'], [`/serie/${S.id}`, 'Collane'], [`/catalogo/serie/${S.id}`, 'Collane'], ['/cestino', 'Impostazioni'], ['/dispositivi', 'Impostazioni'], ['/notizie', 'Impostazioni'], ['/aggiungi/file', 'Aggiungi un libro'], ['/aggiungi/calibre', 'Importa ed esporta'], ['/aggiungi/cartelle', 'Importa ed esporta'], ['/archivi/soggetti', 'Archivi']]) {
    await app.open(from);
    await back(app).click();
    await expect(app.locator('main h1').first(), from).toHaveText(to);
  }
});

test('the form that was saved is not a place to go back to; the keys do the same', async ({ app, lib }) => {
  const b = (await lib.api('GET', '/books?q=maigret')).items[0].id;
  await app.open('/libri');
  await app.locator(`main a[href="#/libro/${b}"]`).first().click();
  await expect(app.locator('main h1')).toContainText('Maigret');
  await app.locator(`main a[href="#/libro/${b}/modifica"]`).first().click();
  await app.locator('[name=titolo]').fill('Maigret e il porto');
  await app.getByRole('button', { name: 'Salva', exact: true }).first().click();
  await expect(app.locator('main h1')).toContainText('Maigret e il porto');
  await app.locator('main h1').click();
  await app.keyboard.press('Alt+ArrowLeft');
  await expect(app.locator('main h1')).toHaveText('Collezione');
});

test('the series have a page of their own, with what is missing', async ({ app }) => {
  await app.open('/');
  await app.locator('#side a.voce', { hasText: 'Collane' }).click();
  const one = app.locator('.gruppo', { hasText: 'Ciclo delle Fondazioni' });
  await expect(one).toContainText('su 7 volumi');
  await expect(one).toContainText('ne mancano 4');
  await app.getByLabel('Ordina per').selectOption('mancano');
  await expect(app.locator('.gruppo').first()).toContainText('Fondazioni');
  await app.locator('main [type=search]').fill('inchieste');
  await expect(app.locator('.gruppo')).toHaveCount(1);
  await app.locator('main [type=search]').fill('');
  await one.getByRole('link').click();
  await expect(app.locator('#mancano')).toContainText('3, 5–7');
  await back(app).click();
  await expect(app.locator('main h1')).toHaveText('Collane');
});
