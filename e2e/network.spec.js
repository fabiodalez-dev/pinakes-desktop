// The library on the phones at home: opened from the settings, entered with the code or the password, by a small screen.
const { test, expect } = require('./lib.js');
test.describe.configure({ mode: 'serial' });
let at, phone, door;

test.beforeAll(async ({ browser, lib }, info) => {
  at = 8700 + info.parallelIndex; door = `http://127.0.0.1:${at}/`;
  await lib.api('PUT', '/net', { porta: at });
  await lib.api('POST', '/books', { titolo: 'Il nome della rosa', autori: [{ nome: 'Umberto Eco' }], private_comment: 'Solo mio' });
  phone = await (await browser.newContext({ viewport: { width: 390, height: 844 }, locale: 'it-IT', userAgent: 'Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X)' })).newPage();
});
test.afterAll(async ({ lib }) => { await phone.context().close(); await lib.api('PUT', '/net', { accesa: false }); });

test('it is shut until somebody turns it on, and says where to go', async ({ app }) => {
  await expect(phone.goto(door)).rejects.toThrow();
  await app.open('/impostazioni?s=rete');
  await app.getByRole('button', { name: 'Accendi' }).click();
  await expect(app.locator('#rete .stato')).toHaveText('Accesa');
  await expect(app.locator('#rete')).toContainText('Finché non scegli una password');
  await phone.goto(door);
  await expect(phone.locator('main')).toContainText('inquadra il codice');
  await expect(phone.locator('input')).toHaveCount(0);
});

test('a phone reads the code, comes in and only looks', async ({ app, lib }) => {
  await app.open('/impostazioni?s=rete');
  await app.getByRole('button', { name: 'Fai entrare un dispositivo' }).click();
  await expect(app.locator('.qr svg')).toBeVisible();
  await expect(app.locator('dialog .indirizzo')).toHaveText(new RegExp(`^http://[\\d.]+:${at}/#/entra/\\w{32}$`));
  // the code is a real one: it is read back from the picture, as a phone would
  const url = await app.locator('dialog .indirizzo').textContent(), shot = await app.locator('.qr').screenshot({ type: 'png' });
  const read = await (await fetch(lib.url + 'api/scan', { method: 'POST', body: shot })).json();
  expect(read.codici).toEqual([url]);
  await phone.goto('about:blank');
  await phone.goto(door + url.slice(url.indexOf('#')));
  await expect(phone.locator('main')).toContainText('Il nome della rosa');
  await expect(phone).toHaveURL(door + '#/catalogo');
  await app.toast('È entrato: iPhone');
  await expect(app.locator('dialog')).toHaveCount(0);
  await expect(app.locator('#dispositivi tbody tr')).toHaveCount(1);
  // no way to the other area, not even by writing its address
  await expect(phone.locator('#aree')).toBeHidden();
  for (const p of ['/libri', '/impostazioni', '/aggiungi']) { await phone.goto('about:blank'); await phone.goto(door + '#' + p); await expect(phone).toHaveURL(door + '#/catalogo'); }
  await phone.locator('.volume').first().click();
  await expect(phone.locator('main h1')).toHaveText('Il nome della rosa');
  await expect(phone.locator('main')).not.toContainText('Solo mio');
  // who has no name here sees how the reading goes, and has nothing to mark it with
  await expect(phone.locator('.segni')).toContainText('Da leggere');
  await expect(phone.locator('.gesti, #presta')).toHaveCount(0);
  expect(await phone.evaluate(() => document.documentElement.scrollWidth - innerWidth)).toBeLessThanOrEqual(0);
});

test('who only looks sees the series with their gaps, and neither loans nor figures', async ({ lib }) => {
  const { id } = await lib.api('POST', '/books', { titolo: 'Terzo della saga', collana: 'Saga di casa', numero_serie: '3', prezzo: 12 });
  await lib.api('POST', '/loans', { libro_id: id, persona: 'Anna Segreta' });
  await phone.goto('about:blank'); await phone.goto(door + '#/catalogo/collane');
  await phone.getByRole('link', { name: /Saga di casa/ }).click();
  await expect(phone.locator('.posto-vuoto')).toHaveText(['1', '2']);
  await phone.locator('main .volume a').click();
  await expect(phone.locator('main h1')).toHaveText('Terzo della saga');
  await expect(phone.locator('#presta')).toHaveCount(0);
  await expect(phone.locator('main')).not.toContainText('Anna Segreta');
  for (const p of ['/prestiti', '/prestiti/attese', '/prestiti/presi', '/prestiti/calendario', '/statistiche', '/statistiche/arrivi']) { await phone.goto('about:blank'); await phone.goto(door + '#' + p); await expect(phone).toHaveURL(door + '#/catalogo'); }
  for (const l of (await lib.api('GET', '/loans')).items.filter(x => x.libro_id === id)) await lib.api('DELETE', `/loans/${l.id}`);
  await lib.api('DELETE', `/books/${id}`);
});
test('the square codes of the labels open the item and the shelf, never the card of a person', async ({ lib }) => {
  const s = await lib.api('POST', '/shelves', { nome: 'Soffitta', tipo: 'stanza' }), b = await lib.api('POST', '/books', { titolo: 'In soffitta', posizione_id: s.id }), p = await lib.api('POST', '/people', { nome: 'Zoe Privata', contatti: '333 999' });
  const read = async c => { await phone.goto('about:blank'); await phone.goto(door + '#/c/' + c); };
  await read('LIB-' + b.id);
  await expect(phone.locator('main h1')).toHaveText('In soffitta');
  await read('POS-' + s.id);
  await expect(phone).toHaveURL(new RegExp('#/catalogo\\?posizione=' + s.id + '$'));
  await expect(phone.locator('main')).toContainText('In soffitta');
  await expect(phone.locator('main')).not.toContainText('Il nome della rosa');
  await read(p.codice);
  await expect(phone.locator('main')).toContainText('Nessuna scheda ha questo codice.');
  for (const to of ['/persone', '/persone/' + p.id, '/banco']) { await phone.goto('about:blank'); await phone.goto(door + '#' + to); await expect(phone).toHaveURL(door + '#/catalogo'); }
  await lib.api('DELETE', '/books/' + b.id);
});

test('from the computer it is allowed to change things, then taken off', async ({ app, lib }) => {
  await app.open('/impostazioni?s=rete');
  await app.getByLabel('iPhone può modificare').check();
  await expect(app.locator('#dispositivi .accanto')).toHaveText('Salvato');
  await expect.poll(async () => (await lib.api('GET', '/net')).dispositivi[0].gestisce).toBe(true);
  await phone.goto('about:blank');
  await phone.goto(door + '#/aggiungi');
  await expect(phone.locator('#aree')).toBeVisible();
  await expect(phone.locator('#side a[href="#/impostazioni"]')).toHaveCount(0);
  await phone.goto(door + '#/nuovo');
  await phone.getByLabel('Titolo', { exact: true }).fill('Dal telefono');
  await phone.getByRole('button', { name: 'Aggiungi alla biblioteca' }).click();
  await expect.poll(async () => (await lib.api('GET', '/books', undefined)).total).toBe(2);
  await app.locator('#dispositivi').getByRole('button', { name: 'Togli' }).click();
  await app.locator('dialog').getByRole('button', { name: 'Togli' }).click();
  await expect(app.locator('#dispositivi')).toHaveCount(0);
  await phone.goto('about:blank');
  await phone.goto(door);
  await expect(phone.locator('main')).toContainText('inquadra il codice');
});

test('with a password one types it, and gives a name to the device', async ({ app }) => {
  await app.open('/impostazioni?s=rete');
  await app.getByRole('button', { name: 'Scegli una password' }).click();
  await app.locator('dialog').getByLabel('Password').fill('corta');
  await app.locator('dialog').getByRole('button', { name: 'Salva' }).click();
  await expect(app.locator('dialog [role=alert]')).toContainText('almeno 8 caratteri');
  await app.locator('dialog').getByLabel('Password').fill('una password di casa');
  await app.locator('dialog').getByRole('button', { name: 'Salva' }).click();
  await expect(app.getByRole('button', { name: 'Cambia la password' })).toBeVisible();
  await phone.goto('about:blank');
  await phone.goto(door);
  await phone.getByLabel('Password').fill('sbagliata');
  await phone.getByRole('button', { name: 'Entra' }).click();
  await expect(phone.locator('[role=alert]')).toHaveText('Password sbagliata.');
  await phone.getByLabel('Password').fill('una password di casa');
  await phone.getByLabel('Come si chiama questo dispositivo?').fill('Telefono di Anna');
  await phone.getByRole('button', { name: 'Entra' }).click();
  await expect(phone.locator('main')).toContainText('Il nome della rosa');
  await app.open('/impostazioni');
  await expect(app.locator('#dispositivi')).toContainText('Telefono di Anna');
  await phone.getByRole('button', { name: 'Esci dalla biblioteca' }).click();
  await expect(phone.getByRole('button', { name: 'Entra' })).toBeVisible();
});

test('turned off, it is shut', async ({ app }) => {
  await app.open('/impostazioni?s=rete');
  await app.getByRole('button', { name: 'Spegni' }).click();
  await expect(app.getByRole('button', { name: 'Accendi' })).toBeVisible();
  await phone.goto('about:blank');
  await expect(phone.goto(door)).rejects.toThrow();
});

test('a switch of the network that is refused goes back, and says so beside it', async ({ app, lib }) => {
  await lib.api('PUT', '/net', { accesa: true, file: false });
  await app.open('/impostazioni?s=rete');
  const files = app.locator('#rete [name=file]'), said = app.locator('#rete label:has([name=file]) .accanto');
  let once = true;
  await app.route('**/api/net', r => once && r.request().method() === 'PUT' ? (once = false, r.fulfill({ status: 500, json: { error: 'Operazione non riuscita.' } })) : r.fallback());
  await files.click();
  await expect(said).toHaveText('Non salvato: Operazione non riuscita.');
  await expect(files).not.toBeChecked();
  expect((await lib.api('GET', '/net')).file).toBe(false);
  // from the keyboard, as Safari does not move it to a box that is clicked
  await files.focus();
  await app.keyboard.press('Space');
  await expect(said).toHaveText('Salvato');
  await expect(files).toBeFocused();
  expect((await lib.api('GET', '/net')).file).toBe(true);
  await lib.api('PUT', '/net', { accesa: false, file: false });
});
