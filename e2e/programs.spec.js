// The library for one's own programs: turned on in the settings, a key made, used, and revoked.
const { test, expect } = require('./lib.js');
const AxeBuilder = require('@axe-core/playwright').default;

test('a key is made in the settings, a program uses it, and once revoked it opens nothing', async ({ app, lib }, info) => {
  const at = 8780 + info.parallelIndex, door = `http://127.0.0.1:${at}/api/v1`;
  // the door is taken: another is asked for
  const other = require('node:net').createServer().listen(at + 10, '127.0.0.1');
  await lib.api('PUT', '/net', { porta: at + 10 });
  await lib.api('POST', '/books', { titolo: 'Emma', autori: [{ nome: 'Jane Austen' }] });
  const call = (key, path, o = {}) => fetch(door + path, { ...o, headers: { authorization: `Bearer ${key}` } });
  await app.open('/impostazioni?s=programmi');
  const box = app.locator('#programmi');
  await box.getByRole('button', { name: 'Attiva l’accesso', exact: true }).click();
  await app.locator('dialog').getByLabel('Porta').fill(String(at));
  await app.locator('dialog').getByRole('button', { name: 'Salva' }).click();
  other.close();
  await expect(box.locator('.indirizzo')).toContainText(':' + at + '/api/v1');
  await box.getByRole('button', { name: 'Crea una chiave' }).click();
  await app.locator('dialog').getByRole('button', { name: 'Crea', exact: true }).click();
  await expect(app.locator('dialog')).toContainText('Scrivi il nome.');
  await app.locator('dialog').getByLabel('Nome').fill('Il mio script');
  await app.locator('dialog').getByRole('button', { name: 'Crea', exact: true }).click();
  const shown = app.locator('dialog .indirizzo');
  await expect(shown).toHaveText(/^pnk_[0-9a-f]{64}$/);
  const key = await shown.textContent();
  expect((await new AxeBuilder({ page: app }).include('dialog').analyze()).violations.map(v => v.id)).toEqual([]);
  await app.locator('dialog').getByRole('button', { name: 'Chiudi' }).click();
  await expect(app.locator('body')).not.toContainText(key);
  expect((await (await call(key, '/books?q=austen')).json()).items[0].titolo).toBe('Emma');
  expect((await call(key, '/books', { method: 'POST', body: '{"titolo":"x"}' })).status).toBe(403);
  await app.reload();
  await expect(box.locator('#chiavi')).toContainText('Il mio script');
  await expect(box.locator('#chiavi')).toContainText('Sola lettura');
  await expect(box.locator('#chiavi')).not.toContainText('Mai');
  const [file] = await Promise.all([app.waitForEvent('download'), box.getByRole('button', { name: 'Salva la descrizione (OpenAPI)' }).click()]);
  expect(file.suggestedFilename()).toBe('pinakes-openapi.json');
  await box.getByRole('button', { name: 'Revoca' }).click();
  await app.locator('dialog').getByRole('button', { name: 'Revoca' }).click();
  await expect(box.locator('#chiavi')).toHaveCount(0);
  expect((await call(key, '/books')).status).toBe(401);
  await box.getByRole('button', { name: 'Disattiva l’accesso' }).click();
  await expect(box.getByRole('button', { name: 'Attiva l’accesso', exact: true })).toBeVisible();
  await expect(call(key, '/books')).rejects.toThrow();
});
