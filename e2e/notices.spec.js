// What there is to say today: the page of the notices, the bell that counts them, what each one lets do, and what the system is told.
const { test, expect } = require('./lib.js');
test.use({ actionTimeout: 5000 });
const day = n => { const d = new Date(); d.setDate(d.getDate() + n); return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`; };
const book = (lib, titolo) => lib.api('POST', '/books', { titolo });
const row = (app, title) => app.locator('.avvisi li').filter({ hasText: title });
/** The window, as far as the notices go: it answers what the test says, and keeps what it was asked to show. */
const window_ = app => app.addInitScript(() => {
  window.shown = []; window.answer = { system: 'macos', ready: true, own: true, click: false, permission: 'unknown', sent: true };
  window.__TAURI__ = { core: { convertFileSrc: x => x, Channel: class {}, invoke: async (cmd, a) => {
    if (cmd === 'notify_test') { window.shown.push(a); return window.answer; }
    if (cmd !== 'api') return;
    const r = await fetch(a.path, { method: a.method, body: a.body == null ? undefined : JSON.stringify(a.body) });
    return { status: r.status, body: await r.json() };
  } } };
});

test('what there is to say is listed by kind, counted by the bell, and set aside one by one or all together', async ({ app, lib }) => {
  const [a, b, c] = [await book(lib, 'Il nome della rosa'), await book(lib, 'Lessico famigliare'), await book(lib, 'Il barone rampante')];
  await lib.api('POST', '/loans', { libro_id: a.id, persona: 'Marta', data_prestito: day(-20), data_scadenza: day(1) });
  await lib.api('POST', '/loans', { libro_id: b.id, persona: 'Luca', data_prestito: day(-40), data_scadenza: day(-9) });
  await lib.api('POST', '/borrowed', { titolo: 'Atlante delle isole remote', persona: 'Biblioteca civica', dal: day(-25), entro: day(0) });
  await lib.api('POST', '/bookings', { libro_id: c.id, persona: 'Bruno' });
  await app.open('/avvisi');
  await expect(app.locator('main h2')).toHaveText(['Prestiti in scadenza', 'Prestiti scaduti', 'Da restituire ad altri', 'Prenotazioni pronte']);
  await expect(app.locator('.avvisi li')).toHaveCount(4);
  await expect(row(app, 'Il nome della rosa')).toContainText('In prestito a Marta: scade domani.');
  await expect(row(app, 'Atlante delle isole remote')).toContainText('Di Biblioteca civica: da restituire oggi.');
  await expect(row(app, 'Il barone rampante')).toContainText('Bruno aspetta questo titolo: ora è in casa.');
  // the title leads to what the notice is about
  await expect(app.getByRole('link', { name: 'Lessico famigliare', exact: true })).toHaveAttribute('href', /^#\/prestiti\/\d+$/);
  // the number on the bell is what its page shows
  const bell = app.locator('#campana');
  await expect(bell).toHaveAccessibleName('Avvisi da vedere: 4');
  await expect(bell.locator('.n')).toHaveText('4');
  await expect(bell).toHaveAttribute('aria-current', 'page');
  await app.getByRole('button', { name: 'Segna come visto: Il nome della rosa' }).click();
  await expect(app.locator('.avvisi li')).toHaveCount(3);
  await expect(bell.locator('.n')).toHaveText('3');
  await expect(app.getByRole('link', { name: 'Da vedere: 3', exact: true })).toHaveAttribute('aria-current', 'page');
  // set aside is not gone: what is still true stays in the whole list
  await app.getByRole('link', { name: 'Tutti: 4' }).click();
  await expect(app.locator('.avvisi li')).toHaveCount(4);
  await expect(row(app, 'Il nome della rosa')).toContainText('Già visto');
  await expect(row(app, 'Il nome della rosa').getByRole('button', { name: /Segna come visto/ })).toHaveCount(0);
  // the bell is in the menu of every page, and opens what it counts
  await app.open('/libri');
  await expect(bell.locator('.n')).toHaveText('3');
  await expect(bell).not.toHaveAttribute('aria-current');
  await bell.click();
  await expect(app.locator('main h1')).toHaveText('Avvisi');
  await expect(app.locator('.avvisi li')).toHaveCount(3);
  await app.getByRole('button', { name: 'Segna tutti come visti' }).click();
  await expect(app.locator('.vuoto h2')).toHaveText('Nessun avviso da vedere');
  await expect(app.getByRole('button', { name: 'Segna tutti come visti' })).toHaveCount(0);
  await expect(bell).toHaveAccessibleName('Avvisi');
  await expect(bell.locator('.n')).toHaveText('');
  // what the system is told is chosen in the settings
  await expect(app.getByRole('link', { name: 'Impostazioni degli avvisi' })).toHaveAttribute('href', '#/impostazioni?s=avvisi');
});

test('a notice lets do what it asks for, and goes away once it is done', async ({ app, lib }) => {
  const [a, b] = [await book(lib, 'Da prorogare'), await book(lib, 'Da prestare')];
  await lib.api('POST', '/loans', { libro_id: a.id, persona: 'Anna', data_prestito: day(-10), data_scadenza: day(0) });
  await lib.api('POST', '/borrowed', { titolo: 'Suo da rendere', persona: 'Carla', dal: day(-5), entro: day(1) });
  await lib.api('POST', '/bookings', { libro_id: b.id, persona: 'Dario' });
  await app.open('/avvisi');
  await expect(row(app, 'Da prorogare')).toContainText('In prestito a Anna: scade oggi.');
  await app.getByRole('button', { name: 'Proroga: Da prorogare' }).click();
  await expect(app.locator('dialog h2')).toHaveText('Proroga «Da prorogare»');
  await app.locator('dialog').getByLabel('Di quanti giorni').fill('30');
  await app.locator('dialog').getByRole('button', { name: 'Proroga' }).click();
  await expect(row(app, 'Da prorogare')).toHaveCount(0);
  await expect(row(app, 'Suo da rendere')).toContainText('Di Carla: da restituire domani.');
  await app.getByRole('button', { name: 'Segna come restituito: Suo da rendere' }).click();
  await app.toast('Restituito.');
  await expect(row(app, 'Suo da rendere')).toHaveCount(0);
  // whose turn it is gets the item from here, with the name already written
  await app.getByRole('button', { name: 'Presta a Dario: Da prestare' }).click();
  await expect(app.locator('dialog').getByLabel('A chi')).toHaveValue('Dario');
  await app.locator('dialog').getByRole('button', { name: 'Presta', exact: true }).click();
  await expect(row(app, 'Da prestare')).toHaveCount(0);
  expect((await lib.api('GET', '/notices')).items.filter(n => ['Da prorogare', 'Suo da rendere', 'Da prestare'].includes(n.titolo))).toEqual([]);
});

test('the settings: what is chosen is kept, and without the window no notification is promised', async ({ app, lib }) => {
  const b = await book(lib, 'Tra cinque giorni');
  await lib.api('POST', '/loans', { libro_id: b.id, persona: 'Elena', data_prestito: day(-3), data_scadenza: day(5) });
  expect((await lib.api('GET', '/notices')).items.some(n => n.titolo === 'Tra cinque giorni')).toBe(false);
  await app.open('/impostazioni?s=avvisi');
  const box = app.locator('#avvisi');
  await expect(box.getByLabel('Mostra gli avvisi anche come notifiche del computer')).toBeDisabled();
  await expect(box).toContainText('Le notifiche del sistema richiedono l’applicazione installata. Qui resta l’elenco degli avvisi.');
  await expect(box.getByRole('button', { name: 'Prova una notifica' })).toBeDisabled();
  await expect(box.getByLabel('Avvisa di una scadenza')).toHaveValue('2');
  await expect(box.getByLabel('Notifiche a partire dalle')).toHaveValue('09:00');
  await box.getByLabel('Avvisa di una scadenza').selectOption({ label: '7 giorni prima' });
  await expect(box.locator('.f:has([name=avvisi_anticipo]) .accanto')).toHaveText('Salvato');
  await box.getByLabel('Notifiche a partire dalle').selectOption('18:00');
  await expect(box.locator('.f:has([name=avvisi_ora]) .accanto')).toHaveText('Salvato');
  await box.getByLabel('Prestiti scaduti').uncheck();
  await expect(box.locator('label:has([name=tipo_scaduto]) .accanto')).toHaveText('Salvato');
  const s = await lib.api('GET', '/settings');
  expect([s.avvisi, s.avvisi_anticipo, s.avvisi_ora, s.avvisi_tipi]).toEqual([null, '7', '18:00', 'scadenza,-scaduto,rendere,prenotazione,abbonamento,fascicolo,copia,lettura,novita,arrivo,ritardo']);
  // a week ahead is also what the page shows; a kind the system is not told about stays in the list
  const r = await lib.api('GET', '/notices');
  expect(r.items.some(n => n.titolo === 'Tra cinque giorni')).toBe(true);
  expect(r.tipi.find(k => k.id === 'scaduto').acceso).toBe(false);
  await box.getByRole('link', { name: 'Apri gli avvisi' }).click();
  await expect(row(app, 'Tra cinque giorni')).toContainText(/In prestito a Elena: scade il /);
  // what is kept is shown again
  await app.open('/impostazioni?s=avvisi');
  await expect(box.getByLabel('Avvisa di una scadenza')).toHaveValue('7');
  await expect(box.getByLabel('Prestiti scaduti')).not.toBeChecked();
  await expect(box.getByLabel('Prestiti in scadenza')).toBeChecked();
});

test('in the window turning them on sends the first one, and a trial says what happened on each system', async ({ app, lib }) => {
  await window_(app);
  await app.open('/impostazioni?s=avvisi');
  const box = app.locator('#avvisi'), on = box.getByLabel('Mostra gli avvisi anche come notifiche del computer'), said = box.locator('#notifica-esito'), trial = box.getByRole('button', { name: 'Prova una notifica' });
  await expect(box).toContainText('Le notifiche arrivano mentre Pinakes Desktop è aperto.');
  await expect(on).not.toBeChecked();
  expect(await app.evaluate(() => window.shown)).toEqual([]);
  await on.check();
  await expect(said).toHaveText('Notifica inviata. Se non compare: Impostazioni di Sistema › Notifiche › Pinakes Desktop. Con la finestra in primo piano macOS può metterla solo nel Centro notifiche.');
  expect(await app.evaluate(() => window.shown)).toEqual([{ title: 'Notifiche attive', text: 'Gli avvisi di Pinakes Desktop arrivano qui.', open: 'Apri' }]);
  expect((await lib.api('GET', '/settings')).avvisi).toBe('1');
  await expect(app.locator('#avvisi > h2 .stato')).toHaveText('Attive');
  // a system that does not take it: said beside the button, never as an error
  await app.evaluate(() => { window.answer = { system: 'linux', ready: false, own: true, click: true, permission: 'none', sent: false, error: 'org.freedesktop.DBus.Error.ServiceUnknown' }; });
  await trial.click();
  await expect(said).toHaveText('Nessun servizio di notifiche risponde in questa sessione. Gli avvisi restano nella pagina Avvisi.');
  await expect(app.locator('#toasts')).toHaveText('');
  await app.evaluate(() => { window.answer = { system: 'windows', ready: true, own: false, click: true, permission: 'unknown', sent: true }; });
  await trial.click();
  await expect(said).toHaveText('Notifica inviata a nome di Windows PowerShell: il programma non risulta installato.');
  await app.evaluate(() => { window.answer = { system: 'windows', ready: true, own: true, click: true, permission: 'unknown', sent: true }; });
  await trial.click();
  await expect(said).toHaveText('Notifica inviata. Se non compare: Impostazioni › Sistema › Notifiche, e «Non disturbare» spento.');
  expect((await app.evaluate(() => window.shown)).at(-1)).toEqual({ title: 'Notifica di prova', text: 'Gli avvisi di Pinakes Desktop arrivano qui.', open: 'Apri' });
  // turned off again nothing is asked of the system
  const before = (await app.evaluate(() => window.shown)).length;
  await on.uncheck();
  await expect(said).toHaveText('');
  await expect(app.locator('#avvisi > h2 .stato')).toBeHidden();
  expect((await lib.api('GET', '/settings')).avvisi).toBe('');
  expect((await app.evaluate(() => window.shown)).length).toBe(before);
});
