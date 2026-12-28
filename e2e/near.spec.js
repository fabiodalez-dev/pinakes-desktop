// A slip of the fingers in the search: what is nearest is offered, and never mixed with what was asked for.
const { test, expect } = require('./lib.js');
test.use({ actionTimeout: 5000 });
test.beforeAll(async ({ lib }) => {
  for (const [titolo, nome] of [['Il nome della rosa', 'Umberto Eco'], ['Le città invisibili', 'Italo Calvino'], ['Il barone rampante', 'Italo Calvino']]) await lib.api('POST', '/books', { titolo, autori: [{ nome }] });
});
const near = app => app.getByRole('region', { name: 'Forse cercavi' });

test('in the collection, set apart from the results; quotes ask for just that', async ({ app }) => {
  await app.open('/libri');
  const box = app.getByRole('searchbox', { name: 'Cerca' });
  await box.fill('clavino');
  await expect(app.getByRole('heading', { name: 'Nessun libro corrisponde' })).toBeVisible();
  await expect(near(app).locator('.volume')).toHaveCount(2);
  await expect(near(app).getByRole('status')).toContainText('clavino');
  await box.fill('"clavino"');
  await expect(near(app)).toHaveCount(0);
  await box.fill('calvino');
  await expect(app.locator('#esito .volume')).toHaveCount(2);
  await expect(near(app)).toHaveCount(0);
  await box.fill('clavino');
  await near(app).getByRole('link', { name: /Italo Calvino/ }).first().click();
  await expect(app.locator('#esito .volume')).toHaveCount(2);
  await expect(app).toHaveURL(/autore=\d+/);
  expect(app.url()).not.toContain('q=');
});

test('what is near comes right under the line of the results, where a low window still shows it', async ({ app }) => {
  await app.setViewportSize({ width: 1280, height: 620 });
  const under = async line => (await near(app).boundingBox()).y - (b => b.y + b.height)(await app.locator(line).boundingBox());
  await app.open('/catalogo');
  await app.locator('#trova').getByRole('searchbox').fill('il nome dela rossa');
  await expect(near(app).getByRole('link', { name: /Il nome della rosa/ })).toBeInViewport();
  expect(await under('.cat-filtri')).toBeLessThan(90);
  await app.open('/');
  await app.locator('.scegli-casa').getByRole('searchbox').fill('barnoe');
  await expect(near(app)).toContainText('Il barone rampante');
  expect(await under('#trovati > .testa')).toBeLessThan(90);
});

test('in the catalogue and on the front page too', async ({ app }) => {
  await app.open('/catalogo');
  await app.locator('#trova').getByRole('searchbox').fill('il nome dela rossa');
  await near(app).getByRole('link', { name: /Il nome della rosa/ }).click();
  await expect(app).toHaveURL(/#\/scheda\/\d+/);
  await app.open('/');
  await app.locator('.scegli-casa').getByRole('searchbox').fill('barnoe');
  await expect(near(app)).toContainText('Il barone rampante');
  // the arrows and the scroll of the catalogue know nothing of what is only near
  await expect(app.locator('#trovati > .scaffale')).toHaveCount(0);
});
