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
