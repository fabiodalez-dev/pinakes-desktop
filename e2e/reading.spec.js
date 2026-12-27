// What a person does while reading: gives halves of a star, times a sitting, sees how long is left.
const { test, expect } = require('./lib.js');
test.use({ actionTimeout: 5000 });
const sheet = page => page.locator('dialog').last();

test('half a star, with the mouse and with the keyboard', async ({ app, lib }) => {
  const b = await lib.api('POST', '/books', { titolo: 'Quasi perfetto', autori: [{ nome: 'Ada Neri' }] });
  const vote = async () => (await lib.api('GET', `/books/${b.id}`)).rating;
  await app.open(`/libro/${b.id}`);
  const four = app.getByRole('button', { name: '4 su 5' }), half = app.getByRole('button', { name: 'Mezza stella in meno' });
  const box = await four.boundingBox();
  await four.click({ position: { x: 4, y: box.height / 2 } });
  await expect(half).toHaveAttribute('aria-pressed', 'true');
  expect(await vote()).toBe(3.5);
  await four.focus(); await app.keyboard.press('Enter');
  await expect(four).toHaveAttribute('aria-pressed', 'true');
  await half.focus(); await app.keyboard.press('Enter');
  await expect(half).toHaveAttribute('aria-pressed', 'true');
  expect(await vote()).toBe(3.5);
  // shown on the shelf, and found by a filter of the same half
  await app.open('/libri?voto=3.5');
  await expect(app.locator('.volume').getByRole('img', { name: '3,5 su 5' })).toHaveText('★★★½');
  await expect(app.locator('.chips')).toContainText('Almeno 3,5 stelle');
  await app.open('/libri?voto=4');
  await expect(app.locator('.volume')).toHaveCount(0);
  await app.open(`/libro/${b.id}/modifica`);
  await app.getByLabel('Voto', { exact: true }).selectOption({ label: '★★★★½' });
  await app.getByRole('button', { name: 'Salva', exact: true }).click();
  await expect(app.locator('.stelle')).toBeVisible();
  expect(await vote()).toBe(4.5);
});

test('a sitting written by hand moves the bookmark, and tells the pace', async ({ app, lib }) => {
  const b = await lib.api('POST', '/books', { titolo: 'Da misurare', numero_pagine: 300 });
  await app.open(`/libro/${b.id}`);
  await expect(app.locator('#tempo')).toContainText('Si legge in circa 7 h 30 min. Stima basata su 40 pagine l’ora');
  await expect(app.locator('#sedute')).toHaveCount(0); // not begun: the page is as simple as it was
  await app.getByRole('combobox', { name: 'Lettura', exact: true }).selectOption({ label: 'In lettura' });
  await app.locator('#sedute').getByRole('button', { name: 'Aggiungi una sessione' }).click();
  await sheet(app).getByRole('button', { name: 'Salva' }).click();
  await expect(sheet(app).getByRole('alert')).toHaveText('Scrivi quante pagine o quanti minuti.');
  await sheet(app).getByLabel('Sono arrivato a: pagina').fill('60');
  await sheet(app).getByLabel('Minuti').fill('60');
  await sheet(app).getByLabel('Com’è andata').fill('In treno');
  await sheet(app).getByRole('button', { name: 'Salva' }).click();
  await expect(app.locator('#sedute li')).toContainText('60 pagine · 1 h 0 min');
  await expect(app.locator('#sedute')).toContainText('In treno');
  await expect(app.getByLabel('Pagina', { exact: true })).toHaveValue('60');
  await expect(app.locator('#tempo')).toHaveText('Restano circa 4 h 0 min. A 60 pagine l’ora, il tuo passo con questo titolo.');
  // the same point as a percentage
  await app.getByLabel('Unità di avanzamento').selectOption('percento');
  await expect(app.getByLabel('Percentuale', { exact: true })).toHaveValue('20');
  // a second day draws how it goes, with its numbers in a table
  await lib.api('POST', `/books/${b.id}/sessions`, { giorno: '2026-01-05', pagine: 12 });
  await app.open(`/libro/${b.id}`);
  const chart = app.locator('#sedute figure');
  await expect(chart.getByRole('img')).toHaveAttribute('aria-label', /Pagine al giorno\. In tutto 72; il massimo è 60/);
  await chart.getByText('Numeri in tabella').click();
  await expect(chart.locator('tbody tr')).toHaveCount(2);
  await app.locator('#sedute').getByRole('button', { name: /^Elimina: 5 gen 2026/ }).click();
  await sheet(app).getByRole('button', { name: 'Elimina' }).click();
  await expect(app.locator('#sedute li')).toHaveCount(1);
});

test('the timer survives a change of page and a new start, and becomes a sitting', async ({ app, lib }) => {
  const b = await lib.api('POST', '/books', { titolo: 'Cronometrato', numero_pagine: 100, stato_lettura: 'in_lettura', pagina_corrente: 10 });
  await app.open(`/libro/${b.id}`);
  await app.getByRole('button', { name: 'Avvia il cronometro' }).click();
  const bar = app.getByRole('region', { name: 'Cronometro' });
  await expect(bar).toContainText('Cronometrato');
  await expect(bar.getByRole('timer')).not.toHaveText('00:00');
  await app.locator('#side').getByRole('link', { name: /Prestiti/ }).click();
  await expect(app.locator('main h1')).toHaveText('Prestiti');
  await expect(bar).toBeVisible();
  await app.open('/catalogo');
  await expect(bar.getByRole('timer')).not.toHaveText('00:00');
  // who uses the keys is not thrown out of the bar when a button becomes another
  await bar.getByRole('button', { name: 'Pausa' }).press('Enter');
  await expect(bar.getByRole('button', { name: 'Riprendi' })).toBeFocused();
  await app.open('/libri');
  await expect(bar.getByRole('button', { name: 'Riprendi' })).toBeVisible();
  await bar.getByRole('button', { name: 'Ferma e segna' }).click();
  // giving up leaves the count where it is
  await app.keyboard.press('Escape');
  await expect(bar).toBeVisible();
  await bar.getByRole('button', { name: 'Ferma e segna' }).click();
  await expect(sheet(app).getByLabel('Minuti')).toHaveValue('1');
  await sheet(app).getByLabel('Sono arrivato a: pagina').fill('25');
  await sheet(app).getByRole('button', { name: 'Salva' }).click();
  await expect(bar).toBeHidden();
  const [s] = (await lib.api('GET', `/books/${b.id}/diary`)).sedute;
  expect([s.pagine, s.minuti]).toEqual([15, 1]);
  // thrown away, nothing is written
  await lib.api('POST', '/timer', { azione: 'avvia', libro_id: b.id });
  await app.open(`/libro/${b.id}`);
  await bar.getByRole('button', { name: 'Butta via il conteggio' }).click();
  await sheet(app).getByRole('button', { name: 'Butta via' }).click();
  await expect(bar).toBeHidden();
  expect((await lib.api('GET', `/books/${b.id}/diary`)).sedute).toHaveLength(1);
});

test('the bookmark on the first page speaks the unit of each', async ({ app, lib }) => {
  const b = await lib.api('POST', '/books', { titolo: 'Voce narrante', tipo_media: 'audiolibro', durata_minuti: 90, stato_lettura: 'in_lettura' });
  await app.open('/');
  const card = app.locator(`.lettura article[data-id="${b.id}"]`);
  await expect(card.locator('form label')).toHaveText('Minuto');
  await expect(card.locator('form span')).toHaveText('/ 90');
  await card.getByLabel('Minuto').fill('45');
  await card.getByRole('button', { name: 'Segna' }).click();
  await app.toast('Segnalibro salvato.');
  await expect(card.getByRole('progressbar')).toHaveAttribute('value', '45');
  await card.getByLabel('Minuto').fill('90');
  await card.getByRole('button', { name: 'Segna' }).click();
  await app.toast('Libro finito.');
  expect((await lib.api('GET', `/books/${b.id}`)).stato_lettura).toBe('letto');
});

test('what can be finished in the hours there are', async ({ app, lib }) => {
  await lib.api('POST', '/books', { titolo: 'Racconto breve', numero_pagine: 20 });
  await lib.api('POST', '/books', { titolo: 'Mattone', numero_pagine: 3000 });
  await app.open('/libri');
  await app.getByRole('button', { name: 'Filtri' }).click();
  await app.getByLabel('Si finisce in, ore').fill('2');
  await app.getByRole('button', { name: 'Applica' }).click();
  await expect(app.locator('.chips')).toContainText('Entro 2 ore');
  await expect(app.locator('.volume', { hasText: 'Racconto breve' })).toBeVisible();
  await expect(app.locator('.volume', { hasText: 'Mattone' })).toHaveCount(0);
  await app.open('/catalogo');
  await app.locator('[data-f=ore] summary').click();
  await app.getByRole('button', { name: 'Entro 3 ore' }).click();
  await expect(app.locator('#esito')).toContainText('Racconto breve');
  await expect(app.locator('#esito')).not.toContainText('Mattone');
});

test('the figures of the years, in drawings that can be read and saved', async ({ app, lib }) => {
  const b = await lib.api('POST', '/books', { titolo: 'Finito', autori: [{ nome: 'Ada Neri' }], stato_lettura: 'letto', date_started: '2025-03-01', date_read: '2025-03-09' });
  await lib.api('POST', '/books', { titolo: 'Lasciato', stato_lettura: 'abbandonato', date_started: '2025-04-01' });
  await lib.api('POST', `/books/${b.id}/sessions`, { giorno: '2025-03-03', pagine: 40, minuti: 60 });
  await app.open('/statistiche?anno=2025');
  const months = app.locator('figure', { has: app.getByRole('img', { name: /Finiti e lasciati nel 2025/ }) });
  await months.getByText('Numeri in tabella').click();
  await expect(months.getByRole('row', { name: 'marzo 1 0' })).toBeVisible();
  await expect(months.getByRole('row', { name: 'aprile 0 1' })).toBeVisible();
  await expect(app.getByRole('img', { name: /Pagine lette nel 2025, settimana per settimana/ })).toBeVisible();
  await expect(app.getByRole('img', { name: /Autori negli anni/ })).toBeVisible();
  await expect(app.locator('#ritmo + br + .cifre')).toContainText('9giorni per finirne uno');
  const png = await app.save_(() => months.getByRole('button', { name: /Salva l’immagine/ }).click());
  expect(png.subarray(1, 4).toString()).toBe('PNG');
  expect(png.length).toBeGreaterThan(5000);
  // in a narrow window nothing goes out at the side
  await app.setViewportSize({ width: 420, height: 800 });
  await app.open('/statistiche?anno=2025');
  expect(await app.evaluate(() => { const m = document.querySelector('#main'); return m.scrollWidth - m.clientWidth; })).toBeLessThanOrEqual(0);
});

test('a bookmark without a page count survives a cancelled conversion', async ({ app, lib }) => {
  const b = await lib.api('POST', '/books', { titolo: 'Senza totale', stato_lettura: 'in_lettura' });
  await app.open('/');
  const card = app.locator(`.lettura article[data-id="${b.id}"]`);
  await expect(card.locator('form label')).toHaveText('Pagina');
  await expect(card.getByRole('progressbar')).toHaveCount(0);
  await card.getByLabel('Pagina').fill('33');
  await card.getByRole('button', { name: 'Segna' }).click();
  await app.toast('Segnalibro salvato.');
  expect(await lib.api('GET', `/books/${b.id}`)).toMatchObject({ stato_lettura: 'in_lettura', pagina_corrente: 33 });
  await app.open(`/scheda/${b.id}`);
  await expect(app.locator('.punto-lettura')).toHaveText('Pagina 33');
  await app.open(`/libro/${b.id}`);
  const unit = app.getByRole('combobox', { name: 'Unità di avanzamento', exact: true });
  await unit.selectOption('percento');
  await sheet(app).getByRole('button', { name: 'Annulla' }).click();
  await expect(unit).toHaveValue('pagine');
  await expect(app.getByLabel('Pagina', { exact: true })).toHaveValue('33');
  await unit.selectOption('percento');
  await sheet(app).getByRole('button', { name: 'Salva' }).click();
  await expect(sheet(app)).toBeVisible();
  await sheet(app).getByLabel('Percentuale').fill('25');
  await sheet(app).getByRole('button', { name: 'Salva' }).click();
  await app.toast('Segnalibro salvato.');
  await app.open(`/scheda/${b.id}`);
  await expect(app.locator('.punto-lettura')).toHaveText('Percentuale 25%');
  await expect(app.locator('.punto-lettura progress')).toHaveAttribute('value', '25');
});
