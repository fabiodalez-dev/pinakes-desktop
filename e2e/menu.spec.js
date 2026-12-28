// The menu can keep its icons alone, on every page, and stays as it was left.
const { AxeBuilder } = require('@axe-core/playwright');
const { test, expect } = require('./lib.js');
const width = page => page.locator('#side').evaluate(e => e.getBoundingClientRect().width);
const names = page => expect.poll(() => width(page)).toBeGreaterThan(200);
const icons = page => expect.poll(() => width(page)).toBeLessThan(90);
// each test begins with the names: the page of the one before may have been closed while its last choice was still on its way to the library
test.beforeEach(async ({ lib }) => { await lib.api('PUT', '/settings', { barra: '' }); });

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

// U5: seventeen entries are more than a low window holds. Under 800 pixels of height the rhythm is tighter and all of them are there;
// lower still the middle scrolls, and files and settings, the last group, never leave.
const inView = page => page.locator('#side a.voce').evaluateAll(l => l.map(a => { const r = a.getBoundingClientRect(); return r.top >= 0 && r.bottom <= innerHeight && document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2)?.closest('a') === a; }));
test('a low window shows the whole menu, and the last group never leaves', async ({ app: page, lib }) => {
  // the test before this one leaves the icons alone
  await lib.api('PUT', '/settings', { barra: '' });
  await page.setViewportSize({ width: 1280, height: 720 });
  await page.open('/');
  await names(page);
  const all = await inView(page);
  expect(all.length).toBe(17);
  expect(all, 'every entry at 1280×720').toEqual(Array(17).fill(true));
  expect(await page.locator('#side .voci').evaluate(e => e.scrollHeight - e.clientHeight), 'nothing to scroll').toBeLessThanOrEqual(0);
  // tighter, not smaller than a finger
  expect(Math.min(...await page.locator('#side a.voce').evaluateAll(l => l.map(a => a.getBoundingClientRect().height)))).toBeGreaterThanOrEqual(24);
  // the second line is still what a screen reader says
  await expect(page.locator('#side').getByRole('link', { name: 'Collezione Libri, dischi e film' })).toBeVisible();
  for (const [w, h] of [[1280, 860], [1280, 520]]) {
    await page.setViewportSize({ width: w, height: h });
    const seen = await inView(page);
    expect(seen.slice(-2), `files and settings at ${w}×${h}`).toEqual([true, true]);
    expect(seen.includes(false), `the middle scrolls at ${w}×${h}`).toBe(true);
    // the keyboard brings an entry of the middle into view
    await page.locator('#side a[href="#/statistiche"]').focus();
    expect((await inView(page))[14]).toBe(true);
    expect(await page.evaluate(() => [document.documentElement.scrollTop, document.body.scrollTop])).toEqual([0, 0]);
  }
  // the icons alone follow the same rule
  await page.keyboard.press('Escape'); await page.locator('#main').focus(); await page.keyboard.press('m');
  await icons(page);
  expect((await inView(page)).slice(-2)).toEqual([true, true]);
});
