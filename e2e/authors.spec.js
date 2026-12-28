// The page of an author, in the two areas; Wikidata and Wikipedia answer from the recorded answers.
const { test, expect } = require('./lib.js');

test('an author is recognised, filled in and seen by who browses', async ({ app, lib }) => {
  await lib.api('POST', '/books', { titolo: 'Il nome della rosa', autori: [{ nome: 'Umberto Eco' }] });
  await lib.api('POST', '/books', { titolo: 'Baudolino', autori: [{ nome: 'Umberto Eco' }], is_desiderata: 1 });
  await app.open('/archivio/autori');
  await app.locator('main').getByRole('link', { name: 'Umberto Eco' }).click();
  await expect(app.locator('.filtrato h2')).toHaveText('Umberto Eco');
  await app.getByRole('button', { name: 'Cerca su Wikipedia' }).click();
  const d = app.getByRole('dialog');
  await expect(d.getByRole('radio')).toHaveCount(2);
  await d.getByRole('radio', { name: /semiologo, filosofo/ }).check();
  await d.getByRole('button', { name: 'Avanti' }).click();
  // everything is empty here, so everything is proposed; the website is left out
  await d.getByRole('checkbox', { name: 'Sito web' }).uncheck();
  await d.getByRole('button', { name: 'Prendi i campi scelti' }).click();
  await app.toast('Salvato.');
  const me = app.locator('.filtrato');
  await expect(me.getByRole('img', { name: 'Ritratto di Umberto Eco' })).toBeVisible();
  await expect.poll(() => me.locator('img').evaluate(i => i.naturalWidth)).toBeGreaterThan(0);
  await expect(me).toContainText('5 gennaio 1932 – 19 febbraio 2016, Italia');
  await expect(me).toContainText('Testo di prova: semiologo');
  await expect(me.locator('.origine')).toHaveText('Testo: Wikipedia, CC BY-SA 4.0. Ritratto: Anna Prova, CC BY-SA 3.0');
  await expect(me.getByRole('link', { name: 'Sito web' })).toHaveCount(0);

  // the twin page in the other area shows the same, with nothing to change
  await app.locator('#aree').getByRole('link', { name: 'Consulta' }).click();
  await expect(me).toContainText('Testo di prova');
  await expect(me.getByRole('img', { name: 'Ritratto di Umberto Eco' })).toBeVisible();
  for (const name of ['Modifica', 'Cerca su Wikipedia', 'Togli il ritratto']) await expect(app.getByRole('button', { name })).toHaveCount(0);
  await expect(app.locator('.volume')).toHaveCount(1);
  // what is still wanted is named, and is not among what is here
  await expect(me.getByText('Desideri:').getByRole('link', { name: 'Baudolino' })).toBeVisible();
  await app.locator('.volume').first().click();
  await expect(app.locator('h1')).toHaveText('Il nome della rosa');
  await app.locator('.firme').getByRole('link', { name: 'Umberto Eco' }).click();
  await expect(app).toHaveURL(/#\/catalogo\?autore=\d+$/);
});

test('the portrait can be taken away, and a name nobody has is said', async ({ app, lib }) => {
  const a = await lib.api('POST', '/authors', { nome: 'Umberto Eco' });
  await lib.api('PUT', `/authors/${a.id}`, await lib.api('GET', `/authors/${a.id}/people/Q12807`));
  await app.open(`/autore/${a.id}`);
  await app.getByRole('button', { name: 'Togli il ritratto' }).click();
  await app.getByRole('dialog').getByRole('button', { name: 'Togli' }).click();
  await expect(app.locator('.filtrato img')).toHaveCount(0);
  await expect(app.locator('.filtrato .origine')).toHaveText('Testo: Wikipedia, CC BY-SA 4.0');
  const b = await lib.api('POST', '/authors', { nome: 'Nessuno Conosciuto' });
  await app.open(`/autore/${b.id}`);
  await app.getByRole('button', { name: 'Cerca su Wikipedia' }).click();
  await app.toast('Wikidata non conosce nessuno con questo nome.');
});

test('local portraits and transparent marks can be uploaded, viewed and removed', async ({ app, lib }) => {
  const b = await lib.api('POST', '/books', { titolo: 'Il veliero', autori: [{ nome: 'Elio Verdi' }], editori: ['Vela'] });
  for (const [k, key, noun, css] of [['autori', 'autore', 'ritratto', '.ritratto'], ['editori', 'editore', 'logo', '.marchio-editore']]) {
    const id = b[k][0].id;
    await app.open('/archivio/' + k);
    await app.locator(`[data-immagine="${id}"]`).click();
    const d = app.locator('dialog');
    await d.locator('input[type=file]').setInputFiles('ui/icon.png');
    await expect.poll(() => d.locator('img').evaluate(i => i.naturalWidth)).toBeGreaterThan(0);
    await d.locator('.azioni .p').click();
    await app.toast('Salvato.');
    await app.open(`/catalogo?${key}=${id}`);
    await expect.poll(() => app.locator('.filtrato ' + css).evaluate(i => i.naturalWidth)).toBeGreaterThan(0);
    await expect(app.locator('[data-immagine]')).toHaveCount(0);
    await app.open(`/libri?${key}=${id}`);
    await app.getByRole('button', { name: 'Togli il ' + noun }).click();
    await d.locator('.azioni .d').click();
    await expect(app.locator('.filtrato ' + css)).toHaveCount(0);
  }
});

test('names are drawn sixty at a time, searched among all of them, and found again where they were left', async ({ app, lib }) => {
  for (let i = 0; i < 150; i++) await lib.api('POST', '/books', { titolo: `Opera ${i}`, autori: [{ nome: `Zeno ${String(i).padStart(3, '0')} Molti` }] });
  const main = app.locator('main'), down = () => main.evaluate(el => el.scrollTo(0, el.scrollHeight));
  for (const [to, row, name] of [['/catalogo/autori', '.nomi > li', '.nomi strong'], ['/archivio/autori', '.nomi-tab tbody tr', '.nomi-tab .chi-e a']]) {
    await app.open(to);
    const rows = app.locator(row), search = app.locator('main .cerca input'), more = app.getByRole('button', { name: 'Mostra altri' });
    await expect(rows).toHaveCount(60);
    await expect(app.locator('main .testa [role=status]')).toHaveText(/Risultati: 15\d/);
    await expect(more).toBeAttached();
    // the search looks among all of them, and keeps what is written, spaces too
    await search.pressSequentially('zeno ', { delay: 30 });
    await expect(app).toHaveURL(/q=zeno$/);
    await app.waitForTimeout(500);
    await search.pressSequentially('149', { delay: 30 });
    await expect(search).toHaveValue('zeno 149');
    await expect(app.locator(name)).toHaveText(['Zeno 149 Molti']);
    await expect(search).toBeFocused();
    await expect(more).toHaveCount(0);
    await search.fill('');
    await expect(rows).toHaveCount(60);
    // the rest arrives while one scrolls; the button is for who does not
    await more.evaluate(b => b.click());
    await expect(rows).toHaveCount(120);
    await expect.poll(async () => { await down(); return rows.count(); }).toBeGreaterThan(150);
    await expect(more).toBeHidden();
    // back from a name far down: the same names, at the same place
    const far = app.locator(name, { hasText: 'Zeno 140 Molti' });
    await far.click();
    await expect(app.locator('.filtrato h2')).toHaveText('Zeno 140 Molti');
    await app.goBack();
    await expect(far).toBeInViewport();
    expect(await rows.count()).toBeGreaterThan(150);
  }
  // what is ticked stays ticked while the list grows
  await app.open('/archivio/autori');
  await app.locator('.nomi-tab tbody input').first().check();
  await app.getByRole('button', { name: 'Mostra altri' }).evaluate(b => b.click());
  await expect(app.locator('.nomi-tab tbody tr')).toHaveCount(120);
  await expect(app.locator('.nomi-tab tbody input').first()).toBeChecked();
  await expect(app.locator('.scelti [role=status]')).toHaveText('Selezionati: 1');
});
