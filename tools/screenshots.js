// Ten screens of the library made by tools/sample-library.py: node tools/screenshots.js <folder> [http://127.0.0.1:8460]
const { chromium } = require('@playwright/test');
const D = process.argv[2], S = process.argv[3] || 'http://127.0.0.1:8460', U = S + '/#';
(async () => {
  const b = await chromium.launch(), p = await (await b.newContext({ viewport: { width: 1280, height: 860 }, locale: 'it-IT', deviceScaleFactor: 1.5 })).newPage();
  const wrong = []; p.on('pageerror', e => wrong.push(e.message));
  const list = await (await fetch(S + '/api/books?per=50')).json(), id = t => list.items.find(x => x.titolo.includes(t)).id;
  const go = async (n, h, f) => { try { await p.goto('about:blank'); await p.goto(U + h); await p.locator('main h1').first().waitFor({ timeout: 8000 }); if (f) await f(); await p.waitForTimeout(600); await p.screenshot({ path: `${D}/${n}.png` }); } catch (e) { process.exitCode = 1; console.log(n, e.message.split('\n')[0]); } };
  await go('01-panoramica', '/'); await go('02-collezione', '/libri'); await go('03-libro', '/libro/' + id('signore degli'));
  await go('04-disco', '/libro/' + id('Abbey')); await go('05-film', '/libro/' + id('dolce vita'));
  await go('06-cerca-un-disco', '/aggiungi?tipo=disco', async () => { await p.locator('input[name=q]').fill('Rumours Fleetwood Mac'); await p.keyboard.press('Enter'); await p.locator('#ris img, #ris li, #ris tr').first().waitFor({ timeout: 20000 }); });
  await go('07-prestiti', '/prestiti'); await go('08-mensola', '/scaffali/' + (await (await fetch(S + '/api/shelves')).json()).items.find(s => s.tipo === 'mensola').id);
  await go('09-importa-esporta', '/scambio');
  await go('10-impostazioni-token', '/impostazioni?s=servizi', () => p.locator('[name=discogs_token]').scrollIntoViewIfNeeded());
  console.log('errors', wrong); await b.close();
})();
