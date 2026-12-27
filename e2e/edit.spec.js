const { test, expect, sheet } = require('./lib.js');
let at;
test('a word is corrected in the whole book, seen, saved and read', async ({ app, lib }) => {
  const b = await lib.api('POST', '/digital/new', { percorso: sheet('pinocchio.epub') });
  at = `/libro/${b.id}/file/${b.digitali[0].id}`;
  await app.open(at);
  await app.getByRole('link', { name: 'Modifica EPUB' }).click();
  const page = app.frameLocator('.bozza iframe');
  await expect(page.locator('body')).toContainText('maestro Ciliegia');
  await expect(app.getByRole('button', { name: 'Salva', exact: true })).toBeDisabled();
  await app.getByLabel('Cerca', { exact: true }).fill('Ciliegia');
  await app.getByLabel('Sostituisci con').fill('Marasca & C');
  await app.getByRole('button', { name: 'Sostituisci in tutto il testo' }).click();
  await app.locator('dialog').getByRole('button', { name: 'Sostituisci' }).click();
  await app.toast('Sostituzioni:');
  await expect(page.locator('body')).toContainText('maestro Marasca & C');
  await expect(page.locator('body')).not.toContainText('Ciliegia');
  // the contents too
  await app.getByLabel('Voce 1', { exact: true }).fill('Il primo');
  await app.getByRole('button', { name: 'Togli: Capitolo terzo' }).click();
  await app.getByRole('button', { name: 'Salva', exact: true }).click();
  await app.toast('Salvato.');
  await app.open(`/leggi/${at.split('/').pop()}`);
  await expect(app.frameLocator('.pagina-libro iframe').locator('body')).toContainText('maestro Marasca & C');
  await app.getByRole('button', { name: 'Indice' }).click();
  await expect(app.locator('.leggio aside li')).toHaveText(['Il primo', 'Capitolo secondo', 'La visita']);
});

test('what does not hold is shown where it is, and leaving asks first', async ({ app }) => {
  await app.open(at + '/modifica');
  const text = app.getByLabel('Testo della parte');
  await expect(text).toHaveValue(/Marasca &amp; C/);
  const was = await text.inputValue();
  await text.fill(was.replace('</h1>', ''));
  await app.getByRole('button', { name: 'Salva', exact: true }).click();
  await app.toast('Il testo contiene un errore');
  await expect(app.locator('#problemi')).toContainText('Riga 3: il testo non è XHTML valido.');
  await app.getByRole('button', { name: 'Indietro' }).click();
  await app.locator('dialog').getByRole('button', { name: 'Annulla' }).click();
  await expect(text).toBeVisible();
  // as it was, there is nothing to save and nothing to ask
  await text.fill(was);
  await expect(app.getByRole('button', { name: 'Salva', exact: true })).toBeDisabled();
  await app.getByLabel('Parte del libro').selectOption({ label: 'stile.css' });
  await expect(text).toHaveValue(/text-indent/);
  await text.fill('h1 { text-align: right');
  await app.getByRole('button', { name: 'Controlla' }).click();
  await expect(app.locator('#problemi')).toContainText('Le parentesi graffe aperte e chiuse non sono in numero uguale.');
  await text.fill('h1 { text-align: right }');
  await expect(app.frameLocator('.bozza iframe').locator('h1')).toHaveCSS('text-align', 'right');
  await app.getByRole('button', { name: 'Indietro' }).click();
  await app.locator('dialog').getByRole('button', { name: 'Esci' }).click();
  await expect(app.locator('h1')).toHaveText('pinocchio.epub');
});

test('what is written while it is being saved is not lost', async ({ app }) => {
  await app.open(at + '/modifica');
  const text = app.getByLabel('Testo della parte'), save = app.getByRole('button', { name: 'Salva', exact: true });
  await expect(text).toHaveValue(/Marasca/);
  const was = await text.inputValue();
  let free; const held = new Promise(ok => { free = ok; });
  await app.route(/\/source$/, async r => { if (r.request().method() === 'POST') await held; await r.continue(); });
  await text.fill(was.replace('Marasca', 'Prima'));
  await save.click();
  await text.fill(was.replace('Marasca', 'Dopo'));
  free();
  await app.toast('Salvato.');
  await expect(text).toHaveValue(/Dopo/);
  await expect(save).toBeEnabled();
  // The button disables on click, before the write and the debounced preview finish.
  const preview = app.frameLocator('.bozza iframe').locator('body');
  const written = app.waitForResponse(r => r.url().endsWith('/source') && r.request().method() === 'POST');
  await save.click();
  expect((await written).ok()).toBe(true);
  await expect(save).toBeDisabled();
  await expect(preview).toContainText('maestro Dopo & C');
  await app.reload();
  await expect(text).toHaveValue(/Dopo/);
  await expect(preview).toContainText('maestro Dopo & C');
});
