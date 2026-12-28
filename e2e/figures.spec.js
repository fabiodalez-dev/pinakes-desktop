// Every number of the statistics is what one finds after clicking it.
const { test, expect } = require('./lib.js');
test.describe.configure({ mode: 'serial' });
const y = new Date().getFullYear(), results = app => app.locator('main .testa p, main p[role=status]').filter({ hasText: 'Risultati' }).first();
const n = s => +s.replace(/\D/g, '');

test('a library with something of everything', async ({ lib }) => {
  const g = (await lib.api('POST', '/genres', { nome: 'Romanzo' })).id, s = (await lib.api('POST', '/shelves', { stanza: 'Studio', scaffale: 'A' })).id;
  const add = b => lib.api('POST', '/books', b);
  const a = await add({ titolo: 'Uno', autori: [{ nome: 'Ada Neri' }], editori: ['Einaudi'], genere_id: g, posizione_id: s, anno_pubblicazione: 1981, lingua: 'Italiano', classificazione_dewey: '853', prezzo: 10, data_acquisizione: `${y}-01-05`, collana: 'Prima', numero_serie: '1', stato_lettura: 'letto' });
  const b = await add({ titolo: 'Due', autori: [{ nome: 'Ada Neri' }], editori: ['Einaudi'], anno_pubblicazione: 1989, lingua: 'Francese', prezzo: 5, data_acquisizione: `${y - 2}-03-05`, collana: 'Prima', numero_serie: '3' });
  await add({ titolo: 'Tre', tipo_media: 'disco', anno_pubblicazione: 1720, data_acquisizione: `${y - 2}-07-05` });
  await add({ titolo: 'Quattro', isbn13: '9788845292613', classificazione_dewey: '510', data_acquisizione: `${y}-01-09` });
  await add({ titolo: 'Desiderato', is_desiderata: 1, prezzo: 99 });
  // something that left for good: it is no longer counted in the collection, and has figures of its own among the arrivals
  for (const [titolo, motivo, giorno, prezzo] of [['Venduto', 'venduto', `${y}-02-02`, 3], ['Perso', 'perso', `${y - 1}-05-05`, null]]) await lib.api('POST', `/books/${(await add({ titolo, prezzo: 7, data_acquisizione: `${y - 3}-02-02` })).id}/leave`, { motivo, giorno, prezzo });
  for (const [i, x] of [a, b, a].entries()) { const l = await lib.api('POST', '/loans', { libro_id: x.id, persona: i ? 'Bruno' : 'Marta', data_prestito: `${y - 1}-0${i + 1}-01`, data_scadenza: `${y - 1}-0${i + 1}-10` }); if (i < 2) await lib.api('POST', `/loans/${l.id ?? (await lib.api('GET', '/loans?stato=aperti&libro=' + x.id)).items[0].id}/return`, { data: `${y - 1}-0${i + 1}-15` }); }
});
for (const p of ['', '/arrivi', '/prestiti', '/schede', `?dal=${y}-01-01&al=${y}-12-31`, `/arrivi?dal=${y - 2}-01-01&al=${y - 2}-12-31`, `/prestiti?dal=${y - 1}-02-01&al=${y - 1}-12-31`, '?media=disco']) test(`/statistiche${p}: each number is what it leads to`, async ({ app }) => {
  await app.open('/statistiche' + p);
  const said = await app.locator('main').evaluate(m => {
    const l = [];
    m.querySelectorAll('.barre li').forEach(x => l.push([x.querySelector('a').hash, x.lastElementChild.textContent]));
    m.querySelectorAll('.cifre a').forEach(a => /\d,\d/.test(a.querySelector('b').textContent) || l.push([a.hash, a.querySelector('b').textContent]));
    m.querySelectorAll('.mancanze a').forEach(a => l.push([a.hash, a.querySelector('b').textContent]));
    m.querySelectorAll('.grafico').forEach(g => /Spesa/.test(g.textContent) || g.querySelectorAll('tbody tr').forEach(r => { const a = r.querySelector('a'); if (a) l.push([a.hash, r.querySelector('td').textContent]); }));
    m.querySelectorAll('#spese tbody a').forEach(a => l.push([a.hash, a.closest('td').cellIndex ? a.textContent : a.closest('tr').cells[1].textContent]));
    return l;
  });
  expect(said.length).toBeGreaterThan(3);
  for (const [to, num] of said) {
    await app.open(to.slice(1));
    await expect(results(app), to).toHaveText(new RegExp(`Risultati: ${n(num)}(\\D|$)`));
  }
});
test('the series of the figures are the ones of their pages', async ({ app }) => {
  await app.open('/statistiche/collane');
  await expect(app.locator('main tbody tr')).toHaveText(/Prima\s*2 su 3 · Stima\s*1 su 2\s*1/);
  await app.locator('.cifre a', { hasText: 'con numeri mancanti' }).click();
  await expect(results(app)).toHaveText('Risultati: 1');
  await app.locator('.gruppo a').first().click();
  await expect(app.locator('#mancano')).toContainText('Manca il numero 2');
});
test('the period is chosen, a column is clicked, the numbers are taken away', async ({ app }) => {
  await app.open('/statistiche');
  await expect(app.locator('.cifre li').first()).toContainText('4');
  await app.getByLabel('Periodo').selectOption('anno');
  await expect(app.locator('.cifre li').first()).toContainText('2');
  await expect(app.getByLabel('Periodo')).toHaveValue('anno');
  await app.getByLabel('Periodo').selectOption('mie');
  await expect(app.getByLabel('Dal', { exact: true })).toBeFocused();
  const csv = (await app.save_(() => app.getByRole('button', { name: 'Esporta i numeri' }).click())).toString();
  expect(csv).toContain('Romanzo'); expect(csv).not.toContain('Francese');
  await app.open('/statistiche/arrivi');
  await app.locator('.grafico rect[data-vai]').first().click();
  await expect(app).toHaveURL(/#\/libri\?.*entrati_da=/);
  // on paper only the figures stay
  await app.open('/statistiche'); await app.emulateMedia({ media: 'print' });
  await expect(app.locator('#side')).toBeHidden(); await expect(app.locator('#capitoli')).toBeHidden(); await expect(app.locator('.barre').first()).toBeVisible();
});
test('the keyboard stays where somebody went after the page was drawn again, however late the page gives it back', async ({ app }) => {
  await app.clock.install();
  await app.open('/statistiche');
  const period = app.getByLabel('Periodo'), old = await period.elementHandle();
  // the clock of the page stands still: the page is drawn again, and what gives the keyboard back to the choice just made has not run yet
  await app.clock.pauseAt(new Date(Date.now() + 60000));
  await period.selectOption('anno');
  await expect.poll(() => old.evaluate(e => e.isConnected)).toBe(false);
  await period.selectOption('mie');
  const from = app.getByLabel('Dal', { exact: true });
  await expect(from).toBeFocused();
  await app.clock.runFor(2000);
  await expect(from).toBeFocused();
});
test('a period written by hand counts when its dates are whole, not at every digit of a year', async ({ app, browserName, headless }) => {
  // the engine Playwright has for Linux without a window leaves the box of a date empty: the one of the program is tried by the CI in a window
  test.skip(browserName === 'webkit' && process.platform === 'linux' && headless, 'no parts of a date to write in');
  await app.open('/statistiche');
  await app.getByLabel('Periodo').selectOption('mie');
  const from = app.getByLabel('Dal', { exact: true }), to = app.getByLabel('Al', { exact: true });
  await expect(from).toBeFocused();
  // Chromium goes on to the next part of a date by itself, WebKit with Tab
  const write = async s => { for (const [i, part] of s.split('/').entries()) { if (i && browserName === 'webkit') await app.keyboard.press('Tab'); for (const k of part) await app.keyboard.press(k); } };
  // and Chromium stops at the button of the calendar on its way out of the field
  const leave = async () => { const was = await app.evaluate(() => document.activeElement.name); do await app.keyboard.press('Tab'); while (await app.evaluate(n => document.activeElement.name === n, was)); };
  await write('01/01/2');
  await app.waitForTimeout(500);
  await expect(app).toHaveURL(/#\/statistiche$/);
  await expect(from).toBeFocused();
  await write(String(y - 2).slice(1));
  await expect(from).toHaveValue(`${y - 2}-01-01`);
  // from one date to the other nothing moves: the two are a period together
  await leave();
  await expect(to).toBeFocused();
  // a day that is also a month: some systems write one first, some the other
  await write(`12/12/${y - 2}`);
  await app.waitForTimeout(500);
  await expect(app).toHaveURL(/#\/statistiche$/);
  await app.keyboard.press('Enter');
  await expect(app).toHaveURL(new RegExp(`dal=${y - 2}-01-01&al=${y - 2}-12-12`));
  await expect(app.locator('.cifre li').first()).toContainText('2');
  await expect(app.getByLabel('Al', { exact: true })).toBeFocused();
});
test('the reading of a year keeps its old address', async ({ app }) => {
  await app.open(`/statistiche?anno=${y}`);
  await expect(app.locator('#anno')).toBeVisible();
  await app.locator('#capitoli').getByRole('link', { name: 'Letture' }).click();
  await expect(app.locator('#anno')).toBeVisible();
});

test('an online index alone cannot prove a complete series', async ({ app, lib }) => {
  let series;
  for (const [i, titolo] of ['Il visconte dimezzato', 'Il barone rampante', 'Il cavaliere inesistente'].entries()) {
    series = (await lib.api('POST', '/books', { titolo, collana: 'I nostri antenati', numero_serie: String(i + 1) })).collana_id;
  }
  expect((await lib.api('POST', '/series/' + series + '/index', { automatico: true })).salvato).toBe(true);
  await app.open('/statistiche/collane');
  const complete = app.locator('.cifre a', { hasText: 'senza mancanze' }).locator('b');
  const row = app.locator('main tbody tr', { hasText: 'I nostri antenati' });
  await expect(row).toContainText('3 su 3 · Stima');
  await expect(complete).toHaveText('0');
  await lib.api('PUT', '/series/' + series, { volumi: 3 });
  await app.reload();
  await expect(complete).toHaveText('1');
  await expect(row).not.toContainText('Stima');
});

test('a calendar review compares periods and saves only its chosen page or quotation', async ({ app, lib }) => {
  const item = await lib.api('POST', '/books', { titolo: 'La pioggia', data_acquisizione: '2024-02-08', stato_lettura: 'letto', date_read: '2024-02-29' });
  await lib.api('POST', '/books', { titolo: 'Il diario nascosto', data_acquisizione: '2024-02-08', non_pubblicare: 1 });
  for (const [citazione, testo] of [[1, 'Una pagina'], [0, 'Riservato']]) await lib.api('POST', '/books/' + item.id + '/notes', { citazione, testo, quando: '2024-02-15' });
  await app.open('/statistiche/resoconto?mesi=1&dal=2024-02-09&media=libro');
  const box = app.locator('.resoconto');
  await expect(box.locator('[name=al]')).toHaveValue('2024-02-29');
  await expect(box.locator('.volume')).toHaveCount(1);
  await expect(box).toContainText('La pioggia');
  const pic = async trigger => {
    await trigger.click();
    const png = await app.save_(() => app.locator('dialog .azioni .p').click());
    expect([png.readUInt32BE(16), png.readUInt32BE(20)]).toEqual([1440, 1440]);
  };
  await pic(box.locator('[data-mosaico]'));
  await box.locator('[data-gruppo=citazioni]').click();
  await expect(box).toContainText('Una pagina');
  await expect(box).not.toContainText('Riservato');
  await pic(box.locator('[data-frase]'));
  await box.locator('[data-gruppo=arrivi]').click();
  await expect(box).not.toContainText('Il diario nascosto');
  await box.locator('[name=mesi]').selectOption('3');
  await box.getByRole('button', { name: 'Applica' }).click();
  await expect(app).toHaveURL(/mesi=3/);
  await expect(box.locator('[name=dal]')).toHaveValue('2024-01-01');
  await expect(box.locator('[name=al]')).toHaveValue('2024-03-31');
  await box.getByRole('link', { name: 'Precedente' }).click();
  await expect(box.locator('[name=dal]')).toHaveValue('2023-10-01');
  await app.setViewportSize({ width: 390, height: 800 });
  expect(await app.locator('main').evaluate(el => el.scrollWidth - el.clientWidth)).toEqual(0);
});

test('the pages of a review are turned from the keyboard without losing the place', async ({ app, lib }) => {
  for (let i = 0; i < 50; i++) await lib.api('POST', '/books', { titolo: `Arrivo ${i}`, data_acquisizione: '2019-05-10' });
  await app.open('/statistiche/resoconto?mesi=1&dal=2019-05-01');
  const box = app.locator('.resoconto [data-periodo]'), on = name => box.getByRole('button', { name });
  await app.locator('[data-gruppo=arrivi]').click();
  await on('Successivo').focus();
  await app.keyboard.press('Enter');
  await expect(box.getByRole('status')).toHaveText(/^25–48/);
  await expect(on('Successivo')).toBeFocused();
  await app.keyboard.press('Enter');
  // on the last page the button used is gone: the other one takes the focus
  await expect(box.getByRole('status')).toHaveText(/^49–50/);
  await expect(on('Precedente')).toBeFocused();
  await app.keyboard.press('Enter');
  await expect(on('Precedente')).toBeFocused();
  await app.keyboard.press('Enter');
  await expect(box.getByRole('status')).toHaveText(/^1–24/);
  await expect(on('Successivo')).toBeFocused();
});
