// The copies that are read back, the sealed ones, and what the first page says of them.
const { test, expect } = require('./lib.js');
const fs = require('node:fs'), os = require('node:os'), path = require('node:path');

test.describe.configure({ mode: 'serial' });

const WORD = 'cavallo pila graffetta';
const sent = (lib, p, body) => fetch(lib.url + 'api' + p, { method: 'POST', body: JSON.stringify(body) });
let sealed, out;

test('the first page says when the last copy was made and that it was read back', async ({ app, lib }) => {
  await app.open('/');
  await expect(app.locator('#copie-stato')).toHaveCount(0); // an empty library has nothing to copy
  await lib.api('POST', '/books', { titolo: 'Il barone rampante', autori: [{ nome: 'Italo Calvino' }] });
  await lib.api('POST', '/books', { titolo: 'Lessico famigliare', autori: [{ nome: 'Natalia Ginzburg' }] });
  await app.open('/');
  const line = app.locator('#copie-stato');
  await expect(line).toContainText(/Ultima copia: oggi \d\d:\d\d · verificata/);
  await line.getByRole('link').click();
  await expect(app).toHaveURL(/#\/scambio\?s=copie$/);
  const row = app.locator('#copie tbody tr').first();
  await expect(row).toContainText('Prima modifica del giorno');
  await expect(row).toContainText('Verificata il');
  await expect(app.locator('#copie-salute')).toHaveCount(0); // nothing is wrong: each copy says of itself
});

test('a copy is verified from its row, and what was done is said in plain words', async ({ app, lib }) => {
  const before = await lib.api('GET', '/books');
  await app.open('/scambio');
  await app.locator('#copie tbody tr').first().getByRole('button', { name: /Verifica la copia del/ }).click();
  const d = app.locator('#esito');
  await expect(d).toContainText('La biblioteca al suo interno è stata aperta su un file di prova, come in un ripristino');
  await expect(d).toContainText('La biblioteca in uso non è stata toccata.');
  await expect(d).toContainText('Libri: 2');
  await expect(d).toContainText('Autori: 2');
  await d.getByRole('button', { name: 'Chiudi' }).click();
  await expect(d).toHaveCount(0);
  expect(await lib.api('GET', '/books')).toEqual(before);
});

test('a copy saved with a passphrase is asked for it twice and is an age file', async ({ app }) => {
  await app.open('/scambio');
  await app.getByLabel('Proteggi con una parola').check();
  await app.getByRole('button', { name: 'Salva una copia', exact: true }).click();
  const d = app.getByRole('dialog');
  await expect(d).toContainText('nessuno può recuperarla');
  await d.getByLabel('Parola', { exact: true }).fill('corta');
  await expect(d.locator('#forza')).toContainText('La parola deve avere almeno 8 caratteri.');
  await d.getByLabel('Parola', { exact: true }).fill(WORD);
  await expect(d.locator('#forza')).toContainText('Buona.');
  await d.getByLabel('Ripeti la parola').fill('cavallo pila graffette');
  await d.getByRole('button', { name: 'Salva' }).click();
  await expect(d.getByRole('alert')).toContainText('Le due parole non coincidono.');
  await d.getByLabel('Ripeti la parola').fill(WORD);
  sealed = await app.save_(() => d.getByRole('button', { name: 'Salva' }).click());
  expect(sealed.subarray(0, 22).toString()).toBe('age-encryption.org/v1\n');
  expect(sealed.includes(Buffer.from('biblioteca.db'))).toBe(false);
  await app.toast('Copia salvata.');
  await expect(app.locator('#mano')).toContainText('L’ultima copia salvata è stata riletta dal disco: 2 titoli.');
});

test('a trial of restore opens a sealed copy only with its passphrase and replaces nothing', async ({ app, lib }) => {
  await lib.api('POST', '/books', { titolo: 'Arrivato dopo la copia' });
  await app.open('/scambio');
  await app.locator('#prova input').setInputFiles({ name: 'copia.zip.age', mimeType: 'application/octet-stream', buffer: sealed });
  const d = app.getByRole('dialog');
  await expect(d).toContainText('Questa copia è cifrata: serve la sua parola.');
  await d.getByLabel('Parola').fill('non è questa qui');
  await d.getByRole('button', { name: 'Apri' }).click();
  await expect(d.getByRole('alert')).toContainText('La parola non è quella giusta.');
  await d.getByLabel('Parola').fill(WORD);
  await d.getByRole('button', { name: 'Apri' }).click();
  const found = app.locator('#esito');
  await expect(found).toContainText('La copia è cifrata: è stata aperta con la sua parola.');
  await expect(found).toContainText('Il file è stato letto fino in fondo');
  await expect(found).toContainText('La biblioteca in uso non è stata toccata.');
  await expect(found).toContainText('Libri: 2');
  await found.getByRole('button', { name: 'Chiudi' }).click();
  expect((await lib.api('GET', '/books')).total).toBe(3);
  // a file that is no copy is said so, in the same words
  await app.locator('#prova input').setInputFiles({ name: 'x.zip', mimeType: 'application/zip', buffer: Buffer.from('non uno zip') });
  await expect(found).toContainText('Questa copia non va usata per un ripristino.');
  await found.getByRole('button', { name: 'Chiudi' }).click();
  expect((await lib.api('GET', '/books')).total).toBe(3);
});

test('a sealed copy is put back with its passphrase, and a wrong one leaves the library as it is', async ({ app, lib }) => {
  await app.open('/scambio');
  await app.locator('#rip input').setInputFiles({ name: 'copia.zip.age', mimeType: 'application/octet-stream', buffer: sealed });
  await app.getByRole('dialog').getByRole('button', { name: 'Ripristina' }).click();
  const d = app.getByRole('dialog');
  await expect(d).toContainText('Questa copia è cifrata: serve la sua parola.');
  await d.getByLabel('Parola').fill('sbagliata di certo');
  await d.getByRole('button', { name: 'Apri' }).click();
  await expect(d.getByRole('alert')).toContainText('La parola non è quella giusta.');
  expect((await lib.api('GET', '/books')).total).toBe(3);
  await d.getByLabel('Parola').fill(WORD);
  await d.getByRole('button', { name: 'Apri' }).click();
  await app.toast('Biblioteca ripristinata. Libri: 2');
  expect((await lib.api('GET', '/books')).total).toBe(2);
});

test('the copies of the week are sealed when asked, and one that is damaged is made again', async ({ app, lib }) => {
  // a key is made from the passphrase five times here, and each takes its time on purpose: a busy computer needs more
  test.setTimeout(90000);
  out = fs.mkdtempSync(path.join(os.tmpdir(), 'pinakes-out-'));
  await app.open('/scambio');
  await app.getByRole('button', { name: 'Scegli la cartella' }).click();
  await app.getByRole('dialog').getByLabel('Cartella').fill(out);
  await app.getByRole('dialog').getByRole('button', { name: 'Salva' }).click();
  await app.toast('Copia salvata.');
  await expect(app.locator('#cifra')).toContainText('Le copie in questa cartella sono in chiaro');
  await expect(app.locator('#cifra')).toContainText('Il file della biblioteca su questo computer non è cifrato.');
  await expect(app.locator('#esterne tbody tr')).toHaveCount(1);
  await expect(app.locator('#esterne tbody tr')).toContainText('Verificata il');
  await app.getByRole('button', { name: 'Cifra le copie' }).click();
  const d = app.getByRole('dialog');
  await expect(d).toContainText('protegge da chi legge la cartella, non da chi usa questo computer');
  await d.getByLabel('Parola', { exact: true }).fill(WORD);
  await d.getByLabel('Ripeti la parola').fill(WORD);
  await d.getByRole('button', { name: 'Salva' }).click();
  await expect(app.locator('#cifra')).toContainText('Le copie in questa cartella vengono cifrate.', { timeout: 30000 });
  const row = app.locator('#esterne tbody tr');
  await expect(row).toHaveCount(1); // the copy of the same day in clear is gone
  await expect(row).toContainText('.zip.age');
  await expect(row).toContainText('cifrata');
  await expect(row).toContainText('Verificata il');
  const [name] = fs.readdirSync(out).filter(f => f.startsWith('pinakes-automatica-'));
  expect(name).toMatch(/\.zip\.age$/);
  expect(fs.readFileSync(path.join(out, name)).subarray(0, 21).toString()).toBe('age-encryption.org/v1');
  // the passphrase is never shown again, nor given to the page
  expect(JSON.stringify(await lib.api('GET', '/settings'))).not.toContain(WORD);
  expect(JSON.stringify(await lib.api('GET', '/copies'))).not.toContain(WORD);
  // half of the file is lost
  const whole = fs.readFileSync(path.join(out, name));
  fs.writeFileSync(path.join(out, name), whole.subarray(0, whole.length >> 1));
  await row.getByRole('button', { name: /Verifica la copia del/ }).click();
  const found = app.locator('#esito');
  await expect(found).toContainText('La copia cifrata è danneggiata o incompleta.', { timeout: 30000 });
  await expect(found).toContainText('Questa copia non va usata per un ripristino.');
  await expect(found).toContainText('Ne è stata fatta subito una nuova, che si rilegge.');
  await found.getByRole('button', { name: 'Chiudi' }).click();
  await expect(row).toContainText('Verificata il');
  expect(fs.statSync(path.join(out, name)).size).toBeGreaterThan(whole.length >> 1);
  await app.getByRole('button', { name: 'Non cifrarle più' }).click();
  await expect(app.locator('#cifra')).toContainText('Le copie in questa cartella sono in chiaro');
});

test('a copy that could not be made is said on the first page until one succeeds', async ({ app, lib }) => {
  fs.rmSync(out, { recursive: true });
  expect((await sent(lib, '/copies/external', { ora: true })).ok).toBe(false);
  await app.open('/');
  const line = app.locator('#copie-stato');
  await expect(line).toContainText('L’ultima copia di sicurezza non è riuscita.');
  await expect(line).toContainText('La cartella delle copie non è raggiungibile.');
  await line.getByRole('link', { name: 'Apri le copie' }).click();
  await expect(app.locator('#copie-salute')).toContainText('L’ultima copia di sicurezza non è riuscita.');
  await expect(app.locator('#settimana')).toContainText('La cartella delle copie non è raggiungibile.');
  fs.mkdirSync(out);
  expect((await sent(lib, '/copies/external', { ora: true })).ok).toBe(true);
  await app.open('/');
  await expect(app.locator('#copie-stato')).toContainText(/Ultima copia: oggi \d\d:\d\d · verificata/);
  await app.open('/scambio');
  await app.getByRole('button', { name: 'Non farla più' }).click();
  await expect(app.getByRole('button', { name: 'Scegli la cartella' })).toBeVisible();
  fs.rmSync(out, { recursive: true });
});

test('a last verified copy that is old is said with its days, the same on both pages', async ({ app }) => {
  const old = { stato: 'vecchia', avviso: 'L’ultima copia verificata ha più di 14 giorni.', errore: null, giorni: 20, limite: 14, ultima: { nome: '20260102-091200-giornaliera.db', tipo: 'automatica', fatta: '2026-01-02T09:12:00', verificata: '2026-01-02T09:12:01', libri: 2, cifrata: false } };
  await app.route('**/api/copies/health', r => r.fulfill({ json: old }));
  await app.route('**/api/copies/verify', r => r.fulfill({ status: 500, json: { error: 'Errore interno.', data: null } }));
  await app.route('**/api/copies', async r => { const v = await (await r.fetch()).json(); await r.fulfill({ json: { ...v, salute: old } }); });
  await app.open('/');
  const line = app.locator('#copie-stato');
  await expect(line).toContainText('L’ultima copia verificata è del 2 gen 2026. Giorni trascorsi: 20.');
  await line.getByRole('link', { name: 'Apri le copie' }).click();
  await expect(app.locator('#copie-salute')).toContainText('L’ultima copia verificata è del 2 gen 2026. Giorni trascorsi: 20.');
  await app.unrouteAll({ behavior: 'wait' });
});
