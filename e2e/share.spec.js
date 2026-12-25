// What a person takes out of the library to show it: a picture of a finished book, the card of an item as text.
const { test, expect } = require('./lib.js');
const fs = require('node:fs'), path = require('node:path');
test.use({ actionTimeout: 5000 });
const sheet = page => page.locator('dialog').last();
/** Width and height written in the head of a PNG. */
const size = b => [b.readUInt32BE(16), b.readUInt32BE(20)];

test('a picture of a finished book, in three sizes, saved and never sent', async ({ app, lib }) => {
  const b = await lib.api('POST', '/books', { titolo: 'Un titolo così lungo che non può stare in una riga sola, e nemmeno in due', autori: [{ nome: 'Ada Neri' }], stato_lettura: 'letto', date_started: '2026-01-01', date_read: '2026-01-09', rating: 4.5 });
  await lib.api('POST', `/books/${b.id}/notes`, { testo: 'Una frase da ricordare. '.repeat(40), citazione: 1 });
  await fetch(`${lib.url}api/books/${b.id}/cover`, { method: 'POST', body: fs.readFileSync(path.join(__dirname, '../app/icons/128x128.png')) });
  const sent = [];
  app.on('request', r => r.method() !== 'GET' && sent.push(r.url()));
  await app.open(`/libro/${b.id}`);
  for (const [name, want] of [['Quadrata', [1080, 1080]], ['Verticale', [1080, 1920]], ['Orizzontale', [1200, 630]]]) {
    await app.getByRole('button', { name: 'Fanne un’immagine' }).click();
    await sheet(app).getByLabel('Misura').selectOption({ label: await sheet(app).getByLabel('Misura').locator('option', { hasText: name }).textContent() });
    await sheet(app).getByLabel('Citazione').selectOption({ index: 1 });
    const png = await app.save_(() => sheet(app).getByRole('button', { name: 'Salva l’immagine' }).click());
    expect(size(png)).toEqual(want);
    await expect(app.locator('dialog')).toHaveCount(0);
  }
  // each choice is seen at once in the drawing
  await app.getByRole('button', { name: 'Fanne un’immagine' }).click();
  const shot = () => sheet(app).locator('canvas').evaluate(k => k.toDataURL());
  let before = await shot();
  for (const c of ['Copertina', 'Voto', 'Date']) { await sheet(app).getByRole('checkbox', { name: c }).uncheck(); const now = await shot(); expect(now).not.toBe(before); before = now; }
  await app.keyboard.press('Escape');
  expect(sent).toEqual([]);
  const other = await lib.api('POST', '/books', { titolo: 'Ancora da leggere' });
  await app.open(`/libro/${other.id}`);
  await expect(app.getByRole('button', { name: 'Fanne un’immagine' })).toHaveCount(0);
});

test('the picture is copied where the window allows it', async ({ app, lib, context, browserName }) => {
  test.skip(browserName !== 'chromium', 'only there the clipboard can be read back');
  await context.grantPermissions(['clipboard-read', 'clipboard-write']);
  const b = await lib.api('POST', '/books', { titolo: 'Copiato', stato_lettura: 'letto' });
  await app.open(`/libro/${b.id}`);
  await app.getByRole('button', { name: 'Fanne un’immagine' }).click();
  await sheet(app).getByRole('button', { name: 'Copia l’immagine' }).click();
  await expect(sheet(app).getByRole('status')).toHaveText('Immagine copiata.');
  expect(await app.evaluate(async () => (await navigator.clipboard.read())[0].types)).toContain('image/png');
});

test('the card as HTML and as Markdown: with or without what I think, everything escaped, no address of this computer', async ({ app, lib }) => {
  const b = await lib.api('POST', '/books', { titolo: '<img src=x onerror=alert(1)> *forte* & [x](http://y)', autori: [{ nome: 'Ada "A" Neri' }], editori: ['Uno_due'], anno_pubblicazione: 1980, isbn13: '9788845292613', rating: 3.5, review: '# Non un titolo\n- né un elenco\n\n1. <script>alert(2)</script>', private_comment: 'SEGRETO', prezzo: 9 });
  await app.open(`/libro/${b.id}`);
  await app.getByRole('button', { name: 'Copia la scheda' }).click();
  const box = sheet(app), text = () => box.getByLabel('Anteprima').inputValue();
  let s = await text();
  expect(s).toContain('<h2>&lt;img src=x onerror=alert(1)&gt; *forte* &amp; [x](http://y)</h2>');
  expect(s).toContain('<dt>ISBN</dt><dd>9788845292613</dd>');
  expect(s).not.toContain('su 5');
  expect(s).not.toContain('Non un titolo');
  await box.getByRole('checkbox', { name: 'Voto' }).check();
  await box.getByRole('checkbox', { name: 'Recensione' }).check();
  s = await text();
  expect(s).toContain('3,5 su 5');
  expect(s).toContain('<p># Non un titolo<br>- né un elenco</p>');
  // put in a page, it makes no element that was not meant
  expect(await app.evaluate(x => [...new Set([...new DOMParser().parseFromString(x, 'text/html').body.querySelectorAll('*')].map(e => e.localName))].sort(), s)).toEqual(['article', 'br', 'dd', 'dl', 'dt', 'h2', 'h3', 'p']);
  await box.getByLabel('Formato').selectOption('markdown');
  const m = await text();
  expect(m).toContain('## \\<img src=x onerror=alert(1)\\> \\*forte\\* \\& \\[x\\](http://y)');
  expect(m).toContain('- **Editore:** Uno\\_due');
  expect(m).toContain('\\# Non un titolo  \n\\- né un elenco\n\n1\\. \\<script\\>');
  for (const x of [s, m]) { expect(x).not.toMatch(/SEGRETO|127\.0\.0\.1|localhost|api\/covers|#\/libr/); }
  await box.getByRole('button', { name: 'Copia', exact: true }).click();
  await app.toast('Scheda copiata.');
});
