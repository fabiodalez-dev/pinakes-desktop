// The people of the house: one computer that changes hands, and the phones of who was invited by name.
const { test, expect } = require('./lib.js');
test.describe.configure({ mode: 'serial' });
let at, door, dune, hidden;

test.beforeAll(async ({ lib }, info) => {
  at = 8720 + info.parallelIndex; door = `http://127.0.0.1:${at}/`;
  await lib.api('PUT', '/net', { porta: at });
  dune = (await lib.api('POST', '/books', { titolo: 'Dune', autori: [{ nome: 'Frank Herbert' }], numero_pagine: 500, stato_lettura: 'letto', date_read: '2025-01-02', rating: 5, private_comment: 'Solo mio' })).id;
  hidden = (await lib.api('POST', '/books', { titolo: 'Non per bambini' })).id;
});
test.afterAll(async ({ lib }) => { await lib.api('PUT', '/net', { accesa: false }); });
const phone = async browser => (await browser.newContext({ viewport: { width: 390, height: 844 }, locale: 'it-IT', userAgent: 'Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X)' })).newPage();
const link = async app => { const u = app.locator('dialog .indirizzo'); await expect(u).toHaveText(/entra/); return door + (await u.textContent()).replace(/^.*\/#/, '#'); };

test('who lives alone finds nothing to choose', async ({ app }) => {
  await app.open(`/libro/${dune}`);
  await expect(app.locator('#lettore select')).toHaveCount(0);
  await app.locator('#altro').click();
  await expect(app.getByRole('button', { name: 'Preferito' })).toBeVisible();
  await expect(app.getByRole('button', { name: 'Chi lo vede' })).toHaveCount(0);
});

test('a second person has their own votes on the same book', async ({ app }) => {
  await app.open('/impostazioni?s=casa');
  await app.getByRole('button', { name: 'Aggiungi una persona' }).click();
  await app.locator('dialog').getByLabel('Nome').fill('Anna');
  await app.locator('dialog').getByRole('button', { name: 'Salva' }).click();
  await expect(app.locator('#lettori')).toContainText('Anna');
  await app.open(`/libro/${dune}`);
  await expect(app.locator('main')).toContainText('Solo mio');
  await app.getByLabel('Chi usa la biblioteca adesso').selectOption('Anna');
  await expect(app.locator('main')).not.toContainText('Solo mio');
  await expect(app.locator('main [name=stato_lettura]')).toHaveValue('da_leggere');
  await app.locator('main [name=stato_lettura]').selectOption('in_lettura');
  await app.toast('Salvato.');
  await app.getByLabel('Chi usa la biblioteca adesso').selectOption('Proprietario');
  await expect(app.locator('main [name=stato_lettura]')).toHaveValue('letto');
  await expect(app.locator('main')).toContainText('Solo mio');
});

test('the name chosen keeps the focus, also when the list of names comes after the page', async ({ app, lib }) => {
  // who lives here is asked apart from the page: here the answer is the last to come
  let slow = false;
  await app.route('**/api/readers', async r => { if (slow && r.request().method() === 'GET') await new Promise(ok => setTimeout(ok, 500)); await r.continue(); });
  await app.open(`/libro/${dune}`);
  const who = app.getByLabel('Chi usa la biblioteca adesso');
  try {
    slow = true;
    await who.selectOption('Anna');
    await expect(app.locator('main')).not.toContainText('Solo mio');
    await expect(who).toBeEnabled();
    await expect(who).toBeFocused();
  } finally { await lib.api('PUT', '/readers/now', { id: null }); }
});

test('a wish of the others can become mine too', async ({ app, lib }) => {
  const anna = (await lib.api('GET', '/readers')).items[0].id;
  await lib.api('PUT', '/readers/now', { id: anna });
  await lib.api('POST', '/books', { titolo: 'Il sogno di Anna', is_desiderata: 1 });
  await lib.api('PUT', '/readers/now', { id: null });
  await app.open('/desideri');
  await expect(app.locator('.volume')).toHaveCount(0);
  await app.getByRole('link', { name: 'Di tutta la casa' }).click();
  await app.locator('.volume', { hasText: 'Il sogno di Anna' }).locator('a').click();
  await app.locator('#altro').click();
  await app.getByRole('button', { name: 'Aggiungi ai miei desideri' }).click();
  await expect(app.locator('#voglio')).toHaveText('Togli dai miei desideri');
  await app.open('/desideri');
  await expect(app.locator('.volume')).toHaveCount(1);
});

test('invited by name: some titles are not there, the rest is read and voted for oneself', async ({ app, browser, lib }) => {
  await app.open('/impostazioni?s=rete');
  await app.getByRole('button', { name: 'Accendi' }).click();
  await expect(app.locator('#rete .stato')).toHaveText('Accesa');
  await app.open(`/libro/${hidden}`);
  await app.locator('#altro').click();
  await app.getByRole('button', { name: 'Chi lo vede' }).click();
  await app.locator('dialog').getByLabel('Anna').uncheck();
  await app.locator('dialog').getByRole('button', { name: 'Salva' }).click();
  await expect(app.locator('dialog')).toHaveCount(0);
  await app.open('/impostazioni?s=casa');
  await expect(app.locator('#lettori')).toContainText('1 scelti a mano');
  await app.locator('#lettori').getByRole('button', { name: 'Invita' }).click();
  const url = await link(app), p = await phone(browser);
  await p.goto(url);
  await expect(p.locator('#lettore')).toHaveText('Anna');
  await app.toast('È entrato: iPhone');
  await expect(p.locator('.volume')).toHaveCount(1);
  await p.locator('.volume a').click();
  await expect(p.locator('main')).not.toContainText('Solo mio');
  await expect(p.locator('#mia [name=stato_lettura]')).toHaveValue('in_lettura');
  await p.locator('#mia').getByRole('button', { name: '4 su 5' }).click();
  await expect(p.locator('#mia [data-voto="4"]')).toHaveAttribute('aria-pressed', 'true');
  await p.locator('#mia [name=private_comment]').fill('Di Anna');
  await p.locator('#mia [name=private_comment]').blur();
  await expect(p.locator('#toasts')).toContainText('Salvato.');
  await expect.poll(async () => (await lib.api('GET', `/books/${dune}`)).private_comment).toBe('Solo mio');
  expect(await p.evaluate(() => document.documentElement.scrollWidth - innerWidth)).toBeLessThanOrEqual(0);
  await p.goto(door + '#/prestiti');
  await expect(p).toHaveURL(door + '#/catalogo');
  // wishes are the one thing they add
  await p.goto(door + '#/catalogo/desideri');
  await p.getByRole('button', { name: 'Aggiungi un desiderio' }).click();
  await p.locator('dialog').getByLabel('Titolo').fill('Hyperion');
  await p.locator('dialog').getByRole('button', { name: 'Salva' }).click();
  await expect(p.locator('.volume', { hasText: 'Hyperion' })).toBeVisible();
  // from the computer Anna may now lend: the phone she has is enough
  await app.open('/impostazioni?s=casa');
  await expect(app.locator('#dispositivi')).toContainText('di Anna');
  await app.locator('#lettori').getByRole('button', { name: 'Modifica Anna' }).click();
  await app.locator('dialog').getByLabel('Dal suo telefono').selectOption('Presta e riprende');
  await app.locator('dialog').getByRole('button', { name: 'Salva' }).click();
  await expect(app.locator('#lettori')).toContainText('Presta e riprende');
  await p.goto('about:blank');
  await p.goto(door + '#/prestiti');
  await p.getByRole('button', { name: 'Nuovo prestito' }).click();
  await p.locator('dialog [name=libro]').fill('Dun');
  await p.locator('dialog [role=option]').first().click();
  await p.locator('dialog [name=persona]').fill('Marta');
  await p.locator('dialog').getByRole('button', { name: 'Presta', exact: true }).click();
  await expect(p.locator('main tbody')).toContainText('Marta');
  await expect(p.getByRole('button', { name: 'Elimina' })).toHaveCount(0);
  await p.locator('main tbody a').first().click();
  await expect(p).toHaveURL(new RegExp(`#/scheda/${dune}$`));
  // gone with the person
  await app.locator('#lettori').getByRole('button', { name: 'Elimina Anna' }).click();
  await app.locator('dialog').getByRole('button', { name: 'Elimina' }).click();
  await expect(app.locator('#lettori')).toHaveCount(0);
  await expect(app.locator('#lettore select')).toHaveCount(0);
  await p.goto('about:blank'); await p.goto(door);
  await expect(p.locator('main')).toContainText('inquadra il codice');
  await p.context().close();
});

test('on the phone a choice made from the keyboard leaves the focus where it was', async ({ app, browser, lib }) => {
  const bruno = (await lib.api('POST', '/readers', { nome: 'Bruno' })).id;
  await lib.api('PUT', '/readers/now', { id: bruno });
  const wish = (await lib.api('POST', '/books', { titolo: 'Il desiderio di Bruno', is_desiderata: 1 })).id;
  await lib.api('PUT', '/readers/now', { id: null });
  await app.open('/impostazioni?s=casa');
  await app.locator('#lettori').getByRole('button', { name: 'Invita' }).click();
  const url = await link(app), p = await phone(browser);
  await p.goto(url);
  await expect(p.locator('#lettore')).toHaveText('Bruno');
  await p.goto(door + `#/scheda/${dune}`);
  await p.locator('#mia [data-voto="3"]').focus();
  await p.keyboard.press('Enter');
  await expect(p.locator('#mia [data-voto="3"]')).toHaveAttribute('aria-pressed', 'true');
  await expect(p.locator('#mia [data-voto="3"]')).toBeFocused();
  await p.locator('#mia [name=stato_lettura]').focus();
  await p.locator('#mia').evaluate(x => { x.dataset.prima = '1'; });
  await p.locator('#mia [name=stato_lettura]').selectOption('in_lettura');
  // the page drawn again, not the one that is about to go
  await expect(p.locator('#mia[data-prima]')).toHaveCount(0);
  await expect(p.locator('#mia [name=stato_lettura]')).toHaveValue('in_lettura');
  await expect(p.locator('#mia [name=stato_lettura]')).toBeFocused();
  // a note is saved on the way out of it: whatever took the focus keeps it
  await p.locator('#mia [name=private_comment]').fill('Di Bruno');
  const sent = p.waitForResponse(r => r.request().method() === 'PUT' && r.url().endsWith(`/books/${dune}`));
  await p.locator('#mia [data-voto="1"]').focus();
  await sent;
  await p.waitForTimeout(400);
  await expect(p.locator('#mia [data-voto="1"]')).toBeFocused();
  await expect(p.locator('#mia [name=private_comment]')).toHaveValue('Di Bruno');
  await p.goto(door + `#/scheda/${wish}`);
  await p.getByRole('button', { name: 'Togli dai miei desideri' }).focus();
  await p.keyboard.press('Enter');
  await expect(p.getByRole('button', { name: 'Aggiungi ai miei desideri' })).toBeFocused();
  await p.context().close();
  await lib.api('DELETE', `/readers/${bruno}`);
});
