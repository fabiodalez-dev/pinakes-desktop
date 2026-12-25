// Barcodes from the camera and from photographs. The camera is a false one of the browser, which films a drawing of a code.
const { test, expect } = require('./lib.js');
const { chromium } = require('@playwright/test');
const fs = require('node:fs'), path = require('node:path');

/** A picture with some EAN-13 codes in it, drawn by the page. */
const picture = (page, codes, w = 1280, h = 720) => page.evaluate(([codes, w, h]) => {
  const L = ['0001101', '0011001', '0010011', '0111101', '0100011', '0110001', '0101111', '0111011', '0110111', '0001011'];
  const ODD = ['LLLLLL', 'LLGLGG', 'LLGGLG', 'LLGGGL', 'LGLLGG', 'LGGLLG', 'LGGGLL', 'LGLGLG', 'LGLGGL', 'LGGLGL'];
  const flip = s => [...s].map(b => +!+b).join(''), back = s => [...s].reverse().join('');
  const bars = c => '101' + [...c.slice(1, 7)].map((d, i) => ODD[c[0]][i] === 'L' ? L[d] : back(flip(L[d]))).join('') + '01010' + [...c.slice(7)].map(d => flip(L[d])).join('') + '101';
  const k = Object.assign(document.createElement('canvas'), { width: w, height: h }), g = k.getContext('2d');
  g.fillStyle = '#e9e4da'; g.fillRect(0, 0, w, h);
  codes.forEach((c, i) => {
    const x = codes.length > 1 && i % 2 ? w * .55 : codes.length > 1 ? w * .08 : w / 2 - 170, y = (i + .5) * h / codes.length - 70;
    g.fillStyle = '#fff'; g.fillRect(x, y, 380, 140); g.fillStyle = '#111';
    [...bars(c)].forEach((b, n) => { if (b === '1') g.fillRect(x + 36 + n * 3, y + 10, 3, 120); });
  });
  return k.toDataURL('image/jpeg', .92).split(',')[1];
}, [codes, w, h]).then(b => Buffer.from(b, 'base64'));

async function filmed(page, lib, code, info) {
  const jpg = await picture(page, [code]), film = path.join(info.outputDir, `${code}.mjpeg`);
  fs.mkdirSync(info.outputDir, { recursive: true });
  fs.writeFileSync(film, Buffer.concat([jpg, jpg, jpg]));
  const b = await chromium.launch({ args: ['--use-fake-device-for-media-stream', '--use-fake-ui-for-media-stream', `--use-file-for-fake-video-capture=${film}`] });
  const p = await b.newPage({ locale: 'it-IT' });
  return { b, p, open: async h => { await p.goto(lib.url + '#' + h); await expect(p.locator('main h1').first()).toBeVisible(); } };
}

test('the camera reads the code of a book to add, and closes', async ({ app, lib }, info) => {
  await app.open('/aggiungi');
  const { b, p, open } = await filmed(app, lib, '9788806219352', info);
  await open('/aggiungi');
  await p.locator('main').getByRole('button', { name: 'Leggi un codice con la fotocamera' }).click();
  await expect(p.locator('dialog.lettore')).toHaveCount(0);
  await expect(p.locator('main [name=q]')).toHaveValue('9788806219352');
  await p.getByRole('button', { name: 'Aggiungi alla biblioteca' }).click();
  await expect(p.locator('#toasts')).toContainText('Aggiunto:');
  // in the area to look at things the same code opens its book
  await open('/catalogo');
  await p.locator('#trova').getByRole('button', { name: 'Leggi un codice con la fotocamera' }).click();
  await expect(p).toHaveURL(/#\/scheda\/\d+$/);
  await b.close();
});

test('one code after the other: the same one held there is taken once', async ({ app, lib }, info) => {
  await app.open('/aggiungi/raffica');
  const { b, p, open } = await filmed(app, lib, '9780141439518', info);
  await open('/aggiungi/raffica');
  await p.locator('main').getByRole('button', { name: 'Leggi un codice con la fotocamera' }).click();
  await expect(p.locator('dialog.lettore [role=status]')).toContainText('Letti: 1. Ultimo: 9780141439518');
  await p.waitForTimeout(1500);
  await expect(p.locator('dialog.lettore [role=status]')).toContainText('Letti: 1.');
  await p.getByRole('button', { name: 'Ho finito' }).click();
  await expect(p.locator('#letti li')).toHaveCount(1);
  await expect(p.locator('video')).toHaveCount(0);
  await b.close();
});

test('without a camera a photograph of the code will do', async ({ app }) => {
  await app.open('/aggiungi');
  const pic = await picture(app, ['9780261103252']);
  await app.evaluate(() => Object.defineProperty(navigator, 'mediaDevices', { value: undefined, configurable: true }));
  await app.locator('main').getByRole('button', { name: 'Leggi un codice con la fotocamera' }).click();
  const d = app.locator('dialog.lettore');
  await expect(d).toContainText('Qui la fotocamera non si può aprire dal vivo');
  const blank = await picture(app, []);
  await d.locator('[type=file]').setInputFiles({ name: 'vuota.jpg', mimeType: 'image/jpeg', buffer: blank });
  await expect(d).toContainText('Nessun codice trovato in questa foto');
  await d.locator('[type=file]').setInputFiles({ name: 'retro.jpg', mimeType: 'image/jpeg', buffer: pic });
  await expect(d).toHaveCount(0);
  await expect(app.locator('main [name=q]')).toHaveValue('9780261103252');
});

test('the codes of a photograph of many books all go to the queue', async ({ app }) => {
  await app.open('/aggiungi');
  const pic = (await picture(app, ['9788807900389', '9780141439518', '9780880381734'], 2400, 1600)).toString('base64');
  // dropped on the page
  await app.evaluate(async b => {
    const f = new File([await (await fetch('data:image/jpeg;base64,' + b)).blob()], 'scaffale.jpg', { type: 'image/jpeg' }), dt = new DataTransfer();
    dt.items.add(f);
    document.querySelector('#main > div').dispatchEvent(new DragEvent('drop', { dataTransfer: dt, bubbles: true, cancelable: true }));
  }, pic);
  await expect(app).toHaveURL(/raffica$/);
  await app.toast('Codici trovati: 3');
  await expect(app.locator('#letti')).toContainText('Aggiunto');
});

test('the code written on a copy, or on a record, is filled in by the camera button', async ({ app, lib }) => {
  const b = await lib.api('POST', '/books', { titolo: 'Con un codice suo' });
  await app.open(`/libro/${b.id}`);
  const pic = await picture(app, ['5099749534728']);
  await app.evaluate(() => Object.defineProperty(navigator, 'mediaDevices', { value: undefined, configurable: true }));
  await app.getByRole('button', { name: 'Segnala danneggiata o persa' }).click();
  await app.locator('dialog [data-scan]').click();
  await app.locator('dialog.lettore [type=file]').setInputFiles({ name: 'c.jpg', mimeType: 'image/jpeg', buffer: pic });
  await expect(app.locator('dialog [name=etichetta]')).toHaveValue('5099749534728');
});
test('at the desk the codes of a photograph are lent, and the camera says so', async ({ app, lib }) => {
  const isbn = '9788804668237', b = (await lib.api('POST', '/books', { titolo: 'Letto da una foto', isbn13: isbn })).id, p = (await lib.api('POST', '/people', { nome: 'Ada' })).id;
  await app.open('/banco?persona=' + p);
  await app.getByRole('button', { name: 'Fotocamera' }).click();
  const d = app.locator('dialog.lettore');
  // there is no camera here: said first, then the photograph is chosen
  await expect(d).toContainText('Puoi scegliere una foto del codice.');
  await d.locator('input[type=file]').setInputFiles({ name: 'codice.jpg', mimeType: 'image/jpeg', buffer: await picture(app, [isbn]) });
  await expect(d).toContainText('Prestato a Ada');
  expect((await lib.api('GET', '/loans?stato=aperti&libro=' + b)).items).toHaveLength(1);
});
