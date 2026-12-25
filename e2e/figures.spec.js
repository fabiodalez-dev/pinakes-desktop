// Every number of the statistics is what one finds after clicking it.
const { test, expect } = require('./lib.js');
test.describe.configure({ mode: 'serial' });
const y = new Date().getFullYear(), results = app => app.locator('main .testa p, main p[role=status]').filter({ hasText: 'Risultati' }).first();
const n = s => +s.replace(/\D/g, '');

test('a library with something of everything', async ({ lib }) => {
  const g = (await lib.api('POST', '/genres', { nome: 'Romanzo' })).id, s = (await lib.api('POST', '/shelves', { stanza: 'Studio', scaffale: 'A' })).id;
  const add = b => lib.api('POST', '/books', b);
  const a = await add({ titolo: 'Uno', autori: [{ nome: 'Ada Neri' }], editori: ['Einaudi'], genere_id: g, posizione_id: s, anno_pubblicazione: 1981, lingua: 'Italiano', classificazione_dewey: '853', prezzo: 10, data_acquisizione: `${y}-01-05`, collana: 'Prima', numero_serie: '1', stato_lettura: 'letto' });
  const b = await add({ titolo: 'Due', autori: [{ nome: 'Ada Neri' }], editori: ['Einaudi'], anno_pubblicazione: 1989, lingua: 'Francese', prezzo: 5, data_acquisizione: `${y - 2}-03-05`, collana: 'Prima', numero_serie: '3' });
  await add({ titolo: 'Tre', tipo_media: 'disco', anno_pubblicazione: 1720, data_acquisizione: `${y - 2}-07-05` });
  await add({ titolo: 'Quattro', isbn13: '9788845292613', classificazione_dewey: '510', data_acquisizione: `${y}-01-09` });
  await add({ titolo: 'Desiderato', is_desiderata: 1, prezzo: 99 });
  for (const [i, x] of [a, b, a].entries()) { const l = await lib.api('POST', '/loans', { libro_id: x.id, persona: i ? 'Bruno' : 'Marta', data_prestito: `${y - 1}-0${i + 1}-01`, data_scadenza: `${y - 1}-0${i + 1}-10` }); if (i < 2) await lib.api('POST', `/loans/${l.id ?? (await lib.api('GET', '/loans?stato=aperti&libro=' + x.id)).items[0].id}/return`, { data: `${y - 1}-0${i + 1}-15` }); }
});
for (const p of ['', '/arrivi', '/prestiti', '/schede', `?dal=${y}-01-01&al=${y}-12-31`, `/arrivi?dal=${y - 2}-01-01&al=${y - 2}-12-31`, `/prestiti?dal=${y - 1}-02-01&al=${y - 1}-12-31`, '?media=disco']) test(`/statistiche${p}: each number is what it leads to`, async ({ app }) => {
  await app.open('/statistiche' + p);
  const said = await app.locator('main').evaluate(m => {
    const l = [];
    m.querySelectorAll('.barre li').forEach(x => l.push([x.querySelector('a').hash, x.lastElementChild.textContent]));
    m.querySelectorAll('.cifre a').forEach(a => /\d,\d/.test(a.querySelector('b').textContent) || l.push([a.hash, a.querySelector('b').textContent]));
    m.querySelectorAll('.mancanze a').forEach(a => l.push([a.hash, a.querySelector('b').textContent]));
    m.querySelectorAll('.grafico').forEach(g => /Spesa/.test(g.textContent) || g.querySelectorAll('tbody tr').forEach(r => { const a = r.querySelector('a'); if (a) l.push([a.hash, r.querySelector('td').textContent]); }));
    m.querySelectorAll('#spese tbody a').forEach(a => l.push([a.hash, a.closest('td').cellIndex ? a.textContent : a.closest('tr').cells[1].textContent]));
    return l;
  });
  expect(said.length).toBeGreaterThan(3);
  for (const [to, num] of said) {
    await app.open(to.slice(1));
    await expect(results(app), to).toHaveText(new RegExp(`Risultati: ${n(num)}(\\D|$)`));
  }
});
test('the series of the figures are the ones of their pages', async ({ app }) => {
  await app.open('/statistiche/collane');
  await expect(app.locator('main tbody tr')).toHaveText(/Prima\s*2 su 3\s*1 su 2\s*1/);
  await app.locator('.cifre a', { hasText: 'con numeri mancanti' }).click();
  await expect(results(app)).toHaveText('Risultati: 1');
  await app.locator('.gruppo a').first().click();
  await expect(app.locator('#mancano')).toContainText('Manca il numero 2');
});
test('the period is chosen, a column is clicked, the numbers are taken away', async ({ app }) => {
  await app.open('/statistiche');
  await expect(app.locator('.cifre li').first()).toContainText('4');
  await app.getByLabel('Periodo').selectOption('anno');
  await expect(app.locator('.cifre li').first()).toContainText('2');
  await expect(app.getByLabel('Periodo')).toHaveValue('anno');
  await app.getByLabel('Periodo').selectOption('mie');
  await expect(app.getByLabel('Dal', { exact: true })).toBeFocused();
  const csv = (await app.save_(() => app.getByRole('button', { name: 'Esporta i numeri' }).click())).toString();
  expect(csv).toContain('Romanzo'); expect(csv).not.toContain('Francese');
  await app.open('/statistiche/arrivi');
  await app.locator('.grafico rect[data-vai]').first().click();
  await expect(app).toHaveURL(/#\/libri\?.*entrati_da=/);
  // on paper only the figures stay
  await app.open('/statistiche'); await app.emulateMedia({ media: 'print' });
  await expect(app.locator('#side')).toBeHidden(); await expect(app.locator('#capitoli')).toBeHidden(); await expect(app.locator('.barre').first()).toBeVisible();
});
test('the reading of a year keeps its old address', async ({ app }) => {
  await app.open(`/statistiche?anno=${y}`);
  await expect(app.locator('#anno')).toBeVisible();
  await app.locator('#capitoli').getByRole('link', { name: 'Letture' }).click();
  await expect(app.locator('#anno')).toBeVisible();
});
