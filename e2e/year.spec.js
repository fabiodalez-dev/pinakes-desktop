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
  app.on('request', r => r.url().includes('/api/update') && asked.push(r.url()));
  await app.open('/impostazioni?s=info');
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

test('native updates require consent and stop on backup failure', async ({ app }) => {
  await app.addInitScript(() => {
    window.updates = { checks: 0, installs: [], version: '0.6.1' };
    window.__TAURI__ = { core: {
      convertFileSrc: x => x, Channel: class {},
      invoke: async (cmd, a) => {
        if (cmd === 'check_update') { window.updates.checks++; return window.updates.version; }
        if (cmd === 'install_update') {
          window.updates.installs.push(a.version);
          a.progress.onmessage(44);
          await new Promise(resolve => { window.completeUpdate = resolve; });
          throw 'backup';
        }
        if (cmd !== 'api') return;
        const r = await fetch(a.path, { method: a.method, body: a.body == null ? undefined : JSON.stringify(a.body) });
        return { status: r.status, body: await r.json() };
      },
    } };
  });
  await app.open('/impostazioni?s=aggiornamenti');
  const area = app.locator('#aggiornamenti');
  await expect(area).toBeVisible();
  expect(await app.evaluate(() => window.updates.checks)).toBe(0);
  await area.getByRole('checkbox').check();
  await expect(area.locator('.accanto')).toHaveText('Salvato');
  await app.reload();
  await expect(area).toContainText('0.6.1');
  expect(await app.evaluate(() => window.updates.checks)).toBe(1);
  const install = area.getByRole('button', { name: 'Installa e riavvia' });
  await install.click();
  await app.getByRole('button', { name: 'Annulla', exact: true }).click();
  expect(await app.evaluate(() => window.updates.installs)).toEqual([]);
  await install.click();
  await app.locator('dialog').getByRole('button', { name: 'Installa e riavvia' }).click();
  await expect(app.getByRole('progressbar')).toHaveJSProperty('value', 44);
  await app.evaluate(() => window.completeUpdate());
  await expect(area).toContainText('Aggiornamento annullato.');
  expect(await app.evaluate(() => window.updates.installs)).toEqual(['0.6.1']);
  await app.reload();
  await expect(area.getByRole('checkbox')).toBeChecked();
  expect(await app.evaluate(() => window.updates.checks)).toBe(0);
  await app.evaluate(() => { window.updates.version = null; });
  await area.locator('#agg').click();
  await expect(area).toContainText('Hai già l’ultima versione.');
});
