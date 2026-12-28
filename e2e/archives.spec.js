// The archives: a tree of papers with their files and the people around them, put in order in one area and looked at in the other.
const { test, expect } = require('./lib.js');
test.describe.configure({ mode: 'serial' });
const PNG = Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==', 'base64');
let fonds, letter;
const idOf = app => +app.url().match(/archivi\/(\d+)$/)[1];

test('a fonds is made, and a letter inside it with its people', async ({ app, lib }) => {
  await app.open('/archivi');
  await expect(app.getByRole('heading', { name: 'Nessun archivio, per ora' })).toBeVisible();
  await app.locator('main').getByRole('link', { name: 'Nuovo fondo' }).click();
  const f = app.locator('#scheda');
  await f.getByLabel('Titolo', { exact: true }).fill('Carte Rossi');
  await f.getByRole('button', { name: 'Salva' }).click();
  // the code is missing: said next to its field
  await expect(f.locator('.err')).toHaveText('Il codice di riferimento è obbligatorio.');
  await f.getByLabel('Segnatura').fill('ROSSI');
  await f.getByRole('button', { name: 'Salva' }).click();
  await expect(app.locator('main h1')).toHaveText('Carte Rossi');
  fonds = idOf(app);
  await app.getByRole('link', { name: 'Aggiungi una serie' }).click();
  await expect(f.getByLabel('Segnatura')).toHaveValue('ROSSI.1');
  await expect(f.getByLabel('Sta dentro')).toHaveValue('Carte Rossi');
  await f.getByLabel('Titolo', { exact: true }).fill('Lettere dalla città');
  await f.getByLabel('Livello').selectOption('file');
  await f.getByLabel('Dall’anno').fill('1912'); await f.getByLabel('All’anno', { exact: true }).fill('1915');
  await f.getByLabel('Che cosa contiene').fill('Lettere spedite a casa.');
  await f.locator('#altro').click();
  await f.locator('.ruolo input').fill('Rossi, Maria');
  await f.getByRole('button', { name: 'Salva' }).click();
  await expect(app.locator('main h1')).toHaveText('Lettere dalla città');
  letter = idOf(app);
  await expect(app.locator('aside')).toContainText('1912–1915');
  await expect(app.locator('aside').getByRole('link', { name: 'Rossi, Maria' })).toBeVisible();
  expect((await lib.api('GET', `/archives/units/${letter}`)).soggetti[0].role).toBe('creator');
});

test('pictures and documents are kept with it', async ({ app }) => {
  await app.open(`/archivi/${letter}`);
  await app.locator('#carica').setInputFiles([{ name: 'busta.png', mimeType: 'image/png', buffer: PNG }, { name: 'lettera.pdf', mimeType: 'application/pdf', buffer: Buffer.from('%PDF-1.4 prova') }]);
  await app.toast('File aggiunti: 2');
  await expect(app.locator('.album img')).toHaveCount(1);
  await app.locator('.album button').click();
  await expect(app.locator('dialog.vista img')).toBeVisible();
  await app.locator('dialog').getByRole('button', { name: 'Chiudi' }).click();
  await app.getByRole('button', { name: 'Cambia nome: lettera.pdf' }).click();
  await app.locator('dialog').getByLabel('Nome').fill('Prima lettera.pdf');
  await app.locator('dialog').getByRole('button', { name: 'Salva' }).click();
  await expect(app.locator('#file')).toContainText('Prima lettera.pdf');
  const down = app.waitForEvent('download');
  await app.locator('#file').getByRole('button', { name: 'Salva una copia' }).click();
  expect((await down).suggestedFilename()).toBe('Prima lettera.pdf');
  await app.locator('#carica').setInputFiles({ name: 'pagina.html', mimeType: 'text/html', buffer: Buffer.from('<b>no</b>') });
  await app.toast('Formato non supportato');
});

test('a place is made and linked, and leads back', async ({ app }) => {
  await app.open('/archivi/luoghi');
  await app.locator('#n').click();
  const d = app.locator('dialog');
  await d.getByLabel('Nome').fill('Padova'); await d.getByRole('button', { name: 'Salva' }).click();
  await expect(app.locator('main h1')).toHaveText('Padova');
  await app.open(`/archivi/${letter}`);
  await app.locator('[data-lega]').click();
  await d.getByLabel('A che cosa').selectOption('luoghi');
  await d.getByLabel('In che modo').selectOption('wasCreatedAt');
  await d.getByLabel('Nome').fill('altrove');
  await d.getByRole('button', { name: 'Collega' }).click();
  await expect(d.locator('.avviso')).toContainText('Scegli dall’elenco');
  await d.getByLabel('Nome').fill('pado');
  await d.getByRole('option', { name: 'Padova' }).click();
  await d.getByRole('button', { name: 'Collega' }).click();
  await expect(app.locator('#relazioni')).toContainText('È stato fatto a Padova');
  await app.locator('#relazioni').getByRole('link', { name: 'Padova' }).click();
  await expect(app.locator('#relazioni')).toContainText('Lettere dalla città');
});

test('the tree opens in its place, and the search finds what is deep inside', async ({ app }) => {
  await app.open('/archivi');
  await expect(app.locator('.fondi li')).toHaveCount(1);
  await app.getByRole('button', { name: 'Mostra che cosa contiene: Carte Rossi' }).click();
  await expect(app.locator('.fondi .fondi li')).toContainText('Lettere dalla città');
  await app.locator('main [name=q]').fill('citta 1912'); await app.keyboard.press('Enter');
  await expect(app.locator('.fondi li')).toHaveCount(1);
  await expect(app.locator('.fondi li')).toContainText('Carte Rossi');
});

test('the browsing area shows them without changing anything, and hides what is kept back', async ({ app, lib }) => {
  await app.open('/catalogo');
  await app.locator('#parti').getByRole('link', { name: 'Archivi' }).click();
  await expect(app.locator('main h1')).toHaveText('Archivi');
  await expect(app.locator('main .azioni')).toHaveCount(0);
  await app.open(`/catalogo/archivi/${letter}`);
  await expect(app.locator('main')).toContainText('Lettere spedite a casa.');
  await expect(app.locator('main').getByRole('button', { name: /Elimina|Modifica|Collega|Cambia/ })).toHaveCount(0);
  // the switch keeps to the same paper
  await app.locator('#aree [data-area=gestione]').click();
  await expect(app).toHaveURL(new RegExp(`#/archivi/${letter}$`));
  await expect(app.locator('#side a[aria-current]')).toHaveText(/^Archivi/);
  await lib.api('POST', '/books', { titolo: 'Lettere a Lucilio' });
  await app.open('/catalogo?q=lettere');
  await app.locator('#negli-archivi').click();
  await expect(app.locator('.fondi li')).toHaveCount(1);
  await lib.api('PUT', `/archives/units/${fonds}`, { published: 0 });
  await app.open('/catalogo/archivi');
  await expect(app.locator('.fondi li')).toHaveCount(0);
});

test('an archive goes out and comes back', async ({ app, lib }) => {
  await app.open('/archivi');
  await app.locator('#esp').click();
  const down = app.waitForEvent('download');
  await app.locator('dialog').getByRole('button', { name: 'Esporta' }).click();
  const file = await (await down).path();
  await app.toast('Esportato.');
  await app.open(`/archivi/${fonds}`);
  await app.locator('#via').click();
  await expect(app.locator('dialog')).toContainText('Viene eliminato anche l’elemento contenuto');
  await app.locator('dialog').getByRole('button', { name: 'Elimina' }).click();
  await app.toast('Eliminato.');
  expect((await lib.api('GET', '/archives/units?tutti=1')).total).toBe(0);
  await app.locator('#imp').click();
  await app.locator('dialog [type=file]').setInputFiles({ name: 'archivio.xml', mimeType: 'text/xml', buffer: require('node:fs').readFileSync(file) });
  await expect(app.locator('#prova')).toContainText('Nuovi: 2');
  await app.locator('dialog').getByRole('button', { name: 'Importa' }).click();
  await app.toast('Importati: 2');
  await expect(app.locator('.fondi li')).toHaveCount(1);
  await expect(app.locator('.fondi li')).toContainText('Carte Rossi');
});

test('the form of a unit left with something written asks first, and once saved lets go', async ({ app, lib }) => {
  const { id } = await lib.api('POST', '/archives/units', { constructed_title: 'Carte da non perdere', reference_code: 'G9', level: 'fonds', soggetti: [{ nome: 'Anna Guardi', role: 'creator', type: 'person' }] });
  const asks = async () => { await expect(app.locator('dialog')).toContainText('Uscire senza salvare?'); await app.locator('dialog').getByRole('button', { name: 'Annulla' }).click(); };
  await app.open(`/archivi/${id}/modifica`);
  await app.locator('#scheda [name=extent]').fill('7 scatole');
  await app.locator('#scheda').getByRole('link', { name: 'Annulla' }).click();
  await asks();
  await expect(app.locator('#scheda [name=extent]')).toHaveValue('7 scatole');
  await app.getByRole('button', { name: 'Salva' }).click();
  await app.toast('Salvato.');
  await expect(app.locator('main')).toContainText('7 scatole');
  // a person taken off is a change like any other
  await app.open(`/archivi/${id}/modifica`);
  await app.locator('#ruoli .ruolo').getByRole('button', { name: 'Togli' }).click();
  await app.locator('#side a[href="#/libri"]').click();
  await asks();
  await app.getByRole('button', { name: 'Salva' }).click();
  await app.toast('Salvato.');
  expect((await lib.api('GET', `/archives/units/${id}`)).soggetti).toEqual([]);
});
