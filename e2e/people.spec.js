// The people who borrow, and the desk where things go out and come back.
const { test, expect } = require('./lib');
test.describe.configure({ mode: 'serial' });
const id = {};
test.beforeAll(async ({ lib }) => {
  const b = async (titolo, x) => (await lib.api('POST', '/books', { titolo, ...x })).id;
  id.rosa = await b('Il nome della rosa', { isbn13: '9788807900389' }); id.blue = await b('Kind of Blue'); id.twins = await b('Due copie', { copie_totali: 2 });
  await lib.api('POST', '/loans', { libro_id: id.blue, persona: 'Rossi Mario', contatto: '333 1' });
});

test('a person is written down with contacts, groups and a face', async ({ app }) => {
  await app.open('/prestiti');
  await app.getByRole('link', { name: 'Persone' }).click();
  await expect(app.getByRole('link', { name: 'Rossi Mario' })).toBeVisible();
  await app.getByRole('button', { name: 'Nuova persona' }).click();
  const d = app.getByRole('dialog');
  await d.getByLabel('Nome').fill('Mario Rossi'); await d.getByLabel('Contatti').fill('mario@example.org'); await d.getByLabel('Gruppi').fill('Colleghi, 3B');
  await d.getByRole('button', { name: 'Salva' }).click();
  await expect(app.locator('h1')).toHaveText('Mario Rossi');
  await expect(app.locator('main')).toContainText('mario@example.org');
  await app.locator('#viso').setInputFiles({ name: 'viso.png', mimeType: 'image/png', buffer: Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR4nGP4z8DwHwAFAAH/iZk9HQAAAABJRU5ErkJggg==', 'base64') });
  await expect(app.locator('.volto img')).toBeVisible();
  await expect.poll(() => app.locator('.volto img').evaluate(i => i.naturalWidth)).toBeGreaterThan(0);
  await app.getByRole('link', { name: '3B' }).click();
  await expect(app.locator('tbody tr')).toHaveCount(1);
});
test('two spellings become one', async ({ app }) => {
  await app.open('/persone');
  await app.getByLabel('Seleziona Mario Rossi').check(); await app.getByLabel('Seleziona Rossi Mario').check();
  await app.getByRole('button', { name: 'Unisci' }).click();
  const d = app.getByRole('dialog');
  await d.getByLabel('Nome da tenere').selectOption({ label: 'Mario Rossi' });
  await d.getByRole('button', { name: 'Unisci' }).click();
  await expect(app.locator('tbody tr')).toHaveCount(1);
  await app.getByRole('link', { name: 'Mario Rossi' }).click();
  await expect(app.locator('#adesso')).toContainText('Kind of Blue');
  await expect(app.locator('main')).toContainText('333 1');
  id.mario = +app.url().split('/').pop();
});
test('a card begins, the items follow, and what is out comes back', async ({ app, lib }) => {
  await app.open('/catalogo');
  await app.locator('#trova input').fill('TES-' + String(id.mario).padStart(6, '0')); await app.keyboard.press('Enter');
  await expect(app.locator('#chi')).toContainText('Mario Rossi');
  const f = app.locator('#lettura input'), read = async c => { await f.fill(c); await app.keyboard.press('Enter'); }, done = app.locator('#fatti li');
  await expect(f).toBeFocused();
  // the reader beeps twice: it is still one loan
  await read('9788807900389'); await read('9788807900389');
  await expect(done.first()).toContainText('Prestato a Mario Rossi fino al');
  await expect(app.locator('#chi')).toContainText('Ha adesso: 2');
  await expect(done).toHaveCount(1);
  await read('LIB-' + id.blue);
  await expect(done.first()).toContainText('Restituito da Mario Rossi');
  await done.first().getByRole('button', { name: 'Com’è tornato?' }).click();
  await app.getByRole('dialog').getByLabel('Condizioni al rientro').fill('Graffiato');
  await app.getByRole('dialog').getByRole('button', { name: 'Salva' }).click();
  await expect(app.getByRole('dialog')).toHaveCount(0);
  await expect(done).toHaveCount(2);
  expect((await lib.api('GET', '/loans?libro=' + id.blue)).items[0].stato_rientro).toBe('Graffiato');
  // two copies at home: it is asked which
  await read('LIB-' + id.twins);
  await app.getByRole('dialog').getByLabel('Due copie').selectOption({ index: 1 });
  await app.getByRole('dialog').getByRole('button', { name: 'Questa' }).click();
  await expect(done.first()).toContainText('Due copie');
  expect((await lib.api('GET', '/loans?stato=aperti&libro=' + id.twins)).items[0].copia).toBe(2);
  // by mistake
  await done.first().getByRole('button', { name: 'Annulla' }).click();
  await expect(done).toHaveCount(2);
  expect((await lib.api('GET', '/loans?libro=' + id.twins)).items).toEqual([]);
});
test('a name is enough, known or new; without one, things only come back', async ({ app, lib }) => {
  await app.open('/prestiti');
  await app.getByRole('link', { name: 'Leggi i codici' }).click();
  const f = app.locator('#lettura input'), says = app.locator('main [role=status]');
  await f.fill('LIB-' + id.twins); await app.keyboard.press('Enter');
  await expect(app.locator('#toasts')).toContainText('per prestarlo leggi prima una tessera');
  await f.pressSequentially('mar');
  await app.getByRole('option', { name: /Mario Rossi/ }).click();
  await expect(app.locator('#chi')).toContainText('Mario Rossi');
  await expect(f).toHaveValue('');
  await app.getByRole('button', { name: 'Ho finito con Mario Rossi' }).click();
  await expect(app.locator('#chi')).toContainText('Nessuna persona scelta');
  await f.fill('LIB-' + id.rosa); await app.keyboard.press('Enter');
  await expect(app.locator('#fatti li')).toContainText('Restituito da Mario Rossi');
  await app.locator('#fatti').getByRole('button', { name: 'Annulla' }).click();
  await expect(says).toHaveText('Annullato.');
  expect((await lib.api('GET', '/loans?stato=aperti&libro=' + id.rosa)).items).toHaveLength(1);
  await f.fill('Elena Verdi'); await app.keyboard.press('Enter');
  const d = app.getByRole('dialog');
  await expect(d.getByLabel('Nome')).toHaveValue('Elena Verdi');
  await d.getByRole('button', { name: 'Salva' }).click();
  await expect(app.locator('#chi')).toContainText('Elena Verdi');
});
test('cards on a sheet, and the history as a spreadsheet', async ({ app }) => {
  await app.open('/persone');
  await app.getByRole('button', { name: 'Tessere' }).click();
  const d = app.getByRole('dialog');
  await d.getByLabel('Misura').selectOption('a4-2x7');
  await expect(d.getByLabel('Etichette già usate sul foglio')).toBeVisible();
  expect((await app.save_(() => d.getByRole('button', { name: 'Crea il PDF' }).click())).subarray(0, 4).toString()).toBe('%PDF');
  await app.open('/prestiti');
  await app.getByRole('button', { name: 'Esporta' }).click();
  expect((await app.save_(() => d.getByRole('button', { name: 'Esporta' }).click())).subarray(0, 2).toString()).toBe('PK');
  await app.open('/persone/' + id.mario);
  await app.getByRole('button', { name: 'Esporta' }).click();
  await d.getByLabel('Formato').selectOption('csv');
  const csv = (await app.save_(() => d.getByRole('button', { name: 'Esporta' }).click())).toString();
  expect(csv).toContain('Kind of Blue'); expect(csv).toContain('Graffiato');
});
test('who still has something stays', async ({ app }) => {
  await app.open('/persone/' + id.mario);
  await app.getByRole('button', { name: 'Elimina', exact: true }).first().click();
  await app.getByRole('dialog').getByRole('button', { name: 'Elimina' }).click();
  await app.toast('Ha ancora qualcosa in prestito');
});
