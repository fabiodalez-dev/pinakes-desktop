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
  await expect(box.locator('details', { hasText: 'Sbagliati, che non aggiungo: 1' }).locator('li')).toHaveText('9788806219350');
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
  await expect(box).toContainText('In questo testo non trovo nessun codice.');
});
