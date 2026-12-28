// A Jellyfin server and a Mastodon account, both played by small servers here.
const { test, expect } = require('./lib.js');
const AxeBuilder = require('@axe-core/playwright').default;
const http = require('node:http');
test.describe.configure({ mode: 'serial' });
const id = n => String(n).padStart(32, '0');
let films, told, posts = [], film, book;
const serve = f => new Promise(ok => { const s = http.createServer((q, r) => { let b = ''; q.on('data', x => { b += x; }); q.on('end', () => { const a = f(q, b); r.writeHead(a ? 200 : 404); r.end(JSON.stringify(a ?? null)); }); }); s.listen(0, '127.0.0.1', () => ok(s)); });
const at = s => `http://127.0.0.1:${s.address().port}`;

test.beforeAll(async ({ lib }) => {
  films = await serve(q => q.url.startsWith('/System') ? { Id: id(9), ServerName: 'Salotto' } : q.url.startsWith('/Items') ? { Items: [{ Id: id(1), Type: 'Movie', Name: 'Solaris', ProductionYear: 1972 }, { Id: id(2), Type: 'Series', Name: 'Emma <i>', ProductionYear: 2009 }] } : null);
  told = await serve((q, b) => q.url.endsWith('verify_credentials') ? { username: 'lia' } : q.method === 'POST' ? (posts.push(JSON.parse(b)), { url: 'https://altro.example.org/1' }) : null);
  film = (await lib.api('POST', '/books', { titolo: 'Solaris', tipo_media: 'dvd', anno_pubblicazione: 1972 })).id;
  await lib.api('POST', '/books', { titolo: 'Emma <i>', tipo_media: 'dvd' });
  book = (await lib.api('POST', '/books', { titolo: 'Dune', autori: [{ nome: 'Frank Herbert' }] })).id;
});
test.afterAll(() => { films.close(); told.close(); });

test('films are matched with the server, confirmed, and opened there', async ({ app }) => {
  await app.open('/impostazioni?s=strumenti');
  await app.getByRole('link', { name: 'Apri i servizi collegati' }).click();
  const box = app.locator('#jellyfin');
  await box.getByLabel('Indirizzo del server').fill(at(films));
  await box.getByRole('button', { name: 'Collega' }).click();
  await expect(box.locator('.err')).toContainText('Chiave non valida');
  await box.getByLabel('Chiave API').fill('abc123');
  await box.getByRole('button', { name: 'Collega' }).click();
  await box.getByRole('link', { name: 'Confronta con il server' }).click();
  const rows = app.locator('#coppie li');
  await expect(rows).toHaveCount(2);
  // the one with only the title in common is not chosen beforehand
  await expect(rows.nth(0).getByRole('checkbox')).not.toBeChecked();
  await expect(rows.nth(1).getByRole('checkbox')).toBeChecked();
  expect((await new AxeBuilder({ page: app }).analyze()).violations.map(v => v.id)).toEqual([]);
  await app.getByRole('button', { name: 'Collega i selezionati' }).click();
  await expect(app.getByText('Già collegati: 1. Da confermare: 1.')).toBeVisible();
  await app.open(`/libro/${film}`);
  await expect(app.locator('#altrove').getByRole('link', { name: 'Jellyfin' })).toHaveAttribute('href', `${at(films)}/web/#/details?id=${id(1)}&serverId=${id(9)}`);
});

test('a finished book is proposed, and published only with the button', async ({ app }) => {
  await app.open('/collegati');
  const box = app.locator('#mastodon');
  await box.getByLabel('Indirizzo del server').fill(at(told));
  await box.getByLabel('Token di accesso').fill('segreto');
  await box.getByRole('button', { name: 'Collega' }).click();
  await expect(box).toContainText('@lia@127.0.0.1');
  // nothing is proposed until it is asked for
  await app.open(`/libro/${book}`);
  await app.getByRole('combobox', { name: 'Stato', exact: true }).selectOption('in_lettura');
  await expect(app.getByRole('button', { name: 'Pubblica su Mastodon' })).toBeVisible();
  await expect(app.getByRole('dialog')).toHaveCount(0);
  await app.open('/collegati');
  await box.getByLabel('Proponi il testo quando un libro viene iniziato o finito').check();
  await expect(app.getByText('Salvato.')).toBeVisible();
  await app.open(`/libro/${book}`);
  await app.getByRole('combobox', { name: 'Stato', exact: true }).selectOption('letto');
  const d = app.getByRole('dialog');
  await expect(d.getByLabel('Testo')).toHaveValue('Lettura finita: «Dune» di Frank Herbert.');
  await d.getByRole('button', { name: 'Annulla' }).click();
  expect(posts).toEqual([]);
  await app.getByRole('button', { name: 'Pubblica su Mastodon' }).click();
  expect((await new AxeBuilder({ page: app }).analyze()).violations.map(v => v.id)).toEqual([]);
  await d.getByLabel('Testo').fill('Finito!');
  await d.getByLabel('Chi lo legge').selectOption('private');
  await d.getByRole('button', { name: 'Pubblica' }).click();
  await expect(app.getByText('Pubblicato.')).toBeVisible();
  expect(posts).toEqual([{ status: 'Finito!', visibility: 'private' }]);
  await app.open('/collegati');
  await box.getByRole('button', { name: 'Scollega' }).click();
  await app.getByRole('dialog').getByRole('button', { name: 'Scollega' }).click();
  await expect(box.getByLabel('Token di accesso')).toBeVisible();
});
