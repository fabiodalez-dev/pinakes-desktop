// A series as somebody keeps it: numbered, with its gaps wished for, near its sisters, joined to a double.
const { test, expect } = require('./lib.js');
test.describe.configure({ mode: 'serial' });
const dlg = app => app.locator('dialog'), rows = app => app.locator('main .volumi tbody tr'), save = app => dlg(app).getByRole('button', { name: 'Salva', exact: true }).click();
const ids = {};

test('many items of the collection go into a series at once, numbered from where one says', async ({ app, lib }) => {
  for (const titolo of ['Alfa', 'Beta', 'Gamma']) ids[titolo] = (await lib.api('POST', '/books', { titolo, autori: [{ nome: 'Ada Neri' }] })).id;
  await app.open('/libri?sort=titolo');
  for (const n of ['Alfa', 'Beta', 'Gamma']) await app.getByRole('checkbox', { name: `Seleziona ${n}` }).check({ force: true });
  await app.locator('.scelti [data-a=collana]').click();
  await dlg(app).getByLabel('Collana').fill('Cicli'); await dlg(app).getByLabel('Numera a partire da').fill('2'); await save(app);
  await app.toast('Aggiunti: 3');
  await expect(app.locator('main h1')).toHaveText('Cicli');
  ids.s = +app.url().split('/').pop();
  // the place of number 1 is there, empty
  await expect(rows(app)).toHaveText([/^1\s*Manca/, /^2\s*Alfa/, /^3\s*Beta/, /^4\s*Gamma/]);
  await expect(app.locator('main .punto')).toContainText('3 su 4 in casa');
  await expect(app.locator('main .punto')).toContainText('0 su 3 finiti');
  await expect(app.locator('main .prossimo')).toContainText('Alfa');
});
test('moving with the arrows gives each the number of its new place, and all can be numbered again', async ({ app }) => {
  await app.open('/serie/' + ids.s);
  await app.getByRole('button', { name: 'Ordina e numera' }).click();
  await dlg(app).getByRole('button', { name: 'Sposta su Gamma' }).click();
  await expect(dlg(app).locator('tbody input').nth(1)).toHaveValue('3');
  await save(app); await app.toast('Salvato.');
  await expect(rows(app)).toHaveText([/^1\s*Manca/, /^2\s*Alfa/, /^3\s*Gamma/, /^4\s*Beta/]);
  await app.getByRole('button', { name: 'Ordina e numera' }).click();
  await dlg(app).getByLabel('Primo numero').fill('4');
  await dlg(app).getByRole('button', { name: 'Numera in quest’ordine' }).click();
  await save(app);
  await expect(app.locator('#mancano')).toContainText('1–3');
  await expect(rows(app).nth(3)).toHaveText(/^4\s*Alfa/);
});
test('a gap becomes a wish with one click, and the others with another', async ({ app, lib }) => {
  await app.open('/serie/' + ids.s);
  await app.getByRole('button', { name: 'Aggiungi ai desideri 2' }).click();
  await app.toast('Aggiunto ai desideri.');
  await expect(app.getByRole('button', { name: 'Aggiungi ai desideri 2' })).toHaveCount(0);
  await app.getByRole('button', { name: 'Aggiungi ai desideri i numeri mancanti' }).click();
  await app.toast('Aggiunti ai desideri: 2');
  await expect(app.locator('main .manca')).toHaveCount(0);
  await expect(app.locator('#mancano')).toContainText('Mancano 3 numeri');
  await app.open('/desideri');
  await expect(app.locator('#esito')).toContainText('Cicli');
  expect((await lib.api('GET', '/books?desiderata=1')).items).toHaveLength(3);
});
test('two with the same number are said, and looking at it shows the empty places', async ({ app, lib }) => {
  const x = await lib.api('POST', '/series', { nome: 'Doppi e vuoti', volumi: 4 });
  for (const n of ['1', '1', '3']) await lib.api('POST', '/books', { titolo: 'Volume ' + n, collana: 'Doppi e vuoti', numero_serie: n });
  await app.open('/serie/' + x.id);
  await expect(app.locator('#doppi')).toContainText('Numeri presenti più volte: 1.');
  await app.open('/catalogo/serie/' + x.id);
  await expect(app.locator('main .posto-vuoto')).toHaveText(['2', '4']);
  await expect(app.locator('main .volume')).toHaveCount(5);
  await expect(app.locator('main').getByRole('button')).toHaveCount(0);
});
test('a group and a cycle put series side by side, and the list finds them', async ({ app, lib }) => {
  const b = await lib.api('POST', '/series', { nome: 'Seconda del gruppo', gruppo: 'Mondo', ciclo: 'Le streghe', ordine_ciclo: 2, volumi: 9 });
  await app.open('/serie/' + ids.s);
  await app.getByRole('button', { name: 'Modifica', exact: true }).click();
  await dlg(app).getByLabel('Gruppo').fill('Mondo'); await dlg(app).getByLabel('Ciclo o stagione').fill('I maghi'); await dlg(app).getByLabel('Posto del ciclo').fill('1');
  await dlg(app).getByLabel('È conclusa: non usciranno altri volumi').check(); await save(app);
  await expect(app.locator('main .testa').first()).toContainText('1. I maghi');
  await expect(app.locator('main .testa').first()).toContainText('conclusa');
  await app.locator('#accanto').getByRole('link').click();
  await expect(app).toHaveURL(new RegExp(`/serie/${b.id}$`));
  await app.locator('main .testa').getByRole('link', { name: 'Mondo' }).click();
  await expect(app.locator('main .gruppo')).toHaveCount(2);
  const names = app.locator('main .gruppo b');
  await app.getByLabel('Ordina per').selectOption('mancano');
  await expect(names.first()).toHaveText('Seconda del gruppo');
  await app.locator('main [name=stato]').selectOption('concluse');
  await expect(names).toHaveText(['Cicli']);
  await expect(app.locator('main [role=status]')).toHaveText('Risultati: 1');
  // what was chosen is in the address
  await app.reload();
  await expect(names).toHaveText(['Cicli']);
});
test('two series that are one are joined from the page of either', async ({ app, lib }) => {
  const x = await lib.api('POST', '/series', { nome: 'Cicli (doppione)' }); await lib.api('POST', '/books', { titolo: 'Delta', collana: 'Cicli (doppione)', numero_serie: '7' });
  await app.open('/serie/' + x.id);
  await app.getByRole('button', { name: 'Unisci', exact: true }).click();
  await dlg(app).getByLabel('L’altra collana').fill('cicl'); await dlg(app).locator('[role=listbox]').getByRole('option', { name: 'Cicli' }).click();
  await dlg(app).getByLabel('Nome da tenere').selectOption('altra');
  await dlg(app).getByRole('button', { name: 'Unisci', exact: true }).click();
  await app.toast('Collane unite.');
  await expect(app).toHaveURL(new RegExp(`/serie/${ids.s}$`));
  await expect(rows(app).last()).toHaveText(/^7\s*Delta/);
  // the name of the series on the page of an item leads to its volumes
  await app.open('/libro/' + ids.Alfa);
  await app.locator('main').getByRole('link', { name: 'Cicli' }).first().click();
  await expect(rows(app).last()).toContainText('Delta');
});
