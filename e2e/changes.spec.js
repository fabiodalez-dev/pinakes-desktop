// Changes looked at before they are made: field by field from the catalogues, and find and replace.
const { test, expect } = require('./lib.js');

test('what the catalogues say stands beside what is written, and only what is chosen is taken', async ({ app: page, lib }) => {
  const b = await lib.api('POST', '/books', { titolo: 'Titolo mio', isbn13: '9788806219352' });
  await page.open(`/libro/${b.id}`);
  await page.locator('#altro').click();
  await page.getByRole('button', { name: 'Confronta' }).click();
  const box = page.getByRole('dialog', { name: 'Confronta con i cataloghi' });
  const title = box.getByRole('group', { name: 'Titolo', exact: true });
  await expect(title).toContainText('Titolo mio');
  // what is written is left unless one asks; what is missing is proposed
  await expect(title.getByRole('checkbox')).not.toBeChecked();
  const house = box.getByRole('group', { name: 'Editore' });
  await expect(house.getByRole('checkbox')).toBeChecked();
  await expect(house).toContainText('Niente');
  // the plot the catalogues have for this Italian edition is in English: that is said beside it, before it is taken
  await expect(box.getByRole('group', { name: 'Descrizione', exact: true })).toContainText('Nei cataloghi · English');
  await expect(house).not.toContainText('·');
  await box.getByRole('group', { name: 'Anno' }).getByRole('checkbox').uncheck();
  await box.getByRole('button', { name: 'Prendi i campi scelti' }).click();
  await expect(box).toHaveCount(0);
  const now = await lib.api('GET', `/books/${b.id}`);
  expect(now.titolo).toBe('Titolo mio');
  expect(now.editori).toHaveLength(1);
  expect(now.anno_pubblicazione).toBeNull();
  // the second time the title is wanted too
  await page.locator('#altro').click();
  await page.getByRole('button', { name: 'Confronta' }).click();
  await title.getByRole('checkbox').check();
  await box.getByRole('button', { name: 'Prendi i campi scelti' }).click();
  await expect(page.locator('h1')).not.toHaveText('Titolo mio');
});
test('find and replace shows every change first, and one can be left out', async ({ app: page, lib }) => {
  const ids = [];
  for (const from_where of ['Libreria Rossi', 'libreria Rossi, Roma', 'Mercatino']) ids.push((await lib.api('POST', '/books', { titolo: `Libro ${ids.length + 1}`, from_where })).id);
  await page.open('/sistemare');
  await page.getByRole('button', { name: 'Trova e sostituisci' }).click();
  const ask = page.getByRole('dialog', { name: 'Trova e sostituisci' });
  await expect(ask.getByLabel('Campo').getByRole('option', { name: /ISBN|Voto|Genere/ })).toHaveCount(0);
  await ask.getByLabel('Campo').selectOption({ label: 'Provenienza' });
  await ask.getByLabel('Testo da cercare').fill('niente di simile');
  await ask.getByRole('button', { name: 'Mostra le modifiche' }).click();
  await expect(ask).toContainText('Non c’è niente da cambiare.');
  await ask.getByLabel('Testo da cercare').fill('libreria rossi');
  await ask.getByLabel('Testo da mettere al suo posto').fill('Rossi libri');
  await ask.getByRole('button', { name: 'Mostra le modifiche' }).click();
  const list = page.getByRole('dialog', { name: 'Modifiche: 2' });
  await expect(list.locator('tbody tr')).toHaveCount(2);
  await expect(list.locator('tbody tr').nth(1)).toContainText('Rossi libri, Roma');
  expect((await lib.api('GET', `/books/${ids[0]}`)).from_where).toBe('Libreria Rossi');
  await list.getByRole('checkbox', { name: 'Seleziona Libro 1' }).uncheck();
  await list.getByRole('button', { name: 'Sostituisci (1)' }).click();
  await page.toast('Libri modificati: 1');
  expect(await Promise.all(ids.map(async i => (await lib.api('GET', `/books/${i}`)).from_where))).toEqual(['Libreria Rossi', 'Rossi libri, Roma', 'Mercatino']);
});
test('from a selection only the chosen items change', async ({ app: page, lib }) => {
  const ids = [];
  for (const n of ['Uno', 'Due']) ids.push((await lib.api('POST', '/books', { titolo: `${n} scelto` })).id);
  await page.open('/libri?q=scelto');
  await page.getByRole('checkbox', { name: 'Seleziona Uno scelto' }).check({ force: true });
  await page.locator('.scelti').getByRole('button', { name: 'Sostituisci' }).click();
  const ask = page.getByRole('dialog', { name: 'Trova e sostituisci nei selezionati' });
  await ask.getByLabel('Testo da cercare').fill('scelto');
  await ask.getByLabel('Testo da mettere al suo posto').fill('cambiato');
  await ask.getByRole('button', { name: 'Mostra le modifiche' }).click();
  await page.getByRole('button', { name: 'Sostituisci (1)' }).click();
  await page.toast('Libri modificati: 1');
  expect(await Promise.all(ids.map(async i => (await lib.api('GET', `/books/${i}`)).titolo))).toEqual(['Uno cambiato', 'Due scelto']);
});
