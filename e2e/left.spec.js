// What leaves the library for good: said from the record, listed on its own page, brought back, deleted for good only there;
// told to who adds it again; and counted in the figures, each number leading to what it counts.
const { test, expect } = require('./lib.js');
test.describe.configure({ mode: 'serial' });
const y = new Date().getFullYear(), ids = {};
const iso = d => new Date(d - d.getTimezoneOffset() * 6e4).toISOString().slice(0, 10), today = iso(new Date());
const results = app => app.locator('main .testa p').filter({ hasText: 'Risultati' }).first();
const n = s => +s.replace(/\D/g, '');

test('something is sold from its record: why, when, to whom, for how much; and it is taken back', async ({ app, lib }) => {
  ids.marta = (await lib.api('POST', '/people', { nome: 'Marta Bianchi' })).id;
  ids.rosa = (await lib.api('POST', '/books', { titolo: 'Il nome della rosa', isbn13: '9788845292613', autori: [{ nome: 'Umberto Eco' }], editori: ['Bompiani'], prezzo: 12, data_acquisizione: `${y}-01-05` })).id;
  await app.open(`/libro/${ids.rosa}`);
  await app.locator('#altro').click();
  await app.getByRole('button', { name: 'Esce dalla biblioteca…' }).click();
  const d = app.locator('dialog');
  await expect(d.getByLabel('Quando')).toHaveValue(today);
  // without a reason nothing leaves, and the dialog says what is missing
  await d.getByRole('button', { name: 'Esce dalla biblioteca' }).click();
  await expect(d.locator('[role=alert]')).toHaveText('Scegli perché esce dalla biblioteca.');
  await d.getByLabel('Perché esce').selectOption('venduto');
  // the people of the library are suggested; any other name is taken as it is written
  await d.getByLabel('A chi è andato').fill('Mar');
  await d.getByRole('option', { name: 'Marta Bianchi' }).click();
  await d.getByLabel('Prezzo ottenuto').fill('5,50');
  await d.getByLabel('Nota').fill('Al mercatino');
  await d.getByRole('button', { name: 'Esce dalla biblioteca' }).click();
  await app.toast('Uscito dalla biblioteca: Il nome della rosa');
  await expect(app).toHaveURL(/#\/libri$/);
  await expect(results(app)).toContainText('Risultati: 0');
  const out = (await lib.api('GET', '/left')).items[0];
  expect([out.motivo, out.giorno, out.a_chi, out.persona_id, out.prezzo, out.nota, out.intero]).toEqual(['venduto', today, 'Marta Bianchi', ids.marta, 5.5, 'Al mercatino', 1]);
  // «Annulla»: it is where it was
  await app.locator('#toasts').getByRole('button', { name: 'Annulla' }).click();
  await expect(app).toHaveURL(new RegExp(`#/libro/${ids.rosa}$`));
  await expect(app.locator('h1')).toHaveText('Il nome della rosa');
  expect((await lib.api('GET', '/left')).total).toBe(0);
});

test('the page of what left lists it, adds it up and filters it; the bin knows nothing of it', async ({ app, lib }) => {
  await lib.api('POST', `/books/${ids.rosa}/leave`, { motivo: 'venduto', giorno: `${y}-03-03`, persona_id: ids.marta, prezzo: '5,50', nota: 'Al mercatino' });
  const gift = await lib.api('POST', '/books', { titolo: 'Regalo riciclato', tipo_media: 'disco' });
  await lib.api('POST', `/books/${gift.id}/leave`, { motivo: 'regalato', giorno: `${y - 1}-12-24`, a_chi: 'Zia Pina' });
  await app.open('/cestino');
  await expect(results(app)).toHaveText('Risultati: 0');
  await expect(app.getByRole('button', { name: 'Svuota il cestino' })).toHaveCount(0);
  await app.getByRole('link', { name: 'Usciti' }).click();
  await expect(app.locator('main h1')).toHaveText('Usciti');
  await expect(results(app)).toContainText('Risultati: 2');
  await expect(app.locator('.cifre li')).toHaveText([/^2\s*usciti$/, /^5,50\s*ricavati$/]);
  await expect(app.locator('#usciti tbody tr')).toHaveText([/Il nome della rosa\s*Umberto Eco\s*Venduto[\s\S]*Marta Bianchi\s*5,50/, /Regalo riciclato\s*Regalato[\s\S]*Zia Pina/]);
  // somebody of the library is a link to their page; a name alone is a name
  await expect(app.locator('#usciti').getByRole('link', { name: 'Marta Bianchi' })).toHaveAttribute('href', `#/persone/${ids.marta}`);
  await expect(app.locator('#usciti').getByRole('link', { name: 'Zia Pina' })).toHaveCount(0);
  await app.getByLabel('Motivo').selectOption('regalato');
  await expect(app).toHaveURL(/usciti\?motivo=regalato/);
  await expect(results(app)).toContainText('Risultati: 1');
  await expect(app.locator('.cifre li')).toHaveText([/^1\s*uscito$/]);
  await app.getByLabel('Anno').selectOption(String(y));
  await expect(results(app)).toContainText('Risultati: 0');
  await expect(app.locator('.vuoto')).toContainText('Niente corrisponde');
  await app.getByRole('link', { name: 'Rimuovi tutti i filtri' }).click();
  await expect(app).toHaveURL(/#\/usciti$/);
  await expect(results(app)).toContainText('Risultati: 2');
  await app.getByLabel('A chi è andato').selectOption({ label: 'Marta Bianchi' });
  await expect(app).toHaveURL(new RegExp(`usciti\\?persona=${ids.marta}$`));
  await expect(app.locator('#usciti tbody tr')).toHaveText([/Il nome della rosa/]);
  await app.open('/usciti');
  await app.locator('main form.barra').getByLabel('Cerca').fill('pina');
  await app.keyboard.press('Enter');
  await expect(app.locator('#usciti tbody tr')).toHaveText([/Regalo riciclato/]);
  // the palette knows the page, which stands under the collection in the menu
  await app.open('/');
  const pal = app.locator('#tavolozza');
  await app.keyboard.press('ControlOrMeta+k');
  await pal.getByRole('combobox').fill('venduti');
  await expect(pal.locator('#tv-lista')).toHaveAttribute('aria-busy', 'false');
  await pal.getByRole('option', { name: /Usciti/ }).first().click();
  await expect(app).toHaveURL(/#\/usciti$/);
  await expect(app.locator('#side a[aria-current]')).toHaveAttribute('href', '#/libri');
});

test('what left is read as it was, with a line that says when and how, and nothing to change', async ({ app, lib }) => {
  const u = (await lib.api('GET', '/left?motivo=venduto')).items[0];
  await app.open('/usciti');
  await app.getByRole('link', { name: 'Il nome della rosa' }).click();
  await expect(app).toHaveURL(new RegExp(`#/usciti/${u.id}$`));
  await expect(app.locator('h1')).toHaveText('Il nome della rosa');
  await expect(app.locator('#uscita')).toContainText('Non è più in biblioteca.');
  await expect(app.locator('#uscita')).toContainText(new RegExp(`Venduto il 3 mar \\w* ?${y}`));
  await expect(app.locator('main dl').first()).toContainText('Marta Bianchi');
  await expect(app.locator('main dl').first()).toContainText('5,50');
  await expect(app.locator('main')).toContainText('9788845292613');
  await expect(app.locator('main input, main select, main textarea')).toHaveCount(0);
  await expect(app.getByRole('link', { name: 'Modifica' })).toHaveCount(0);
  // its old address in the collection is nobody's
  await expect(lib.api('GET', `/books/${ids.rosa}`)).rejects.toThrow('Libro non trovato');
});

test('adding again what once left is allowed, and said in one quiet line with a link', async ({ app, lib }) => {
  // by code
  const old = await lib.api('POST', '/books', { titolo: 'Il fu Mattia Pascal', isbn13: '9788807900389', autori: [{ nome: 'Luigi Pirandello' }] });
  const u = await lib.api('POST', `/books/${old.id}/leave`, { motivo: 'donato', giorno: `${y}-02-02`, a_chi: 'Biblioteca civica' });
  await app.open('/aggiungi');
  await app.getByLabel('ISBN, titolo o autore', { exact: true }).fill('88-07-90038-6');
  await app.keyboard.press('Enter');
  await expect(app.locator('.trovato')).toContainText('Il fu Mattia Pascal');
  await expect(app.locator('.trovato')).not.toContainText('Ce l’hai già');
  const line = app.locator('.trovato [data-avuto]');
  await expect(line).toContainText('Avevi questo titolo: donato il 2 feb');
  await expect(line.getByRole('link')).toHaveAttribute('href', `#/usciti/${u.id}`);
  await app.getByRole('button', { name: 'Aggiungi alla biblioteca' }).click();
  await app.toast('Aggiunto: Il fu Mattia Pascal');
  expect((await lib.api('GET', '/books?q=pascal&desiderata=0')).total).toBe(1);
  // by hand: the title is enough
  await app.open('/nuovo');
  await app.getByLabel('Titolo', { exact: true }).fill('il nome della ROSA');
  await app.getByLabel('Sottotitolo', { exact: true }).focus();
  await expect(app.locator('form [data-avuto]')).toContainText('Avevi questo titolo: venduto il 3 mar');
  await app.getByLabel('Titolo', { exact: true }).fill('Un altro titolo');
  await app.getByLabel('Sottotitolo', { exact: true }).focus();
  await expect(app.locator('form [data-avuto]')).toHaveCount(0);
});

test('it comes back as it was; kindly not, when its code is now of another record', async ({ app, lib }) => {
  // the one that was donated: its ISBN was added again in the test above
  await app.open('/usciti?motivo=donato');
  await app.getByRole('button', { name: 'È tornato: Il fu Mattia Pascal' }).click();
  await app.toast('Il suo codice è ora di un’altra scheda: non può tornare com’era. Il fu Mattia Pascal');
  await expect(app.locator('#usciti tbody tr')).toHaveCount(1);
  const twin = (await lib.api('GET', '/books?q=pascal&desiderata=0')).items[0].id;
  await app.locator('#toasts').getByRole('button', { name: 'Apri' }).click();
  await expect(app).toHaveURL(new RegExp(`#/libro/${twin}$`));
  // the one that was sold has nothing in its way
  await app.open('/usciti?motivo=venduto');
  await app.getByRole('button', { name: 'È tornato: Il nome della rosa' }).click();
  await app.toast('È tornato in biblioteca: Il nome della rosa');
  await expect(results(app)).toContainText('Risultati: 0');
  const b = await lib.api('GET', `/books/${ids.rosa}`);
  expect([b.titolo, b.isbn13, b.prezzo, b.data_acquisizione]).toEqual(['Il nome della rosa', '9788845292613', 12, `${y}-01-05`]);
  // and «Annulla» sends it out again, as it had left
  await app.locator('#toasts').getByRole('button', { name: 'Annulla' }).click();
  await expect(results(app)).toContainText('Risultati: 1');
  const again = (await lib.api('GET', '/left?motivo=venduto')).items[0];
  expect([again.giorno, again.persona_id, again.prezzo, again.nota]).toEqual([`${y}-03-03`, ids.marta, 5.5, 'Al mercatino']);
});

test('of several copies one leaves, and the record stays', async ({ app, lib }) => {
  const b = await lib.api('POST', '/books', { titolo: 'Doppione', copie_totali: 3, prezzo: 8 });
  await app.open(`/libro/${b.id}`);
  await app.locator('#altro').click();
  await app.getByRole('button', { name: 'Esce dalla biblioteca…' }).click();
  const d = app.locator('dialog');
  await expect(d).toContainText('Esce una copia, e la scheda resta; oppure escono tutte.');
  await expect(d.getByLabel('Quale copia').locator('option')).toHaveText(['Una copia', 'Copia 1', 'Copia 2', 'Copia 3', 'Tutte le copie: 3']);
  await d.getByLabel('Perché esce').selectOption('perso');
  await d.getByRole('button', { name: 'Esce dalla biblioteca' }).click();
  await app.toast('Una copia è uscita dalla biblioteca: Doppione');
  await expect(app).toHaveURL(new RegExp(`#/libro/${b.id}$`));
  await expect.poll(async () => (await lib.api('GET', `/books/${b.id}`)).copie_totali).toBe(2);
  await app.open('/usciti?motivo=perso');
  await expect(app.locator('#usciti tbody tr')).toHaveText([/Doppione\s*una copia/]);
  await app.getByRole('link', { name: 'Doppione' }).click();
  await expect(app.locator('#uscita')).toContainText('Una copia non è più in biblioteca: la scheda è nella collezione.');
  await app.locator('#uscita').getByRole('link', { name: 'Apri la scheda' }).click();
  await expect(app).toHaveURL(new RegExp(`#/libro/${b.id}$`));
  await app.open('/usciti?motivo=perso');
  await app.getByRole('button', { name: 'È tornato: Doppione' }).click();
  await app.toast('La copia è tornata: Doppione');
  expect((await lib.api('GET', `/books/${b.id}`)).copie_totali).toBe(3);
});

test('what is on loan is taken back first', async ({ app, lib }) => {
  const b = await lib.api('POST', '/books', { titolo: 'Fuori casa' });
  await lib.api('POST', '/loans', { libro_id: b.id, persona: 'Bruno' });
  await app.open(`/libro/${b.id}`);
  await app.locator('#altro').click();
  await app.getByRole('button', { name: 'Esce dalla biblioteca…' }).click();
  const d = app.locator('dialog');
  await d.getByLabel('Perché esce').selectOption('regalato');
  await d.getByRole('button', { name: 'Esce dalla biblioteca' }).click();
  await expect(d.locator('[role=alert]')).toHaveText('Il libro è in prestito: registra prima la restituzione.');
  await d.getByRole('button', { name: 'Annulla' }).click();
  expect((await lib.api('GET', `/books/${b.id}`)).titolo).toBe('Fuori casa');
});

test('the figures of what left: year by year, by reason, what it brought; each number is what it leads to', async ({ app }) => {
  await app.open('/statistiche/arrivi');
  const box = app.locator('#usciti-cifre');
  await expect(box.locator('.cifre li')).toHaveText([/^3\s*usciti$/, /^5,50\s*ricavati$/]);
  await expect(box.locator('#ricavi tbody tr')).toHaveText([new RegExp(`^${y}\\s*2\\s*5,50$`), new RegExp(`^${y - 1}\\s*1\\s*0,00$`)]);
  const said = await box.evaluate(m => {
    const l = [];
    m.querySelectorAll('.barre li').forEach(x => l.push([x.querySelector('a').hash, x.lastElementChild.textContent]));
    m.querySelectorAll('.cifre a').forEach(a => l.push([a.hash, a.querySelector('b').textContent]));
    m.querySelectorAll('.grafico tbody tr').forEach(r => l.push([r.querySelector('a').hash, r.querySelector('td').textContent]));
    m.querySelectorAll('#ricavi tbody tr').forEach(r => l.push([r.querySelector('a').hash, r.cells[1].textContent]));
    return l;
  });
  expect(said.length).toBeGreaterThan(6);
  for (const [to, num] of said) {
    await app.open(to.slice(1));
    await expect(results(app), to).toHaveText(new RegExp(`Risultati: ${n(num)}(\\D|$)`));
  }
  // a period narrows both alike
  await app.open(`/statistiche/arrivi?dal=${y - 1}-01-01&al=${y - 1}-12-31`);
  await expect(box.locator('.cifre li')).toHaveText([/^1\s*uscito$/]);
  await box.locator('.cifre a').click();
  await expect(app).toHaveURL(new RegExp(`usciti\\?dal=${y - 1}-01-01&al=${y - 1}-12-31`));
  await expect(results(app)).toContainText('Risultati: 1');
});

test('only «Elimina per sempre» on that page removes one, after asking', async ({ app, lib }) => {
  await app.open('/usciti?motivo=regalato');
  await app.getByRole('button', { name: 'Elimina per sempre: Regalo riciclato' }).click();
  const d = app.locator('dialog');
  await expect(d).toContainText('Le copie automatiche la conservano ancora per qualche tempo.');
  await d.getByRole('button', { name: 'Elimina per sempre' }).click();
  await app.toast('Eliminato per sempre.');
  await expect(results(app)).toContainText('Risultati: 0');
  expect((await lib.api('GET', '/left')).items.map(u => u.titolo).sort()).toEqual(['Il fu Mattia Pascal', 'Il nome della rosa']);
  expect((await lib.api('GET', '/copies')).items.some(c => c.motivo === 'eliminazione')).toBe(true);
});

test('a narrow window shows each of them as a card, and the page fits', async ({ app }) => {
  await app.setViewportSize({ width: 390, height: 844 });
  await app.open('/usciti');
  await expect(app.locator('#usciti tbody tr').first()).toBeVisible();
  expect(await app.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
  await expect(app.locator('#usciti td[data-nome="Motivo"]').first()).toBeVisible();
});
