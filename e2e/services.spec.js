// The other sites: votes and pages of a film, what a record is worth, the collection of Discogs, who is asked.
// TMDB, OMDb and Discogs answer only to a key: the answers here are made up, in the form their documentation gives.
const { test, expect } = require('./lib.js');
test.describe.configure({ mode: 'serial' });
let film;
const opened = app => app.addInitScript(() => { window.usciti = []; window.open = u => { window.usciti.push(u); return null; }; });

test('without keys the page of a film says how to have the votes, and nothing is asked', async ({ app, lib }) => {
  film = (await lib.api('POST', '/books', { titolo: 'la dolce vita', tipo_media: 'dvd', autori: [{ nome: 'Federico Fellini' }] })).id;
  await app.open(`/libro/${film}`);
  await expect(app.locator('#critica')).toContainText('Con una chiave gratuita di OMDb');
  await expect(app.locator('#voti, #altrove, #mercato')).toHaveCount(0);
  await app.open('/aggiungi?tipo=dvd');
  await expect(app.getByRole('link', { name: 'Aggiungi la chiave' })).toHaveAttribute('href', '#/impostazioni?s=servizi');
});
test('the keys are set one by one in the settings', async ({ app }) => {
  await app.open('/impostazioni?s=servizi');
  for (const [id, name, field] of [['bgg', 'BoardGameGeek', 'Token di BoardGameGeek'], ['tmdb', 'TMDB', 'Chiave di TMDB'], ['omdb', 'OMDb', 'Chiave di OMDb']]) {
    const card = app.locator('.servizio', { has: app.getByRole('heading', { name }) });
    for (const [stato, word] of [['rifiutato', 'Chiave rifiutata'], ['finito', 'Finito per oggi'], ['ok', 'Collegato']]) {
      await app.route(`**/api/settings/${id}`, r => r.fulfill({ json: { stato } }));
      await card.getByLabel(field).fill('prova');
      await card.getByRole('button', { name: 'Salva e prova' }).click();
      await expect(card.locator('.stato')).toHaveText(word);
      await expect(card.locator('.azioni .accanto')).toHaveText('Salvato');
      await app.unroute(`**/api/settings/${id}`);
    }
  }
  await app.locator('[data-sezione=crediti]').click();
  await expect(app.locator('#crediti img[alt=TMDB]')).toBeVisible();
  await expect(app.locator('#crediti')).toContainText('non è approvato né certificato da TMDB');
});
test('the votes are read, and shown in both areas with the page of each', async ({ app }) => {
  await opened(app);
  await app.open(`/libro/${film}`);
  await app.getByRole('button', { name: 'Leggi i voti' }).click();
  await expect(app.locator('.critica li')).toHaveText(['8,0IMDb', '95%Rotten Tomatoes', '93Metacritic']);
  await expect(app.getByRole('button', { name: 'Aggiorna i voti' })).toBeVisible();
  await app.open(`/scheda/${film}`);
  await expect(app.locator('.critica b')).toHaveText(['8,0', '95%', '93']);
  await expect(app.locator('main')).toContainText('Letti da OMDb il');
  await expect(app.locator('main').locator('input, select, textarea, form, a[href^="#/libro/"]')).toHaveCount(0);
  // the site opens outside: this page stays where it is
  await app.locator('.critica a').first().click();
  await app.locator('aside').getByRole('link', { name: 'Letterboxd' }).click();
  expect(await app.evaluate(() => window.usciti)).toEqual(['https://www.imdb.com/title/tt0053779/', 'https://letterboxd.com/film/la-dolce-vita/']);
  await expect(app).toHaveURL(new RegExp(`#/scheda/${film}$`));
});
test('films go in the order of their vote, only where there are films', async ({ app, lib }) => {
  await lib.api('POST', '/books', { titolo: 'Senza voto', tipo_media: 'dvd' });
  await lib.api('POST', '/books', { titolo: 'Un libro' });
  await app.open('/catalogo');
  await expect(app.locator('[name=sort] option[value=imdb]')).toHaveCount(0);
  await app.open('/catalogo?media=dvd');
  await app.locator('[name=sort]').selectOption('imdb');
  await expect(app).toHaveURL(/sort=imdb/);
  await expect(app.locator('.volume b')).toHaveText(['la dolce vita', 'Senza voto']);
});
test('the number of a page is corrected by pasting its address', async ({ app }) => {
  await app.open(`/libro/${film}/modifica`);
  await expect(app.getByLabel('IMDb')).toHaveValue('tt0053779');
  await expect(app.getByLabel('Discogs', { exact: true })).toBeHidden();
  await expect(app.getByLabel('Discogs, tutte le edizioni', { exact: true })).toBeHidden();
  await app.getByLabel('Letterboxd').fill('https://example.org/altro');
  await app.getByRole('button', { name: 'Salva', exact: true }).click();
  await expect(app.getByLabel('Letterboxd')).toHaveAttribute('aria-invalid', 'true');
  await app.getByLabel('Letterboxd').fill('');
  await app.getByLabel('Rotten Tomatoes').fill('https://www.rottentomatoes.com/m/1000001_prova');
  await app.getByRole('button', { name: 'Salva', exact: true }).click();
  await expect(app.locator('#altrove a')).toHaveCount(5);
  await expect(app.locator('#altrove').getByRole('link', { name: 'Rotten Tomatoes' })).toHaveAttribute('href', 'https://www.rottentomatoes.com/m/1000001_prova');
  await expect(app.locator('.critica li')).toHaveCount(3);
});
test('with its key a film comes from TMDB, with the votes at once', async ({ app, lib }) => {
  for (const b of (await lib.api('GET', '/books?media=dvd')).items) await lib.api('DELETE', `/books/${b.id}`);
  await app.open('/aggiungi?tipo=dvd');
  await app.locator('main [name=q]').fill('la dolce vita');
  await app.locator('main [name=q]').press('Enter');
  await app.locator('#ris').getByRole('button').first().click();
  await expect(app.locator('.trovato')).toContainText('Marcello Mastroianni, Anita Ekberg');
  await expect(app.locator('.trovato')).toContainText('TMDB');
  await app.waitForTimeout(600);
  await app.getByRole('button', { name: 'Aggiungi alla biblioteca' }).click();
  await app.toast('Aggiunto: La dolce vita');
  const b = (await lib.api('GET', '/books?media=dvd')).items[0];
  await app.open(`/scheda/${b.id}`);
  await expect(app.locator('.critica b')).toHaveText(['8,0', '95%', '93']);
  await expect(app.locator('.racconto')).toContainText('sette notti e sette albe. (TMDB)');
});
test('the collection of Discogs comes in, page after page, with copies and wants', async ({ app, lib }) => {
  await app.open('/scambio');
  await expect(app.locator('#discogs')).toContainText('Serve il token di Discogs.');
  await lib.api('PUT', '/settings', { discogs_token: 'prova' });
  await app.open('/scambio');
  const box = app.locator('#discogs');
  await box.getByRole('button', { name: 'Leggi il mio account' }).click();
  await expect(box).toContainText('La collezione: 3');
  await box.getByLabel('Poi cerca copertine e tracce').uncheck();
  await box.getByRole('button', { name: 'Importa' }).click();
  await expect(box).toContainText('Importazione finita. Nuovi: 3, completati: 0, già a posto: 0.');
  const all = (await lib.api('GET', '/books?media=disco&sort=titolo')).items.map(b => [b.titolo, b.copie_totali, b.is_desiderata]);
  expect(all.sort()).toEqual([['Disco Due', 1, 0], ['Disco Tre', 0, 1], ['Disco Uno', 2, 0]]);
});
test('an import cut short says so and goes on from there', async ({ app }) => {
  await app.open('/scambio');
  const box = app.locator('#discogs');
  await box.getByRole('button', { name: 'Leggi il mio account' }).click();
  await box.getByLabel('Poi cerca copertine e tracce').uncheck();
  await app.route('**/api/import/discogs?*pagina=2*', r => r.fulfill({ status: 502, json: { error: 'Discogs non risponde.' } }));
  await box.getByRole('button', { name: 'Importa' }).click();
  await expect(box.locator('.avviso')).toHaveClass(/male/);
  await app.unroute('**/api/import/discogs?*pagina=2*');
  await box.getByRole('button', { name: 'Riprendi' }).click();
  await expect(box).toContainText('Importazione finita. Nuovi: 0');
});
test('what a record is worth is read when asked, and a price becomes its value', async ({ app, lib }) => {
  const id = (await lib.api('GET', '/books?q=Disco%20Uno')).items[0].id;
  await app.open(`/libro/${id}`);
  await expect(app.locator('#mercato dl')).toHaveCount(0);
  await app.getByRole('button', { name: 'Guarda quanto vale' }).click();
  await expect(app.locator('#mercato dl')).toContainText('4,25 su 5, da 18 persone');
  await expect(app.locator('#mercato dl')).toContainText('4, da 12,50');
  await expect(app.locator('#mercato')).toContainText('Dati forniti da Discogs');
  await app.getByRole('button', { name: /Segna 14,00.* come valore/ }).click();
  await app.toast('Salvato.');
  expect((await lib.api('GET', `/books/${id}`)).value).toBe(14);
});
test('a service is turned off in the settings, and stays off', async ({ app, lib }) => {
  await app.open('/impostazioni?s=fonti');
  await app.getByRole('group', { name: 'Film' }).getByLabel('OMDb').uncheck();
  await app.getByRole('group', { name: 'Dischi' }).getByLabel('Deezer').uncheck();
  // each switch is kept as it is moved, and says so beside itself
  for (const id of ['omdb', 'deezer']) await expect(app.locator(`label:has([data-servizio=${id}]) .accanto`)).toHaveText('Salvato');
  expect((await lib.api('GET', '/settings')).servizi_spenti).toBe('deezer,omdb');
  await app.open('/impostazioni?s=fonti');
  await expect(app.getByLabel('Deezer')).not.toBeChecked();
  await expect(app.getByLabel('MusicBrainz')).toBeChecked();
  const b = (await lib.api('GET', '/books?media=dvd')).items[0];
  await app.open(`/libro/${b.id}`);
  await expect(app.locator('#voti')).toHaveCount(0);
  await expect(app.locator('.critica li')).toHaveCount(3);
});
test('the new pages stand on a narrow window', async ({ app, lib }) => {
  await app.setViewportSize({ width: 390, height: 800 });
  const f = (await lib.api('GET', '/books?media=dvd')).items[0].id, d = (await lib.api('GET', '/books?media=disco')).items[0].id;
  for (const p of [`/scheda/${f}`, `/libro/${f}`, `/libro/${f}/modifica`, `/scheda/${d}`, `/libro/${d}`, '/scambio', '/impostazioni']) {
    await app.open(p);
    expect(await app.evaluate(() => document.documentElement.scrollWidth), p).toBeLessThanOrEqual(390);
  }
});
test('going to something far down a page moves the page, never the menu', async ({ app, lib }) => {
  await lib.api('PUT', '/settings', { servizi_spenti: '' });
  const d = (await lib.api('GET', '/books?q=Disco%20Uno')).items[0].id;
  for (const [p, s] of [['/scambio', '#dove'], [`/libro/${d}`, '#mercato']]) {
    await app.setViewportSize({ width: 1280, height: 600 });
    await app.open(p);
    await app.locator(s).evaluate(x => x.scrollIntoView({ block: 'center' }));
    expect(await app.evaluate(() => [document.documentElement.scrollTop, document.body.scrollTop, Math.round(document.querySelector('#side').getBoundingClientRect().top)]), p).toEqual([0, 0, 0]);
  }
});

test('service status follows its switch and edited credentials, with no unsolicited probe', async ({ app, lib }) => {
  await lib.api('PUT', '/settings', { servizi_spenti: 'omdb', omdb_key: 'vecchia' });
  let probes = 0;
  await app.route('**/api/settings/omdb', r => { probes++; return r.fulfill({ json: { stato: 'ok' } }); });
  await app.open('/impostazioni?s=servizi');
  const key = app.locator('[name=omdb_key]'), card = app.locator('.servizio', { has: key });
  await expect(key).toHaveAttribute('type', 'password');
  await expect(card.locator('.stato')).toHaveText('Disattivato');
  // the key of a service that is off can still be kept: there is no other button to do it
  await expect(card.locator('[data-prova]')).toBeEnabled();
  await app.locator('[data-sezione=fonti]').click();
  await app.locator('[data-servizio=omdb]').check();
  await expect(app.locator('label:has([data-servizio=omdb]) .accanto')).toHaveText('Salvato');
  await expect(card.locator('.stato')).toHaveText('Configurato');
  expect(probes).toBe(0);
  await card.locator('[data-prova]').click();
  await expect(card.locator('.stato')).toHaveText('Collegato');
  expect(probes).toBe(1);
  await key.fill('nuova');
  await expect(card.locator('.stato')).toHaveText('Da salvare');
  await app.locator('[data-sezione=rete]').click();
  await expect(app.locator('#rete h2')).toBeInViewport();
  await expect(key).toHaveValue('nuova');
});

test('every catalogue has a working switch, and a saved key stays private in the form', async ({ app, lib }) => {
  const services = (await lib.api('GET', '/services')).items;
  await app.open('/impostazioni?s=servizi');
  const switches = app.locator('[data-servizio]');
  expect((await switches.evaluateAll(list => list.map(s => s.dataset.servizio))).sort()).toEqual(services.map(s => s.id).sort());
  for (const card of await app.locator('.servizio').all()) {
    const key = card.locator('input[type=password]');
    await expect(key).toHaveCount(1);
    await card.locator('.rivela').click();
    await expect(card.locator('input[type=text]')).toHaveCount(1);
    await card.locator('.rivela').click();
    await expect(key).toHaveCount(1);
  }
  const cards = await app.locator('.servizio').count();
  for (const checked of [false, true]) {
    await app.locator('[data-sezione=fonti]').click();
    for (const checkbox of await switches.all()) await checkbox.setChecked(checked);
    // they are kept one after the other, in the order they were moved
    await expect.poll(async () => (await lib.api('GET', '/services')).items.every(s => s.attivo === checked)).toBe(true);
    await expect(app.locator('.servizio .stato', { hasText: 'Disattivato' })).toHaveCount(checked ? 0 : cards);
    await app.open('/impostazioni?s=servizi');
    await expect(app.locator('[data-servizio]:checked')).toHaveCount(checked ? services.length : 0);
    await expect(app.locator('.servizio .stato', { hasText: 'Disattivato' })).toHaveCount(checked ? 0 : cards);
  }
});

test('settings search reaches a provider, errors keep the draft, and only modified settings are sent', async ({ app, lib }) => {
  await app.open('/impostazioni');
  const search = app.getByLabel('Cerca nelle impostazioni');
  await search.fill('Europeana');
  await search.press('Enter');
  await expect(app.locator('[name=europeana_key]')).toBeInViewport();
  await search.fill('');
  await app.locator('[data-sezione=generali]').click();
  const days = app.locator('[name=giorni_prestito]');
  await days.fill('1000');
  await app.locator('[name=nome]').fill('La libreria');
  await app.locator('#generali button.p').click();
  await expect(days).toHaveAttribute('aria-invalid', 'true');
  await expect(days).toBeFocused();
  await days.fill('45');
  const sent = app.waitForRequest(r => r.method() === 'PUT' && r.url().endsWith('/api/settings'));
  await app.locator('#generali button.p').click();
  expect((await sent).postDataJSON()).toEqual({ nome: 'La libreria', giorni_prestito: '45' });
  await expect(app.locator('#generali .azioni .accanto')).toHaveText('Salvato');
  expect(await lib.api('GET', '/settings')).toMatchObject({ nome: 'La libreria', giorni_prestito: '45' });
});

test('about shows the installed version and opens the project links only on request', async ({ app, lib }) => {
  await opened(app);
  await app.open('/impostazioni');
  await app.locator('[data-sezione=info]').click();
  await expect(app.locator('#info h2')).toBeInViewport();
  await expect(app.locator('#info')).toContainText((await lib.api('GET', '/settings')).versione);
  expect(await app.evaluate(() => window.usciti)).toEqual([]);
  const base = 'https://github.com/fabiodalez-dev', repo = base + '/pinakes-desktop';
  for (const id of ['autore-app', 'licenza', 'progetto', 'segnala', 'web']) await app.locator('#' + id).click();
  expect(await app.evaluate(() => window.usciti)).toEqual([base, repo + '/blob/main/LICENSE', repo, repo + '/issues/new', base + '/Pinakes']);
  await app.setViewportSize({ width: 390, height: 800 });
  await app.locator('.indice select').selectOption('crediti');
  await expect(app.locator('#crediti h2')).toBeInViewport();
});

test('personal LibraryThing token, explicit searches and removal', async ({ app, lib }) => {
  const { id } = await lib.api('POST', '/books', { titolo: 'Dune', isbn13: '9780441172719' });
  await app.open('/scheda/' + id);
  await expect(app.locator('[data-lt]')).toHaveCount(0);
  await app.route('**/api/settings/librarything', route => route.fulfill({ json: { stato: 'ok' } }));
  await app.open('/impostazioni?s=servizi');
  const input = app.locator('[name=librarything_key]');
  await input.fill('personal-token');
  await app.locator('[data-prova=librarything]').click();
  await expect(app.locator('[data-fonte=librarything] .stato')).toHaveText('Collegato');
  await expect(input).toHaveValue('••••••••');
  // kept, it is covered: it is neither shown again nor asked about before leaving
  await expect(app.locator('[data-fonte=librarything] .rivela')).toBeHidden();
  await expect(app.locator('#servizi > h2 button')).not.toContainText('Da salvare');
  expect(JSON.stringify(await lib.api('GET', '/settings'))).not.toContain('personal-token');
  const sent = [];
  await app.route('**/api/librarything/*', async route => {
    sent.push(route.request().postDataJSON().q);
    await route.fulfill({ json: { stato: 'ok', opera: '12', items: [{ codice: '9780306406157' }] } });
  });
  await app.open('/scheda/' + id);
  expect(sent).toEqual([]);
  await app.route('**/api/covers/remote?*', route => route.fulfill({ path: require('./lib.js').sheet('notizie.example_porto.png'), contentType: 'image/png' }));
  await app.locator('[data-lt=editions]').click();
  await app.locator('[data-lt-cover]').click();
  await expect(app.locator('.lt-anteprima img')).toBeVisible();
  await expect(app.locator('.lt-anteprima button')).toHaveText('Salva questa copertina');
  await expect(app.locator('.lt-riga')).toContainText('9780306406157');
  await app.locator('.lt-riga a[href^="#/aggiungi"]').click();
  await expect(app.locator('main input[name=q]')).toHaveValue('9780306406157');
  await app.open('/libro/' + id);
  await app.locator('[data-lt=recommend]').click();
  await expect(app.locator('.lt-riga')).toBeVisible();
  await app.open('/catalogo/scopri');
  await app.locator('.lt-comandi input[type=search]').fill('astronaut stranded on mars');
  await app.locator('[data-lt=talpa]').click();
  await expect(app.locator('.lt-riga')).toBeVisible();
  await app.locator('.lt-multi summary').click();
  await app.locator('.lt-multi input').fill('0300178727, 024543391937');
  await app.locator('.lt-multi button').click();
  await expect(app.locator('.lt-riga')).toBeVisible();
  expect(sent).toEqual(['9780441172719', '9780441172719', 'astronaut stranded on mars', '0300178727, 024543391937']);
  await app.open('/impostazioni?s=servizi');
  await expect(input).toHaveValue('••••••••');
  await input.fill('');
  await app.locator('[data-prova=librarything]').click();
  await expect(app.locator('[data-fonte=librarything] .azioni .accanto')).toHaveText('Salvato');
  expect((await lib.api('GET', '/settings')).librarything_key).toBeFalsy();
});

// ---- settings: one way of saving, the question before leaving, a page that stays short ----
const bar = (app, id) => app.locator(`#${id} > h2 button`);
/** The word beside a control: in its label, or after the button of the written fields. */
const beside = (app, name) => app.locator(`label.check:has([name="${name}"]) .accanto, .f:has([name="${name}"]) .accanto`);
const refuse = async (app, path, method = 'PUT') => { let once = true; await app.route('**/api' + path, r => once && r.request().method() === method ? (once = false, r.fulfill({ status: 422, json: { error: 'Valore non valido.' } })) : r.fallback()); };

test('what is written in the settings and not saved is not lost without asking', async ({ app, lib }) => {
  const keys = ['tmdb_key', 'omdb_key', 'comicvine_key'];
  await lib.api('PUT', '/settings', Object.fromEntries(keys.map(k => [k, ''])));
  await app.open('/libri');
  await app.locator('#side a[href="#/impostazioni"]').click();
  await app.locator('[data-sezione=servizi]').click();
  for (const k of keys) await app.locator(`[name=${k}]`).fill('incollata-' + k);
  const ask = app.getByRole('dialog'), stay = async how => {
    await expect(ask.getByRole('heading', { name: 'Uscire senza salvare?' }), how).toBeVisible();
    await ask.getByRole('button', { name: 'Annulla' }).click();
    await expect(ask).toHaveCount(0);
    await expect(app.locator('main h1')).toHaveText('Impostazioni');
    for (const k of keys) await expect(app.locator(`[name=${k}]`), how).toHaveValue('incollata-' + k);
  };
  await app.goBack(); await stay('the way back');
  await app.locator('#side a[href="#/libri"]').click(); await stay('the menu');
  await app.locator('#aree a[data-area=consulta]').click(); await stay('the other area');
  // each one says that it waits, and so do the bar of its section and the index
  for (const k of keys) await expect(beside(app, k)).toHaveText('Da salvare');
  await expect(bar(app, 'servizi')).toContainText('Da salvare');
  await expect(app.locator('[data-sezione=servizi]')).toContainText('Da salvare');
  await expect(bar(app, 'generali')).not.toContainText('Da salvare');
  // a link of the page itself asks too; leaving throws the three keys away
  await app.locator('[data-sezione=strumenti]').click();
  await app.getByRole('link', { name: 'Apri il cestino' }).click();
  await ask.getByRole('button', { name: 'Esci' }).click();
  await expect(app.locator('main h1')).toHaveText('Cestino');
  const s = await lib.api('GET', '/settings');
  for (const k of keys) expect(s[k] ?? '', k).toBe('');
  // saved with its button, a key is asked about no more
  await app.open('/impostazioni?s=servizi');
  await app.route('**/api/settings/omdb', r => r.fulfill({ json: { stato: 'ok' } }));
  await app.locator('[name=omdb_key]').fill('tenuta');
  await app.locator('[name=omdb_key]').press('Enter');
  await expect(app.locator('[data-fonte=omdb] .stato')).toHaveText('Collegato');
  await expect(app.locator('[data-fonte=omdb] .azioni .accanto')).toHaveText('Salvato');
  await expect(beside(app, 'omdb_key')).toHaveCount(0);
  await app.locator('#side a[href="#/libri"]').click();
  await expect(app.locator('main h1')).not.toHaveText('Impostazioni');
  await expect(ask).toHaveCount(0);
  expect((await lib.api('GET', '/settings')).omdb_key).toBe('tenuta');
  await lib.api('PUT', '/settings', { omdb_key: '' });
});

test('a choice is saved as it changes; one the library refuses goes back and says why', async ({ app, lib }) => {
  await lib.api('PUT', '/settings', { tema: 'chiaro', servizi_spenti: '', indici_automatici: '1' });
  await app.open('/impostazioni');
  // nothing on the page saves everything together
  await expect(app.locator('.salva-preferenze')).toHaveCount(0);
  const theme = app.locator('[name=tema]');
  await refuse(app, '/settings');
  await theme.selectOption('scuro');
  await expect(beside(app, 'tema')).toHaveText('Non salvato: Valore non valido.');
  await expect(theme).toHaveValue('chiaro');
  await expect(app.locator('html')).toHaveAttribute('data-tema', 'chiaro');
  expect((await lib.api('GET', '/settings')).tema).toBe('chiaro');
  // chosen again, it is kept, and the keyboard is still on it
  await theme.focus();
  await theme.selectOption('scuro');
  await expect(beside(app, 'tema')).toHaveText('Salvato');
  await expect(theme).toBeFocused();
  await expect(app.locator('html')).toHaveAttribute('data-tema', 'scuro');
  expect((await lib.api('GET', '/settings')).tema).toBe('scuro');
  await lib.api('PUT', '/settings', { tema: '' });
  // a switch of a service, and one of the things done by themselves
  await app.locator('[data-sezione=fonti]').click();
  const deezer = app.locator('[data-servizio=deezer]'), said = app.locator('label:has([data-servizio=deezer]) .accanto');
  // from the keyboard, as Safari does not move it to a box that is clicked
  await deezer.focus();
  await app.keyboard.press('Space');
  await expect(said).toHaveText('Salvato');
  await expect(deezer).toBeFocused();
  expect((await lib.api('GET', '/settings')).servizi_spenti).toBe('deezer');
  await refuse(app, '/settings');
  await deezer.click();
  await expect(said).toHaveText('Non salvato: Valore non valido.');
  await expect(deezer).not.toBeChecked();
  expect((await lib.api('GET', '/settings')).servizi_spenti).toBe('deezer');
  await deezer.click();
  await expect(said).toHaveText('Salvato');
  expect((await lib.api('GET', '/settings')).servizi_spenti).toBe('');
  await app.locator('[name=indici_automatici]').click();
  await expect(beside(app, 'indici_automatici')).toHaveText('Salvato');
  expect((await lib.api('GET', '/settings')).indici_automatici).toBe('0');
  await lib.api('PUT', '/settings', { indici_automatici: '1' });
});

test('written fields are saved by their button, and a refusal leaves them waiting', async ({ app, lib }) => {
  await lib.api('PUT', '/settings', { nome: 'Prima', giorni_prestito: '30' });
  await app.open('/impostazioni');
  const name = app.locator('[name=nome]'), days = app.locator('[name=giorni_prestito]'), save = app.locator('#generali').getByRole('button', { name: 'Salva', exact: true }), said = app.locator('#generali .azioni .accanto');
  await name.fill('Dopo');
  await expect(beside(app, 'nome')).toHaveText('Da salvare');
  await expect(beside(app, 'giorni_prestito')).toHaveCount(0);
  expect((await lib.api('GET', '/settings')).nome).toBe('Prima');
  // the library is not there: nothing looks saved
  let down = true;
  await app.route('**/api/settings', r => down && r.request().method() === 'PUT' ? r.fulfill({ status: 500, json: { error: 'Operazione non riuscita.' } }) : r.fallback());
  await save.click();
  await expect(said).toHaveText('Non salvato: Operazione non riuscita.');
  await expect(beside(app, 'nome')).toHaveText('Da salvare');
  await expect(name).toHaveValue('Dopo');
  down = false;
  // a value it refuses is told beside its field, and the other one is not kept either
  await days.fill('1000');
  await save.click();
  await expect(days).toHaveAttribute('aria-invalid', 'true');
  await expect(app.locator('#generali .err')).toBeVisible();
  await expect(beside(app, 'nome')).toHaveText('Da salvare');
  expect((await lib.api('GET', '/settings')).nome).toBe('Prima');
  await days.fill('45');
  const sent = app.waitForRequest(r => r.method() === 'PUT' && r.url().endsWith('/api/settings'));
  await days.press('Enter');
  expect((await sent).postDataJSON()).toEqual({ nome: 'Dopo', giorni_prestito: '45' });
  await expect(said).toHaveText('Salvato');
  await expect(beside(app, 'nome')).toHaveCount(0);
  await expect(app.locator('#generali .err')).toHaveCount(0);
  expect(await lib.api('GET', '/settings')).toMatchObject({ nome: 'Dopo', giorni_prestito: '45' });
  await lib.api('PUT', '/settings', { nome: '', giorni_prestito: '30' });
});

test('a word beside a control does not move the controls of its row', async ({ app, lib }) => {
  await lib.api('PUT', '/settings', { copertine: '' });
  await app.open('/impostazioni');
  const tops = names => Promise.all(names.map(async n => Math.round((await app.locator(`[name=${n}]`).boundingBox()).y)));
  const general = ['lingua', 'nome', 'giorni_prestito'], look = ['tema', 'testo', 'copertine'], before = await tops([...general, ...look]);
  expect(new Set(before.slice(0, 3)).size).toBe(1);
  expect(new Set(before.slice(3)).size).toBe(1);
  await app.locator('[name=nome]').fill('Da scrivere');
  await app.locator('[name=giorni_prestito]').fill('12');
  await expect(beside(app, 'giorni_prestito')).toHaveText('Da salvare');
  expect(await tops(general)).toEqual(before.slice(0, 3));
  // the longest name of its row, with the word of a kept choice and then with the reason of a refused one
  const covers = app.locator('[name=copertine]');
  await covers.selectOption({ index: 1 });
  await expect(beside(app, 'copertine')).toHaveText('Salvato');
  expect(await tops(look)).toEqual(before.slice(3));
  await refuse(app, '/settings');
  await covers.selectOption({ index: 0 });
  await expect(beside(app, 'copertine')).toHaveText('Non salvato: Valore non valido.');
  expect(new Set(await tops(look)).size).toBe(1);
  await lib.api('PUT', '/settings', { copertine: '' });
});

test('the page is short: sections open and close, the index follows, the address keeps the place', async ({ app }) => {
  await app.open('/impostazioni');
  const screens = () => app.evaluate(() => { const m = document.querySelector('main'); return m.scrollHeight / m.clientHeight; });
  const opened = app.locator('.sezione > h2 button[aria-expanded=true]');
  expect(await screens()).toBeLessThan(2.5);
  // what is rarely used waits closed, and says so to who does not see it
  await expect(bar(app, 'generali')).toHaveAttribute('aria-expanded', 'true');
  for (const id of ['servizi', 'fonti', 'rete', 'programmi', 'strumenti', 'crediti']) await expect(bar(app, id)).toHaveAttribute('aria-expanded', 'false');
  await expect(app.locator('[name=tmdb_key]')).toBeHidden();
  // from the index with the keyboard: arrows move, Enter opens and goes there
  await app.locator('[data-sezione=generali]').focus();
  await app.keyboard.press('ArrowDown'); await app.keyboard.press('ArrowDown');
  await expect(app.locator('[data-sezione=servizi]')).toBeFocused();
  await app.keyboard.press('Enter');
  await expect(bar(app, 'servizi')).toHaveAttribute('aria-expanded', 'true');
  await expect(bar(app, 'servizi')).toBeFocused();
  await expect(app.locator('[name=tmdb_key]')).toBeVisible();
  await expect(app).toHaveURL(/#\/impostazioni\?s=servizi$/);
  await expect(app.locator('[data-sezione=servizi]')).toHaveAttribute('aria-current', 'location');
  expect(await app.locator('.indice').evaluate(i => Math.round(i.getBoundingClientRect().top - document.querySelector('main').getBoundingClientRect().top))).toBeGreaterThanOrEqual(0);
  await expect(app.locator('[data-sezione=generali]')).toBeInViewport();
  // its bar closes it again
  await app.keyboard.press('Enter');
  await expect(bar(app, 'servizi')).toHaveAttribute('aria-expanded', 'false');
  await expect(app).toHaveURL(/#\/impostazioni$/);
  // an address opens its section, and the way back finds it again
  await app.open('/impostazioni?s=strumenti');
  await expect(bar(app, 'strumenti')).toHaveAttribute('aria-expanded', 'true');
  await expect(app.locator('#strumenti > h2')).toBeInViewport();
  await app.getByRole('link', { name: 'Apri il cestino' }).click();
  await expect(app.locator('main h1')).toHaveText('Cestino');
  await app.goBack();
  await expect(app.getByRole('link', { name: 'Apri il cestino' })).toBeInViewport();
  // every heading follows the one before, also with everything open
  for (const id of await app.locator('.sezione').evaluateAll(l => l.map(x => x.id))) if (await bar(app, id).getAttribute('aria-expanded') === 'false') await bar(app, id).click();
  await expect(opened).toHaveCount(await app.locator('.sezione').count());
  const levels = await app.locator('main :is(h1,h2,h3,h4,h5)').evaluateAll(l => l.filter(x => x.getClientRects().length).map(x => +x.tagName[1]));
  expect(levels.filter((n, i) => i && n > levels[i - 1] + 1)).toEqual([]);
  // on a phone: a chooser at the top, everything closed, one section at a time
  await app.setViewportSize({ width: 390, height: 844 });
  await app.open('/impostazioni');
  await expect(opened).toHaveCount(0);
  // two more bars since the lock and the icon beside the clock
  expect(await screens()).toBeLessThan(1.8);
  const all = await app.evaluate(() => document.querySelector('main').scrollHeight);
  await app.locator('.indice select').selectOption('aspetto');
  await expect(bar(app, 'aspetto')).toHaveAttribute('aria-expanded', 'true');
  await expect(app.locator('#aspetto > h2')).toBeInViewport();
  await app.locator('.indice select').selectOption('fonti');
  await expect(opened).toHaveCount(1);
  await expect(bar(app, 'fonti')).toHaveAttribute('aria-expanded', 'true');
  await expect(app.locator('.indice select')).toBeInViewport();
  await bar(app, 'generali').click();
  await expect(opened).toHaveCount(1);
  const one = await app.evaluate(() => [document.querySelector('main').scrollHeight, document.querySelector('#generali').offsetHeight, document.documentElement.scrollWidth]);
  expect(one[0]).toBeLessThanOrEqual(all + one[1]);
  expect(one[2]).toBeLessThanOrEqual(390);
});
