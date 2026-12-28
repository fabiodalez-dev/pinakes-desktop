// Lending as it happens at home: put off, asked back, waited for, seen in a month, printed; and what is of others.
const { test, expect } = require('./lib.js');
test.describe.configure({ mode: 'serial' });
const dlg = app => app.locator('dialog'), rows = app => app.locator('main table.tab tbody tr'), ids = {};
const day = n => { const d = new Date(Date.now() + n * 864e5); return new Date(d - d.getTimezoneOffset() * 6e4).toISOString().slice(0, 10); };

test('filters find a loan by person, kind and days', async ({ app, lib }) => {
  await lib.api('POST', '/people', { nome: 'Marta', contatti: 'marta@example.org', gruppi: ['Famiglia'] });
  const lend = async (k, titolo, persona, dal, al, tipo_media = 'libro') => { ids[k] = (await lib.api('POST', '/books', { titolo, tipo_media })).id; ids['p' + k] = (await lib.api('POST', '/loans', { libro_id: ids[k], persona, data_prestito: day(dal), data_scadenza: day(al) })).id; };
  await lend('a', 'Tardi uno', 'Marta', -40, -10); await lend('b', 'Tardi due', 'Marta', -30, -3); await lend('c', 'In tempo', 'Bruno', -5, 5, 'disco');
  ids.pa ??= (await lib.api('GET', '/loans?libro=' + ids.a)).items[0].id;
  await app.open('/prestiti');
  await expect(rows(app)).toHaveCount(3);
  await expect(rows(app).first()).toContainText('10 giorni di ritardo');
  await app.getByLabel('Gruppo').selectOption({ label: 'Famiglia' });
  await expect(rows(app)).toHaveCount(2);
  await app.getByRole('link', { name: 'Rimuovi tutti i filtri' }).click();
  await expect(rows(app)).toHaveCount(3);
  await app.locator('main form [name=media]').selectOption('disco');
  await expect(rows(app)).toHaveCount(1); await expect(rows(app)).toContainText('In tempo');
  await app.open('/prestiti?stato=aperti&dal=' + day(-31));
  await expect(rows(app)).toHaveCount(2);
  await expect(app.getByLabel('Usciti dal')).toHaveValue(day(-31));
});
test('several are put off at once, and the page of one tells its story', async ({ app }) => {
  await app.open('/prestiti');
  await app.getByRole('checkbox', { name: 'Seleziona: Tardi uno, Marta' }).check(); await app.getByRole('checkbox', { name: 'Seleziona: In tempo, Bruno' }).check();
  await app.locator('.scelti').getByRole('button', { name: 'Proroga' }).click();
  await dlg(app).getByLabel('Di quanti giorni').fill('7'); await dlg(app).getByRole('button', { name: 'Proroga', exact: true }).click();
  await app.toast('Prorogati: 2');
  await rows(app).filter({ hasText: 'Tardi uno' }).getByRole('link', { name: 'Fuori' }).click();
  await expect(app.locator('main h1')).toHaveText('Tardi uno');
  await expect(app.locator('#rinnovi h2')).toHaveText('Proroghe: 1');
  await expect(app.locator('#prestito dl')).toContainText('fra 7 giorni');
  await app.locator('#rinnovi').getByRole('button', { name: 'Annulla' }).click();
  await expect(app.locator('#rinnovi h2')).toHaveText('Proroghe');
  await expect(app.locator('#prestito dl')).toContainText('10 giorni di ritardo');
  const pdf = await app.save_(() => app.getByRole('button', { name: 'Ricevuta' }).click());
  expect(pdf.subarray(0, 4).toString()).toBe('%PDF');
});
test('reminders are grouped by person and open in the mail program', async ({ app, lib }) => {
  await app.open('/prestiti');
  for (const x of ['Tardi uno, Marta', 'Tardi due, Marta', 'In tempo, Bruno']) await app.getByRole('checkbox', { name: 'Seleziona: ' + x }).check();
  await app.locator('.scelti').getByRole('button', { name: 'Promemoria' }).click();
  await expect(dlg(app).locator('h2')).toHaveText('Promemoria per 2 persone');
  await expect(dlg(app).getByLabel('Marta', { exact: true })).toHaveValue(/Tardi uno[^]*Tardi due/);
  const mail = dlg(app).getByRole('link', { name: 'Apri nella posta: Marta' });
  await expect(mail).toHaveCount(1); await expect(dlg(app).locator('[data-posta]')).toHaveCount(1); // no address, no link
  await mail.evaluate(a => a.addEventListener('click', e => e.preventDefault()));
  await dlg(app).getByLabel('Marta', { exact: true }).fill('Ciao & grazie');
  await mail.click();
  expect(await mail.getAttribute('href')).toBe('mailto:marta%40example.org?subject=Un%20promemoria%20per%20i%20miei%20libri&body=Ciao%20%26%20grazie');
  await dlg(app).getByRole('button', { name: 'Fatto' }).click();
  await expect.poll(async () => (await lib.api('GET', '/loans?stato=aperti')).items.filter(x => x.sollecitato).map(x => x.titolo).sort()).toEqual(['Tardi due', 'Tardi uno']);
});
test('who waits is told when the item is back, and is lent it', async ({ app, lib }) => {
  await app.open('/libro/' + ids.a);
  for (const who of ['Teo', 'Bruno']) {
    await app.locator('#attese').getByRole('button', { name: 'Nuova prenotazione' }).click();
    await dlg(app).getByLabel('Persona').fill(who); await dlg(app).getByRole('button', { name: 'Aggiungi', exact: true }).click();
    await expect(app.locator('#attese tbody')).toContainText(who);
  }
  await app.locator('#attese').getByRole('button', { name: 'Sposta su Bruno' }).click();
  await expect(app.locator('#attese tbody tr').first()).toContainText('Bruno');
  await app.locator('[data-rit]').click();
  await app.toast('Prenotato da Bruno.');
  await app.open('/prestiti');
  await expect(app.locator('#pronti')).toContainText('«Tardi uno» è disponibile per Bruno.');
  await app.open('/prestiti/attese');
  await app.getByRole('button', { name: 'Presta: Tardi uno, Bruno' }).click();
  await expect(dlg(app).getByLabel('A chi')).toHaveValue('Bruno');
  await dlg(app).getByRole('button', { name: 'Presta', exact: true }).click();
  await expect(rows(app)).toHaveCount(1); await expect(rows(app)).toContainText('Teo');
  expect((await lib.api('GET', `/loans?stato=aperti&libro=${ids.a}`)).items[0].persona).toBe('Bruno');
});
test('the month shows what goes out and what is due, and is given to another calendar', async ({ app }) => {
  const m = day(5).slice(0, 7);
  await app.open('/prestiti/calendario?mese=' + m);
  await expect(app.locator('.ev.scadenza').first()).toBeVisible();
  const h = await app.locator('.mese-nome').textContent();
  await app.getByRole('link', { name: 'Mese successivo' }).click();
  await expect(app.locator('.mese-nome')).not.toHaveText(h);
  await app.getByRole('link', { name: 'Mese precedente' }).click();
  await expect(app.locator('.mese-nome')).toHaveText(h);
  const ics = (await app.save_(() => app.getByRole('button', { name: 'Esporta per un altro calendario' }).click())).toString();
  expect(ics).toContain('BEGIN:VEVENT'); expect(ics).toContain('In tempo');
});
test('what belongs to others is kept apart and given back', async ({ app, lib }) => {
  const n = (await lib.api('GET', '/books')).total;
  await app.open('/prestiti/presi');
  await app.getByRole('button', { name: 'Aggiungi un prestito ricevuto' }).click();
  await dlg(app).getByLabel('Titolo').fill('Atlante'); await dlg(app).getByLabel('Di chi è').fill('Biblioteca civica'); await dlg(app).getByLabel('Preso il').fill(day(-20)); await dlg(app).getByLabel('Da restituire entro il').fill(day(-1));
  await dlg(app).getByRole('button', { name: 'Salva' }).click();
  await expect(rows(app)).toContainText('Biblioteca civica'); await expect(rows(app).locator('.scaduto')).toHaveCount(1);
  await app.getByRole('link', { name: 'Biblioteca civica' }).click();
  await expect(app.locator('#fra')).toContainText('Atlante');
  await app.getByRole('button', { name: 'Segna come restituito: Atlante' }).click();
  await expect(app.locator('#fra')).toContainText('Restituito il');
  expect((await lib.api('GET', '/books')).total).toBe(n);
});
test('from the page that only shows an item one can lend it', async ({ app, lib }) => {
  const { id } = await lib.api('POST', '/books', { titolo: 'Da mostrare' });
  await app.open('/scheda/' + id);
  await app.locator('#presta').click();
  await dlg(app).getByLabel('A chi').fill('Marta'); await dlg(app).getByRole('button', { name: 'Presta', exact: true }).click();
  await expect(app.locator('#presta')).toHaveCount(0);
  await app.getByRole('link', { name: 'Dettagli del prestito' }).click();
  await expect(app.locator('#prestito')).toContainText('Marta');
});

test('several come back at once: after one that fails only the rest is sent again, and the table says what came back', async ({ app, lib }) => {
  const out = {};
  // due one day after the other: that is the order of the table
  for (const [k, n] of ['uno', 'due', 'tre'].entries()) { const { id } = await lib.api('POST', '/books', { titolo: 'Rientro ' + n }); out[n] = (await lib.api('POST', '/loans', { libro_id: id, persona: 'Gino', data_scadenza: day(k + 1) })).id; }
  const sent = []; let broken = 2;
  await app.route('**/api/loans/*/return', async r => {
    const id = +r.request().url().split('/').at(-2); sent.push(id);
    if (id === out.due && broken-- > 0) return r.fulfill({ status: 502, json: { error: 'Errore di prova.' } });
    await r.continue();
  });
  const start = async () => {
    await app.open('/prestiti?q=Rientro');
    for (const c of await app.getByRole('checkbox', { name: /^Seleziona: Rientro/ }).all()) await c.check();
    await app.locator('.scelti').getByRole('button', { name: 'Restituiti' }).click();
    await dlg(app).getByRole('button', { name: 'Restituiti' }).click();
    await expect(dlg(app).getByRole('alert')).toHaveText('Errore di prova.');
  };
  await start();
  // given up after the failure: what came back is no longer shown as out
  await dlg(app).getByRole('button', { name: 'Annulla' }).click();
  await app.toast('Restituzioni registrate: 1');
  await expect(rows(app)).toHaveCount(2);
  await expect(app.locator('main table.tab')).not.toContainText('Rientro uno');
  // tried again in the same window: the ones already closed are left alone
  await start();
  await expect(dlg(app).locator('li')).toHaveCount(2);
  await dlg(app).getByRole('button', { name: 'Restituiti' }).click();
  await app.toast('Restituzioni registrate: 2');
  await expect(rows(app)).toHaveCount(0);
  expect(sent).toEqual([out.uno, out.due, out.due, out.due, out.tre]);
  expect((await lib.api('GET', '/loans?q=Rientro')).items.every(l => l.data_restituzione)).toBe(true);
});

test('a return marked by mistake is taken back from its notice', async ({ app, lib }) => {
  const { id } = await lib.api('POST', '/books', { titolo: 'Tornato per sbaglio' });
  const loan = (await lib.api('POST', '/loans', { libro_id: id, persona: 'Gino' })).id;
  await app.open('/prestiti?q=sbaglio');
  await rows(app).getByRole('button', { name: 'Restituito' }).click();
  await app.toast('Restituzione registrata.');
  await expect(rows(app)).toHaveCount(0);
  await app.locator('#toasts').getByRole('button', { name: 'Annulla' }).click();
  await expect(rows(app)).toHaveCount(1);
  await expect(rows(app)).toContainText('Fuori');
  expect((await lib.api('GET', `/loans/${loan}`)).data_restituzione).toBeNull();
});

test('a booking is deleted only after saying who loses the place', async ({ app, lib }) => {
  const { id } = await lib.api('POST', '/books', { titolo: 'Molto richiesto' });
  await lib.api('POST', '/loans', { libro_id: id, persona: 'Gino' });
  await lib.api('POST', '/bookings', { libro_id: id, persona: 'Bruno' });
  await app.open('/prestiti/attese');
  const line = app.locator('table.attese tbody tr').filter({ hasText: 'Molto richiesto' });
  await line.getByRole('button', { name: 'Elimina la prenotazione: Bruno' }).click();
  await expect(dlg(app)).toContainText('Bruno perde il posto in coda per «Molto richiesto».');
  await dlg(app).getByRole('button', { name: 'Annulla' }).click();
  await expect(line).toHaveCount(1);
  await line.getByRole('button', { name: 'Elimina la prenotazione: Bruno' }).click();
  await dlg(app).getByRole('button', { name: 'Elimina' }).click();
  await app.toast('Prenotazione eliminata.');
  await expect(line).toHaveCount(0);
});

test('every loan has its actions on one line: the main one in sight, the others behind one button', async ({ app, lib }) => {
  const { id } = await lib.api('POST', '/books', { titolo: 'In ritardo da tanto' });
  await lib.api('POST', '/loans', { libro_id: id, persona: 'Marta', data_prestito: day(-50), data_scadenza: day(-20) });
  await app.open('/prestiti?stato=tutti');
  await expect(app.locator('main table.tab [data-menu]')).toHaveCount(await rows(app).count());
  const boxes = await rows(app).evaluateAll(l => l.map(r => [Math.round(r.querySelector('.azioni').getBoundingClientRect().height), Math.round(r.querySelector('[data-menu]').getBoundingClientRect().left)]));
  expect(new Set(boxes.map(b => b[0])).size, 'one height').toBe(1);
  expect(new Set(boxes.map(b => b[1])).size, 'one axis').toBe(1);
  // the others open under their button, and Esc gives the keyboard back to it
  const late = rows(app).filter({ hasText: 'In ritardo da tanto' }), more = late.getByRole('button', { name: 'Azioni per In ritardo da tanto' }), menu = app.getByRole('group', { name: 'Azioni per In ritardo da tanto' });
  await more.click();
  await expect(menu.getByRole('button')).toHaveText(['Promemoria', 'Proroga', 'Modifica', 'Elimina']);
  await app.keyboard.press('Escape');
  await expect(menu).toHaveCount(0);
  await expect(more).toBeFocused();
  await more.click();
  await menu.getByRole('button', { name: 'Elimina' }).click();
  await dlg(app).getByRole('button', { name: 'Elimina' }).click();
  await expect(late).toHaveCount(0);
});
