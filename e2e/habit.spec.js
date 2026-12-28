// The habit of every day and «In questo giorno»: the cards of the overview, the calendar among the figures of reading, the sittings behind every number.
const AxeBuilder = require('@axe-core/playwright').default;
const { test, expect } = require('./lib');
test.describe.configure({ mode: 'serial' });
const iso = d => new Date(d - d.getTimezoneOffset() * 6e4).toISOString().slice(0, 10), back = n => { const d = new Date(); d.setDate(d.getDate() - n); return iso(d); };
const today = back(0);
// the same day of other years: the twenty-ninth of February has one every four
const years = n => `${+today.slice(0, 4) - (today.endsWith('02-29') ? 4 : 1) * n}${today.slice(4)}`, ago = n => today.endsWith('02-29') ? 4 * n : n;
const ids = {};
const card = app => app.locator('#abitudine'), day = app => app.locator('#questo-giorno');
const wrong = async page => (await new AxeBuilder({ page }).withTags(['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22aa', 'best-practice']).disableRules(['region']).analyze()).violations.map(v => `${v.id} (${v.impact}): ${v.nodes.slice(0, 3).map(n => n.target.join(' ')).join(' | ')}`);
const still = async app => { await app.waitForTimeout(150); await app.waitForFunction(() => document.getAnimations().every(a => a.playState !== 'running' || a.effect.getComputedTiming().iterations === Infinity)); };
/** Writes what was read today from the card of the overview. */
const write = async (app, title, n) => { const c = card(app); await c.getByLabel('Titolo').selectOption({ label: title }); await c.getByLabel('Aggiungi la lettura di oggi').fill(String(n)); await c.getByRole('button', { name: 'Aggiungi' }).click(); await app.toast('Sessione aggiunta.'); };
const sittings = async (lib, q = '') => (await lib.api('GET', '/sessions' + q)).total;

test.beforeAll(async ({ lib }) => {
  ids.b = (await lib.api('POST', '/books', { titolo: 'Il barone rampante', autori: [{ nome: 'Italo Calvino' }], stato_lettura: 'in_lettura', numero_pagine: 300 })).id;
  ids.d = (await lib.api('POST', '/books', { titolo: 'Kind of Blue', tipo_media: 'disco', stato_lettura: 'in_lettura' })).id;
});

test('with no goal and nothing read the overview says nothing of the day', async ({ app }) => {
  await app.open('/');
  await expect(app.locator('.lettura article')).toHaveCount(2);
  await expect(app.locator('.giornata')).toHaveCount(0);
  await app.open('/statistiche/letture');
  await expect(card(app).getByRole('button', { name: 'Scegli una meta' })).toBeVisible();
  await expect(card(app).locator('.grafico')).toHaveCount(0);
});

test('with sittings and no goal the card shows the days in a row and offers a goal in one line', async ({ app, lib }) => {
  for (const n of [2, 1]) await lib.api('POST', `/books/${ids.b}/sessions`, { giorno: back(n), pagine: 30 });
  await app.open('/');
  await expect(card(app).locator('.oggi')).toHaveText('Oggi: 0 pagine · 2 giorni di fila');
  await expect(card(app).locator('progress')).toHaveCount(0);
  await expect(day(app)).toHaveCount(0);
  await card(app).getByRole('button', { name: 'Scegli una meta' }).click();
  const d = app.locator('dialog[open]');
  await expect(d.getByLabel('Unità')).toHaveValue('pagine');
  // a goal that cannot be is refused in words, and the dialog stays
  await d.getByLabel('Quanto al giorno').fill('99999');
  await d.getByRole('button', { name: 'Salva' }).click();
  await expect(d.getByRole('alert')).toHaveText('Valore non valido.');
  await d.getByLabel('Quanto al giorno').fill('30');
  await d.getByLabel('Promemoria alle').fill('21:30');
  await d.getByRole('button', { name: 'Salva' }).click();
  await app.toast('Salvato.');
  await expect(card(app).locator('.oggi')).toHaveText('Oggi: 0 di 30 pagine · 2 giorni di fila');
  await expect(card(app).getByRole('progressbar', { name: 'Oggi mancano 30 pagine' })).toHaveAttribute('value', '0');
  await expect(card(app).getByRole('button', { name: 'Cambia la meta' })).toBeFocused();
});

test('what was read today is written from the card, counts at once and can be undone', async ({ app, lib }) => {
  await app.open('/');
  const c = card(app);
  // what is heard is counted in minutes, a book in the unit of the goal
  await c.getByLabel('Titolo').selectOption({ label: 'Kind of Blue' });
  await expect(c.getByLabel('Unità')).toHaveValue('minuti');
  await write(app, 'Il barone rampante', 24);
  await expect(c.locator('.oggi')).toHaveText('Oggi: 24 di 30 pagine · 2 giorni di fila');
  await expect(c.getByRole('progressbar', { name: 'Oggi mancano 6 pagine' })).toHaveAttribute('value', '24');
  await expect(c.getByLabel('Aggiungi la lettura di oggi')).toBeFocused();
  expect(await sittings(lib, `?giorno=${today}`)).toBe(1);
  await app.locator('#toasts').getByRole('button', { name: 'Annulla' }).click();
  await app.toast('Annullato: Sessione aggiunta.');
  await expect(c.locator('.oggi')).toHaveText('Oggi: 0 di 30 pagine · 2 giorni di fila');
  expect(await sittings(lib, `?giorno=${today}`)).toBe(0);
  // the day that reaches its goal is one more in the row, and nothing is made of it
  await write(app, 'Il barone rampante', 30);
  await expect(c.locator('.oggi')).toHaveText('Oggi: 30 di 30 pagine · 3 giorni di fila');
  await expect(c.getByRole('progressbar', { name: 'Meta di oggi raggiunta' })).toHaveAttribute('value', '30');
  // minutes of listening are reckoned in pages, and the card says so
  await expect(c.locator('.nota')).toHaveCount(0);
  await c.getByLabel('Titolo').selectOption({ label: 'Kind of Blue' });
  await c.getByLabel('Aggiungi la lettura di oggi').fill('20');
  await c.getByRole('button', { name: 'Aggiungi' }).click();
  await expect(c.locator('.nota')).toHaveText('Le pagine di oggi sono in parte stimate dai minuti, al ritmo di lettura.');
  await app.locator('#toasts').getByRole('button', { name: 'Annulla' }).last().click();
  await expect(c.locator('.nota')).toHaveCount(0);
  expect(await sittings(lib)).toBe(3);
  // undone from another page, the sitting goes and that page is not drawn over
  await write(app, 'Kind of Blue', 20);
  await app.evaluate(d => { location.hash = `#/statistiche?sedute=1&giorno=${d}`; }, today);
  await expect(app.locator('main h1')).toHaveText('Sessioni di lettura');
  // a total is said when there is something of it: pages and time here, pages alone elsewhere
  await expect(app.locator('main .cifre')).toHaveText('2sessioni1giorno30pagine20 mindi lettura');
  await app.locator('#toasts').getByRole('button', { name: 'Annulla' }).last().click();
  await app.toast('Annullato: Sessione aggiunta.');
  await expect.poll(() => sittings(lib)).toBe(3);
  await app.waitForTimeout(400);
  await expect(app.locator('main h1')).toHaveText('Sessioni di lettura');
});

test('every number leads to the sittings it counts', async ({ app }) => {
  await app.open('/');
  await card(app).getByRole('link', { name: '3 giorni di fila' }).click();
  await expect(app.locator('main h1')).toHaveText('Sessioni di lettura');
  await expect(app).toHaveURL(new RegExp(`sedute=1&dal=${back(2)}&al=${today}`));
  await expect(app.locator('main tbody tr')).toHaveCount(3);
  await expect(app.locator('main .cifre')).toHaveText('3sessioni3giorni90pagine');
  await expect(app.getByLabel('Dal', { exact: true })).toHaveValue(back(2));
  // one day of the week of the period, then the period made shorter by hand
  await app.getByLabel('Giorno della settimana').selectOption(String((new Date().getDay() + 6) % 7 + 1));
  await expect(app.locator('main tbody tr')).toHaveCount(1);
  await expect(app.getByLabel('Giorno della settimana')).toBeFocused();
  await app.getByLabel('Giorno della settimana').selectOption('');
  await app.getByLabel('Al', { exact: true }).fill(back(1));
  await expect(app.locator('main tbody tr')).toHaveCount(2);
  await app.getByRole('link', { name: 'Tutte le sessioni' }).click();
  await expect(app.locator('main tbody tr')).toHaveCount(3);
  await expect(app.getByRole('link', { name: 'Tutte le sessioni' })).toHaveCount(0);
  await app.locator('main tbody a').first().click();
  await expect(app).toHaveURL(new RegExp(`#/libro/${ids.b}$`));
  await app.open('/');
  await card(app).getByRole('link', { name: 'Oggi: 30 di 30 pagine' }).click();
  await expect(app.locator('main tbody tr')).toHaveCount(1);
  // a period with nothing in it says so
  await app.open(`/statistiche?sedute=1&giorno=${back(40)}`);
  await expect(app.locator('.vuoto h2')).toHaveText('Nessuna sessione');
});

test('the last weeks day by day among the figures of reading, with the runs and the days of the week', async ({ app, lib }) => {
  await app.open('/statistiche/letture');
  const s = card(app), weeks = s.locator('figure[data-nome="Pagine lette ogni giorno, ultime 26 settimane"]');
  await expect(s.locator('.cifre li')).toHaveText(['30pagine, oggi', '3giorni di fila', new RegExp('^3giorni, la serie più lunga')]);
  await expect(s).toContainText('Meta: 30 pagine al giorno. Promemoria alle 21:30.');
  await expect(weeks.locator('rect.s0')).toHaveCount(3);
  await expect(weeks.locator('rect.poco')).toHaveCount(0);
  // the drawing says itself in words and in a table, whose numbers are the way in for who has no mouse
  await expect(weeks.locator('svg')).toHaveAttribute('aria-label', /In tutto 90; il massimo è 30/);
  await weeks.locator('summary').click();
  await expect(weeks.locator('thead th')).toHaveCount(8);
  await expect(weeks.locator('tbody tr')).toHaveCount(26);
  await expect(weeks.locator('tbody td a')).toHaveText(['30', '30', '30']);
  await expect(s.locator('figure[data-nome="Pagine in media per giorno della settimana"] rect[data-vai]')).toHaveCount(3);
  for (const colorScheme of ['light', 'dark']) { await app.emulateMedia({ colorScheme }); await still(app); expect(await wrong(app), colorScheme).toEqual([]); }
  await app.emulateMedia({ colorScheme: 'light' });
  await weeks.locator('rect.s0').last().click();
  await expect(app).toHaveURL(new RegExp(`sedute=1&giorno=${today}$`));
  await expect(app.locator('main tbody tr')).toHaveCount(1);
  // a day under its goal is drawn empty, not in another colour alone, and the row of days stops at yesterday until today is over
  const { items } = await lib.api('GET', `/sessions?giorno=${today}`);
  await lib.api('PUT', `/sessions/${items[0].id}`, { pagine: 10 });
  await app.open('/statistiche/letture');
  await expect(weeks.locator('rect.poco')).toHaveCount(1);
  await expect(weeks.locator('rect.s0')).toHaveCount(2);
  await expect(s.locator('.cifre li').nth(1)).toHaveText('2giorni di fila');
  await expect(s.getByRole('progressbar', { name: 'Oggi mancano 20 pagine' })).toBeVisible();
  await expect(s.locator('.nota').first()).toContainText('Quadrato vuoto: è stato letto meno della meta.');
  // the goal in minutes: pages are reckoned at the pace of reading, and the figures say that they are
  await s.getByRole('button', { name: 'Cambia la meta' }).click();
  const d = app.locator('dialog[open]');
  await expect(d.getByLabel('Quanto al giorno')).toHaveValue('30');
  await expect(d.getByLabel('Promemoria alle')).toHaveValue('21:30');
  await d.getByLabel('Unità').selectOption('minuti');
  await d.getByLabel('Quanto al giorno').fill('1');
  await d.getByRole('button', { name: 'Salva' }).click();
  await expect(s).toContainText('Meta: 1 minuto al giorno.');
  await expect(s.locator('figure[data-nome="Minuti letti ogni giorno, ultime 26 settimane"]')).toBeVisible();
  await expect(s.locator('.nota', { hasText: '≈' })).toBeVisible();
  await lib.api('PUT', '/reading/habit', { unita: 'pagine', quanto: 30 });
  await lib.api('PUT', `/sessions/${items[0].id}`, { pagine: 30 });
});

test('this day in other years: a quotation of the diary, another when asked, and what happened', async ({ app, lib }) => {
  const said = ['Chi vuole guardare bene la terra deve tenersi alla distanza necessaria', 'Le imprese che si basano su una tenacia interiore devono essere mute e oscure'];
  for (const testo of said) await lib.api('POST', `/books/${ids.b}/notes`, { testo, citazione: 1, pagina: '77' });
  for (const titolo of ['Le città invisibili', 'Palomar', 'Marcovaldo']) ids[titolo] = (await lib.api('POST', '/books', { titolo, data_acquisizione: years(3) })).id;
  const then = new Date(years(2) + 'T12:00'); then.setDate(then.getDate() + 20);
  await lib.api('POST', `/books/${ids.Palomar}/readings`, { inizio: years(2), fine: iso(then) });
  await lib.api('POST', '/loans', { libro_id: ids.Marcovaldo, persona: 'Marta', data_prestito: years(1), data_scadenza: '' });
  await app.open('/');
  const c = day(app), quote = c.locator('blockquote');
  await expect(c.getByRole('heading', { name: 'In questo giorno' })).toBeVisible();
  const first = await quote.textContent();
  expect(said).toContain(first);
  await expect(c.locator('figcaption')).toHaveText('Il barone rampante · Italo Calvino · pagina 77');
  await expect(c.locator('figcaption a')).toHaveAttribute('href', `#/libro/${ids.b}`);
  await expect(c.locator('.ricordi li')).toHaveText([`${ago(2)} anni fa · Lettura iniziataPalomar`, `${ago(1)} ${ago(1) > 1 ? 'anni' : 'anno'} fa · Prestato a MartaMarcovaldo`, `${ago(3)} anni fa · Entrati in biblioteca3 titoli`]);
  // another one when asked: the keyboard stays on the button, and the day keeps the one it was left with
  await c.getByRole('button', { name: 'Un’altra citazione' }).click();
  await expect(quote).toHaveText(said.find(x => x !== first));
  await expect(c.getByRole('button', { name: 'Un’altra citazione' })).toBeFocused();
  await app.reload();
  await expect(quote).toHaveText(said.find(x => x !== first));
  await c.getByRole('button', { name: 'Anteprima dell’immagine' }).click();
  await expect(app.locator('dialog[open] canvas')).toBeVisible();
  await app.locator('dialog[open]').getByRole('button', { name: 'Annulla' }).click();
  // the titles that came in that day are the ones the collection lists
  await c.getByRole('link', { name: '3 titoli' }).click();
  await expect(app).toHaveURL(new RegExp(`#/libri\\?entrati_da=${years(3)}&entrati_a=${years(3)}`));
  await expect(app.locator('main .volume')).toHaveCount(3);
});

test('the two cards stand side by side, in both themes and on a narrow window', async ({ app }) => {
  await app.open('/');
  const [a, b] = [await card(app).boundingBox(), await day(app).boundingBox()];
  expect(Math.abs(a.y - b.y)).toBeLessThan(1); expect(Math.abs(a.height - b.height)).toBeLessThan(1);
  for (const colorScheme of ['light', 'dark']) { await app.emulateMedia({ colorScheme }); await still(app); expect(await wrong(app), colorScheme).toEqual([]); }
  await app.emulateMedia({ colorScheme: 'light' });
  await app.setViewportSize({ width: 390, height: 800 });
  for (const p of ['/', '/statistiche/letture', '/statistiche?sedute=1', '/impostazioni?s=giornata']) {
    await app.open(p);
    expect(await app.evaluate(() => document.documentElement.scrollWidth), p).toBeLessThanOrEqual(390);
  }
  await app.open('/');
  const [c, d] = [await card(app).boundingBox(), await day(app).boundingBox()];
  expect(d.y).toBeGreaterThanOrEqual(c.y + c.height);
  // what is touched in the cards answers a finger
  expect(await app.evaluate(() => [...document.querySelectorAll('.giornata :is(a[href], button, input:not([type=hidden]), select)')].filter(e => { const r = e.getBoundingClientRect(); return r.width < 24 || r.height < 24; }).map(e => e.outerHTML.slice(0, 80)))).toEqual([]);
  // on a narrow window the list of sittings keeps the names of its columns
  await app.open('/statistiche?sedute=1');
  await expect(app.locator('td[data-nome="Pagine"]').first()).toBeVisible();
});

test('the goal and the card of the day are choices of the settings', async ({ app, lib }) => {
  await app.open('/impostazioni?s=giornata');
  const box = app.locator('#giornata'), amount = box.getByRole('spinbutton', { name: 'Quanto al giorno' });
  await expect(amount).toHaveValue('30');
  await expect(box.getByLabel('Promemoria alle')).toHaveValue('21:30');
  await amount.fill('25');
  await expect(box.locator('.f:has([name=quanto]) > label .accanto')).toHaveText('Da salvare');
  await box.getByRole('button', { name: 'Salva', exact: true }).click();
  await expect(box.locator('.azioni .accanto')).toHaveText('Salvato');
  expect((await lib.api('GET', '/reading/habit')).meta).toEqual({ unita: 'pagine', quanto: 25 });
  // the unit is kept as it is chosen, of the goal there is
  await box.getByLabel('Unità').selectOption('minuti');
  await expect(box.locator('.f:has([name=unita]) .accanto')).toHaveText('Salvato');
  expect((await lib.api('GET', '/reading/habit')).meta).toEqual({ unita: 'minuti', quanto: 25 });
  // an hour that is none is refused beside its field
  await app.route('**/api/reading/habit', r => r.request().method() === 'PUT' ? r.fulfill({ status: 422, json: { error: 'Ora non valida.', data: { field: 'promemoria' } } }) : r.fallback());
  await amount.fill('26');
  await box.getByRole('button', { name: 'Salva', exact: true }).click();
  await expect(box.locator('.f:has([name=promemoria]) .err')).toHaveText('Ora non valida.');
  await app.unroute('**/api/reading/habit');
  await lib.api('PUT', '/reading/habit', { unita: 'pagine', quanto: 30 });
  // «In questo giorno» is put away and taken back
  await app.open('/impostazioni?s=giornata');
  const shown = box.getByLabel('In questo giorno: una citazione del diario e i ricordi della giornata');
  await expect(shown).toBeChecked();
  await shown.uncheck();
  await expect(box.locator('label:has([name=in_questo_giorno]) .accanto')).toHaveText('Salvato');
  await app.open('/');
  await expect(card(app)).toBeVisible();
  await expect(day(app)).toHaveCount(0);
  await app.open('/impostazioni?s=giornata');
  await expect(shown).not.toBeChecked();
  await shown.check();
  await expect(box.locator('label:has([name=in_questo_giorno]) .accanto')).toHaveText('Salvato');
  await app.open('/');
  await expect(day(app)).toBeVisible();
});

test('each one of the house has days of their own', async ({ app, lib }) => {
  const anna = (await lib.api('POST', '/readers', { nome: 'Anna' })).id;
  try {
    await lib.api('PUT', '/readers/now', { id: anna });
    await app.open('/');
    // nothing read and no goal: no card of reading; what came in and went out is of the library, readings and quotations of who made them
    await expect(day(app).locator('.ricordi li')).toHaveText([/Prestato a MartaMarcovaldo$/, /Entrati in biblioteca3 titoli$/]);
    await expect(card(app)).toHaveCount(0);
    await expect(day(app).locator('blockquote')).toHaveCount(0);
    // the reminder is of who keeps the library on this computer
    await app.open('/impostazioni?s=giornata');
    await expect(app.locator('#giornata').getByRole('spinbutton', { name: 'Quanto al giorno' })).toHaveValue('');
    await expect(app.locator('#giornata [name=promemoria]')).toHaveCount(0);
    await lib.api('POST', `/books/${ids.b}/sessions`, { minuti: 15 });
    await app.open('/');
    await expect(card(app).locator('.oggi')).toHaveText('Oggi: 15 minuti · 1 giorno di fila');
  } finally { await lib.api('PUT', '/readers/now', { id: null }); await lib.api('DELETE', `/readers/${anna}`); }
  await app.open('/');
  await expect(card(app).locator('.oggi')).toHaveText('Oggi: 30 di 30 pagine · 3 giorni di fila');
});
