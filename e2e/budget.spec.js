// What the library costs against what was meant to be spent: the chapter «Spesa e budget» of the statistics, where the two budgets
// are set; the line of the first page; and the quiet word of a dialog when a price would take the month over.
const { test, expect } = require('./lib.js');
test.describe.configure({ mode: 'serial' });
const now = new Date(), y = now.getFullYear(), iso = d => new Date(d - d.getTimezoneOffset() * 6e4).toISOString().slice(0, 10), today = iso(now), ym = today.slice(0, 7);
const money = v => new Intl.NumberFormat('it-IT', { minimumFractionDigits: 2, maximumFractionDigits: 2 }).format(v);
const month = (m, how = 'long') => new Date(y, m, 15).toLocaleDateString('it-IT', { month: how }), cap = s => s[0].toLocaleUpperCase('it-IT') + s.slice(1);
const results = app => app.locator('main .testa p').filter({ hasText: 'Risultati' }).first();
const n = s => +s.replace(/\D/g, '');
// what is bought in the year, the last of them today: the sums of the tests are worked out from here, whatever the month
const BOUGHT = [
  { titolo: 'Primo', prezzo: 20, data_acquisizione: `${y}-01-10`, from_where: 'Libreria Centrale' },
  { titolo: 'Secondo', prezzo: 15.5, data_acquisizione: `${y}-01-20`, from_where: 'Bancarella' },
  { titolo: 'Terzo', prezzo: 30, data_acquisizione: `${y}-01-25`, from_where: 'libreria centrale', tipo_media: 'disco' },
  { titolo: 'Di oggi', prezzo: 60, data_acquisizione: today },
];
const spent = f => BOUGHT.filter(f).reduce((s, b) => s + b.prezzo, 0), all = spent(() => true), thisMonth = spent(b => b.data_acquisizione.startsWith(ym));

test('the year, month by month, by shop and by kind: each number is the list it opens', async ({ app, lib }) => {
  for (const b of BOUGHT) await lib.api('POST', '/books', b);
  await lib.api('POST', '/books', { titolo: 'Senza prezzo', data_acquisizione: today });
  await lib.api('POST', '/books', { titolo: 'Di un altro anno', prezzo: 99, data_acquisizione: `${y - 1}-06-01`, from_where: 'Bancarella' });
  await lib.api('POST', '/books', { titolo: 'Solo un desiderio', prezzo: 500, is_desiderata: 1 });
  await app.open('/statistiche');
  await app.locator('#capitoli').getByRole('link', { name: 'Spesa e budget' }).click();
  await expect(app).toHaveURL(/#\/statistiche\/spesa$/);
  await expect(app.locator('#capitoli a[aria-current]')).toHaveText('Spesa e budget');
  await expect(app.locator('.cifre li')).toHaveText([`${money(all)}spesi nel ${y}`, '4titoli con un prezzo']);
  await expect(app.locator('#negozi tbody tr')).toHaveText([/^Libreria Centrale\s*2\s*50,00$/, /^Bancarella\s*1\s*15,50$/, /^Non indicato\s*1\s*60,00$/]);
  await expect(app.locator('#tipi-spesa tbody tr')).toHaveText([new RegExp(`^Libro\\s*3\\s*${money(all - 30)}$`), /^Disco\s*1\s*30,00$/]);
  const rows = app.locator('#spesa-mesi tbody tr');
  await expect(rows).toHaveCount(12);
  await expect(rows.nth(now.getMonth())).toHaveText(new RegExp(`^${month(now.getMonth())}\\s*${BOUGHT.filter(b => b.data_acquisizione.startsWith(ym)).length}\\s*${money(thisMonth)}$`));
  // a budget not yet set: no column that measures against it
  await expect(app.locator('#spesa-mesi thead th')).toHaveText(['Mese', 'Titoli', 'Spesa']);
  const said = await app.locator('main').evaluate(m => {
    const l = [];
    m.querySelectorAll('.cifre a').forEach(a => l.push([a.hash, a.querySelector('b').textContent]));
    m.querySelectorAll('table.spesa tbody tr').forEach(r => { const a = r.cells[1].querySelector('a'); if (a) l.push([a.hash, a.textContent]); if (a && r.cells[0].querySelector('a').hash !== a.hash) l.push(['', 'the name and the number lead to different lists']); });
    return l;
  });
  expect(said.length).toBeGreaterThan(6);
  for (const [to, num] of said) {
    await app.open(to.slice(1));
    await expect(results(app), to).toHaveText(new RegExp(`Risultati: ${n(num)}(\\D|$)`));
  }
  // a column of the drawing opens its month
  await app.open('/statistiche/spesa');
  await app.locator('#mesi .grafico rect[data-vai]').first().click();
  await expect(app).toHaveURL(/#\/libri\?.*entrati_da=.*con_prezzo=1/);
  // another year
  await app.open('/statistiche/spesa');
  await app.locator('#periodo').getByLabel('Anno').selectOption(String(y - 1));
  await expect(app).toHaveURL(new RegExp(`spesa\\?anno=${y - 1}$`));
  await expect(app.locator('.cifre li')).toHaveText([`99,00spesi nel ${y - 1}`, '1titolo con un prezzo']);
});

test('the two budgets are set right there, and the months and the year are measured against them', async ({ app, lib }) => {
  await app.open('/statistiche/spesa');
  await expect(app.locator('#anno-budget')).toHaveCount(0);
  await app.getByLabel('Budget del mese').fill('abc');
  await app.locator('#budget-form').getByRole('button', { name: 'Salva' }).click();
  await app.toast('Valore non valido.');
  await app.getByLabel('Budget del mese').fill('50');
  await app.getByLabel('Budget dell’anno').fill('1.000,50');
  await app.locator('#budget-form').getByRole('button', { name: 'Salva' }).click();
  await app.toast('Budget salvato.');
  expect(await lib.api('GET', '/settings')).toMatchObject({ budget_mese: '50', budget_anno: '1.000,50' });
  await expect(app.locator('#spesa-mesi thead th')).toHaveText(['Mese', 'Titoli', 'Spesa', 'Rispetto al budget']);
  const row = app.locator('#spesa-mesi tbody tr').nth(now.getMonth());
  await expect(row.locator('td').last()).toHaveText(`oltre di ${money(thisMonth - 50)}`);
  await expect(row.locator('td').last()).toHaveClass(/oltre/);
  // some systems write a dot after the thousand, some do not
  await expect(app.locator('#anno-budget')).toHaveText(new RegExp(`^${y}: ${money(all)} di 1\\.?000,50 · restano ${money(1000.5 - all)}$`));
  await expect(app.getByLabel('Budget del mese')).toHaveValue('50');
  await expect(app.getByLabel('Budget dell’anno')).toHaveValue('1000.5');
  // the drawing has the budget beside the spending, and says both to who cannot see it
  await expect(app.locator('#mesi .grafico table thead th')).toHaveText(['Mese', 'Spesa', 'Budget del mese']);
  // emptied, it is no budget
  await app.getByLabel('Budget dell’anno').fill('');
  await app.locator('#budget-form').getByRole('button', { name: 'Salva' }).click();
  await app.toast('Budget salvato.');
  await expect(app.locator('#anno-budget')).toHaveCount(0);
});

test('the first page says it in one line, only when a budget is set', async ({ app, lib }) => {
  await app.open('/');
  const line = app.locator('#spesa-mese');
  await expect(line.locator('a')).toHaveText([`${cap(month(now.getMonth()))}: ${money(thisMonth)} di 50,00`]);
  await lib.api('PUT', '/settings', { budget_anno: '300' });
  await app.open('/');
  await expect(line.locator('a')).toHaveText([`${cap(month(now.getMonth()))}: ${money(thisMonth)} di 50,00`, `${y}: ${money(all)} di 300,00`]);
  await line.locator('a').first().click();
  await expect(app).toHaveURL(/#\/statistiche\/spesa$/);
  await lib.api('PUT', '/settings', { budget_mese: '', budget_anno: '' });
  await app.open('/');
  await expect(app.locator('.cifre')).toBeVisible();
  await expect(line).toHaveCount(0);
});

test('«L’ho comprato» and «Ordinato…» say quietly when the price would take the month over', async ({ app, lib }) => {
  await lib.api('PUT', '/settings', { budget_mese: String(thisMonth + 40) });
  const w = await lib.api('POST', '/books', { titolo: 'Tentazione', is_desiderata: 1 });
  const o = await lib.api('POST', '/books', { titolo: 'Già ordinato', is_desiderata: 1 });
  await lib.api('PUT', `/books/${o.id}/order`, { acquisto: 'ordinato', prezzo: 20, ordinato_il: today });
  await app.open(`/libro/${w.id}`);
  await app.getByRole('button', { name: 'L’ho comprato' }).click();
  const d = app.locator('dialog'), word = d.locator('[data-oltre]');
  await d.getByLabel('Prezzo').fill('40');
  await expect(word).toBeHidden();
  await d.getByLabel('Prezzo').fill('45,50');
  await expect(word).toHaveText(`Con questo acquisto la spesa di ${month(now.getMonth())} arriva a ${money(thisMonth + 45.5)}: il budget del mese è ${money(thisMonth + 40)}.`);
  // bought in another month, it is not of this one
  await d.getByLabel('Acquistato il').fill(`${y - 1}-02-02`);
  await expect(word).toBeHidden();
  await d.getByRole('button', { name: 'Annulla' }).click();
  // an order is not spent yet: it counts with what is still to come
  await app.locator('#altro').click();
  await app.getByRole('button', { name: 'Ordinato…' }).first().click();
  await d.getByLabel('Prezzo').fill('20');
  await expect(word).toBeHidden();
  await d.getByLabel('Prezzo').fill('21');
  await expect(word).toHaveText(`Con questo ordine, la spesa di ${month(now.getMonth())} e gli ordini da ricevere arrivano a ${money(thisMonth + 41)}: il budget del mese è ${money(thisMonth + 40)}.`);
  // it is a word, not a wall: the order is taken all the same
  await d.getByRole('button', { name: 'Segna come ordinato' }).click();
  await app.toast('Ordinato: Tentazione');
  // the chapter counts the two orders, and what they commit
  await app.open('/statistiche/spesa');
  await expect(app.locator('.cifre li')).toHaveText([`${money(all)}spesi nel ${y}`, '4titoli con un prezzo', '2ordini da ricevere', '41,00impegnati negli ordini']);
  await app.locator('.cifre a', { hasText: 'ordini da ricevere' }).click();
  await expect(app.locator('main .testa [role=status]')).toHaveText('Risultati: 2');
});

test('what left counts in what was spent, and what it brought is said beside', async ({ app, lib }) => {
  const b = (await lib.api('GET', '/books?q=Secondo')).items[0];
  await lib.api('POST', `/books/${b.id}/leave`, { motivo: 'venduto', giorno: today, prezzo: '6' });
  await app.open('/statistiche/spesa');
  await expect(app.locator('.cifre li')).toHaveText([`${money(all)}spesi nel ${y}`, '3titoli con un prezzo', '2ordini da ricevere', '41,00impegnati negli ordini', '1uscito nell’anno', '6,00ricavati']);
  await expect(app.locator('#mesi .nota')).toHaveText('Nella spesa conta anche ciò che nel frattempo è uscito dalla biblioteca: 15,50. Gli elenchi mostrano quello che c’è ancora.');
  await app.locator('.cifre a', { hasText: 'uscito nell’anno' }).click();
  await expect(app).toHaveURL(new RegExp(`#/usciti\\?anno=${y}$`));
  await expect(results(app)).toContainText('Risultati: 1');
});

test('the cost of what was read says exactly what it divides', async ({ app, lib }) => {
  await app.open('/statistiche/spesa');
  await expect(app.locator('#letti')).toContainText(`Nessun elemento finito nel ${y}.`);
  const read = async (t, body) => { const b = (await lib.api('GET', '/books?q=' + t)).items[0] ?? await lib.api('POST', '/books', { titolo: t, ...body }); await lib.api('POST', `/books/${b.id}/readings`, { inizio: today, fine: today }); };
  await read('Primo');
  await app.open('/statistiche/spesa');
  await expect(app.locator('#letti .cifre li')).toHaveText([`20,00per elemento finito nel ${y}`]);
  await expect(app.locator('#letti p')).toHaveText(`È il prezzo dell’unico elemento finito nel ${y}: 20,00. Conta la spesa di quando è stato comprato, in qualunque anno; se non ha un prezzo vale zero.`);
  await read('Regalato da un amico', { data_acquisizione: `${y - 3}-01-01` });
  await read('Di un altro anno');
  await app.open('/statistiche/spesa');
  await expect(app.locator('#letti .cifre li')).toHaveText([`${money(119 / 3)}per elemento finito nel ${y}`]);
  await expect(app.locator('#letti p')).toHaveText(`È la spesa per i 3 elementi finiti nel ${y}, 119,00, divisa per il loro numero. Conta la spesa di quando sono stati comprati, in qualunque anno; quelli senza un prezzo valgono zero.`);
});

test('the palette knows the chapter, and a narrow window holds it', async ({ app }) => {
  await app.open('/');
  const pal = app.locator('#tavolozza');
  await app.keyboard.press('ControlOrMeta+k');
  await pal.getByRole('combobox').fill('budget');
  await expect(pal.locator('#tv-lista')).toHaveAttribute('aria-busy', 'false');
  await pal.getByRole('option', { name: /Spesa e budget/ }).first().click();
  await expect(app).toHaveURL(/#\/statistiche\/spesa$/);
  await app.setViewportSize({ width: 390, height: 844 });
  await app.open('/statistiche/spesa');
  await expect(app.locator('#spesa-mesi')).toBeVisible();
  expect(await app.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
});
