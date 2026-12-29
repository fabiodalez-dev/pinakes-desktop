const { test, expect } = require('./lib.js');

test('choose a language on first launch, reopen in Arabic and switch to Chinese', async ({ app, lib }) => {
  await app.goto(lib.url);
  const choices = app.locator('.scelta-lingua [data-l]');
  await expect(choices).toHaveCount(9);
  expect(await choices.evaluateAll(buttons => buttons.map(b => b.lang))).toEqual(['it', 'en', 'fr', 'es', 'de', 'ar', 'zh', 'ca', 'da']);
  expect((await lib.api('GET', '/settings')).lingua).toBeFalsy();
  await app.locator('[data-l=ar]').click();
  await expect(app.locator('html')).toHaveAttribute('dir', 'rtl');
  await expect(choices).toHaveCount(0);
  await expect(app.locator('main h1').first()).toBeVisible();
  const genres = (await lib.api('GET', '/genres')).items;
  expect(genres.some(g => g.nome === 'نثر')).toBeTruthy();
  const { id } = await lib.api('POST', '/books', { titolo: 'Cucina', classificazione_dewey: '641.5945' });
  await app.open(`/libro/${id}/modifica`);
  await expect(app.locator('#dw')).toContainText('الطهي الإيطالي');
  await app.locator('#sfoglia summary').click();
  await expect(app.locator('#classi select').last()).toHaveValue('641.5945');
  const code = app.locator('[name=classificazione_dewey]');
  await code.fill('٥٩٩٫٩');
  await expect(code).toHaveValue('599.9');
  await code.blur();
  await expect(app.locator('#dw')).toContainText('الثدييات');
  await app.open('/impostazioni');
  await expect(app.locator('html')).toHaveAttribute('lang', 'ar');
  await expect(app.locator('[name=lingua]')).toHaveValue('ar');
  await app.locator('[name=lingua]').selectOption('zh');
  await expect(app.locator('html')).toHaveAttribute('lang', 'zh');
  await app.open('/impostazioni');
  await expect(app.locator('html')).toHaveAttribute('dir', 'ltr');
  await expect(app.locator('[name=lingua]')).toHaveValue('zh');
  await expect(choices).toHaveCount(0);
  expect((await lib.api('GET', '/settings')).lingua).toBe('zh');
  expect((await lib.api('GET', '/genres')).items).toEqual(genres);
  await app.open(`/scheda/${id}`);
  await expect(app.locator('main')).toContainText('641.5945 · 意大利烹饪');
  await app.open(`/libro/${id}/modifica`);
  await expect(app.locator('#dw')).toContainText('意大利烹饪');
  await code.fill('５９９．９');
  await expect(code).toHaveValue('599.9');
  await code.blur();
  await expect(app.locator('#dw')).toContainText('哺乳动物');
  expect((await lib.api('GET', `/books/${id}`)).classificazione_dewey).toBe('641.5945');
});

test('one, two, a few, many: each language counts in its own way', async ({ app, lib }) => {
  const said = l => async n => { if ((await lib.api('GET', '/settings')).lingua !== l) { await lib.api('PUT', '/settings', { lingua: l }); await app.open('/'); } return app.evaluate(n => import('./js/lib.js').then(m => [m.plural(n, '{n} titolo', '{n} titoli'), m.plural(n, 'desiderio', 'desideri'), m.count(n)]), n); };
  try {
    const ar = said('ar'), forms = [];
    for (const n of [0, 1, 2, 3, 11, 100]) { const [title, , digits] = await ar(n); forms.push(title.replace(digits, '#')); }
    // none, one and two are said without a number; then a few, many, and the hundreds
    expect(forms).toEqual(['لا عناوين', 'عنوان واحد', 'عنوانان', '# عناوين', '# عنوانًا', '# عنوان']);
    expect(new Set(forms).size).toBe(6);
    // a word that stands beside its number has its cases too, the one after a hundred among them
    expect(await app.evaluate(() => import('./js/lib.js').then(m => [2, 5, 11, 200].map(n => m.plural(n, 'titolo', 'titoli'))))).toEqual(['عنوانان', 'عناوين', 'عنوانًا', 'عنوان']);
    await expect(app.locator('html')).toHaveAttribute('dir', 'rtl');
    await lib.api('POST', '/books', { titolo: 'أمنية', is_desiderata: 1 });
    await app.open('/');
    await expect(app.locator('.cifre li').last()).toContainText((await ar(1))[1]);
    // in French nothing is singular too
    const fr = said('fr');
    expect([(await fr(0))[0], (await fr(1))[0], (await fr(2))[0]]).toEqual(['0 titre', '1 titre', '2 titres']);
    for (const [l, one, many] of [['en', '1 title', '0 titles'], ['de', '1 Titel', '0 Titel'], ['da', '1 titel', '0 titler'], ['it', '1 titolo', '0 titoli']]) expect([(await said(l)(1))[0], (await said(l)(0))[0]], l).toEqual([one, many]);
    // a number as the language writes it
    expect((await said('it')(15000))[0]).toBe('15.000 titoli');
  } finally { await lib.api('PUT', '/settings', { lingua: 'zh' }); }
});

test('days, hours, stars and pages are counted on their pages as the language counts them', async ({ app, lib }) => {
  const day = n => { const d = new Date(); d.setHours(12); d.setDate(d.getDate() + n); return d.toISOString().slice(0, 10); };
  // WebKit on Linux writes Arabic with the digits of Arabic, the other engines with ours: both are right
  const said = s => new RegExp(s.replace(/\./g, '[.٫]').replace(/\d/g, d => `[${d}${'٠١٢٣٤٥٦٧٨٩'[d]}]`));
  await lib.api('PUT', '/settings', { lingua: 'ar' });
  try {
    const { id } = await lib.api('POST', '/books', { titolo: 'Cinque pagine', numero_pagine: 5, voto: 4 });
    const loan = await lib.api('POST', '/loans', { libro_id: id, persona: 'Gino', data_scadenza: day(3) });
    await app.open(`/prestiti/${loan.id}`);
    await expect(app.locator('main')).toContainText(said('بعد 3 أيام'));
    await app.open(`/libro/${id}`);
    await expect(app.locator('main')).toContainText(said('5 صفحات'));
    await app.open('/catalogo');
    await expect(app.locator('[data-f=ore] button')).toHaveText(['خلال ساعة واحدة', 'خلال ساعتين', 'خلال 3 ساعات', 'خلال 5 ساعات', 'خلال 8 ساعات', 'خلال 12 ساعة', 'خلال 20 ساعة'].map(said));
    const votes = await app.locator('[data-f=voto] button').allTextContents();
    for (const v of ['5 نجوم على الأقل', '3.5 نجمة على الأقل', 'نجمتان على الأقل', 'نجمة واحدة على الأقل']) expect(votes.some(x => said(v).test(x)), v).toBe(true);
    // one hour is one hour in Italian too
    await lib.api('PUT', '/settings', { lingua: 'it' });
    await app.open('/catalogo');
    await expect(app.locator('[data-f=ore] button').first()).toContainText('Entro 1 ora');
  } finally { await lib.api('PUT', '/settings', { lingua: 'zh' }); }
});

test('a word with two senses has two translations', async ({ app, lib }) => {
  await lib.api('PUT', '/settings', { lingua: 'en' });
  try {
    const paper = (await lib.api('POST', '/periodicals', { titolo: 'La Lanterna' })).id, { id } = await lib.api('POST', '/books', { titolo: 'Two senses' });
    await app.open(`/emeroteca/fascicolo/nuovo?testata=${paper}`);
    await expect(app.locator('.f:has([name=numero]) label')).toHaveText('Issue number');
    await expect(app.locator('[name=tipo] option[value=normale]')).toHaveText('Regular');
    await expect(app.locator('[name=acquisizione] option[value=dono]')).toHaveText('As a gift');
    await app.open('/archivi/nuova');
    await expect(app.locator('[name=level] option[value=file]')).toHaveText('File');
    const series = (await lib.api('POST', '/archives/units', { level: 'series', constructed_title: 'Letters', reference_code: 'S1' })).id;
    await app.open(`/archivi/${series}`);
    await expect(app.getByRole('link', { name: 'Add a file' })).toBeVisible();
    await app.open(`/emeroteca/${paper}`);
    await expect(app.getByRole('link', { name: 'Add an issue' })).toBeVisible();
    await app.open('/emeroteca/articolo/nuovo');
    await expect(app.locator('#numero label')).toHaveText('Issue');
    await app.open(`/libro/${id}`);
    await app.locator('#altro').click();
    await app.getByRole('button', { name: 'Leaves the library…' }).click();
    await expect(app.locator('dialog [name=motivo] option')).toHaveText(['Choose a reason', 'Sold', 'Given away', 'Donated', 'Lost', 'Other']);
  } finally { await lib.api('PUT', '/settings', { lingua: 'zh' }); }
});
