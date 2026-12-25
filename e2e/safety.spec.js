// The copies the library makes by itself, seen from the page, and a trash with more than one page.
const { test, expect } = require('./lib.js');
const fs = require('node:fs'), os = require('node:os'), path = require('node:path');

test.describe.configure({ mode: 'serial' });

test('an import that went wrong is taken back from the list of copies', async ({ app, lib }) => {
  await lib.api('POST', '/books', { titolo: 'Atlante', isbn13: '9788845292613' });
  await app.open('/scambio');
  await expect(app.getByText('Nessuna copia presente')).toBeVisible();
  await fetch(lib.url + 'api/import?esegui=1', { method: 'POST', body: 'titolo;isbn13\nSbagliato;9788845292613\n' });
  await app.open('/scambio');
  const row = app.locator('#copie tbody tr').first();
  await expect(row).toContainText('Importazione');
  await row.getByRole('button', { name: /Ripristina la copia del/ }).click();
  await app.getByRole('dialog').getByRole('button', { name: 'Ripristina' }).click();
  await app.toast('Biblioteca ripristinata. Libri: 1');
  await app.open('/libri');
  await expect(app.locator('.volume')).toContainText('Atlante');
});
test('whole copies go every week in the chosen folder', async ({ app }) => {
  const out = fs.mkdtempSync(path.join(os.tmpdir(), 'pinakes-out-'));
  await app.open('/scambio');
  await app.getByRole('button', { name: 'Scegli la cartella' }).click();
  await app.getByRole('dialog').getByLabel('Cartella').fill('non-esiste');
  await app.getByRole('dialog').getByRole('button', { name: 'Salva' }).click();
  await expect(app.getByRole('dialog').getByRole('alert')).toContainText('Scegli una cartella che esiste');
  await app.getByRole('dialog').getByLabel('Cartella').fill(out);
  await app.getByRole('dialog').getByRole('button', { name: 'Salva' }).click();
  await app.toast('Copia salvata.');
  await expect(app.getByText('Ultima copia')).toHaveCount(2);
  expect(fs.readdirSync(out)).toHaveLength(1);
  await app.getByRole('button', { name: 'Non farla più' }).click();
  await expect(app.getByRole('button', { name: 'Scegli la cartella' })).toBeVisible();
  fs.rmSync(out, { recursive: true });
});
test('a trash of 201 books is seen whole and emptied knowingly', async ({ app, lib }) => {
  const ids = [];
  for (let i = 0; i < 201; i++) ids.push((await lib.api('POST', '/books', { titolo: `Scarto ${i}` })).id);
  await app.open('/');
  await lib.api('PUT', '/settings', { ultimo_backup: '2025-01-01' });
  await app.open('/');
  await expect(app.locator('#vecchia')).toContainText('L’ultima copia completa è del');
  await lib.api('POST', '/books/bulk', { ids, elimina: true });
  await app.open('/cestino');
  await expect(app.getByText('Risultati: 201')).toBeVisible();
  const seen = new Set();
  for (;;) {
    for (const x of await app.locator('tbody [data-via]').all()) seen.add(await x.getAttribute('data-via'));
    const next = app.getByRole('button', { name: 'Pagina successiva' });
    if (await next.isDisabled()) break;
    const first = await app.locator('tbody [data-via]').first().getAttribute('data-via');
    await next.click();
    await expect(app.locator('tbody [data-via]').first()).not.toHaveAttribute('data-via', first);
  }
  expect(seen.size).toBe(201);
  await app.getByRole('button', { name: 'Svuota il cestino' }).click();
  await expect(app.getByRole('dialog')).toContainText('Vengono eliminati 201 libri');
  await app.getByRole('dialog').getByRole('button', { name: 'Elimina per sempre' }).click();
  await expect(app.getByText('Il cestino è vuoto')).toBeVisible();
});
