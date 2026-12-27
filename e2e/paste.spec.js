// A list of codes pasted from anywhere, and what becomes of each one.
const { test, expect } = require('./lib.js');

test('a pasted list is checked first, then goes to the queue', async ({ app: page, lib }) => {
  const mine = await lib.api('POST', '/books', { titolo: 'Già mio', isbn13: '9780306406157' });
  await page.open('/aggiungi/raffica');
  await page.getByText('Incolla un elenco di codici').click();
  await page.getByLabel('Elenco').fill('Ecco i miei libri:\n978-88-07-90038-9, 0-306-40615-2 (già letto)\n8807900386; ISBN 9788806219352\n9788806219350');
  await page.getByRole('button', { name: 'Controlla l’elenco' }).click();
  const box = page.locator('#elenco');
  await expect(box).toContainText('Codici trovati: 5');
  await expect(box.locator('details', { hasText: 'Non validi, non aggiunti: 1' }).locator('li')).toHaveText('9788806219350');
  await box.getByText('Ripetuti: 1').click();
  await expect(box.getByText('8807900386', { exact: true })).toBeVisible();
  await box.getByText('Già in biblioteca: 1').click();
  await expect(box.getByRole('link', { name: 'Già mio' })).toHaveAttribute('href', `#/libro/${mine.id}`);
  // nothing has been added yet
  expect((await lib.api('GET', '/books')).total).toBe(1);
  await box.getByRole('button', { name: 'Cerca e aggiungi: 2' }).click();
  await expect(page.locator('#letti .ok')).toHaveCount(2);
  const { items } = await lib.api('GET', '/books?sort=primi');
  expect(items.map(b => b.isbn13)).toEqual(['9780306406157', '9788807900389', '9788806219352']);
  // the same list again: everything is here
  await page.getByText('Incolla un elenco di codici').click();
  await page.getByLabel('Elenco').fill('9788807900389 9788806219352');
  await page.getByRole('button', { name: 'Controlla l’elenco' }).click();
  await expect(box).toContainText('Non c’è niente di nuovo da aggiungere.');
  await page.getByLabel('Elenco').fill('solo parole, e il 1980');
  await page.getByRole('button', { name: 'Controlla l’elenco' }).click();
  await expect(box).toContainText('Nessun codice trovato in questo testo.');
});

test('deferred scans last through reload and run only on request', async ({ app: page, lib }) => {
  const size = (await lib.api('GET', '/books')).total;
  let lookups = 0;
  page.on('request', r => { if (r.url().includes('/api/lookup?')) lookups++; });
  await page.open('/aggiungi/raffica');
  await page.locator('#rinvia').check();
  const field = page.locator('#raffica input');
  for (const code of ['978-88-452-9261-3', '9788845292613', '9780306406157']) {
    await field.fill(code);
    await field.press('Enter');
  }
  const box = page.locator('#attesa-codici');
  await expect(box.locator('summary')).toHaveText('Scansioni salvate: 2');
  await page.reload();
  await expect(box.locator('summary')).toHaveText('Scansioni salvate: 2');
  await box.locator('summary').click();
  await box.locator('[data-code="9780306406157"]').click();
  await expect(box.locator('summary')).toHaveText('Scansioni salvate: 1');
  expect(lookups).toBe(0);
  expect((await lib.api('GET', '/books')).total).toBe(size);
  await box.locator('[data-resume]').click();
  await expect(page.locator('#letti .ignoto')).toHaveCount(1);
  expect((await lib.api('GET', '/scan/queue')).items).toEqual(['9788845292613']);
  await page.locator('[data-soli]').click();
  await expect(page.locator('#letti .ok')).toHaveCount(1);
  await expect(box).toBeHidden();
  expect((await lib.api('GET', '/scan/queue')).items).toEqual([]);
});
