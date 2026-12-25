// The year of who reads: a goal, how it goes, what was read.
const { test, expect } = require('./lib.js');
test.use({ actionTimeout: 5000 });
const year = new Date().getFullYear();

test('a goal for the year, and what was read in it', async ({ app, lib }) => {
  const b = await lib.api('POST', '/books', { titolo: 'Letto due volte', autori: [{ nome: 'Ada Neri' }], stato_lettura: 'letto', date_read: `${year}-01-02` });
  await lib.api('POST', `/books/${b.id}/readings`, { fine: `${year}-01-03`, nota: 'Meglio della prima' });
  await app.open('/statistiche/letture');
  const box = app.locator('#anno');
  await expect(box.locator('li')).toHaveCount(2);
  await expect(box).toContainText('Meglio della prima');
  await box.getByRole('button', { name: 'Scegli un obiettivo' }).click();
  await app.locator('dialog').getByLabel('Quanti in un anno').fill('3');
  await app.locator('dialog').getByRole('button', { name: 'Salva' }).click();
  await expect(box.locator('h2')).toHaveText(`Obiettivo ${year}: 2 su 3`);
  await expect(box).toContainText('Ne mancano 1');
  await app.open(`/statistiche?anno=${year - 1}`);
  await expect(box.locator('h2')).toHaveText('Obiettivo dell’anno');
  await expect(box.locator('li')).toHaveCount(0);
  await app.open('/statistiche/letture');
  await box.getByRole('button', { name: 'Cambia l’obiettivo' }).click();
  await app.locator('dialog').getByLabel('Quanti in un anno').fill('2');
  await app.locator('dialog').getByRole('button', { name: 'Salva' }).click();
  await expect(box).toContainText('Obiettivo raggiunto.');
});
test('the program looks for a newer version only when asked', async ({ app }) => {
  const asked = [];
  app.on('request', r => r.url().includes('/update') && asked.push(r.url()));
  await app.open('/impostazioni');
  expect(asked).toEqual([]);
  await app.getByRole('button', { name: 'Controlla aggiornamenti' }).click();
  await expect(app.locator('#nuove')).toContainText('Le versioni non sono pubbliche');
  await expect(app.locator('#nuove').getByRole('button', { name: 'Apri la pagina' })).toBeVisible();
});
test('a Goodreads file from the page of the imports', async ({ app, lib }) => {
  await app.open('/scambio');
  await app.locator('#imp input').setInputFiles({ name: 'goodreads.csv', mimeType: 'text/csv', buffer: Buffer.from('Title,Author,My Rating,Date Read,Exclusive Shelf\n"Emma (Classics, #4)",Jane Austen,4,2022/05/06,read\n') });
  await expect(app.locator('#ant')).toContainText('Emma');
  await app.locator('#ant').getByRole('button', { name: /^Importa/ }).click();
  await expect.poll(async () => (await lib.api('GET', '/books?q=emma')).items[0]?.collana ?? (await lib.api('GET', '/books?q=emma')).total).toBeTruthy();
  const b = await lib.api('GET', '/books/' + (await lib.api('GET', '/books?q=emma')).items[0].id);
  expect([b.titolo, b.collana, b.rating, b.date_read]).toEqual(['Emma', 'Classics', 4, '2022-05-06']);
});
