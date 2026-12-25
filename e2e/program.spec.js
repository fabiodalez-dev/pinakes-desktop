const fs = require('node:fs'), os = require('node:os'), path = require('node:path');
const { test, expect, sheet } = require('./lib.js');
// a small script answers in the place of Calibre, which is not on every machine
test.skip(process.platform === 'win32', 'the script is for a Unix shell');

test('Calibre is shown by hand, converts a file and lends its editor', async ({ app, lib }) => {
  const at = fs.mkdtempSync(path.join(os.tmpdir(), 'calibre-')), put = (n, s) => fs.writeFileSync(path.join(at, n), `#!/bin/sh\n${s}\n`, { mode: 0o755 });
  put('ebook-convert', `if [ "$1" = --version ]; then echo 'ebook-convert (calibre 7.0)'; exit 0; fi\necho '40% Running'; while [ ! -e '${at}/via' ]; do sleep 0.1; done; cp '${sheet('pinocchio.epub')}' "$2"`);
  put('ebook-edit', 'exit 0');
  const b = await lib.api('POST', '/digital/new', { percorso: sheet('dante.pdf') }), f = b.digitali[0].id;
  await app.open(`/libro/${b.id}/file/${f}`);
  const box = app.locator('#calibre');
  await expect(box).toContainText('Calibre non è stato trovato su questo computer.');
  await box.getByRole('button', { name: 'Indica dove si trova Calibre' }).click();
  await app.getByLabel('Cartella di Calibre').fill('/nessuno');
  await app.locator('dialog').getByRole('button', { name: 'Salva' }).click();
  await expect(app.locator('dialog')).toContainText('In questa posizione non c’è Calibre.');
  await app.getByLabel('Cartella di Calibre').fill(at);
  await app.locator('dialog').getByRole('button', { name: 'Salva' }).click();
  await box.getByLabel('Formato').selectOption('epub');
  await box.getByRole('button', { name: 'Converti' }).click();
  await expect(box).toContainText('Conversione in EPUB: 40%');
  // whoever leaves and comes back still finds it, and can stop it
  await app.open(`/libro/${b.id}/file/${f}`);
  await expect(box).toContainText('Conversione in EPUB: 40%');
  await box.getByRole('button', { name: 'Interrompi' }).click();
  await expect(box.getByRole('button', { name: 'Converti' })).toBeEnabled();
  fs.writeFileSync(path.join(at, 'via'), '');
  await box.getByLabel('Formato').selectOption('epub');
  await box.getByRole('button', { name: 'Converti' }).click();
  await app.toast('Aggiunto alla scheda: dante.epub');
  await expect(app.locator('#digitali')).toContainText('dante.epub');

  const e = (await lib.api('GET', `/books/${b.id}`)).digitali.find(x => x.formato === 'epub').id;
  const desk = app.locator('#editor');
  await app.open(`/libro/${b.id}/file/${e}`);
  await desk.getByRole('button', { name: 'Apri nell’editor di Calibre' }).click();
  await desk.getByRole('button', { name: 'Riporta le modifiche' }).click();
  await app.toast('Il file non è stato ancora modificato');
  await desk.getByRole('button', { name: 'Scarta la copia' }).click();
  await app.locator('dialog').getByRole('button', { name: 'Scarta' }).click();
  await expect(desk.getByRole('button', { name: 'Apri nell’editor di Calibre' })).toBeVisible();
});
