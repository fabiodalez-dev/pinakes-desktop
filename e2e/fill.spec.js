const { test, expect } = require('./lib.js');
const card = page => page.locator('[data-recupero]');
const seed = lib => lib.api('POST', '/books', { titolo: 'La casa rossa', autori: [{ nome: 'Ada Neri' }] });
const book = (lib, b) => lib.api('GET', '/books/' + b.id);
const options = page => page.locator('[name=completa_automatico]');

test('fill all descriptions, pause across navigation, preserve local data and skip wishes', async ({ app, lib }) => {
  const b = await seed(lib);
  const c = await lib.api('POST', '/books', { titolo: 'Se questo è un uomo', isbn13: '9788806219352' });
  const d = await lib.api('POST', '/books', { titolo: 'Testo personale', descrizione: 'Le mie parole' });
  const wish = await lib.api('POST', '/books', { titolo: 'Desiderio', is_desiderata: 1 });
  await app.open('/sistemare');
  const box = card(app);
  await box.locator('[name=copertina]').uncheck();
  await expect(box.locator('[data-numero]')).toHaveText('Da completare: 2');
  await box.locator('[name=desideri]').check();
  await expect(box.locator('[data-numero]')).toHaveText('Da completare: 3');
  await box.locator('[name=desideri]').uncheck();
  await box.getByRole('button', { name: 'Cerca in tutti i libri' }).click();
  await box.locator('[data-pausa]').click();
  await expect(box.locator('[data-fase]')).toHaveText('In pausa');
  await app.evaluate(() => { location.hash = '#/libri'; });
  await expect(box).toHaveCount(0);
  await app.evaluate(() => { location.hash = '#/sistemare'; });
  await box.getByRole('button', { name: 'Riprendi' }).click();
  await expect(box.locator('summary')).toContainText('Descrizioni aggiunte: 2 · Copertine aggiunte: 0');
  await box.locator('summary').click();
  await expect(box.locator('li')).toHaveCount(2);
  expect((await book(lib, b)).descrizione).toContain('Una ragazza');
  expect((await book(lib, c)).copertina).toBeNull();
  expect((await book(lib, d)).descrizione).toBe('Le mie parole');
  expect((await book(lib, wish)).descrizione).toBeNull();
});

test('automatic search is opt-in, runs once a day and can be stopped', async ({ app, lib }) => {
  const b = await seed(lib);
  await app.open('/impostazioni');
  await app.locator('[data-sezione=fonti]').click();
  await expect(options(app)).not.toBeChecked();
  await options(app).check();
  // kept as it is ticked, the search starts without anything else
  await expect(app.locator('label:has([name=completa_automatico]) .accanto')).toHaveText('Salvato');
  await app.evaluate(() => { location.hash = '#/sistemare'; });
  const box = card(app);
  await expect(box.locator('progress')).toBeVisible();
  await expect.poll(async () => (await book(lib, b)).descrizione, { timeout: 22000 }).toContain('Una ragazza');
  if (await box.locator('[data-ferma]').isVisible()) await box.locator('[data-ferma]').click();
  await expect(box.locator('summary')).toBeVisible();
  await app.reload();
  await expect(box.locator('form')).toBeVisible();
  await expect(box.locator('progress')).toHaveCount(0);
  await lib.api('PUT', '/settings', { completa_automatico: '0' });
});

test('stopping after the first request leaves unprocessed titles in the queue', async ({ app, lib }) => {
  for (let i = 0; i < 3; i++) await lib.api('POST', '/books', { titolo: 'Titolo isolato ' + i });
  await app.open('/sistemare');
  const box = card(app);
  await box.locator('form button').click();
  await box.locator('[data-ferma]').click();
  await expect(box.locator('summary')).toContainText('Interrotto');
  await expect(box.locator('li')).toHaveCount(1);
  await expect(box.locator('form button')).toBeEnabled();
});

test('the next automatic run continues past the last processed book', async ({ app, lib }) => {
  const b = await seed(lib);
  const c = await lib.api('POST', '/books', { titolo: 'Dopo la pausa', descrizione: 'Già presente' });
  await lib.api('PUT', '/settings', { completa_automatico: '1' });
  const q = await lib.api('GET', '/books/missing-media');
  await app.addInitScript(({ profile, id }) => {
    if (location.protocol !== 'http:') return;
    localStorage.setItem('pinakes-media-' + profile + '-ultimo', String(id));
  }, { profile: q.profilo, id: b.id });
  const request = app.waitForRequest(r => r.url().endsWith('/fill-media'));
  await app.open('/sistemare');
  expect((await request).url()).toBe(lib.url + 'api/books/' + c.id + '/fill-media');
  await card(app).locator('[data-ferma]').click();
  await expect(card(app).locator('summary')).toContainText('Interrotto');
  await lib.api('PUT', '/settings', { completa_automatico: '0' });
});
