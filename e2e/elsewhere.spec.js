// Where a book is on the other sites, and where to look for one that nobody here knows.
const { test, expect } = require('./lib.js');

test('a book leads to its pages elsewhere, and one can be written by hand', async ({ app: page, lib }) => {
  const b = await lib.api('POST', '/books', { titolo: 'Il Signore degli Anelli', isbn13: '9788845292613' });
  await page.open(`/libro/${b.id}`);
  const links = page.locator('#altrove');
  await expect(links.getByRole('link')).toHaveText(['Goodreads', 'WorldCat', 'LibraryThing', 'Google Books']);
  await expect(links.getByRole('link', { name: 'LibraryThing' })).toHaveAttribute('href', 'https://www.librarything.com/isbn/9788845292613');
  await page.open(`/libro/${b.id}/modifica`);
  await expect(page.locator('#numeri')).toContainText('si creano dall’ISBN');
  await page.getByLabel('Goodreads').fill('https://www.goodreads.com/book/show/9661681-il-signore-degli-anelli');
  await page.getByRole('button', { name: 'Salva', exact: true }).click();
  await expect(links.getByRole('link', { name: 'Goodreads' })).toHaveAttribute('href', 'https://www.goodreads.com/book/show/9661681');
  await page.open(`/scheda/${b.id}`);
  await expect(page.locator('aside').getByRole('link', { name: 'WorldCat' })).toBeVisible();
});
test('what no catalogue knows is looked for on WorldCat', async ({ app: page }) => {
  await page.open('/aggiungi');
  const q = page.locator('main [name=q]');
  await q.fill('9780306406157'); await q.press('Enter');
  await expect(page.getByRole('link', { name: 'Cerca su WorldCat' })).toHaveAttribute('href', 'https://search.worldcat.org/search?q=bn%3A9780306406157');
  await q.fill('titolo che non esiste'); await q.press('Enter');
  await expect(page.getByRole('link', { name: 'Cerca su WorldCat' })).toHaveAttribute('href', 'https://search.worldcat.org/search?q=titolo%20che%20non%20esiste');
});
test('Europeana wants a key, and says whether it is good', async ({ app: page }) => {
  await page.open('/impostazioni?s=servizi');
  const card = page.locator('.servizio', { has: page.getByRole('heading', { name: 'Europeana' }) });
  await page.route('**/api/settings/europeana', r => r.fulfill({ json: { stato: 'rifiutato' } }));
  await card.getByLabel('Chiave di Europeana').fill('prova');
  await card.getByRole('button', { name: 'Salva e prova' }).click();
  await expect(card.locator('.stato')).toHaveText('Chiave rifiutata');
});
