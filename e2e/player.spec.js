const { test, expect, sheet } = require('./lib.js');
const bar = app => app.getByRole('region', { name: 'Riproduzione' });

/** An audiobook in one file, or in more. */
async function book(lib, ...files) {
  const id = (await lib.api('POST', '/books', { titolo: 'La coscienza di Zeno', tipo_media: 'audiolibro', autori: [{ nome: 'Italo Svevo', ruolo: 'principale' }] })).id, f = [];
  for (const [i, n] of files.entries()) { f.push((await lib.api('POST', '/digital', { libro_id: id, percorso: sheet(n) })).id); await lib.api('PUT', `/digital/${f[i]}`, { nome: `Parte ${i + 1}` }); }
  return { id, f };
}
const at = app => app.evaluate(() => document.querySelector('#ascolto input[type=range]').value).then(Number);

test('one listens while looking at something else, and finds the place again', async ({ app, lib }) => {
  const { id } = await book(lib, 'zeno.m4b');
  await app.open(`/libro/${id}`);
  await app.locator('#digitali').getByRole('button', { name: /^Ascolta/ }).click();
  await expect(bar(app).getByRole('button', { name: 'Pausa' })).toBeVisible();
  await expect(bar(app)).toContainText('Prefazione');
  await expect.poll(() => at(app)).toBeGreaterThan(0);
  await bar(app).getByRole('button', { name: 'Capitoli e opzioni' }).click();
  await bar(app).getByRole('button', { name: 'Il fumo' }).click();
  await expect(bar(app).locator('[data-cap]')).toHaveText('Il fumo');
  expect(await at(app)).toBeGreaterThanOrEqual(20);
  await bar(app).getByRole('button', { name: 'Aggiungi un segnalibro' }).click();
  await expect(bar(app).getByRole('button', { name: /^Il fumo · 0:2/ })).toBeVisible();
  await bar(app).getByLabel('Velocità').selectOption('2');
  await app.keyboard.press('Escape');
  // another page, and the sound goes on
  await app.evaluate(() => { location.hash = '/autori'; });
  await expect(app).toHaveURL(/autori/);
  await expect(bar(app).getByRole('button', { name: 'Pausa' })).toBeVisible();
  await bar(app).getByRole('button', { name: 'Avanti di 30 secondi' }).click();
  await expect(bar(app).locator('[data-cap]')).toHaveText('La morte di mio padre');
  await bar(app).getByRole('button', { name: 'Pausa' }).click();
  const was = await at(app);
  await bar(app).getByRole('button', { name: 'Chiudi' }).click();
  await expect(bar(app)).toHaveCount(0);
  await app.open(`/libro/${id}`);
  await app.locator('#digitali').getByRole('button', { name: /^Continua/ }).click();
  await expect.poll(() => at(app)).toBeGreaterThanOrEqual(was);
  expect(await at(app)).toBeLessThan(was + 10);
  await bar(app).getByRole('button', { name: 'Chiudi' }).click();
});

test('the files of a recording follow one another to the end', async ({ app, lib }) => {
  const { id, f } = await book(lib, 'zeno.mp3', 'zeno.flac');
  // almost at the end of the first
  await lib.api('PUT', `/digital/${f[0]}/place`, { punto: { secondo: 68 }, fatto: 0.97, secondi: 68 });
  await app.open(`/libro/${id}`);
  await app.getByRole('button', { name: 'Riprendi l’ascolto' }).click();
  await expect(bar(app)).toContainText('Parte 1');
  await expect(bar(app)).toContainText('Parte 2', { timeout: 15_000 });
  await expect(app.locator('#toasts')).toContainText('Ascolto terminato', { timeout: 25_000 });
  const b = await lib.api('GET', `/books/${id}`);
  expect([b.stato_lettura, b.pagina_corrente]).toEqual(['letto', b.durata_minuti]);
  await bar(app).getByRole('button', { name: 'Chiudi' }).click();
});

test('a format the system does not play is said', async ({ app, lib }) => {
  const { id } = await book(lib, 'zeno.mp3');
  await app.route('**/file', r => r.fulfill({ body: 'niente', contentType: 'audio/mpeg' }));
  await app.open(`/libro/${id}`);
  await app.locator('#digitali').getByRole('button', { name: /^Ascolta/ }).click();
  await expect(app.locator('#toasts')).toContainText('Riproduzione non riuscita');
  await expect(bar(app)).toHaveCount(0);
});

test('when the computer changes hands the listening stops, and the place stays with who was listening', async ({ app, lib }) => {
  const { id, f } = await book(lib, 'zeno.m4b'), bea = (await lib.api('POST', '/readers', { nome: 'Bea' })).id;
  const order = [];
  app.on('request', r => { const u = new URL(r.url()).pathname; if (r.method() === 'PUT' && /\/place$|\/readers\/now$/.test(u)) order.push(u.endsWith('/now') ? 'now' : 'place'); });
  try {
    await app.open(`/libro/${id}`);
    await app.locator('#digitali').getByRole('button', { name: /^Ascolta/ }).click();
    await bar(app).getByRole('button', { name: 'Capitoli e opzioni' }).click();
    await bar(app).getByRole('button', { name: 'Il fumo' }).click();
    await app.keyboard.press('Escape');
    await expect(bar(app).getByRole('button', { name: 'Pausa' })).toBeVisible();
    await app.getByLabel('Chi usa la biblioteca adesso').selectOption('Bea');
    await expect(app.getByLabel('Chi usa la biblioteca adesso')).toBeFocused();
    await expect(bar(app)).toHaveCount(0);
    // the last word on where it got to is said before the person changes, and none after
    expect(order.at(-1)).toBe('now');
    expect(order.at(-2)).toBe('place');
    expect((await lib.api('GET', `/digital/${f[0]}/marks`)).punto ?? null).toBeNull();
    await lib.api('PUT', '/readers/now', { id: null });
    expect((await lib.api('GET', `/digital/${f[0]}/marks`)).punto.secondo).toBeGreaterThanOrEqual(20);
  } finally { await lib.api('PUT', '/readers/now', { id: null }); await lib.api('DELETE', `/readers/${bea}`); }
});
