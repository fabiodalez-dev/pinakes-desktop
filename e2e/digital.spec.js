const fs = require('node:fs'), path = require('node:path');
const { test, expect, sheet } = require('./lib.js');
const kept = lib => fs.readdirSync(path.join(lib.dir, 'digitali'));
const book = async (lib, b) => (await lib.api('POST', '/books', b)).id;
const add = (app, files) => app.locator('#digitali').getByLabel('Aggiungi un file').setInputFiles(files);

test('a paper book takes its files too, more than one at a time', async ({ app, lib }) => {
  const id = await book(lib, { titolo: 'Pinocchio', formato: 'Brossura' });
  const wrong = path.join(lib.dir, 'lista.epub'); fs.writeFileSync(wrong, 'questo non è un libro');
  await app.open(`/libro/${id}`);
  await add(app, [sheet('pinocchio.epub'), sheet('dante.pdf'), wrong]);
  await expect(app.locator('#toasts')).toContainText('lista.epub: ');
  const l = app.locator('#digitali li');
  await expect(l).toHaveCount(2);
  await expect(l.filter({ hasText: 'pinocchio.epub' })).toContainText('EPUB');
  expect(kept(lib).length).toBe(2);
  // what comes out is what went in
  const out = await app.save_(() => l.filter({ hasText: 'pinocchio.epub' }).getByRole('button', { name: /Salva una copia/ }).click());
  expect(out.equals(fs.readFileSync(sheet('pinocchio.epub')))).toBe(true);
  await l.filter({ hasText: 'pinocchio.epub' }).getByRole('button', { name: /Cambia nome/ }).click();
  await app.locator('dialog').getByLabel('Nome').fill('Edizione del 1883');
  await app.keyboard.press('Enter');
  await expect(app.locator('#digitali')).toContainText('Edizione del 1883.epub');
  await app.open(`/scheda/${id}`);
  await expect(app.locator('main')).toContainText('Edizione del 1883.epub');
  await expect(app.locator('main')).toContainText('Brossura');
});

test('a file taken off is gone from the item, after being told what that means', async ({ app, lib }) => {
  const id = await book(lib, { titolo: 'Commedia' });
  await app.open(`/libro/${id}`);
  await add(app, sheet('dante.pdf'));
  const l = app.locator('#digitali li');
  await expect(l).toHaveCount(1);
  await l.getByRole('button', { name: /Togli/ }).click();
  await expect(app.locator('dialog')).toContainText('Il file viene tolto dalla biblioteca');
  await app.locator('dialog').getByRole('button', { name: 'Togli' }).click();
  await expect(l).toHaveCount(0);
  await expect(app.locator('#digitali')).toContainText('Nessun file.');
});

test('a linked file that moved is said, and nothing breaks', async ({ app, lib }) => {
  const id = await book(lib, { titolo: 'Fuori' }), own = path.join(lib.dir, 'mio.pdf');
  fs.copyFileSync(sheet('dante.pdf'), own);
  await lib.api('POST', '/digital', { libro_id: id, percorso: own, collega: true });
  await app.open(`/libro/${id}`);
  const l = app.locator('#digitali li');
  await expect(l).toContainText(own);
  fs.renameSync(own, path.join(lib.dir, 'spostato.pdf'));
  await app.open(`/libro/${id}`);
  await expect(l).toContainText('File non trovato');
  await expect(l.getByRole('button', { name: /Salva una copia/ })).toHaveCount(0);
});

test('the backup says whether it holds the files, and does as it says', async ({ app, lib }) => {
  const id = await book(lib, { titolo: 'Salvato' });
  await app.open(`/libro/${id}`);
  const own = path.join(lib.dir, 'altro.fb2'); fs.writeFileSync(own, fs.readFileSync(sheet('canne.fb2')) + '\n');
  await add(app, own);
  await expect(app.locator('#digitali li')).toHaveCount(1);
  await app.open('/scambio');
  const box = app.getByLabel(/Includi i file da leggere/);
  await expect(box).toBeChecked();
  const names = async () => { const z = (await app.save_(() => app.getByRole('button', { name: 'Salva una copia', exact: true }).click())).toString('latin1'); return kept(lib).filter(n => z.includes('digitali/' + n)).length; };
  // one taken off is on the disk still, for the older copies, and not in a new one
  expect(await names()).toBe((await lib.api('GET', '/digital')).file);
  await box.uncheck();
  await expect(box).not.toBeChecked();
  await expect.poll(async () => (await lib.api('GET', '/settings')).copia_digitali).toBe('no');
  expect(await names()).toBe(0);
});

/** Lets files fall on the window, as a hand would. */
const drop = async (app, on, names) => {
  const files = names.map(n => ({ n, b: fs.readFileSync(sheet(n)).toString('base64') }));
  const data = await app.evaluateHandle(files => { const d = new DataTransfer(); for (const f of files) d.items.add(new File([Uint8Array.from(atob(f.b), c => c.charCodeAt(0))], f.n)); return d; }, files);
  await app.dispatchEvent(on, 'dragover', { dataTransfer: data }); await app.dispatchEvent(on, 'drop', { dataTransfer: data });
};

test('files dropped on any page become items, after the ones already here are pointed out', async ({ app, lib }) => {
  const paper = await book(lib, { titolo: 'Canne al vento', autori: [{ nome: 'Grazia Deledda' }] });
  await app.open('/libri');
  await drop(app, 'main', ['pascal.mobi', 'canne.fb2', 'fumetto.cbz']);
  await expect(app.locator('main h1')).toHaveText('Aggiungi da file digitali');
  const row = n => app.locator('#proposte li').filter({ hasText: n });
  await expect(app.locator('#proposte li')).toHaveCount(3);
  await expect(row('Il fu Mattia Pascal')).toContainText('Luigi Pirandello');
  await expect(row('La luna di carta')).toContainText('Notturni 4');
  // the paper book takes the file, and does not become two
  await expect(row('Canne al vento')).toContainText('Titolo già presente');
  await row('Canne al vento').getByRole('button', { name: /Aggiungi alla scheda esistente/ }).click();
  await expect(app.locator('#proposte li')).toHaveCount(2);
  expect((await lib.api('GET', `/books/${paper}`)).digitali.map(f => f.formato)).toEqual(['fb2']);
  await app.getByLabel('Completa i dati mancanti dai cataloghi').uncheck();
  await app.getByRole('button', { name: 'Aggiungi le nuove schede: 2' }).click();
  await app.toast('Schede aggiunte: 2');
  await app.locator('#aggiunte').getByRole('link', { name: 'Il fu Mattia Pascal' }).click();
  await expect(app.locator('#digitali li')).toContainText('pascal.mobi');
});

test('what is ignored or cannot be read leaves nothing behind', async ({ app, lib }) => {
  const bad = path.join(lib.dir, 'finto.epub'); fs.writeFileSync(bad, 'niente');
  const before = kept(lib).length, books = (await lib.api('GET', '/books')).total;
  await app.open('/aggiungi/file');
  await app.locator('#porta input').setInputFiles([sheet('fumetto.cbz'), bad]);
  await expect(app.locator('#errori')).toContainText('finto.epub: Formato non riconosciuto');
  await expect(app.locator('#proposte li')).toHaveCount(1);
  await app.getByRole('button', { name: /^Ignora/ }).click();
  await expect(app.locator('#proposte')).toBeHidden();
  await expect.poll(() => kept(lib).length).toBe(before);
  expect((await lib.api('GET', '/books')).total).toBe(books);
});

test('what was read from the files is still there after looking at an item', async ({ app, lib }) => {
  const before = kept(lib).length;
  await app.open('/aggiungi/file');
  await app.locator('#porta input').setInputFiles([sheet('canne.fb2'), sheet('fumetto.cbz')]);
  await expect(app.locator('#proposte li')).toHaveCount(2);
  await app.locator('#proposte li').filter({ hasText: 'Canne al vento' }).getByRole('link', { name: 'Canne al vento' }).click();
  await expect(app.locator('#digitali li')).toContainText('canne.fb2');
  await app.goBack();
  await expect(app.locator('main h1')).toHaveText('Aggiungi da file digitali');
  await expect(app.locator('#proposte li')).toHaveCount(2);
  await expect(app.locator('#proposte h2')).toHaveText('File letti: 2');
  for (const n of [2, 1]) { await expect(app.locator('#proposte li')).toHaveCount(n); await app.getByRole('button', { name: /^Ignora/ }).first().click(); }
  await expect(app.locator('#proposte')).toBeHidden();
  await expect.poll(() => kept(lib).length).toBe(before);
});

test('a file that could not be added stays in the list with the reason, and focus follows what was added', async ({ app, lib }) => {
  const before = kept(lib).length;
  let n = 0;
  await app.route('**/api/digital/new', r => ++n === 1 ? r.fulfill({ status: 502, json: { error: 'Errore di prova.' } }) : r.continue());
  await app.open('/aggiungi/file');
  await app.locator('#porta input').setInputFiles([sheet('zeno.m4b'), sheet('zeno.mp3')]);
  await expect(app.locator('#proposte li')).toHaveCount(2);
  await app.getByLabel('Completa i dati mancanti dai cataloghi').uncheck();
  await app.getByRole('button', { name: 'Aggiungi le nuove schede: 2' }).click();
  await app.toast('Schede aggiunte: 1');
  // the one refused is still a file that was read: it says why, and can be tried again or ignored
  await expect(app.locator('#proposte li')).toHaveCount(1);
  await expect(app.locator('#proposte li')).toContainText('Errore di prova.');
  await expect(app.locator('#errori')).not.toContainText('File non letti');
  await expect(app.locator('#aggiunte a').last()).toBeFocused();
  await app.getByRole('button', { name: /^Ignora/ }).click();
  await expect(app.locator('#proposte')).toBeHidden();
  await expect.poll(() => kept(lib).length).toBe(before + 1);
});

test('a file dropped on the files of an item goes with that item', async ({ app, lib }) => {
  const id = await book(lib, { titolo: 'Con il file' });
  await app.open(`/libro/${id}`);
  await drop(app, '#digitali', ['dante.pdf']);
  await expect(app.locator('#digitali li')).toContainText('dante.pdf');
});

test('a file linked in another library is chosen again', async ({ page, lib }) => {
  const id = await book(lib, { titolo: 'Dante di un altro computer' }), own = path.resolve('core/tests/fixtures/dante.pdf');
  await lib.api('POST', '/digital', { libro_id: id, percorso: own, collega: true });
  // the window of the program, with somebody who chooses that file
  await page.addInitScript(own => {
    window.__TAURI__ = { core: { convertFileSrc: x => x, invoke: async (cmd, a) => {
      if (cmd === 'choose_files') return [own];
      const r = await fetch(a.path, { method: a.method, body: a.body == null ? undefined : JSON.stringify(a.body) });
      return { status: r.status, body: await r.json() };
    } } };
  }, own);
  let chosen = false;
  await page.route(`**/api/books/${id}`, async r => {
    const a = await r.fetch(), b = await a.json();
    if (!chosen) Object.assign(b.digitali[0], { da_confermare: true, si_legge: false });
    await r.fulfill({ response: a, json: b });
  });
  await page.goto(`${lib.url}#/libro/${id}`);
  const row = page.locator('#digitali li');
  await expect(row).toContainText('scegli di nuovo il file su questo computer');
  await expect(row).toContainText(own);
  await expect(row.getByRole('button', { name: /^(Apri|Salva|Copia)/ })).toHaveCount(0);
  const sent = page.waitForResponse(r => r.url().endsWith('/link') && r.ok());
  chosen = true;
  await row.getByRole('button', { name: 'Scegli il file' }).click();
  await sent;
  await expect(row.getByRole('button', { name: /^Copia nella biblioteca/ })).toBeVisible();
});
