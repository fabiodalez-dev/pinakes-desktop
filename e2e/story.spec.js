// The history of an item: what was changed in it, a field put back as it was, and a save taken back with the keyboard.
const { test, expect } = require('./lib.js');

const LONG = 'Cosimo sale su un albero a dodici anni.\n' + 'E non ne scende più, per tutta la vita. '.repeat(12) + 'Fine della trama.';
const now = async (lib, id) => { const b = await lib.api('GET', `/books/${id}`); return { ...b, editori: b.editori.map(e => e.nome) }; };
const ops = page => page.locator('#cronologia .storia > li');

test('the page of an item tells what was changed, and a field goes back to what it was', async ({ app: page, lib }) => {
  const b = await lib.api('POST', '/books', { titolo: 'Il barone <b>rampante</b>', editori: ['Einaudi'], anno_pubblicazione: 1957 });
  await page.open(`/libro/${b.id}`);
  const sec = page.locator('#cronologia');
  await expect(sec.getByRole('button', { name: 'Cronologia' })).toBeVisible();
  await expect(sec).toContainText('Nessuna modifica registrata.');
  await lib.api('PUT', `/books/${b.id}`, { editori: ['Giulio <i>Einaudi</i> editore'], descrizione: LONG, firmata: 1, autori: [{ nome: 'Italo Calvino' }, { nome: 'Anna Rossi', ruolo: 'curatore' }], fonti: ['SBN'] });
  await lib.api('PUT', `/books/${b.id}`, { anno_pubblicazione: 1960 });
  await page.open(`/libro/${b.id}`);
  // the newest first: each says when, and where it came from
  await expect(ops(page)).toHaveCount(2);
  await expect(ops(page).nth(0)).toContainText('a mano');
  await expect(ops(page).nth(0).locator('li')).toContainText(['Anno']);
  await expect(ops(page).nth(1)).toContainText('dal catalogo SBN');
  await expect(ops(page).nth(1).locator('li b')).toHaveText(['Autori', 'Editore', 'Descrizione', 'Copia firmata']);
  // what was written is shown as it was written: it is somebody's words, not a piece of the page
  const house = ops(page).nth(1).locator('li', { hasText: 'Editore' });
  await expect(house).toContainText('Prima: Einaudi → Dopo: Giulio <i>Einaudi</i> editore');
  await expect(sec.locator('i')).toHaveCount(0);
  await expect(ops(page).nth(1).locator('li', { hasText: 'Autori' })).toContainText('Niente → Dopo: Italo Calvino, Anna Rossi (Curatore)');
  await expect(ops(page).nth(1).locator('li', { hasText: 'Copia firmata' })).toContainText('No → Dopo: Sì');
  // of a long text the first lines, and all of it side by side when asked
  const plot = ops(page).nth(1).locator('li', { hasText: 'Descrizione' });
  await expect(plot).toContainText('Cosimo sale su un albero');
  await expect(plot).not.toContainText('Fine della trama.');
  await plot.getByRole('button', { name: 'Leggi tutto' }).click();
  const all = page.getByRole('dialog', { name: 'Descrizione' });
  await expect(all).toContainText('Fine della trama.');
  await expect(all.locator('.confronto > div')).toHaveCount(2);
  await all.getByRole('button', { name: 'Annulla' }).click();
  // one field goes back, at once, and that is one more line of the history
  await house.getByRole('button', { name: 'Ripristina: Editore' }).click();
  await page.toast('Ripristinato: Editore');
  expect((await now(lib, b.id)).editori).toEqual(['Einaudi']);
  await expect(ops(page)).toHaveCount(3);
  await expect(ops(page).first()).toContainText('con un ripristino');
  // the row that was put back has nothing more to offer, the others still do
  await expect(ops(page).nth(2).locator('li', { hasText: 'Editore' })).toContainText('Adesso è di nuovo come prima.');
  await expect(ops(page).nth(2).locator('li', { hasText: 'Editore' }).getByRole('button', { name: 'Ripristina: Editore' })).toHaveCount(0);
  // and the restore itself is taken back from its notice
  await page.locator('#toasts').getByRole('button', { name: 'Annulla' }).click();
  await page.toast('Annullato: Ripristinato: Editore');
  expect((await now(lib, b.id)).editori).toEqual(['Giulio <i>Einaudi</i> editore']);
  // a whole operation, all its fields together
  await expect(ops(page)).toHaveCount(4);
  await ops(page).nth(3).getByRole('button', { name: 'Ripristina tutto' }).click();
  await page.toast('Ripristinato: Il barone <b>rampante</b>');
  const back = await now(lib, b.id);
  expect([back.editori, back.descrizione, back.firmata, back.autori.length, back.anno_pubblicazione]).toEqual([['Einaudi'], null, 0, 0, 1960]);
});

test('a field changed again says how it is now, and is put back only when asked twice', async ({ app: page, lib }) => {
  const b = await lib.api('POST', '/books', { titolo: 'Marcovaldo', luogo_pubblicazione: 'Torino' });
  await lib.api('PUT', `/books/${b.id}`, { luogo_pubblicazione: 'Milano' });
  await lib.api('PUT', `/books/${b.id}`, { luogo_pubblicazione: 'Roma' });
  await page.open(`/libro/${b.id}`);
  const first = ops(page).nth(1).locator('li', { hasText: 'Luogo di pubblicazione' });
  await expect(first).toContainText('Prima: Torino → Dopo: Milano');
  await expect(first).toContainText('Adesso: Roma');
  await first.getByRole('button', { name: 'Ripristina: Luogo di pubblicazione' }).click();
  const ask = page.getByRole('dialog', { name: 'Cambiato di nuovo' });
  await expect(ask).toContainText('Adesso');
  await expect(ask).toContainText('Roma');
  // given up: nothing has changed
  await ask.getByRole('button', { name: 'Annulla' }).click();
  expect((await now(lib, b.id)).luogo_pubblicazione).toBe('Roma');
  await first.getByRole('button', { name: 'Ripristina: Luogo di pubblicazione' }).click();
  await ask.getByRole('button', { name: 'Ripristina comunque' }).click();
  await page.toast('Ripristinato: Luogo di pubblicazione');
  expect((await now(lib, b.id)).luogo_pubblicazione).toBe('Torino');
});

test('what the form saved goes back with the keyboard, and so does what the catalogues filled', async ({ app: page, lib }) => {
  const b = await lib.api('POST', '/books', { titolo: 'Le città invisibili', editori: ['Einaudi'], luogo_pubblicazione: 'Torino', rating: 4 });
  await page.open(`/libro/${b.id}/modifica`);
  await page.getByLabel('Luogo di pubblicazione', { exact: true }).fill('Milano');
  await page.getByLabel('Editore', { exact: true }).fill('Mondadori');
  await page.getByRole('button', { name: 'Salva', exact: true }).click();
  await page.toast('Modifiche salvate: Le città invisibili');
  await expect(page).toHaveURL(new RegExp(`#/libro/${b.id}$`));
  let is = await now(lib, b.id);
  expect([is.luogo_pubblicazione, is.editori]).toEqual(['Milano', ['Mondadori']]);
  await expect(ops(page)).toHaveCount(1);
  await page.keyboard.press('ControlOrMeta+z');
  await page.toast('Annullato: Modifiche salvate: Le città invisibili');
  is = await now(lib, b.id);
  expect([is.luogo_pubblicazione, is.editori, is.rating]).toEqual(['Torino', ['Einaudi'], 4]);
  // the page is drawn again with what came back, and the history tells both
  await expect(ops(page)).toHaveCount(2);
  await expect(ops(page).first()).toContainText('con un ripristino');
  // a save that changes nothing of the item has nothing to take back
  await page.open(`/libro/${b.id}/modifica`);
  await page.getByRole('button', { name: 'Salva', exact: true }).click();
  await page.toast('Salvato.');
  await expect(page.locator('#toasts').getByRole('button', { name: 'Annulla' })).toHaveCount(0);
  // «Completa i dati»: what the catalogues wrote is one operation, and goes back as one
  const c = await lib.api('POST', '/books', { titolo: 'Il mio Pascal', isbn13: '9788807900389' });
  await page.open(`/libro/${c.id}`);
  await page.locator('#altro').click(); await page.locator('#compl').click();
  await page.toast('Campi completati');
  expect((await now(lib, c.id)).editori).not.toEqual([]);
  await expect(ops(page).first()).toContainText(/dal catalogo|dai cataloghi/);
  await page.keyboard.press('ControlOrMeta+z');
  await page.toast('Annullato: Campi completati');
  is = await now(lib, c.id);
  expect([is.editori, is.anno_pubblicazione, is.titolo, is.isbn13]).toEqual([[], null, 'Il mio Pascal', '9788807900389']);
});

test('a replace through many items is taken back in all of them', async ({ app: page, lib }) => {
  const ids = [];
  for (const from_where of ['Libreria Rossi', 'Libreria Rossi, Roma', 'Mercatino']) ids.push((await lib.api('POST', '/books', { titolo: `Libro ${ids.length + 1}`, from_where })).id);
  await page.open('/sistemare');
  await page.getByRole('button', { name: 'Trova e sostituisci' }).click();
  const ask = page.getByRole('dialog', { name: 'Trova e sostituisci' });
  await ask.getByLabel('Campo').selectOption({ label: 'Provenienza' });
  await ask.getByLabel('Testo da cercare').fill('Rossi');
  await ask.getByLabel('Testo da mettere al suo posto').fill('Bianchi');
  await ask.getByRole('button', { name: 'Mostra le modifiche' }).click();
  await page.getByRole('dialog', { name: 'Modifiche: 2' }).getByRole('button', { name: /^Sostituisci/ }).click();
  await page.toast('Libri modificati: 2');
  expect((await Promise.all(ids.map(i => now(lib, i)))).map(x => x.from_where)).toEqual(['Libreria Bianchi', 'Libreria Bianchi, Roma', 'Mercatino']);
  await page.locator('#toasts').getByRole('button', { name: 'Annulla' }).click();
  await page.toast('Annullato: Libri modificati: 2');
  expect((await Promise.all(ids.map(i => now(lib, i)))).map(x => x.from_where)).toEqual(['Libreria Rossi', 'Libreria Rossi, Roma', 'Mercatino']);
});
