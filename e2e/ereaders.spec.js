const fs = require('node:fs'), net = require('node:net'), path = require('node:path');
const { test, expect, sheet } = require('./lib.js');
let book;
test.beforeAll(async ({ lib }) => { book = (await lib.api('POST', '/digital/new', { percorso: sheet('pinocchio.epub') })).id; });

test('without a reader it says what is needed; once connected, the book goes on it', async ({ app, lib }) => {
  await app.open(`/libro/${book}`);
  await app.getByRole('button', { name: 'Invia a un lettore' }).click();
  await expect(app.locator('dialog')).toContainText('Nessun lettore collegato.');
  await app.locator('dialog').getByRole('link', { name: 'Imposta i lettori' }).click();
  await expect(app.locator('main h1')).toHaveText('Lettori e dispositivi');
  const kobo = path.join(lib.dir, 'dischi', 'KOBOeReader');
  fs.mkdirSync(path.join(kobo, '.kobo'), { recursive: true });
  await app.getByRole('button', { name: 'Cerca di nuovo' }).click();
  await expect(app.locator('#cavo')).toContainText('Kobo');
  await app.open(`/libro/${book}`);
  await app.getByRole('button', { name: 'Invia a un lettore' }).click();
  await expect(app.getByRole('radio', { name: 'Kobo · con il cavo · EPUB' })).toBeChecked();
  await app.locator('dialog').getByRole('button', { name: 'Invia' }).click();
  await app.toast('Copiato su Kobo. Espelli il lettore prima di staccare il cavo.');
  await expect(app.locator('#invii li')).toContainText('EPUB · con il cavo');
  expect(fs.readdirSync(kobo).filter(n => n.endsWith('.epub'))).toEqual(['Le avventure di Pinocchio - Carlo Collodi.epub']);
  await app.getByRole('button', { name: 'Invia a un lettore' }).click();
  await app.locator('dialog').getByRole('button', { name: 'Invia' }).click();
  await expect(app.locator('dialog [role=alert]')).toHaveText('Il file è già sul lettore.');
});

test('an address and a mail server are set, tried and used', async ({ app }) => {
  // a server that takes everything, on this computer
  let heard = '';
  const server = net.createServer(c => { let data = false; c.on('error', () => {}); c.write('220 qui\r\n'); c.on('data', d => {
    heard += d;
    if (data) { if (heard.endsWith('\r\n.\r\n')) { data = false; c.write('250 preso\r\n'); } return; }
    for (const l of String(d).split('\r\n').filter(Boolean)) { if (l === 'DATA') data = true; c.write(l.startsWith('EHLO') ? '250-qui\r\n250 AUTH PLAIN\r\n' : l.startsWith('AUTH') ? '235 bene\r\n' : l === 'DATA' ? '354 avanti\r\n' : l === 'QUIT' ? '221 ciao\r\n' : '250 bene\r\n'); }
  }); });
  await new Promise(ok => server.listen(0, '127.0.0.1', ok));
  await app.open('/dispositivi');
  await app.getByLabel('Nome del lettore').fill('Kindle di casa');
  await app.getByLabel('Indirizzo del lettore').fill('sbagliato');
  await app.getByRole('button', { name: 'Aggiungi', exact: true }).click();
  await app.toast('Scrivi un indirizzo di posta valido.');
  await expect(app.getByLabel('Indirizzo del lettore')).toBeFocused();
  await app.getByLabel('Indirizzo del lettore').fill('casa@kindle.com');
  await app.getByRole('button', { name: 'Aggiungi', exact: true }).click();
  await expect(app.locator('#posta li')).toContainText('casa@kindle.com');
  await app.getByLabel('Server', { exact: true }).fill('127.0.0.1');
  await app.getByLabel('Porta').fill(String(server.address().port));
  await app.getByLabel('Indirizzo del mittente').fill('io@example.com');
  await app.getByLabel('Nome utente').fill('io');
  await app.getByLabel('Password').fill('una prova');
  await app.locator('#server').getByRole('button', { name: 'Salva' }).click();
  await app.getByRole('button', { name: 'Prova la connessione' }).click();
  await app.toast('Il server risponde e accetta i dati.');
  await expect(app.getByLabel('Password')).toHaveValue('');
  await app.open(`/libro/${book}`);
  await app.getByRole('button', { name: 'Invia a un lettore' }).click();
  await app.getByRole('radio', { name: 'Kindle di casa · per posta · EPUB' }).check();
  await app.locator('dialog').getByRole('button', { name: 'Invia' }).click();
  await app.toast('Inviato a Kindle di casa.');
  expect(heard).toContain('RCPT TO:<casa@kindle.com>');
  await app.getByRole('button', { name: 'Togli dall’elenco: Kindle di casa' }).click();
  await expect(app.locator('#invii')).not.toContainText('Kindle di casa');
  server.close();
});

test('a reading program gets a key, finds the book and is sent away', async ({ app, lib }, info) => {
  await app.open('/dispositivi');
  await expect(app.locator('#opds')).toContainText('Funziona con la rete di casa accesa.');
  const port = 8760 + info.parallelIndex;
  await lib.api('PUT', '/net', { porta: port }); await lib.api('PUT', '/net', { accesa: true });
  await app.open('/dispositivi');
  await app.getByRole('button', { name: 'Crea un accesso' }).click();
  await app.toast('Scrivi il nome.');
  await app.getByLabel('Nome del programma o del dispositivo').fill('KOReader');
  await app.getByRole('button', { name: 'Crea un accesso' }).click();
  await expect(app.locator('dialog h2')).toHaveText('Accesso per KOReader');
  const key = await app.locator('#chiave').textContent();
  await app.locator('dialog').getByRole('button', { name: 'Chiudi' }).click();
  await expect(app.locator('#opds li')).toContainText('Mai usato');
  await expect(app.locator('main')).not.toContainText(key);
  const ask = () => fetch(`http://127.0.0.1:${port}/opds/recent`, { headers: { authorization: 'Basic ' + btoa('pinakes:' + key) } });
  expect(await (await ask()).text()).toContain('Le avventure di Pinocchio');
  await app.open('/dispositivi');
  await expect(app.locator('#opds li')).toContainText('Ultima visita');
  await app.getByRole('button', { name: 'Revoca: KOReader' }).click();
  await app.locator('dialog').getByRole('button', { name: 'Revoca' }).click();
  await expect(app.locator('#opds li')).toHaveCount(0);
  expect((await ask()).status).toBe(404);
  await lib.api('PUT', '/net', { accesa: false });
});
