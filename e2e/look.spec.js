// How the pages look, as chosen in the settings: light or dark, large or small, of which colour.
const { AxeBuilder } = require('@axe-core/playwright');
const zlib = require('node:zlib');
const { test, expect, contrast } = require('./lib.js');
test.use({ actionTimeout: 5000, colorScheme: 'light' });
test.describe.configure({ mode: 'serial' });

/** A picture of one colour. */
const png = (r, g, b) => {
  const part = (kind, data) => { const body = Buffer.concat([Buffer.from(kind), data]), n = Buffer.alloc(4), c = Buffer.alloc(4); n.writeUInt32BE(data.length); c.writeUInt32BE(zlib.crc32(body)); return Buffer.concat([n, body, c]); };
  const W = 40, H = 60, row = Buffer.concat([Buffer.from([0]), Buffer.concat(Array(W).fill(Buffer.from([r, g, b])))]), head = Buffer.alloc(13);
  head.writeUInt32BE(W, 0); head.writeUInt32BE(H, 4); head[8] = 8; head[9] = 2;
  return Buffer.concat([Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]), part('IHDR', head), part('IDAT', zlib.deflateSync(Buffer.concat(Array(H).fill(row)))), part('IEND', Buffer.alloc(0))]);
};
const ground = page => page.evaluate(() => getComputedStyle(document.body).backgroundColor);
const dark = c => contrast(c, 'rgb(255 255 255)') > 7;
const kept = (page, lib, k, v) => expect.poll(async () => (await lib.api('GET', '/settings'))[k]).toBe(v);

test('the theme follows the system, until one is chosen', async ({ app, lib }) => {
  await app.open('/impostazioni');
  expect(dark(await ground(app))).toBe(false);
  await app.emulateMedia({ colorScheme: 'dark' });
  await expect.poll(async () => dark(await ground(app))).toBe(true);
  await app.getByLabel('Tema').selectOption('Chiaro');
  await expect.poll(async () => dark(await ground(app))).toBe(false);
  await kept(app, lib, 'tema', 'chiaro');
  await app.emulateMedia({ colorScheme: 'light' });
  await app.getByLabel('Tema').selectOption('Scuro');
  await expect.poll(async () => dark(await ground(app))).toBe(true);
  await kept(app, lib, 'tema', 'scuro');
  await app.open('/libri');
  expect(dark(await ground(app))).toBe(true);
});

test('a dark window is dark before the program answers', async ({ app, lib }) => {
  await lib.api('PUT', '/settings', { tema: 'scuro' });
  await app.open('/');
  // the program never starts: what is seen is what is drawn while one waits
  await app.route('**/js/app.js', r => r.abort());
  await app.goto('about:blank');
  await app.goto(lib.url);
  expect(dark(await ground(app))).toBe(true);
  expect(dark(await app.evaluate(() => getComputedStyle(document.documentElement).backgroundColor))).toBe(true);
  await lib.api('PUT', '/settings', { tema: '' });
});

test('the colour of a cover goes with the theme, and every word on it is read', async ({ app, lib }) => {
  const ids = [];
  for (const [name, ...c] of [['Giallo', 250, 230, 0], ['Azzurro', 0, 190, 250], ['Rosso', 220, 20, 20], ['Verde', 20, 230, 60]]) {
    const b = await lib.api('POST', '/books', { titolo: name, autori: [{ nome: 'Ada Neri' }], rating: 3.5, preferito: 1, stato_lettura: 'letto', numero_pagine: 200 });
    expect((await fetch(`${lib.url}api/books/${b.id}/cover`, { method: 'POST', body: png(...c) })).ok).toBe(true);
    ids.push(b.id);
  }
  for (const colorScheme of ['light', 'dark']) {
    await app.emulateMedia({ colorScheme, reducedMotion: 'reduce' });
    for (const to of ['/catalogo', ...ids.map(i => `/scheda/${i}`)]) {
      await app.open(to);
      await expect.poll(() => app.evaluate(() => document.body.style.getPropertyValue('--tinta'))).not.toBe('');
      await expect.poll(async () => dark(await app.locator('.palco').evaluate(p => getComputedStyle(p).backgroundColor))).toBe(colorScheme === 'dark');
      await app.waitForFunction(() => document.getAnimations().every(a => a.playState !== 'running' || a.effect.getComputedTiming().iterations === Infinity));
      expect((await new AxeBuilder({ page: app }).withRules(['color-contrast']).analyze()).violations.map(v => v.nodes.map(n => n.target.join(' ') + ' ' + n.any[0]?.message)), `${colorScheme} ${to}`).toEqual([]);
    }
  }
});

test('a colour of accent is read whatever it is, in both themes', async ({ app, lib }) => {
  await app.open('/impostazioni');
  await app.getByLabel('Colore di accento').selectOption('Un colore mio');
  for (const c of ['#ffff00', '#000000', '#ffffff', '#00ff88', '#0000ff']) {
    await app.getByLabel('Il tuo colore').fill(c);
    await kept(app, lib, 'accento', c);
    for (const colorScheme of ['light', 'dark']) {
      await app.emulateMedia({ colorScheme });
      const [accent, soft] = await app.evaluate(() => ['--magenta', '--soft'].map(v => { const x = document.createElement('i'); x.style.color = `var(${v})`; document.body.append(x); const c = getComputedStyle(x).color; x.remove(); return c; }));
      expect(contrast(accent, soft), `${c} ${colorScheme}: ${accent}`).toBeGreaterThanOrEqual(4.5);
    }
  }
  await app.getByLabel('Colore di accento').selectOption('Magenta di Pinakes');
  await kept(app, lib, 'accento', '');
});

test('no size of text is left out of the choice', () => {
  // `perl -pi -e 's/(font(?:-size)?:(?:italic )?(?:\d{3} )?)(\d+px|clamp\([^)]*\))/$1calc($2*var(--t))/g unless /\.senza/' ui/app.css` puts them right; the words on a cover follow the cover
  const css = require('node:fs').readFileSync(require('node:path').join(__dirname, '../ui/app.css'), 'utf8');
  expect(css.split('\n').filter(l => !l.includes('.senza') && /font(-size)?:(italic )?(\d{3} )?(\d+px|clamp)/.test(l))).toEqual([]);
});
test('text, covers and lists as large as one wants', async ({ app, lib }) => {
  await app.emulateMedia({ colorScheme: 'light' });
  const size = async (to, what, of) => { await app.open(to); return app.locator(what).first().evaluate((x, of) => of === 'text' ? parseFloat(getComputedStyle(x).fontSize) : x.getBoundingClientRect()[of], of); };
  const all = async () => [await size('/libri', '.volume b', 'text'), await size('/libri', '.volume .cop', 'width'), await size('/archivio', '.tab tbody tr, .righe li', 'height')];
  const usual = await all();
  const choose = async (label, option, k, v) => { await app.open('/impostazioni'); await app.getByLabel(label).selectOption({ label: option }); await kept(app, lib, k, v); };
  await choose('Grandezza del testo', 'Molto grande', 'testo', 'enorme');
  await choose('Grandezza delle copertine', 'Grandi', 'copertine', 'grandi');
  await choose('Spazio negli elenchi', 'Largo', 'densita', 'larga');
  const large = await all();
  large.forEach((n, i) => expect(n).toBeGreaterThan(usual[i]));
  // the largest of all still fits a phone
  await app.setViewportSize({ width: 420, height: 800 });
  for (const to of ['/', '/libri', '/catalogo', '/impostazioni', '/statistiche', '/nuovo', '/prestiti']) {
    await app.open(to);
    expect(await app.evaluate(() => { const m = document.querySelector('main'); return Math.max(m.scrollWidth - m.clientWidth, document.documentElement.scrollWidth - innerWidth); }), to).toBeLessThanOrEqual(0);
  }
  await app.setViewportSize({ width: 1280, height: 860 });
  await lib.api('PUT', '/settings', { testo: 'piccolo', copertine: 'piccole', densita: 'fitta' });
  (await all()).forEach((n, i) => expect(n).toBeLessThan(usual[i]));
  await lib.api('PUT', '/settings', { testo: '', copertine: '', densita: '' });
});

test('under a cover there is what one chose, and nothing at all when nothing is wanted', async ({ app, lib }) => {
  await app.open('/libri');
  // the words on a cover without a picture are part of the cover
  const one = app.locator('.volume', { hasText: 'Giallo' }), below = () => one.locator('a > :not(.cop)').allTextContents();
  await expect(one).toBeVisible();
  expect((await below()).join(' ')).toMatch(/Giallo.*Ada Neri.*Letto/);
  await app.open('/impostazioni');
  const box = app.getByRole('group', { name: 'Sotto le copertine, oltre al titolo' });
  for (const c of ['Autore', 'Stato', 'Voto']) await box.getByRole('checkbox', { name: c }).uncheck();
  await box.getByRole('checkbox', { name: 'Pagine' }).check();
  await kept(app, lib, 'sotto_copertina', 'pagine');
  await app.open('/libri');
  expect(await below()).toEqual(['Giallo', '200 pagine']);
  await app.open('/impostazioni');
  await box.getByRole('checkbox', { name: 'Pagine' }).uncheck();
  await kept(app, lib, 'sotto_copertina', 'nessuno');
  await app.open('/libri');
  expect(await below()).toEqual(['Giallo']);
  await lib.api('PUT', '/settings', { sotto_copertina: '' });
});

test('the bar of who browses keeps its search readable, and no page is wider than the window', async ({ app, lib }) => {
  const b = await lib.api('POST', '/books', { titolo: 'La storia', autori: [{ nome: 'Elsa Morante' }], editori: ['Einaudi'], collana: 'Oscar', genere_id: 1 });
  await lib.api('POST', '/collections', { nome: 'Mare', libri: [b.id] });
  for (const width of [420, 768, 1024, 1280, 1500, 1800]) {
    await app.setViewportSize({ width, height: 860 });
    for (const to of ['/catalogo', `/scheda/${b.id}`]) {
      await app.open('/catalogo/autori'); await app.open(to);
      expect((await app.locator('#trova input').boundingBox()).width, `${to} at ${width}`).toBeGreaterThan(240);
      expect(await app.evaluate(() => document.documentElement.scrollWidth - innerWidth), `${to} at ${width}`).toBeLessThanOrEqual(0);
    }
  }
});

test('on a narrow window the rows of a table are whole, with their buttons and the names of the columns', async ({ app, lib }) => {
  const b = await lib.api('POST', '/books', { titolo: 'La storia' }), s = await lib.api('POST', '/shelves', { stanza: 'Studio', scaffale: 'Alta', mensola: '1' });
  await lib.api('POST', '/loans', { libro_id: b.id, persona: 'Marta', data_prestito: '2026-01-10', data_scadenza: '2026-02-10' });
  await app.setViewportSize({ width: 420, height: 860 });
  for (const to of ['/prestiti', '/scaffali', '/archivio/autori', '/tipi', '/persone']) {
    await app.open(to);
    expect(await app.locator('.tabw').first().evaluate(e => e.scrollWidth - e.clientWidth), to).toBeLessThanOrEqual(0);
  }
  await app.open('/prestiti');
  await expect(app.locator('td[data-nome="Rientro"]')).toBeVisible();
  await app.getByRole('button', { name: 'Restituito' }).click();
  await app.open('/scaffali'); await app.locator(`tr[data-id="${s.id}"]`).getByRole('button').last().click();
  await expect(app.locator('dialog[open]')).toBeVisible();
});

test('a language written from right to left turns the page, its arrows and its keys', async ({ app, lib }) => {
  const ids = []; for (const titolo of ['Uno', 'Due', 'Tre']) ids.push((await lib.api('POST', '/books', { titolo, collana: 'Girata' })).id);
  try {
    await lib.api('PUT', '/settings', { lingua: 'ar' });
    await app.setViewportSize({ width: 1280, height: 800 });
    await app.open('/libri');
    await expect(app.locator('html')).toHaveAttribute('dir', 'rtl');
    const box = async s => app.locator(s).first().boundingBox();
    expect((await box('#side')).x, 'the menu is on the right').toBeGreaterThan((await box('main')).x);
    await app.open('/catalogo'); await app.locator(`#main a[href="#/scheda/${ids[1]}"]`).last().click();
    const [back, on] = [await box('[data-passo=su]'), await box('[data-passo=giu]')];
    expect(back.x, 'what comes before is on the right').toBeGreaterThan(on.x);
    const next = await app.locator('[data-passo=giu]').getAttribute('href');
    await app.keyboard.press('ArrowLeft');
    await expect(app).toHaveURL(new RegExp(next.split('?')[0].slice(1) + '(\\?|$)'));
    await app.setViewportSize({ width: 420, height: 800 });
    for (const p of ['/', '/catalogo', '/libri', '/scheda/' + ids[0], '/libro/' + ids[0], '/prestiti', '/archivio/generi', '/statistiche', '/impostazioni']) {
      await app.open(p);
      expect(await app.evaluate(() => [document.documentElement.scrollWidth, ...[...document.querySelectorAll('main h1,main button,main input,main select')].filter(e => e.offsetParent && !e.closest('.giostra,.tabw,.sr,details:not([open])') && !e.matches('.sr')).filter(e => { const r = e.getBoundingClientRect(); return r.width && (r.left < -1 || r.right > innerWidth + 1); }).map(e => e.outerHTML.slice(0, 90))]), p).toEqual([420]);
    }
    // a box of choices opens inside the window, whichever side it is on
    await app.open('/catalogo');
    await app.locator('[data-action=filtri]').click();
    await expect(app.locator('.tendina:visible').nth(2)).toBeVisible();
    for (const d of await app.locator('.tendina:visible').all()) {
      await d.locator('summary').click();
      await expect.poll(async () => { const r = await d.locator('summary + div').boundingBox(); return r.x >= 0 && r.x + r.width <= 420; }).toBe(true);
    }
  } finally { await lib.api('PUT', '/settings', { lingua: 'it' }); }
});

/** The covers of a page in the order they are read: the title on each, the drawing it took, how far down it is. */
const drawn = page => page.locator('#main .cop .senza').evaluateAll(l => l.map(x => [x.querySelector('span').textContent.toLowerCase().replace(/\s+/g, ' ').trim(), x.className, Math.round(x.getBoundingClientRect().top)]));
test('a title without a picture has a drawn cover of its own, the same wherever it is shown', async ({ app, lib }) => {
  const titles = ['Il barone rampante', 'La luna e i falò', 'Menzogna e sortilegio', 'Il male oscuro', 'Canne al vento', 'Lessico famigliare', 'Una questione privata', 'Fontamara', 'I Malavoglia', 'Palomar', 'Sostiene Pereira', 'Cuore'];
  let last;
  for (const titolo of titles) last = await lib.api('POST', '/books', { titolo });
  // written by another hand it is still the same title
  await lib.api('POST', '/books', { titolo: 'il  barone RAMPANTE' });
  await app.setViewportSize({ width: 1280, height: 860 });
  const seen = {};
  for (const to of ['/catalogo', '/catalogo?sort=titolo', '/libri', '/', `/scheda/${last.id}`, `/libro/${last.id}`]) {
    await app.open(to);
    await expect(app.locator('#main .cop .senza').first()).toBeAttached();
    const covers = await drawn(app);
    for (const [title, look] of covers) (seen[title] ??= new Set()).add(look);
    // on a shelf a cover is not drawn as the one above it, as when the drawings came in turn
    if (to === '/catalogo') {
      const across = covers.filter(c => c[2] === covers[0][2]).length;
      expect(across).toBeGreaterThan(3);
      expect(covers.some((c, i) => i >= across && c[1] !== covers[i - across][1])).toBe(true);
    }
  }
  expect(Object.entries(seen).filter(([, looks]) => looks.size > 1).map(([title]) => title)).toEqual([]);
  expect(new Set(titles.map(x => [...seen[x.toLowerCase()]][0])).size, 'several drawings among a dozen titles').toBeGreaterThan(5);
});

test('a record stands on the same line as the books beside it, its cover and its words', async ({ app, lib }) => {
  await lib.api('POST', '/books', { titolo: 'Prima del disco' });
  await lib.api('POST', '/books', { titolo: 'Kind of Blue', tipo_media: 'disco' });
  await lib.api('POST', '/books', { titolo: 'Dopo il disco' });
  await app.setViewportSize({ width: 1280, height: 860 });
  for (const to of ['/', '/libri']) {
    await app.open(to);
    const shelf = to === '/' ? app.locator('section', { has: app.getByRole('heading', { name: 'Ultimi arrivi' }) }).locator('.scaffale') : app.locator('#main .scaffale').first();
    const row = await shelf.locator('.volume').evaluateAll(l => l.map(v => { const c = v.querySelector('.cop'); return { top: Math.round(v.getBoundingClientRect().top), square: c.matches('.quadra'), foot: c.getBoundingClientRect().bottom, words: v.querySelector('b').getBoundingClientRect().top }; }));
    const first = row.filter(v => v.top === row[0].top);
    expect(first.map(v => v.square), to).toEqual(expect.arrayContaining([true, false]));
    for (const k of ['foot', 'words']) expect(Math.max(...first.map(v => v[k])) - Math.min(...first.map(v => v[k])), `${to}: ${k}`).toBeLessThan(1);
  }
});

test('a star not given is seen in both themes, and a mark on a cover says what it means', async ({ app, lib }) => {
  const b = await lib.api('POST', '/books', { titolo: 'Con tre stelle', rating: 3, stato_lettura: 'letto' }), d = await lib.api('POST', '/books', { titolo: 'Sentito', tipo_media: 'disco', stato_lettura: 'letto' });
  await app.open(`/libro/${b.id}`);
  for (const colorScheme of ['light', 'dark']) {
    await app.emulateMedia({ colorScheme });
    const line = await app.locator('.stelle [data-voto="5"] svg').evaluate(x => getComputedStyle(x).stroke);
    expect(contrast(line, await ground(app)), `${colorScheme}: ${line}`).toBeGreaterThanOrEqual(3);
  }
  await app.emulateMedia({ colorScheme: 'light' });
  const { vista } = await lib.api('GET', '/settings');
  try {
    await lib.api('PUT', '/settings', { vista: 'scaffale' });
    await app.open('/catalogo');
    for (const [id, words] of [[b.id, 'Letto'], [d.id, 'Ascoltato']]) {
      const mark = app.locator(`.parete a[data-libro="${id}"] .segno`);
      await expect(mark).toHaveAttribute('title', words);
      await expect(mark).toHaveAttribute('aria-label', words);
    }
  } finally { await lib.api('PUT', '/settings', { vista: vista ?? '' }); }
});

/** What in a page answers a finger for less than 24px one way or the other: its own box, the label around it, or the area about it that is still it. */
const small = () => {
  const mine = (e, x) => !!x && (x === e || e.contains(x) || !!x.closest('label')?.contains(e));
  const reach = (e, r, dx, dy) => { let n = 0; for (let d = -20; d <= 20; d += 0.5) if (mine(e, document.elementFromPoint(r.x + r.width / 2 + d * dx, r.y + r.height / 2 + d * dy))) n += 0.5; return n; };
  const out = new Set();
  for (const e of document.querySelectorAll('main a[href], main button, main input:not([type=hidden]), main select, main summary')) {
    if (!e.getClientRects().length || e.closest('.sr, details:not([open]) > :not(summary)') || getComputedStyle(e).visibility === 'hidden') continue;
    // a link in a sentence is as tall as its line
    if (e.tagName === 'A' && [e.previousSibling, e.nextSibling].some(n => n?.nodeType === 3 && n.textContent.trim().length > 1)) continue;
    let r = e.getBoundingClientRect();
    if (r.width >= 24 && r.height >= 24) continue;
    e.scrollIntoView({ block: 'center', inline: 'center' });
    r = e.getBoundingClientRect();
    const w = Math.max(r.width, reach(e, r, 1, 0)), h = Math.max(r.height, reach(e, r, 0, 1));
    if (w < 23.5 || h < 23.5) out.add(`${Math.round(w)}×${Math.round(h)} ${e.outerHTML.slice(0, 70)}`);
  }
  return [...out].slice(0, 12);
};
test('what is touched answers a finger for at least 24px each way', async ({ app, lib }) => {
  await lib.api('POST', '/shelves', { stanza: 'Sala', scaffale: 'Bassa', mensola: '2' });
  const place = (await lib.api('GET', '/shelves')).items.find(x => x.percorso.startsWith('Sala') && x.tipo === 'mensola');
  const b = await lib.api('POST', '/books', { titolo: 'Da toccare', isbn13: '9788806219352', autori: [{ nome: 'Primo Levi' }], editori: ['Einaudi'], genere_id: 1, posizione_id: place.id, rating: 3 });
  for (const width of [1280, 390]) {
    await app.setViewportSize({ width, height: 860 });
    for (const to of ['/', '/libri', '/archivio/generi', '/archivio/autori', `/scheda/${b.id}`, `/libro/${b.id}`]) {
      await app.open(to);
      expect(await app.evaluate(small), `${to} at ${width}`).toEqual([]);
      if (to !== '/libri') continue;
      await app.getByRole('button', { name: 'Mostra elenco' }).click();
      await expect(app.locator('main .tab tbody tr').first()).toBeVisible();
      expect(await app.evaluate(small), `the list of ${to} at ${width}`).toEqual([]);
    }
  }
});

test('where one reads from the right a chart is still read from the left', async ({ app, lib }) => {
  await lib.api('POST', '/books', { titolo: 'Con il suo anno', anno_pubblicazione: 1957 });
  try {
    await lib.api('PUT', '/settings', { lingua: 'ar' });
    await app.setViewportSize({ width: 1280, height: 860 });
    await app.open('/statistiche');
    await expect(app.locator('html')).toHaveAttribute('dir', 'rtl');
    const chart = app.locator('.grafico svg').first();
    await expect(chart).toHaveCSS('direction', 'ltr');
    // the numbers of the scale end where the lines begin
    const [numbers, lines] = await chart.evaluate(x => [[...x.querySelectorAll('text[text-anchor=end]')].map(n => n.getBoundingClientRect().right), [...x.querySelectorAll('line')].map(n => n.getBoundingClientRect().left)]);
    expect(numbers.length).toBeGreaterThan(1);
    expect(Math.max(...numbers)).toBeLessThanOrEqual(Math.min(...lines));
  } finally { await lib.api('PUT', '/settings', { lingua: 'it' }); }
});

test('one title has one cover, preserving the picture in the catalogue and on its page', async ({ app, lib }) => {
  const b = await lib.api('POST', '/books', { titolo: 'Un unico titolo' });
  expect((await fetch(lib.url + 'api/books/' + b.id + '/cover', { method: 'POST', body: png(72, 131, 146) })).ok).toBe(true);
  await app.route('**/api/books?*', async route => {
    const url = new URL(route.request().url());
    url.searchParams.set('ids', b.id);
    await route.fulfill({ response: await route.fetch({ url: url.href }) });
  });
  await app.open('/catalogo');
  await expect(app.locator('#main .cop')).toHaveCount(1);
  for (const selector of ['.unico', '.tomo']) {
    const img = app.locator(selector + ' .cop img');
    await expect(img).toBeVisible();
    await expect(img).toHaveCSS('object-fit', 'contain');
    if (selector === '.unico') await img.click();
  }
});
