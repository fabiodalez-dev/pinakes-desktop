// Periodicals, as somebody with a pile of magazines uses them: the mastheads, the grid of the numbers, what is missing.
const { test, expect } = require('./lib.js');
test.describe.configure({ mode: 'serial' });
const PIC = Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==', 'base64');
const PDF = { name: 'pagine.pdf', mimeType: 'application/pdf', buffer: Buffer.from('%PDF-1.4\n%prova\n') };
const day = n => new Date(Date.now() + n * 864e5).toISOString().slice(0, 10);
const field = (app, name) => app.locator(`#scheda [name=${name}]`);
const dialog = app => app.locator('dialog[open]');
let m, five; // the masthead, and its fifth number

test('a masthead is written, and the numbers of a year are prepared from its frequency', async ({ app, lib }) => {
  await app.open('/');
  await app.locator('#side').getByRole('link', { name: /^Emeroteca/ }).click();
  await expect(app.locator('.vuoto')).toContainText('Nessuna testata');
  await app.locator('.vuoto').getByRole('link', { name: 'Nuova testata' }).click();
  await field(app, 'titolo').fill('La Lanterna');
  await field(app, 'issn').fill('1234-5678');
  await field(app, 'periodicita').selectOption('mensile');
  await field(app, 'editori').fill('Edizioni del Molo; Porto Franco');
  await field(app, 'anno_inizio').fill('1987');
  await field(app, 'parole_chiave').fill('porti, viaggi');
  await field(app, 'note_private').fill('Regalo della zia');
  await app.getByRole('button', { name: 'Salva' }).click();
  // the check digit of the ISSN is wrong
  await expect(app.locator('#scheda')).toContainText('ISSN');
  await expect(app).toHaveURL(/nuova/);
  await field(app, 'issn').fill('12345679');
  await app.getByRole('button', { name: 'Salva' }).click();
  await expect(app.locator('main h1')).toHaveText('La Lanterna');
  m = +app.url().match(/(\d+)$/)[1];
  await expect(app.locator('aside')).toContainText('1234-5679');
  await expect(app.locator('aside')).toContainText('Edizioni del Molo, Porto Franco');
  await app.getByRole('button', { name: 'Prepara i numeri attesi' }).click();
  await dialog(app).locator('[name=anno]').fill('2020');
  await expect(app.locator('#prova')).toContainText('Numeri da creare: 12, dal 1 al 12.');
  expect((await lib.api('GET', `/periodicals/issues?testata=${m}`)).total).toBe(0);
  await dialog(app).getByRole('button', { name: 'Prepara' }).click();
  await expect(app.locator('.numeri button')).toHaveCount(12);
});

test('one click and a number has arrived; the click can be taken back', async ({ app, lib }) => {
  await app.open(`/emeroteca/${m}`);
  await app.locator('.numeri').getByRole('button', { name: /^n\. 5,/ }).click();
  await app.toast('n. 5: segnato arrivato.');
  await expect(app.locator('.numeri a')).toHaveCount(1);
  await expect(app.locator('.numeri a')).toBeFocused();
  await app.locator('#toasts').getByRole('button', { name: 'Annulla' }).click();
  await expect(app.locator('.numeri a')).toHaveCount(0);
  // the keyboard does the same
  await app.locator('.numeri').getByRole('button', { name: /^n\. 5,/ }).press('Enter');
  await expect(app.locator('.numeri a')).toHaveCount(1);
  // many at once, from the table
  for (const n of [1, 2, 3, 4]) await app.getByLabel(`Seleziona n. ${n}`, { exact: true }).check();
  await app.locator('#segna').selectOption('posseduto');
  await expect(app.locator('.numeri a')).toHaveCount(5);
  await expect(app.locator('#cardex')).toContainText('5 fascicoli · Ne mancano 7');
  await expect(app.locator('#annata')).toContainText('1-5; lac. 6-12');
  five = (await lib.api('GET', `/periodicals/issues?testata=${m}`)).items.find(f => f.numero === '5').id;
});

test('the list of what is missing says as many as the masthead, and can be worked through', async ({ app }) => {
  await app.open(`/emeroteca/${m}`);
  await app.getByRole('link', { name: 'Ne mancano 7' }).click();
  await expect(app.locator('.righe li')).toHaveCount(7);
  await app.getByRole('button', { name: 'Segna reclamato: n. 6' }).click();
  await expect(app.locator('.righe li', { hasText: 'n. 6' })).toContainText('Reclamato');
  await app.getByRole('button', { name: 'È arrivato: n. 7' }).click();
  await expect(app.locator('.righe li')).toHaveCount(6);
  await expect(app.locator('nav.chips')).toContainText('Mancano (6)');
  await app.locator('.righe').getByRole('link', { name: /n\. 6/ }).click();
  await expect(app.locator('aside')).toContainText('Reclamato il');
  await app.locator('#arrivato').click();
  await expect(app.locator('#arrivato')).toHaveCount(0);
  await expect(app.locator('.stato')).toHaveText('Posseduto');
});

test('an issue has its own page: cover, data, PDF, and the next one', async ({ app }) => {
  await app.open(`/emeroteca/fascicolo/${five}`);
  await app.locator('#copertina').setInputFiles({ name: 'c.png', mimeType: 'image/png', buffer: PIC });
  await expect(app.locator('.testata img')).toBeVisible();
  await app.locator('#carica').setInputFiles(PDF);
  await app.toast('File aggiunto.');
  expect((await app.save_(() => app.locator('#pdf').click())).toString()).toContain('%PDF-1.4');
  await app.locator('main').getByRole('link', { name: 'Modifica' }).click();
  await field(app, 'titolo').fill('I fari del Tirreno');
  await field(app, 'pagine').fill('132');
  await field(app, 'prezzo').fill('7,50');
  await field(app, 'condizione').selectOption('danneggiato');
  await field(app, 'stato').selectOption('prestato');
  await field(app, 'prestato_a').fill('Bruno');
  await app.getByRole('button', { name: 'Salva' }).click();
  await expect(app.locator('main h1')).toHaveText('n. 5 · I fari del Tirreno');
  await expect(app.locator('aside')).toContainText('Danneggiata');
  await expect(app.locator('aside')).toContainText('Bruno');
  await app.getByRole('link', { name: 'Fascicolo successivo' }).click();
  await expect(app.locator('main h1')).toHaveText('n. 6');
});

test('a loose issue is added by hand, and one held in the hand by its code', async ({ app }) => {
  await app.open(`/emeroteca/${m}`);
  await app.getByRole('link', { name: 'Aggiungi un fascicolo' }).click();
  await field(app, 'numero').fill('1');
  await field(app, 'anno').fill('2021');
  await field(app, 'codice').fill('9771234567898');
  await app.getByRole('button', { name: 'Salva' }).click();
  await expect(app.locator('main h1')).toHaveText('n. 1');
  await app.open('/emeroteca');
  await app.locator('#codice').click();
  await dialog(app).locator('[name=codice]').fill('977123456789802');
  await dialog(app).getByRole('button', { name: 'Cerca' }).click();
  await expect(app.locator('main h1')).toHaveText('Nuovo fascicolo');
  await expect(field(app, 'numero')).toHaveValue('2');
  await app.locator('#scheda').getByRole('link', { name: 'Annulla' }).click();
  await expect(app.locator('main h1')).toHaveText('La Lanterna');
});

test('a subscription warns before it ends, on the first page too, and is renewed', async ({ app }) => {
  await app.open('/emeroteca/abbonamenti');
  await app.locator('#nabb').click();
  await dialog(app).locator('[name=testata_id_]').pressSequentially('lant');
  await dialog(app).getByRole('option', { name: /La Lanterna/ }).click();
  await dialog(app).locator('[name=fornitore]').fill('L’edicola di sotto');
  await dialog(app).locator('[name=inizio]').fill(day(-350));
  await dialog(app).locator('[name=scadenza]').fill(day(10));
  await dialog(app).locator('[name=costo]').fill('40');
  await dialog(app).getByRole('button', { name: 'Salva' }).click();
  await expect(app.locator('#scadono')).toContainText('La Lanterna');
  await app.open('/');
  await app.locator('#scadono').getByRole('link', { name: 'La Lanterna' }).click();
  await app.getByRole('button', { name: /^Rinnova/ }).click();
  await app.toast('Rinnovato');
  await expect(app.locator('#scadono')).toHaveCount(0);
  // the period that ends stays as history beside the new one
  await expect(app.locator('.righe li')).toHaveCount(2);
  await expect(app.locator('.righe li', { hasText: 'Attivo' })).toHaveCount(1);
  await expect(app.locator('.righe li', { hasText: 'Concluso' })).toHaveCount(1);
});

test('an article is written with its people, found again, quoted and taken away', async ({ app, lib }) => {
  await app.open(`/emeroteca/fascicolo/${five}`);
  await app.getByRole('link', { name: 'Aggiungi un articolo' }).click();
  await field(app, 'titolo').fill('Il guardiano che leggeva Conrad');
  await field(app, 'pagine').fill('12-27');
  await app.locator('.ruolo input').first().fill('Olga Ferrante');
  await app.locator('#altro').click();
  await app.locator('.ruolo input').nth(1).fill('Lea Marchi');
  await app.locator('.ruolo select').nth(1).selectOption('illustratore');
  await field(app, 'abstract').fill('Trent’anni di quaderni tenuti in un faro.');
  // the issue says when: it is not asked twice
  await expect(field(app, 'anno')).toBeHidden();
  await app.getByRole('button', { name: 'Salva' }).click();
  await expect(app.locator('main h1')).toHaveText('Il guardiano che leggeva Conrad');
  await expect(app.locator('.fatti')).toHaveText('La Lanterna, 2020, n. 5, pp. 12-27');
  await expect(app.locator('#cita')).toContainText('Ferrante, O. (2020)');
  const ris = (await app.save_(() => app.locator('#ris').click())).toString();
  expect(ris).toContain('TI  - Il guardiano che leggeva Conrad');
  await app.locator('#carica').setInputFiles(PDF);
  await expect(app.locator('#senzapdf')).toBeVisible();
  // a clipping of a paper that is not kept
  await app.open('/emeroteca/articolo/nuovo');
  await field(app, 'titolo').fill('La piena');
  await field(app, 'testata_id_').fill('Gazzetta del Delta');
  await field(app, 'anno').fill('1951');
  await app.getByRole('button', { name: 'Salva' }).click();
  await expect(app.locator('.fatti')).toHaveText('Gazzetta del Delta, 1951');
  // words of the summary find it
  await app.open('/emeroteca/articoli');
  await expect(app.locator('.righe li')).toHaveCount(2);
  await app.locator('form.barra [name=q]').fill('quaderni faro');
  await app.locator('form.barra [name=q]').press('Enter');
  await expect(app.locator('.righe li')).toHaveCount(1);
  await expect(app.locator('.righe li')).toContainText('Olga Ferrante');
  expect((await lib.api('GET', '/periodicals/articles')).total).toBe(2);
});

test('the search of the books says what there is among the magazines', async ({ app, lib }) => {
  await lib.api('POST', '/books', { titolo: 'Il porto sepolto', autori: [{ nome: 'Olga Ferrante' }], editori: ['Edizioni del Molo'] });
  await app.open('/libri?q=lanterna');
  await app.locator('#nell-emeroteca').getByRole('link', { name: '1 testata' }).click();
  await expect(app.locator('.scaffale li')).toHaveCount(1);
  await app.open('/catalogo?q=guardiano');
  await app.locator('#nell-emeroteca').getByRole('link', { name: '1 articolo' }).click();
  await expect(app.locator('.righe li')).toHaveCount(1);
  const who = (await lib.api('GET', '/authors?q=ferrante')).items[0].id;
  await app.open(`/libri?autore=${who}`);
  await app.locator('#nell-emeroteca').getByRole('link', { name: '1 articolo' }).click();
  await expect(app.locator('main h1')).toHaveText('Articoli di Olga Ferrante');
  await expect(app.locator('.righe li')).toHaveCount(1);
  await app.open('/libri?q=sepolto');
  await expect(app.locator('#nell-emeroteca')).toHaveCount(0);
});

test('the browsing area is for leafing through: covers, years, articles, and nothing private', async ({ app }) => {
  await app.open('/catalogo');
  await app.locator('#parti').getByRole('link', { name: 'Emeroteca' }).click();
  await app.locator('.scaffale').last().getByRole('link', { name: /La Lanterna/ }).click();
  await expect(app.locator('main h1')).toHaveText('La Lanterna');
  await expect(app.locator('#annate .chip')).toHaveCount(2);
  await app.locator('#annate').getByRole('link', { name: /^2020/ }).click();
  // the number beside the year is what is seen under it
  await expect(app.locator('#annate .chip[aria-current] small')).toHaveText('7');
  await expect(app.locator('#annate .volume')).toHaveCount(7);
  await expect(app.locator('main')).not.toContainText('Regalo della zia');
  await app.locator('#annate').getByRole('link', { name: /n\. 5/ }).click();
  await expect(app.locator('main h1')).toHaveText('n. 5 · I fari del Tirreno');
  await expect(app.locator('main')).not.toContainText('Bruno');
  await expect(app.locator('main').getByRole('button', { name: /Elimina|Modifica|Cambia|arrivato/ })).toHaveCount(0);
  await app.locator('#aree [data-area=gestione]').click();
  await expect(app).toHaveURL(new RegExp(`#/emeroteca/fascicolo/${five}$`));
});

test('a weekly says the day, and a bound year is seen even without its single numbers', async ({ app, lib }) => {
  const w = (await lib.api('POST', '/periodicals', { titolo: 'L’Eco', periodicita: 'settimanale' })).id;
  await lib.api('POST', '/periodicals/issues', { testata_id: w, anno: 1968, numero: '13', data_pubblicazione: '1968-04-01' });
  await lib.api('POST', `/periodicals/${w}/years`, { anno: 1967, rilegata: 1, consistenza: 'Un volume' });
  await app.open(`/catalogo/emeroteca/${w}`);
  await expect(app.locator('#annate .volume')).toContainText('1 apr 1968');
  await app.locator('#annate').getByRole('link', { name: '1967' }).click();
  await expect(app.locator('#annate')).toContainText('Rilegata · Un volume');
  await lib.api('DELETE', `/periodicals/${w}`);
});

test('one issue is said as one, when it goes away with its masthead', async ({ app, lib }) => {
  const w = (await lib.api('POST', '/periodicals', { titolo: 'Numero unico' })).id;
  await lib.api('POST', '/periodicals/issues', { testata_id: w, anno: 1970, numero: '1' });
  await app.open(`/emeroteca/${w}`);
  await app.locator('#via').click();
  await expect(dialog(app)).toContainText('Viene eliminato anche 1 fascicolo, con copertina e PDF.');
  await dialog(app).getByRole('button', { name: 'Annulla' }).click();
  await lib.api('DELETE', `/periodicals/${w}`);
});
test('on a narrow window nothing sticks out', async ({ app }) => {
  await app.setViewportSize({ width: 420, height: 800 });
  for (const p of ['/emeroteca', `/emeroteca/${m}`, `/emeroteca/fascicolo/${five}`, '/emeroteca/mancano', '/emeroteca/abbonamenti', '/emeroteca/articoli', '/emeroteca/articolo/1', '/emeroteca/articolo/1/modifica', '/catalogo/emeroteca', `/catalogo/emeroteca/${m}`]) {
    await app.open(p);
    expect(await app.evaluate(() => document.documentElement.scrollWidth - innerWidth), p).toBeLessThanOrEqual(0);
  }
});

test('two mastheads that are one are joined', async ({ app, lib }) => {
  const other = (await lib.api('POST', '/periodicals', { titolo: 'Lanterna (la)' })).id;
  await lib.api('POST', '/periodicals/issues', { testata_id: other, anno: 1999, numero: '4' });
  await app.open(`/emeroteca/${m}`);
  await app.locator('#unisci').click();
  await dialog(app).locator('[name=altra_]').pressSequentially('lanterna');
  await dialog(app).getByRole('option', { name: /Lanterna \(la\)/ }).click();
  await dialog(app).getByRole('button', { name: 'Unisci' }).click();
  await expect(app.locator('.cardex')).toContainText('1999');
  await app.open('/emeroteca');
  await expect(app.locator('.scaffale li')).toHaveCount(1);
});

test('mastheads and issues go out as a sheet and come back; the articles outlive them', async ({ app, lib }) => {
  const out = async what => { await app.locator('#esp').click(); await dialog(app).locator('[name=cosa]').selectOption(what); return app.save_(() => dialog(app).getByRole('button', { name: 'Esporta' }).click()); };
  await app.open('/emeroteca');
  const heads = await out('testate'), issues = await out('fascicoli');
  expect((await out('kbart')).toString()).toContain('publication_title');
  await app.open(`/emeroteca/${m}`);
  await app.locator('#via').click();
  await dialog(app).getByRole('button', { name: 'Elimina' }).click();
  await app.toast('Eliminato.');
  // the article stays, and still knows where it came out
  await app.open('/emeroteca/articolo/1');
  await expect(app.locator('.fatti')).toHaveText('La Lanterna, 2020, n. 5, pp. 12-27');
  await app.open('/emeroteca');
  for (const [what, buffer, n] of [['testate', heads, 1], ['fascicoli', issues, 14]]) {
    await app.locator('#imp').click();
    await dialog(app).locator('[name=cosa]').selectOption(what);
    await dialog(app).locator('[type=file]').setInputFiles({ name: 'elenco.csv', mimeType: 'text/csv', buffer });
    await expect(app.locator('#prova')).toContainText(`Nuovi: ${n}.`);
    await dialog(app).getByRole('button', { name: 'Importa' }).click();
    await app.toast(`Importati: ${n}.`);
  }
  await expect(app.locator('.scaffale li')).toContainText('9 fascicoli');
});

test('a form left with something written asks first, and once saved lets go', async ({ app, lib }) => {
  const id = (await lib.api('POST', '/periodicals', { titolo: 'Da non perdere' })).id;
  const asks = async () => { await expect(dialog(app)).toContainText('Uscire senza salvare?'); await dialog(app).getByRole('button', { name: 'Annulla' }).click(); };
  await app.open(`/emeroteca/${id}/modifica`);
  await field(app, 'sottotitolo').fill('Scritto e non salvato');
  await app.locator('#side a[href="#/libri"]').click();
  await asks();
  await expect(field(app, 'sottotitolo')).toHaveValue('Scritto e non salvato');
  await app.getByRole('button', { name: 'Salva' }).click();
  await app.toast('Salvato.');
  await expect(app.locator('main')).toContainText('Scritto e non salvato');
  // the form of an issue, left by its own link
  await app.open(`/emeroteca/fascicolo/nuovo?testata=${id}`);
  await field(app, 'numero').fill('77');
  await app.locator('#scheda').getByRole('link', { name: 'Annulla' }).click();
  await asks();
  await app.getByRole('button', { name: 'Salva' }).click();
  await app.toast('Salvato.');
  // in the one of an article, a person taken off is a change like any other
  const art = (await lib.api('POST', '/periodicals/articles', { titolo: 'Con due firme', testata_id: id, autori: [{ nome: 'Ada Prima' }, { nome: 'Ugo Secondo' }] })).id;
  await app.open(`/emeroteca/articolo/${art}/modifica`);
  await app.locator('#ruoli .ruolo').last().getByRole('button', { name: 'Togli' }).click();
  await app.locator('#side a[href="#/libri"]').click();
  await asks();
  await app.getByRole('button', { name: 'Salva' }).click();
  await app.toast('Salvato.');
  expect((await lib.api('GET', `/periodicals/articles/${art}`)).autori.map(a => a.nome)).toEqual(['Ada Prima']);
});

test('renewing twice in a hurry is one renewal, and one that fails can be asked again', async ({ app, lib }) => {
  const id = (await lib.api('POST', '/periodicals', { titolo: 'Con abbonamento' })).id;
  await lib.api('POST', '/periodicals/subscriptions', { testata_id: id, fornitore: 'Edicola', inizio: day(-300), scadenza: day(10) });
  let sent = 0, free; const held = new Promise(ok => { free = ok; });
  // the first is refused (as for a field: nothing for the console), the second waits: what is pressed meanwhile must not become another request
  await app.route('**/api/periodicals/subscriptions/*/renew', async r => { if (++sent === 1) return r.fulfill({ status: 422, json: { error: 'Errore di prova.', data: { field: 'scadenza' } } }); await held; await r.continue(); });
  await app.open(`/emeroteca/${id}`);
  const renew = app.getByRole('button', { name: /^Rinnova/ });
  await renew.click();
  await app.toast('Errore di prova.');
  await expect(renew).toBeEnabled();
  await renew.evaluate(b => { b.click(); b.click(); });
  await expect(renew).toBeDisabled();
  free();
  await app.toast('Rinnovato');
  await expect(app.locator('.righe li', { hasText: 'Edicola' })).toHaveCount(2);
  expect(sent).toBe(2);
});

test('while a masthead is being deleted its button does not start again', async ({ app, lib }) => {
  const id = (await lib.api('POST', '/periodicals', { titolo: 'Da eliminare una volta' })).id;
  let sent = 0, free; const held = new Promise(ok => { free = ok; });
  await app.route(`**/api/periodicals/${id}`, async r => { if (r.request().method() !== 'DELETE') return r.continue(); sent++; await held; await r.continue(); });
  await app.open(`/emeroteca/${id}`);
  await app.locator('#via').click();
  await dialog(app).getByRole('button', { name: 'Elimina' }).click();
  await expect(app.locator('#via')).toBeDisabled();
  free();
  await app.toast('Eliminato.');
  expect(sent).toBe(1);
});
