// Readings, notes, photographs, and loans that say how a book left and came back.
const { test, expect } = require('./lib.js');
test.use({ actionTimeout: 5000 });
const sheet = page => page.locator('dialog').last();

/** A real picture, drawn by the browser: `n` tells one from another. */
async function pictures(page, ...colours) {
  const made = [];
  for (const c of colours) {
    const url = await page.evaluate(c => { const k = document.createElement('canvas'); k.width = 1600; k.height = 1200; const g = k.getContext('2d'); g.fillStyle = c; g.fillRect(0, 0, 1600, 1200); return k.toDataURL('image/jpeg'); }, c);
    made.push({ name: `${c}.jpg`, mimeType: 'image/jpeg', buffer: Buffer.from(url.split(',')[1], 'base64') });
  }
  return made;
}

test('a book is read, and then read again', async ({ app: page, lib }) => {
  const b = await lib.api('POST', '/books', { titolo: 'Il barone rampante', stato_lettura: 'letto', date_started: '2020-01-01', date_read: '2020-02-01', rating: 3 });
  await page.open(`/libro/${b.id}`);
  const diary = page.locator('#letture');
  await expect(diary.locator('li')).toHaveCount(1);
  await page.locator('[name=stato_lettura]').selectOption('in_lettura');
  await expect(diary.locator('li')).toHaveCount(2);
  await expect(diary.locator('li').first()).toContainText('in corso dal');
  await page.locator('[name=stato_lettura]').selectOption('letto');
  await expect(diary).not.toContainText('in corso');
  await expect(diary.locator('li')).toHaveCount(2);
  // a time long gone, remembered by hand
  await diary.getByRole('button', { name: 'Aggiungi una lettura' }).click();
  await sheet(page).getByLabel('Iniziato il').fill('');
  await sheet(page).getByLabel('Finito il').fill('1999-08-10');
  await sheet(page).getByLabel('Com’è andata').fill('Al mare, tutto d’un fiato');
  await sheet(page).getByRole('button', { name: 'Salva' }).click();
  await expect(diary.locator('li').last()).toContainText('Al mare, tutto d’un fiato');
  expect((await lib.api('GET', `/books/${b.id}`)).date_read).not.toBe('1999-08-10');
  await diary.locator('li').last().getByRole('button', { name: 'Elimina' }).click();
  await sheet(page).getByRole('button', { name: 'Elimina' }).click();
  await expect(diary.locator('li')).toHaveCount(2);
});

test('notes and quotations', async ({ app: page, lib }) => {
  const b = await lib.api('POST', '/books', { titolo: 'Con note' });
  await page.open(`/libro/${b.id}`);
  const notes = page.locator('#appunti');
  await notes.getByRole('button', { name: 'Aggiungi una nota' }).click();
  await sheet(page).getByLabel('Nota', { exact: true }).fill('<i>Chi legge</i>\nnon è mai solo');
  await sheet(page).getByLabel('Pagina').fill('42');
  await sheet(page).getByLabel('È una citazione').check();
  await sheet(page).getByRole('button', { name: 'Salva' }).click();
  await expect(notes.locator('blockquote')).toHaveText('<i>Chi legge</i>\nnon è mai solo');
  await expect(notes).toContainText('pagina 42');
  await notes.getByRole('button', { name: /^Modifica/ }).click();
  await sheet(page).getByLabel('È una citazione').uncheck();
  await sheet(page).getByRole('button', { name: 'Salva' }).click();
  await expect(notes.locator('blockquote')).toHaveCount(0);
  await expect(notes).toContainText('non è mai solo');
});

test('stars, pencils and bins say what they do to who points at them', async ({ app: page, lib }) => {
  const b = await lib.api('POST', '/books', { titolo: 'Con suggerimenti', stato_lettura: 'letto', date_read: '2021-03-01' });
  await lib.api('POST', `/books/${b.id}/notes`, { testo: 'Una nota' });
  await page.open(`/libro/${b.id}`);
  await expect(page.locator('#letture li .ico')).toHaveCount(2);
  await expect(page.locator('#appunti li .ico')).toHaveCount(2);
  for (const x of await page.locator('.stelle button, #letture li .ico, #appunti li .ico').all()) expect(await x.getAttribute('title'), await x.getAttribute('aria-label')).toBeTruthy();
  await expect(page.locator('.stelle [data-voto="3"]')).toHaveAttribute('title', '3 su 5');
  await expect(page.locator('#letture li').getByRole('button', { name: /^Modifica/ })).toHaveAttribute('title', 'Modifica');
  await expect(page.locator('#appunti li').getByRole('button', { name: /^Elimina/ })).toHaveAttribute('title', 'Elimina');
});

test('photographs: added, looked at, named, made the cover, thrown away', async ({ app: page, lib }) => {
  const b = await lib.api('POST', '/books', { titolo: 'Con foto' });
  await page.open(`/libro/${b.id}`);
  const box = page.locator('#foto');
  await box.locator('input[type=file]').setInputFiles([...await pictures(page, 'red', 'blue'), { name: 'falsa.jpg', mimeType: 'image/jpeg', buffer: Buffer.from('niente') }]);
  await expect(box.locator('img')).toHaveCount(2);
  // they are loaded when one gets to them
  await box.locator('img').first().scrollIntoViewIfNeeded();
  await expect.poll(() => box.locator('img').first().evaluate(i => i.naturalWidth)).toBeGreaterThan(0);
  await box.locator('[data-apri]').first().click();
  const view = page.locator('dialog.vista');
  await expect(view).toContainText('1 di 2');
  await view.getByRole('button', { name: 'Foto successiva' }).click();
  await expect(view).toContainText('2 di 2');
  await view.getByLabel('Didascalia').fill('La dedica del nonno');
  await view.getByRole('button', { name: 'Salva' }).click();
  await page.toast('Salvato.');
  await view.getByRole('button', { name: 'Usa come copertina' }).click();
  await expect(box).toContainText('La dedica del nonno');
  expect((await lib.api('GET', `/books/${b.id}`)).copertina).toBeTruthy();
  await box.locator('[data-apri]').last().click();
  await view.getByRole('button', { name: 'Elimina' }).click();
  await page.locator('dialog').last().getByRole('button', { name: 'Elimina' }).click();
  await view.getByRole('button', { name: 'Chiudi' }).click();
  await expect(box.locator('img')).toHaveCount(1);
});

test('a new book with its details, a first note and a picture', async ({ app: page, lib }) => {
  await page.open('/nuovo');
  await page.getByLabel('Titolo', { exact: true }).fill('Lessico famigliare');
  await page.getByLabel('Di chi è').fill('Lia');
  await page.getByLabel('Dedica').fill('A Lia, Natale 1998');
  await page.getByLabel('Copia firmata').check();
  await page.getByLabel('Prima nota o citazione').fill('Regalo della zia');
  await page.getByLabel('Foto di questa copia').setInputFiles(await pictures(page, 'green'));
  await page.getByRole('button', { name: 'Aggiungi alla biblioteca' }).or(page.locator('form button.p')).first().click();
  await expect(page.locator('#appunti')).toContainText('Regalo della zia');
  await expect(page.locator('#foto img')).toHaveCount(1);
  await expect(page.locator('main')).toContainText('A Lia, Natale 1998');
  // edited, it keeps them
  const id = page.url().match(/libro\/(\d+)/)[1];
  await page.open(`/libro/${id}/modifica`);
  await expect(page.getByLabel('Di chi è')).toHaveValue('Lia');
  await expect(page.getByLabel('Copia firmata')).toBeChecked();
  await page.getByLabel('Da non prestare').check();
  await page.locator('form button.p').click();
  await expect(page.getByRole('button', { name: 'Presta', exact: true })).toBeDisabled();
});

test('a loan from the day it leaves to the day it comes back', async ({ app: page, lib }) => {
  const b = await lib.api('POST', '/books', { titolo: 'Prestito completo', condition_lt: 'Ottimo' });
  await page.open(`/libro/${b.id}`);
  await page.getByRole('button', { name: 'Presta', exact: true }).click();
  await sheet(page).getByLabel('A chi').fill('Marta');
  await expect(sheet(page).getByLabel('Condizioni all’uscita')).toHaveValue('Ottimo');
  await sheet(page).getByLabel('Note', { exact: true }).fill('per la tesi');
  await sheet(page).getByLabel('Foto all’uscita').setInputFiles(await pictures(page, 'orange'));
  await sheet(page).getByRole('button', { name: 'Presta' }).click();
  await expect(sheet(page)).toHaveCount(0);
  await page.open('/prestiti');
  const row = page.locator('tbody tr', { hasText: 'Prestito completo' });
  await expect(row).toContainText('per la tesi');
  await expect(row).toContainText('Uscito: Ottimo');
  await row.getByRole('button', { name: 'Foto: 1' }).click();
  await expect(page.locator('dialog.vista')).toContainText('Prima del prestito a Marta');
  await page.locator('dialog.vista').getByRole('button', { name: 'Chiudi' }).click();
  // back in one click; how it came back can be said right after
  await row.getByRole('button', { name: 'Restituito' }).click();
  await page.getByRole('button', { name: 'Com’è tornato?' }).click();
  await sheet(page).getByLabel('Condizioni al rientro').fill('Costa piegata');
  await sheet(page).getByRole('button', { name: 'Salva' }).click();
  await expect(page.locator('dialog')).toHaveCount(0);
  await page.open('/prestiti?stato=chiusi');
  await expect(row).toContainText('Rientrato: Costa piegata');
  // the closed one can still be annotated, not rewritten
  await row.getByRole('button', { name: /^Azioni per/ }).click();
  await page.getByRole('button', { name: 'Modifica' }).click();
  await expect(sheet(page).getByLabel('A chi')).toHaveCount(0);
  await sheet(page).getByLabel('Nota al rientro').fill('chiarito');
  await sheet(page).getByRole('button', { name: 'Salva' }).click();
  await expect(row).toContainText('chiarito');
});

test('loans are searched, put off, and reminded of', async ({ app: page, lib, context }) => {
  const one = await lib.api('POST', '/books', { titolo: 'In ritardo' }), two = await lib.api('POST', '/books', { titolo: 'In tempo' });
  await lib.api('POST', '/loans', { libro_id: one.id, persona: 'Ugo', data_prestito: '2025-01-01', data_scadenza: '2025-02-01' });
  await lib.api('POST', '/loans', { libro_id: two.id, persona: 'Ada' });
  await page.open('/prestiti');
  await page.getByLabel('Cerca tra i prestiti').fill('ugo');
  await page.getByLabel('Cerca tra i prestiti').press('Enter');
  await expect(page.locator('tbody tr')).toHaveCount(1);
  await page.getByRole('button', { name: /^Azioni per/ }).click();
  await page.getByRole('button', { name: 'Promemoria' }).click();
  await expect(sheet(page).getByLabel('Messaggio')).toHaveValue(/Ciao Ugo.*«In ritardo»/);
  await sheet(page).getByRole('button', { name: 'Copia' }).click();
  await page.toast('Messaggio copiato.');
  await page.getByRole('button', { name: /^Azioni per/ }).click();
  await page.getByRole('button', { name: 'Modifica' }).click();
  await sheet(page).getByRole('button', { name: /^Altri \d+ giorni/ }).click();
  await sheet(page).getByRole('button', { name: 'Salva' }).click();
  await expect(page.locator('tbody')).not.toContainText('Scaduto');
});
