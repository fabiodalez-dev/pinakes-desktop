// From a wish to a purchase: ordered, on its way, arrived. Each step is one click or one small dialog, each can be taken back,
// and the numbers of the first page and of the wishes are the lists they open.
const { test, expect } = require('./lib.js');
test.describe.configure({ mode: 'serial' });
const iso = d => new Date(d - d.getTimezoneOffset() * 6e4).toISOString().slice(0, 10), day = n => { const d = new Date(); d.setDate(d.getDate() + n); return iso(d); }, today = day(0);
const ids = {};
const results = app => app.locator('main .testa [role=status]');
const order = (lib, id) => lib.api('GET', `/books/${id}/order`);

test('a wish is ordered from its record: shop, price, the two days, a note', async ({ app, lib }) => {
  await lib.api('POST', '/books', { titolo: 'Già in casa', from_where: 'Libreria Centrale', prezzo: 9 });
  ids.a = (await lib.api('POST', '/books', { titolo: 'Atlante delle nuvole', autori: [{ nome: 'David Mitchell' }], is_desiderata: 1 })).id;
  await app.open(`/libro/${ids.a}`);
  await expect(app.locator('.dati > .azioni').locator('.b:visible')).toHaveText(['L’ho comprato', 'Modifica', 'Altro']);
  await app.locator('#altro').click();
  await app.getByRole('button', { name: 'Ordinato…' }).first().click();
  const d = app.locator('dialog');
  await expect(d.getByLabel('Ordinato il')).toHaveValue(today);
  // the shops already written are suggested
  await d.getByLabel('Negozio').fill('lib');
  await d.getByRole('option', { name: 'Libreria Centrale' }).click();
  await d.getByLabel('Prezzo').fill('18,50');
  // it cannot be expected before it was ordered
  await d.getByLabel('Atteso il').fill(day(-3));
  await d.getByRole('button', { name: 'Segna come ordinato' }).click();
  await expect(d.locator('[role=alert]')).toHaveText('La data attesa precede quella dell’ordine.');
  await d.getByLabel('Atteso il').fill(day(5));
  await d.getByLabel('Nota').fill('Ordine 77');
  await d.getByRole('button', { name: 'Segna come ordinato' }).click();
  await app.toast('Ordinato: Atlante delle nuvole');
  expect(await order(lib, ids.a)).toMatchObject({ acquisto: 'ordinato', ordinato_il: today, atteso_il: day(5), nota_ordine: 'Ordine 77', from_where: 'Libreria Centrale', prezzo: 18.5, in_ritardo: false });
  // the page says it beside the title and in its section, and what comes next is in sight
  await expect(app.locator('.dati > .segnali [data-stato-ordine]')).toContainText('Ordine fatto · atteso il');
  await expect(app.locator('.dati > .azioni').locator('.b:visible')).toHaveText(['È arrivato', 'Modifica', 'Altro']);
  await expect(app.locator('#acquisto dl')).toContainText('Libreria Centrale');
  await expect(app.locator('#acquisto dl')).toContainText('18,50');
  await expect(app.locator('#acquisto dl')).toContainText('Ordine 77');
  // «Annulla» makes it a wish as any other, with the price it had
  await app.locator('#toasts').getByRole('button', { name: 'Annulla' }).click();
  await expect(app.locator('.dati > .azioni').locator('.b:visible')).toHaveText(['L’ho comprato', 'Modifica', 'Altro']);
  expect(await order(lib, ids.a)).toMatchObject({ acquisto: '', ordinato_il: null, atteso_il: null, prezzo: null, from_where: null });
});

test('on the wishes each one says how its order stands, and the next step is one click', async ({ app, lib }) => {
  await lib.api('PUT', `/books/${ids.a}/order`, { acquisto: 'ordinato', from_where: 'Libreria Centrale', prezzo: '18,50', ordinato_il: day(-2), atteso_il: day(5) });
  ids.b = (await lib.api('POST', '/books', { titolo: 'Bestiario', is_desiderata: 1 })).id;
  ids.c = (await lib.api('POST', '/books', { titolo: 'Cosmicomiche', is_desiderata: 1 })).id;
  ids.d = (await lib.api('POST', '/books', { titolo: 'Dissipatio', is_desiderata: 1 })).id;
  await lib.api('PUT', `/books/${ids.b}/order`, { acquisto: 'in_arrivo', from_where: 'Bancarella', prezzo: 4, ordinato_il: day(-9), atteso_il: day(2) });
  await lib.api('PUT', `/books/${ids.c}/order`, { acquisto: 'ordinato', ordinato_il: day(-20), atteso_il: day(-1) });
  await app.open('/desideri');
  await expect(results(app)).toHaveText('Risultati: 4');
  const bar = app.locator('#ordini');
  await expect(bar.locator('.chip')).toHaveText([/^Ordinati\s*2$/, /^In arrivo\s*1$/, /^In ritardo\s*1$/]);
  const item = t => app.locator('.volume', { hasText: t });
  await expect(item('Atlante').locator('.ordine')).toContainText('Ordine fatto · atteso il');
  await expect(item('Bestiario').locator('.ordine')).toContainText('In arrivo · atteso il');
  await expect(item('Cosmicomiche').locator('.ordine')).toContainText('In ritardo · atteso il');
  await expect(item('Dissipatio').locator('.ordine [data-stato-ordine]')).toHaveCount(0);
  await expect(item('Dissipatio').locator('.ordine button')).toHaveText(['Ordinato…']);
  await expect(item('Atlante').locator('.ordine button')).toHaveText(['In arrivo', 'È arrivato']);
  await expect(item('Bestiario').locator('.ordine button')).toHaveText(['È arrivato']);
  // each number is the list it opens, the one expected first at the top
  for (const [name, total, first] of [['Ordinati', 2, 'Cosmicomiche'], ['In arrivo', 1, 'Bestiario'], ['In ritardo', 1, 'Cosmicomiche']]) {
    await bar.getByRole('button', { name }).click();
    await expect(results(app), name).toHaveText(`Risultati: ${total}`);
    await expect(app.locator('.volume b').first(), name).toHaveText(first);
    await expect(app.locator('#ordini').getByRole('button', { name })).toHaveAttribute('aria-pressed', 'true');
    await expect(app.locator('select[name=sort] option').first()).toHaveText('Arrivo atteso');
    await app.locator('#ordini').getByRole('button', { name }).click();
    await expect(results(app)).toHaveText('Risultati: 4');
  }
  // one click from «ordinato» to «in arrivo»; the day it is expected is put right from the notice
  await item('Atlante').getByRole('button', { name: 'In arrivo' }).click();
  await app.toast('In arrivo: Atlante delle nuvole');
  await expect(item('Atlante').locator('.ordine')).toContainText('In arrivo · atteso il');
  await expect(app.locator('#ordini .chip')).toHaveText([/^Ordinati\s*1$/, /^In arrivo\s*2$/, /^In ritardo\s*1$/]);
  await app.locator('#toasts').getByRole('button', { name: 'Data attesa' }).click();
  const d = app.locator('dialog');
  await expect(d.locator('h2')).toHaveText('Modifica l’ordine');
  await d.getByLabel('Atteso il').fill(day(1));
  await d.getByRole('button', { name: 'Salva' }).click();
  await expect.poll(async () => (await order(lib, ids.a)).atteso_il).toBe(day(1));
  expect((await order(lib, ids.a)).acquisto).toBe('in_arrivo');
  // from the list, something that was never ordered is ordered in the same dialog
  await item('Dissipatio').getByRole('button', { name: 'Ordinato…' }).click();
  await d.getByLabel('Prezzo').fill('7');
  await d.getByRole('button', { name: 'Segna come ordinato' }).click();
  await expect(item('Dissipatio').locator('.ordine [data-stato-ordine]')).toHaveText('Ordine fatto');
  expect(await order(lib, ids.d)).toMatchObject({ acquisto: 'ordinato', ordinato_il: today, atteso_il: null, prezzo: 7 });
  // the same in the list by rows
  await app.getByRole('button', { name: 'Mostra elenco' }).click();
  await expect(app.locator('#esito tbody tr', { hasText: 'Bestiario' }).locator('.ordine')).toContainText('In arrivo · atteso il');
  await app.getByRole('button', { name: 'Mostra copertine' }).click();
  await expect(app.locator('.volume').first()).toBeVisible();
});

test('«È arrivato» makes it something of the collection in one click, keeping what the order said, and offers its place', async ({ app, lib }) => {
  const shelf = (await lib.api('POST', '/shelves', { stanza: 'Studio', scaffale: 'A' })).id;
  await app.open('/desideri?acquisto=in_arrivo');
  await app.locator('.volume', { hasText: 'Bestiario' }).getByRole('button', { name: 'È arrivato' }).click();
  await app.toast('Ora è nella tua collezione.');
  await expect(app.locator('.volume', { hasText: 'Bestiario' })).toHaveCount(0);
  let b = await lib.api('GET', `/books/${ids.b}`);
  expect([b.is_desiderata, b.from_where, b.prezzo, b.data_acquisizione, b.copie_totali]).toEqual([0, 'Bancarella', 4, today, 1]);
  expect(await order(lib, ids.b)).toMatchObject({ acquisto: '', ordinato_il: day(-9), atteso_il: null });
  // the place is one click away: its page, on the choice of the place
  await app.locator('#toasts').getByRole('button', { name: 'Scegli il posto' }).click();
  await expect(app).toHaveURL(new RegExp(`#/libro/${ids.b}$`));
  await expect(app.locator('#posto select[name=posizione_id]')).toBeFocused();
  await app.locator('#posto select[name=posizione_id]').selectOption(String(shelf));
  await expect.poll(async () => (await lib.api('GET', `/books/${ids.b}`)).posizione_id).toBe(shelf);
  // from its page too, and «Annulla» puts it back among the orders as it was
  await app.open(`/libro/${ids.a}`);
  await app.getByRole('button', { name: 'È arrivato' }).first().click();
  await app.toast('Ora è nella tua collezione.');
  await expect(app.locator('#presta')).toBeVisible();
  b = await lib.api('GET', `/books/${ids.a}`);
  expect([b.is_desiderata, b.from_where, b.prezzo, b.data_acquisizione]).toEqual([0, 'Libreria Centrale', 18.5, today]);
  await app.locator('#toasts').getByRole('button', { name: 'Annulla' }).click();
  await expect(app.getByRole('button', { name: 'È arrivato' }).first()).toBeVisible();
  expect(await order(lib, ids.a)).toMatchObject({ is_desiderata: 1, acquisto: 'in_arrivo', ordinato_il: day(-2), atteso_il: day(1), prezzo: 18.5 });
});

test('an order is put right or cancelled from the page of the wish', async ({ app, lib }) => {
  await app.open(`/libro/${ids.a}`);
  const box = app.locator('#acquisto');
  await box.getByRole('button', { name: 'Modifica l’ordine' }).click();
  const d = app.locator('dialog');
  await expect(d.getByLabel('Negozio')).toHaveValue('Libreria Centrale');
  await d.getByLabel('Nota').fill('Corriere espresso');
  await d.getByRole('button', { name: 'Salva' }).click();
  await app.toast('Ordine modificato: Atlante delle nuvole');
  await expect(box.locator('dl')).toContainText('Corriere espresso');
  await box.getByRole('button', { name: 'Annulla l’ordine' }).click();
  await app.toast('Ordine annullato: Atlante delle nuvole');
  await expect(app.locator('.dati > .azioni').locator('.b:visible')).toHaveText(['L’ho comprato', 'Modifica', 'Altro']);
  // the shop and the price are of the record, and stay
  expect(await order(lib, ids.a)).toMatchObject({ acquisto: '', ordinato_il: null, atteso_il: null, nota_ordine: null, from_where: 'Libreria Centrale', prezzo: 18.5 });
  await app.locator('#toasts').getByRole('button', { name: 'Annulla' }).click();
  await expect(app.locator('.dati > .azioni').locator('.b:visible')).toHaveText(['È arrivato', 'Modifica', 'Altro']);
  expect(await order(lib, ids.a)).toMatchObject({ acquisto: 'in_arrivo', atteso_il: day(1), nota_ordine: 'Corriere espresso' });
});

test('«L’ho comprato» asks what it cost and where, and the wish is in the collection', async ({ app, lib }) => {
  const w = await lib.api('POST', '/books', { titolo: 'Preso al volo', is_desiderata: 1, prezzo: 6 });
  await app.open(`/libro/${w.id}`);
  await app.getByRole('button', { name: 'L’ho comprato' }).click();
  const d = app.locator('dialog');
  await expect(d.getByLabel('Prezzo')).toHaveValue('6');
  await expect(d.getByLabel('Acquistato il')).toHaveValue(today);
  await d.getByLabel('Prezzo').fill('5');
  await d.getByLabel('Negozio').fill('Bancarella');
  await d.getByRole('button', { name: 'Aggiungi alla collezione' }).click();
  await app.toast('Ora è nella tua collezione.');
  await expect(app.locator('#presta')).toBeVisible();
  let b = await lib.api('GET', `/books/${w.id}`);
  expect([b.is_desiderata, b.prezzo, b.from_where, b.data_acquisizione]).toEqual([0, 5, 'Bancarella', today]);
  await app.locator('#toasts').getByRole('button', { name: 'Annulla' }).click();
  await expect(app.getByRole('button', { name: 'L’ho comprato' })).toBeVisible();
  b = await lib.api('GET', `/books/${w.id}`);
  expect([b.is_desiderata, b.prezzo, b.from_where, b.data_acquisizione]).toEqual([1, 6, null, null]);
});

test('the first page says what is on its way only when something is, and each number is its list', async ({ app, lib }) => {
  await app.open('/');
  const line = app.locator('#in-arrivo');
  await expect(line.locator('a')).toHaveText(['Ordinati: 2', 'In arrivo: 1', 'In ritardo: 1']);
  for (const a of await line.locator('a').evaluateAll(l => l.map(x => [x.hash, x.textContent]))) {
    await app.open(a[0].slice(1));
    await expect(results(app), a[1]).toHaveText(`Risultati: ${a[1].replace(/\D/g, '')}`);
  }
  for (const id of [ids.a, ids.c, ids.d]) await lib.api('PUT', `/books/${id}/order`, { acquisto: '', ordinato_il: null, atteso_il: null });
  await app.open('/');
  await expect(app.locator('.cifre')).toBeVisible();
  await expect(line).toHaveCount(0);
  await app.open('/desideri');
  await expect(app.locator('.volume .ordine').first()).toBeVisible();
  await expect(app.locator('#ordini')).toHaveCount(0);
});

test('the day an order is expected, and while it is late, the notices say so', async ({ app, lib }) => {
  await lib.api('PUT', `/books/${ids.a}/order`, { acquisto: 'in_arrivo', ordinato_il: day(-4), atteso_il: today });
  await lib.api('PUT', `/books/${ids.c}/order`, { acquisto: 'ordinato', ordinato_il: day(-20), atteso_il: day(-1) });
  await app.open('/avvisi');
  const of = name => app.locator('section.sez', { has: app.getByRole('heading', { name }) });
  await expect(of('Ordini attesi oggi').locator('li')).toHaveText([/Atlante delle nuvole\s*Ordinato da Libreria Centrale: è atteso oggi\./]);
  await expect(of('Ordini in ritardo').locator('li')).toHaveText([/Cosmicomiche\s*Atteso il .*: non è ancora arrivato\./]);
  await of('Ordini attesi oggi').getByRole('link', { name: 'Atlante delle nuvole' }).first().click();
  await expect(app).toHaveURL(new RegExp(`#/libro/${ids.a}$`));
  await app.getByRole('button', { name: 'È arrivato' }).first().click();
  await app.toast('Ora è nella tua collezione.');
  await app.open('/avvisi');
  await expect(of('Ordini attesi oggi')).toHaveCount(0);
});

test('a narrow window keeps the steps within reach', async ({ app }) => {
  await app.setViewportSize({ width: 390, height: 844 });
  await app.open('/desideri');
  const step = app.locator('.volume', { hasText: 'Cosmicomiche' }).getByRole('button', { name: 'È arrivato' });
  await expect(step).toBeVisible();
  const box = await step.boundingBox();
  expect(box.height).toBeGreaterThanOrEqual(24);
  expect(await app.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
});
