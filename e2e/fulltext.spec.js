const fs = require('node:fs'), path = require('node:path');
const { test, expect, sheet } = require('./lib.js');
test.describe.configure({ mode: 'serial' });

const ids = {};
/** Reads the files that are left, as the window does by itself. */
const read = async lib => { for (let i = 0; i < 200; i++) if ((await lib.api('POST', '/digital/index/step')).finito) return; throw new Error('the reading never ends'); };
const inside = app => app.frameLocator('.pagina-libro iframe').locator('body');

test('words written in a book are found from the catalogue and open the reader where they are', async ({ app, lib }) => {
  ids.b = (await lib.api('POST', '/books', { titolo: 'Le avventure di Pinocchio', autori: [{ nome: 'Carlo Collodi' }] })).id;
  ids.f = (await lib.api('POST', '/digital', { libro_id: ids.b, percorso: sheet('pinocchio.epub') })).id;
  await lib.api('POST', '/books', { titolo: 'Un libro di carta' });
  await read(lib);
  // no record is called like this: the catalogue says where else the words are
  await app.open('/catalogo?q=' + encodeURIComponent('pezzo di legno'));
  const link = app.locator('#nel-testo a');
  await expect(link).toHaveText('Nel testo dei libri: 1');
  await link.click();
  await expect(app.locator('h1')).toHaveText('Nel testo dei libri');
  await expect(app.locator('.esiti')).toHaveText('Risultati: 1');
  // the number beside the name is what the page shows
  await expect(app.locator('.brani > li')).toHaveCount(1);
  const record = app.locator('.brani > li').first();
  await expect(record.locator('.di')).toContainText('Le avventure di Pinocchio');
  await expect(record.locator('.di')).toContainText('Carlo Collodi');
  await expect(record.locator('.di')).toHaveAttribute('href', `#/scheda/${ids.b}`);
  await expect(record.locator('mark', { hasText: 'pezzo di legno' }).first()).toBeVisible();
  await expect(record.locator('ul li').first()).toContainText('Sezione');
  await record.locator('ul a').first().click();
  // the reader opens at that chapter, with its own search already made and the words lit
  await expect(app.locator('.leggio')).toBeVisible();
  await expect(app.getByRole('searchbox', { name: 'Cerca nel libro' })).toHaveValue('pezzo di legno');
  await expect(app.locator('#trovati button').first()).toBeVisible();
  await expect(inside(app).locator('mark.qui').first()).toHaveText(/pezzo di legno/i);
  await expect(inside(app).locator('mark.qui').first()).toBeInViewport();
});

test('where the library is kept the same search leads to the records one can change', async ({ app }) => {
  await app.open('/libri?q=' + encodeURIComponent('"pezzo di legno"'));
  await expect(app.locator('#nel-testo a')).toHaveText('Nel testo dei libri: 1');
  await app.locator('#nel-testo a').click();
  await expect(app.locator('h1')).toHaveText('Nel testo dei libri');
  await expect(app.locator('.brani .di')).toHaveAttribute('href', `#/libro/${ids.b}`);
  // another question from the page itself: the beginning of a word, without its accent
  await app.getByRole('searchbox', { name: 'Cerca nel testo dei libri' }).fill('falegnam');
  await app.getByRole('button', { name: 'Cerca', exact: true }).click();
  await expect(app.locator('.brani mark').first()).toHaveText(/^falegnam/i);
  await app.getByRole('searchbox', { name: 'Cerca nel testo dei libri' }).fill('zz');
  await app.getByRole('button', { name: 'Cerca', exact: true }).click();
  await expect(app.locator('.vuoto')).toContainText('Scrivi almeno tre lettere');
  await app.getByRole('searchbox', { name: 'Cerca nel testo dei libri' }).fill('supercalifragilistico');
  await app.getByRole('button', { name: 'Cerca', exact: true }).click();
  await expect(app.locator('.vuoto')).toHaveText('Nessun libro digitale contiene queste parole.');
  // a search of the catalogue that finds nothing in the files says nothing about them
  await app.open('/libri?q=supercalifragilistico');
  await expect(app.locator('#esito')).toBeVisible();
  await expect(app.locator('#nel-testo')).toHaveCount(0);
});

test('what a book says is shown as words, whatever it looks like', async ({ app, lib }) => {
  const p = path.join(lib.dir, 'furbo.fb2');
  fs.writeFileSync(p, '<?xml version="1.0" encoding="UTF-8"?><FictionBook xmlns="http://www.gribuser.ru/xml/fictionbook/2.0"><description><title-info><author><first-name>Ada</first-name><last-name>Neri</last-name></author><book-title>Il libro furbo</book-title><lang>it</lang></title-info></description><body><section><p>Il &lt;img src=x onerror="document.title=\'preso\'"&gt; &lt;b&gt;drago&lt;/b&gt; vola sopra la valle.</p></section></body></FictionBook>');
  const b = (await lib.api('POST', '/books', { titolo: 'Il libro furbo' })).id;
  await lib.api('POST', '/digital', { libro_id: b, percorso: p });
  // nobody read it yet: the page does, and shows what it finds when the reading is over
  await app.open('/testo?q=drago');
  const hit = app.locator('.brani ul li').first();
  await expect(hit.locator('mark')).toHaveText('drago');
  await expect(hit).toContainText('<img src=x onerror="document.title=\'preso\'"> <b>drago</b> vola');
  await expect(app.locator('.brani img[onerror], .brani b:not(.di b)')).toHaveCount(0);
  expect(await app.title()).not.toBe('preso');
  // a format the reader does not open is found, and is not a way into the reader
  await expect(hit.locator('a')).toHaveCount(0);
  await expect(hit).toContainText('FB2');
});

test('a page of a PDF is found with its number', async ({ app, lib }) => {
  const b = (await lib.api('POST', '/books', { titolo: 'Commedia', autori: [{ nome: 'Dante Alighieri' }] })).id;
  ids.pdf = (await lib.api('POST', '/digital', { libro_id: b, percorso: sheet('dante.pdf') })).id;
  await read(lib);
  await app.open('/testo?q=' + encodeURIComponent('"mezzo del cammin"'));
  const hit = app.locator('.brani ul li').first();
  await expect(hit.locator('mark')).toHaveText('mezzo del cammin');
  await expect(hit).toContainText('Pagina 2');
  await expect(hit.locator('a')).toHaveAttribute('href', `#/leggi/${ids.pdf}?parte=1&cerca=mezzo%20del%20cammin`);
  await hit.locator('a').click();
  await expect(app.locator('.leggio')).toBeVisible();
  await expect(app.getByRole('searchbox', { name: 'Cerca nel libro' })).toHaveValue('mezzo del cammin');
});

test('on a narrow window the passage is lit without a panel in the way', async ({ app, lib }) => {
  await app.setViewportSize({ width: 390, height: 800 });
  const hit = (await lib.api('GET', '/digital/search?q=' + encodeURIComponent('"pezzo di legno"'))).items[0].passi[0];
  await app.open(`/leggi/${hit.file}?parte=${hit.parte}&cerca=${encodeURIComponent(hit.trova)}`);
  await expect(inside(app).locator('mark.qui').first()).toHaveText(/pezzo di legno/i);
  await expect(app.getByRole('searchbox', { name: 'Cerca nel libro' })).toBeHidden();
});

test('the settings say how far the reading is, start it again and switch it off', async ({ app, lib }) => {
  await app.open('/impostazioni?s=testi');
  const box = app.locator('#testi');
  await expect(box.locator('#stato-testi')).toContainText('3 di 3 file');
  await expect(box.locator('#stato-testi')).toContainText('KB');
  await box.getByRole('button', { name: 'Ricostruisci' }).click();
  await expect(box.locator('#stato-testi')).toContainText('3 di 3 file');
  await expect.poll(async () => (await lib.api('GET', '/digital/search?q=drago&conta=1')).total).toBe(1);
  await box.getByRole('checkbox', { name: 'Cerca anche nel testo dei libri digitali' }).uncheck();
  await expect(box.locator('#stato-testi')).toContainText('spenta');
  await expect(box.getByRole('button', { name: 'Ricostruisci' })).toBeHidden();
  expect(fs.existsSync(path.join(lib.dir, 'testi.db'))).toBe(false);
  // switched off, the catalogue does not offer it and the page says why it is empty
  await app.open('/libri?q=' + encodeURIComponent('pezzo di legno'));
  await expect(app.locator('#esito')).toBeVisible();
  await expect(app.locator('#nel-testo')).toHaveCount(0);
  await app.open('/testo?q=drago');
  await expect(app.locator('.vuoto')).toContainText('La ricerca nel testo dei libri è spenta.');
  await app.getByRole('link', { name: 'Apri le impostazioni' }).click();
  await app.locator('#testi').getByRole('checkbox', { name: 'Cerca anche nel testo dei libri digitali' }).check();
  await expect(app.locator('#testi #stato-testi')).toContainText('3 di 3 file');
  await expect.poll(async () => (await lib.api('GET', '/digital/search?q=drago&conta=1')).total).toBe(1);
});
