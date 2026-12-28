// The lock of the window: its screen and what it lets through, the minutes after which the window shuts itself, and its settings.
const { test, expect } = require('./lib.js');
test.use({ actionTimeout: 5000 });
// one library for the file, and a lock is something a library has or has not: each test leaves it open for the next
test.describe.configure({ mode: 'serial' });

const PASSWORD = 'una frase lunga', OTHER = 'un’altra frase lunga';
const box = (p, l) => p.getByLabel(l, { exact: true });
const screen = page => page.locator('#lucchetto'), secret = page => box(screen(page), 'Password');
/** An answer of the library as it is, refused or not. */
const ask = async (lib, method, path, body) => { const r = await fetch(lib.url + 'api' + path, { method, body: body && JSON.stringify(body) }); return { status: r.status, body: await r.json().catch(() => null) }; };
/** The page as the program finds it when it starts: nothing drawn yet. */
const start = async (page, lib, at) => { await page.goto('about:blank'); await page.goto(lib.url + '#' + at); };
const shut = async page => { await expect(screen(page).getByRole('heading', { name: 'Pinakes è bloccato' })).toBeVisible(); await expect(page).toHaveTitle('Pinakes'); expect(new URL(page.url()).hash).toBe('#/'); };
const open = async (page, password = PASSWORD) => { await secret(page).fill(password); await screen(page).getByRole('button', { name: 'Apri' }).click(); await expect(screen(page)).toHaveCount(0); };

test('a password is set, changed and taken away from the settings, by who knows the present one', async ({ app, lib }) => {
  await app.open('/impostazioni?s=blocco');
  const here = app.locator('#blocco'), d = app.getByRole('dialog'), chip = here.locator('> h2 .stato');
  // what it is, said before anything is asked
  await expect(here).toContainText('Tiene le altre persone di casa fuori da questa finestra.');
  await expect(here).toContainText('Non è una cifratura: il file della biblioteca resta leggibile sul disco');
  await expect(chip).toBeHidden();
  await here.getByRole('button', { name: 'Imposta una password' }).click();
  await box(d, 'Nuova password').fill(PASSWORD);
  await box(d, 'Ripeti la password').fill('una frase lungo');
  await d.getByRole('button', { name: 'Imposta', exact: true }).click();
  await expect(d.getByRole('alert')).toHaveText('Le due password non sono uguali.');
  for (const l of ['Nuova password', 'Ripeti la password']) await box(d, l).fill('corta');
  await d.getByRole('button', { name: 'Imposta', exact: true }).click();
  await expect(d.getByRole('alert')).toHaveText('La password deve avere almeno 8 caratteri.');
  for (const l of ['Nuova password', 'Ripeti la password']) await box(d, l).fill(PASSWORD);
  await d.getByRole('button', { name: 'Imposta', exact: true }).click();
  await app.toast('Blocco impostato.');
  await expect(chip).toHaveText('Attivo');
  // setting it does not shut the window one is working in
  expect(await lib.api('GET', '/lock')).toMatchObject({ chiuso: false, impostato: true });
  // nobody sees the password again: not in the settings, not in a copy
  expect(JSON.stringify(await lib.api('GET', '/settings'))).not.toContain('blocco"');

  // when it shuts by itself
  await box(here, 'Blocco automatico').selectOption({ label: 'Dopo 5 minuti senza usare il programma' });
  await expect(here.locator('.f:has([name=blocco_dopo]) .accanto')).toHaveText('Salvato');
  expect(+(await lib.api('GET', '/lock')).dopo).toBe(5);
  // «Salvato» stands beside the name of the field from now on
  await here.locator('[name=blocco_dopo]').selectOption({ label: 'Mai: solo all’apertura' });
  await expect.poll(async () => +(await lib.api('GET', '/lock')).dopo).toBe(0);

  // another one: the present one is asked, and a wrong one is said
  await here.getByRole('button', { name: 'Cambia la password' }).click();
  await box(d, 'Password attuale').fill('non è questa');
  for (const l of ['Nuova password', 'Ripeti la password']) await box(d, l).fill(OTHER);
  await d.getByRole('button', { name: 'Salva' }).click();
  await expect(d.getByRole('alert')).toHaveText('Password sbagliata.');
  await box(d, 'Password attuale').fill(PASSWORD);
  await d.getByRole('button', { name: 'Salva' }).click();
  await app.toast('Password cambiata.');
  expect((await ask(lib, 'POST', '/lock/remove', { attuale: PASSWORD })).status).toBe(403);

  // and none at all
  await here.getByRole('button', { name: 'Togli il blocco' }).click();
  await expect(d).toContainText('Pinakes Desktop si aprirà senza chiedere niente.');
  await box(d, 'Password attuale').fill(OTHER);
  await d.getByRole('button', { name: 'Togli il blocco' }).click();
  await app.toast('Blocco tolto.');
  await expect(chip).toBeHidden();
  await expect(here.getByRole('button', { name: 'Imposta una password' })).toBeVisible();
  expect(await lib.api('GET', '/lock')).toMatchObject({ chiuso: false, impostato: false });
});

test('a locked library opens on the screen of its lock, which says nothing of what is inside', async ({ app, lib }) => {
  await lib.api('POST', '/books', { titolo: 'Il segreto di Elena', autori: [{ nome: 'Ada Negri' }] });
  await lib.api('PUT', '/settings', { nome: 'Biblioteca dei Rossi' });
  await lib.api('PUT', '/lock', { password: PASSWORD });
  expect((await lib.api('POST', '/lock/close')).chiuso).toBe(true);
  const asked = [];
  app.on('response', r => { const u = new URL(r.url()); if (u.pathname.startsWith('/api/')) asked.push(`${r.status()} ${u.pathname}`); });
  await start(app, lib, '/libri?q=segreto');
  await shut(app);
  await expect(secret(app)).toBeFocused();
  // nothing was asked of the library but how its lock is, and nothing of it is in the page: not its name, not what was looked for
  expect(asked.filter(x => x !== '200 /api/lock')).toEqual([]);
  const page = await app.content();
  for (const word of ['segreto', 'Elena', 'Negri', 'Rossi']) expect(page).not.toContain(word);
  for (const hidden of ['#side', '#area', 'main']) await expect(app.locator(hidden)).toBeHidden();
  // and the library answers nothing else, to the page or to who asks behind it
  for (const [m, p] of [['GET', '/books'], ['GET', '/settings'], ['GET', '/home'], ['GET', '/search?q=segreto'], ['POST', '/books'], ['GET', '/export/library'], ['POST', '/lock/remove'], ['PUT', '/lock']]) expect((await ask(lib, m, p, m === 'GET' ? undefined : { titolo: 'x', password: OTHER, attuale: '' })).status, `${m} ${p}`).toBe(423);
  expect((await fetch(lib.url + 'api/covers/1')).status).toBe(423);
  // no key of the program answers, and Esc does not take the screen away
  await app.keyboard.press('Escape');
  await app.keyboard.press('ControlOrMeta+k');
  await expect(app.locator('#tavolozza')).toHaveCount(0);
  await expect(screen(app)).toBeVisible();
  // a wrong password is said plainly, and the field is ready for another
  await secret(app).fill('non è questa');
  await app.keyboard.press('Enter');
  await expect(screen(app).getByRole('alert')).toHaveText('Password sbagliata.');
  await expect(secret(app)).toBeFocused();
  await open(app);
  // the page that was asked for, as if nothing had been in the way
  await expect(app.locator('main h1')).toBeVisible();
  expect(decodeURIComponent(new URL(app.url()).hash)).toBe('#/libri?q=segreto');
  await expect(app.locator('main')).toContainText('Il segreto di Elena');
  await expect(app).toHaveTitle(/Pinakes Desktop$/);
  await expect(app.locator('#side')).toBeVisible();
});

test('«Blocca ora» hides the page as it is and gives it back as it was, also a form not saved yet', async ({ app, lib }) => {
  await app.open('/nuovo');
  await box(app, 'Titolo').fill('Un titolo scritto a metà');
  await app.keyboard.press('ControlOrMeta+k');
  await app.locator('#tavolozza').getByRole('combobox').fill('blocca ora');
  await expect(app.locator('#tavolozza [role=option][aria-selected=true]')).toContainText('Blocca ora');
  await app.keyboard.press('Enter');
  await shut(app);
  await expect(secret(app)).toBeFocused();
  // what stays on the screen says nothing, and the library is shut for everybody
  await expect(app.locator('main')).toBeHidden();
  expect(await app.locator('body').innerText()).not.toContain('Un titolo scritto');
  expect((await ask(lib, 'GET', '/books')).status).toBe(423);
  await open(app);
  expect(new URL(app.url()).hash).toBe('#/nuovo');
  await expect(box(app, 'Titolo')).toHaveValue('Un titolo scritto a metà');
  // from the settings too, and what was refused meanwhile is asked again
  await app.goto('about:blank');
  await app.open('/impostazioni?s=blocco');
  await app.locator('#blocco').getByRole('button', { name: 'Blocca ora' }).click();
  await shut(app);
  await open(app);
  await expect(app.locator('main h1')).toHaveText('Impostazioni');
  await expect(app.locator('#blocco').getByRole('button', { name: 'Blocca ora' })).toBeVisible();
});

test('a lock shut elsewhere is seen at the first thing asked, and one opened elsewhere takes the screen away', async ({ app, lib }) => {
  await app.open('/');
  // the menu of the icon, or another window, shut it
  await lib.api('POST', '/lock/close');
  // whatever asks first finds it shut: another page here, unless something the first page was still waiting for got there before
  await app.evaluate(() => { location.hash = '#/libri'; });
  await shut(app);
  await expect(app.locator('main')).toBeHidden();
  // and opened it again: the program tells its windows, and each looks
  await lib.api('POST', '/lock/open', { password: PASSWORD });
  await app.evaluate(() => window.dispatchEvent(new Event('pinakes-sblocco')));
  await expect(screen(app)).toHaveCount(0);
  await expect(app.locator('main h1')).toBeVisible();
});

test('a command of the window refused by the lock draws its screen', async ({ app, lib }) => {
  // the window as far as the lock goes: its commands are refused while the library is shut, as app/src/main.rs does
  await app.addInitScript(() => {
    const door = async (a, o) => { const r = await fetch(a.path, { method: a.method, body: a.body == null ? undefined : JSON.stringify(a.body), ...o }); return { status: r.status, body: await r.json() }; };
    window.__TAURI__ = { core: { convertFileSrc: x => x, Channel: class {}, invoke: async (cmd, a) => {
      if (cmd === 'api') return door(a);
      if (cmd === 'set_theme') return null;
      if ((await door({ method: 'GET', path: '/api/lock' })).body.chiuso) throw { status: 423, error: 'Pinakes è bloccato.', data: null };
      return cmd === 'desk' ? { system: 'macos', icon: false, sight: true, login: false, why: '' } : null;
    } } };
  });
  await app.open('/impostazioni?s=icona');
  const show = app.locator('#icona').getByLabel('Mostra l’icona di Pinakes Desktop');
  await expect(show).toBeEnabled();
  await lib.api('POST', '/lock/close');
  await app.evaluate(() => import('./js/lib.js').then(m => m.call('desk').catch(e => { window.refused = e.status; })));
  await shut(app);
  expect(await app.evaluate(() => window.refused)).toBe(423);
  await open(app);
  await expect(app.locator('main h1')).toHaveText('Impostazioni');
});

test('the page of the small window is behind the lock too', async ({ app, lib }) => {
  await lib.api('POST', '/lock/close');
  await start(app, lib, '/rapida');
  await shut(app);
  await expect(app.locator('main')).toBeHidden();
  await open(app);
  await expect(app.locator('main h1')).toHaveText('Aggiungi o cerca');
  await expect(app.locator('#side')).toBeHidden();
});

test('after the minutes chosen without anybody at the window, it shuts itself', async ({ app, lib }) => {
  await lib.api('PUT', '/settings', { blocco_dopo: '1' });
  await app.clock.install();
  await app.open('/');
  await app.clock.fastForward(50_000);
  // somebody is here: the minute starts again
  await app.mouse.move(300, 300);
  await app.clock.fastForward(50_000);
  await app.locator('main h1').waitFor();
  await expect(screen(app)).toHaveCount(0);
  expect((await ask(lib, 'GET', '/books')).status).toBe(200);
  await app.clock.fastForward(70_000);
  await shut(app);
  expect((await ask(lib, 'GET', '/books')).status).toBe(423);
  await open(app);
  await expect(app.locator('main h1')).toBeVisible();
  // «Mai»: the window stays open however long nobody touches it
  await lib.api('PUT', '/settings', { blocco_dopo: '' });
  await app.open('/');
  await app.clock.fastForward(3_600_000);
  await app.locator('main h1').waitFor();
  await expect(screen(app)).toHaveCount(0);
  expect((await ask(lib, 'GET', '/books')).status).toBe(200);
});

// the last one: the library is left waiting, as it must
test('after too many wrong passwords the screen says how long to wait, and the right one waits too', async ({ app, lib }) => {
  await lib.api('POST', '/lock/close');
  await app.clock.install();
  await start(app, lib, '/');
  await shut(app);
  const say = screen(app).locator('[role=alert]'), button = screen(app).getByRole('button', { name: 'Apri' });
  // four wrong ones are only wrong
  for (let i = 0; i < 4; i++) {
    await secret(app).fill('sbagliata ' + i);
    await Promise.all([app.waitForResponse(r => r.url().endsWith('/api/lock/open')), app.keyboard.press('Enter')]);
    await expect(say).toHaveText('Password sbagliata.');
    await expect(button).toBeEnabled();
    await expect(secret(app)).toBeFocused();
  }
  // the fifth starts the wait, and the screen says so at once
  await secret(app).fill('sbagliata ancora');
  await app.keyboard.press('Enter');
  await expect(say).toHaveText('Troppi tentativi sbagliati. Riprova tra un minuto.');
  await expect(button).toBeDisabled();
  const refused = await ask(lib, 'POST', '/lock/open', { password: PASSWORD });
  expect(refused.status).toBe(429);
  expect(refused.body.data.attesa).toBeGreaterThan(0);
  // a window opened now says it at once
  await start(app, lib, '/');
  await shut(app);
  await expect(say).toHaveText('Troppi tentativi sbagliati. Riprova tra un minuto.');
  await expect(button).toBeDisabled();
  // when the wait of the page is over, the button comes back
  await app.clock.fastForward(61_000);
  await expect(button).toBeEnabled();
  await expect(say).toBeHidden();
});
