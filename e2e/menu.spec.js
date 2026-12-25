// The menu can keep its icons alone, on every page, and stays as it was left.
const { AxeBuilder } = require('@axe-core/playwright');
const { test, expect } = require('./lib.js');
const width = page => page.locator('#side').evaluate(e => e.getBoundingClientRect().width);
const names = page => expect.poll(() => width(page)).toBeGreaterThan(200);
const icons = page => expect.poll(() => width(page)).toBeLessThan(90);

test('only the icons, on every page and at the next start; then the names again', async ({ app: page }) => {
  await page.open('/');
  await names(page);
  await page.getByRole('button', { name: 'Lascia solo le icone nel menu' }).click();
  await icons(page);
  for (const p of ['/libri', '/prestiti', '/impostazioni']) { await page.open(p); await icons(page); }
  await page.waitForLoadState('networkidle'); await page.reload();
  await icons(page);
  const link = page.locator('#side').getByRole('link', { name: 'Scaffali' });
  await expect(link).toHaveAttribute('title', 'Scaffali');
  expect((await new AxeBuilder({ page }).include('#side').analyze()).violations).toEqual([]);
  await link.click();
  await expect(page.locator('main h1')).toHaveText('Scaffali');
  await page.getByRole('button', { name: 'Mostra i nomi nel menu' }).click();
  await names(page);
  await page.waitForLoadState('networkidle'); await page.reload();
  await names(page);
});

test('the key m does the same, but not while writing', async ({ app: page }) => {
  await page.open('/libri');
  const search = page.locator('.cerca input').first();
  await search.focus();
  await page.keyboard.type('mm m');
  await names(page);
  await search.blur();
  await page.keyboard.press('m');
  await icons(page);
  await page.keyboard.press('m');
  await names(page);
});

test('the catalogue keeps the whole window, and a narrow window keeps its own menu', async ({ app: page }) => {
  await page.open('/');
  await page.keyboard.press('m');
  await icons(page);
  await page.open('/catalogo');
  await expect(page.locator('#side')).toBeHidden();
  expect(await page.locator('main').evaluate(e => e.getBoundingClientRect().left)).toBe(0);
  await page.setViewportSize({ width: 700, height: 800 });
  await page.open('/');
  await expect(page.locator('#stringi')).toBeHidden();
  await page.locator('#menu').click();
  await expect(page.locator('#side').getByRole('link', { name: 'Scaffali' })).toBeVisible();
  expect(await page.locator('#side a.voce span').first().evaluate(e => e.getBoundingClientRect().width)).toBeGreaterThan(50);
});
