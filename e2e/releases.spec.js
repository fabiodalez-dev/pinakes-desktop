// What is new from the authors and the series one follows: followed from their pages, shown on a page of its own that says which
// catalogues were asked and when, and never that it is all there is. The catalogues are the recorded ones.
const { test, expect } = require('./lib.js');
test.describe.configure({ mode: 'serial' });
const ids = {};
const undo = app => app.locator('#toasts').getByRole('button', { name: 'Annulla', exact: true });

test('nobody is followed at first: the page says how to, and the first page says nothing', async ({ app, lib }) => {
  const b = await lib.api('POST', '/books', { titolo: 'It', autori: [{ nome: 'Stephen King' }], lingua: 'Italiano' });
  ids.a = (await lib.api('GET', `/books/${b.id}`)).autori[0].id;
  await app.open('/novita');
  await expect(app.getByRole('heading', { name: 'Nessun autore e nessuna collana seguiti' })).toBeVisible();
  await expect(app.getByRole('button', { name: 'Controlla ora' })).toHaveCount(0);
  await app.open('/');
  await expect(app.locator('#novita-seguiti')).toHaveCount(0);
  expect(await lib.api('POST', '/releases/due')).toEqual({ controllati: 0, restano: 0, nuove: 0 });
});

test('an author is followed from the page of the author, and followed no more from there', async ({ app, lib }) => {
  await app.open(`/libri?autore=${ids.a}`);
  await app.getByRole('button', { name: 'Segui', exact: true }).click();
  await app.toast('Seguito: Stephen King');
  await expect(app.getByRole('button', { name: 'Non seguire più' })).toBeVisible();
  const f = (await lib.api('GET', `/releases/follow?autore=${ids.a}`)).id;
  await expect(app.locator('#novita-di')).toHaveAttribute('href', `#/novita?seguito=${f}`);
  // the catalogues are asked at once, behind the page
  await expect.poll(async () => (await lib.api('GET', '/releases')).seguiti[0].controllato_il).toBeTruthy();
  await app.getByRole('button', { name: 'Non seguire più' }).click();
  await app.toast('Non più seguito: Stephen King');
  await expect(app.getByRole('button', { name: 'Segui', exact: true })).toBeVisible();
  expect((await lib.api('GET', '/releases')).seguiti).toEqual([]);
  // taken back, the author is followed again from the same day
  await undo(app).click();
  await expect(app.getByRole('button', { name: 'Non seguire più' })).toBeVisible();
  const again = (await lib.api('GET', '/releases')).seguiti[0];
  expect(again.nome).toBe('Stephen King');
  await lib.api('DELETE', `/releases/follow/${again.id}`);
  // where one only looks there is nothing to follow
  await app.open(`/catalogo?autore=${ids.a}`);
  await expect(app.getByRole('button', { name: 'Segui', exact: true })).toHaveCount(0);
});

test('the page shows what the catalogues found, each date as precise as it was given, and which catalogues were asked', async ({ app, lib }) => {
  ids.f = (await lib.api('POST', '/releases/follow', { autore_id: ids.a, dal: '2025-03-01', lingue: 'Italiano, English' })).id;
  await app.open('/novita');
  await expect(app.getByRole('heading', { name: 'Nessuna novità da vedere' })).toBeVisible();
  await expect(app.locator('.vuoto')).toContainText('I cataloghi non sono ancora stati interrogati.');
  const row = app.locator('.seguiti li');
  await expect(row).toHaveCount(1);
  await expect(row).toContainText('Mai interrogati');
  await expect(row).toContainText('Italiano, English');
  await app.locator('#controlla').click();
  await expect(app.locator('#novita-esito')).toHaveText('Controllati: 1. Novità trovate: 19.');
  await expect(app.locator('.novita li')).toHaveCount(19);
  await expect(app.getByRole('link', { name: 'Nuove: 19' })).toHaveAttribute('aria-current', 'page');
  // a year stays a year; a day is said only when the catalogue wrote one
  await expect(app.locator('.novita li').filter({ hasText: 'Apt Pupil' }).locator('.quando')).toHaveText('2026');
  await expect(app.locator('.novita li').filter({ hasText: 'Hansel and Gretel' }).locator('.quando')).toHaveText('2 set 2025');
  await expect(app.locator('.novita li').filter({ hasText: 'Holly' }).first()).toContainText('Stephen King · Italiano');
  // which catalogues, when, and how it went with each
  await expect(row).toContainText('Interrogati il');
  await expect(row.locator('.fonte')).toHaveText(['Open Library', 'Google Books: non interrogato, serve una chiave propria']);
  await expect(app.locator('main')).toContainText('possono essere in ritardo o incompleti');
  // asked again, nothing is found twice
  await row.getByRole('button', { name: 'Controlla ora: Stephen King' }).click();
  await expect(app.locator('#novita-esito')).toHaveText('Controllati: 1. Novità trovate: 0.');
  await expect(app.locator('.novita li')).toHaveCount(19);
  // the first page says it, with the number the page shows, and so does the page of the author
  await app.open('/');
  await expect(app.locator('#novita-seguiti')).toHaveText('Novità di autori e collane seguiti: 19');
  await app.locator('#novita-seguiti a').click();
  await expect(app.locator('.novita li')).toHaveCount(19);
  await app.open(`/libri?autore=${ids.a}`);
  await expect(app.locator('#novita-di')).toHaveText('Novità 19');
  await app.locator('#novita-di').click();
  await expect(app).toHaveURL(new RegExp(`#/novita\\?seguito=${ids.f}$`));
  await expect(app.locator('.novita li')).toHaveCount(19);
  await expect(app.getByRole('link', { name: 'Tutte le novità' })).toBeVisible();
});

test('seen, ignored, wished for: each is taken back, and the numbers follow', async ({ app, lib }) => {
  await app.open('/novita');
  await app.getByRole('button', { name: 'Già visto: Apt Pupil' }).click();
  await app.toast('Già visto: Apt Pupil');
  await expect(app.locator('.novita li')).toHaveCount(18);
  await expect(app.getByRole('link', { name: 'Nuove: 18' })).toBeVisible();
  await app.getByRole('button', { name: 'Ignora: King Noir' }).click();
  await app.toast('Ignorato: King Noir');
  await expect(app.locator('.novita li')).toHaveCount(17);
  // what was seen stays among all of them; what was ignored is apart, and can be put back
  await app.getByRole('link', { name: 'Tutte: 18' }).click();
  await expect(app.locator('.novita li')).toHaveCount(18);
  await expect(app.locator('.novita li').filter({ hasText: 'Apt Pupil' }).locator('.stato')).toHaveText('Già visto');
  await app.getByRole('link', { name: 'Ignorate: 1' }).click();
  await expect(app.locator('.novita li')).toHaveText([/King Noir/]);
  await app.getByRole('button', { name: 'Rimetti tra le novità: King Noir' }).click();
  await app.toast('Rimesso tra le novità: King Noir');
  await expect(app.getByRole('heading', { name: 'Nessuna novità ignorata' })).toBeVisible();
  await undo(app).click();
  await expect(app.locator('.novita li')).toHaveCount(1);
  // a wish with what the catalogue knew; thrown away, the title is new again
  await app.getByRole('link', { name: 'Nuove: 17' }).click();
  await app.getByRole('button', { name: 'Aggiungi ai desideri: Holly' }).click();
  await app.toast('Aggiunto ai desideri: Holly');
  await expect(app.getByRole('link', { name: 'Nuove: 16' })).toBeVisible();
  const wish = (await lib.api('GET', '/books?desiderata=1')).items.find(b => b.titolo === 'Holly');
  expect([wish.isbn13, wish.anno_pubblicazione, wish.is_desiderata]).toEqual(['9788855442954', 2024, 1]);
  await app.getByRole('link', { name: 'Tutte: 18' }).click();
  await expect(app.getByRole('link', { name: 'Nei desideri: Holly' })).toHaveAttribute('href', `#/libro/${wish.id}`);
  await undo(app).click();
  await expect(app.getByRole('link', { name: 'Nuove: 17' })).toBeVisible();
  expect((await lib.api('GET', '/releases/count')).nuove).toBe(17);
  // what comes into the library is no longer new
  await lib.api('POST', '/books', { titolo: 'Never Flinch', autori: [{ nome: 'Stephen King' }], lingua: 'English' });
  await app.open('/novita');
  await expect(app.getByRole('link', { name: 'Nuove: 16' })).toBeVisible();
  await expect(app.locator('.novita li').filter({ hasText: 'Never Flinch' })).toHaveCount(0);
});

test('the languages are chosen, the weekly asking is turned off, and a catalogue that is off is said', async ({ app, lib }) => {
  await app.open('/novita');
  await app.getByRole('button', { name: 'Cambia le lingue: Stephen King' }).click();
  const d = app.locator('dialog');
  await expect(d.getByLabel('Lingue', { exact: true })).toHaveValue('Italiano, English');
  await d.getByLabel('Lingue', { exact: true }).fill('Italiano');
  await d.getByRole('button', { name: 'Salva' }).click();
  await expect(app.locator('.lingue-seguite')).toContainText('Italiano');
  await expect(app.locator('.lingue-seguite')).not.toContainText('English');
  const auto = app.getByLabel('Interroga i cataloghi una volta alla settimana, senza che sia chiesto');
  await expect(auto).toBeChecked();
  await auto.uncheck();
  await app.toast('Salvato.');
  expect((await lib.api('GET', '/settings')).novita_automatiche).toBe('0');
  expect((await lib.api('POST', '/releases/due')).spento).toBe(true);
  await auto.check();
  await app.toast('Salvato.');
  await lib.api('PUT', '/settings', { servizi_spenti: 'openlibrary' });
  await app.locator('#controlla').click();
  await expect(app.locator('.seguiti li')).toContainText('Open Library: spento nelle impostazioni');
  await lib.api('PUT', '/settings', { servizi_spenti: '' });
});

test('a series is followed from its page; the palette knows the page and asks the catalogues from anywhere', async ({ app, lib }) => {
  const s = (await lib.api('POST', '/series', { nome: 'Una collana qualunque' })).id;
  await app.open(`/serie/${s}`);
  await app.getByRole('button', { name: 'Segui', exact: true }).click();
  await app.toast('Seguito: Una collana qualunque');
  await expect(app.getByRole('button', { name: 'Non seguire più' })).toBeVisible();
  await app.locator('#novita-di').click();
  await expect(app.locator('.seguiti li')).toHaveCount(1);
  await expect(app.locator('.seguiti li')).toContainText('Collana');
  const pal = app.locator('#tavolozza');
  await app.keyboard.press('ControlOrMeta+k');
  await pal.getByRole('combobox').fill('novità seguiti');
  await expect(pal.locator('#tv-lista')).toHaveAttribute('aria-busy', 'false');
  // the page is there by its name, and what is done from it without going there first
  await expect(pal.getByRole('group', { name: 'Pagine', exact: true }).getByRole('option', { name: 'Novità' })).toBeVisible();
  await pal.getByRole('group', { name: 'Azioni', exact: true }).getByRole('option', { name: 'Controlla le novità di autori e collane seguiti' }).click();
  await expect(app).toHaveURL(/#\/novita$/);
  await expect(app.locator('#novita-esito')).toContainText('Controllati: 2.');
  await expect(app.locator('.seguiti li')).toHaveCount(2);
  await app.locator('.seguiti li').filter({ hasText: 'Una collana qualunque' }).getByRole('button', { name: 'Non seguire più' }).click();
  await app.toast('Non più seguito: Una collana qualunque');
  await expect(app.locator('.seguiti li')).toHaveCount(1);
});
