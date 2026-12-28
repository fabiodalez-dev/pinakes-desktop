// A new library for each file of tests, answered by the recorded catalogues: no network.
const { test: base, expect } = require('@playwright/test');
const { spawn } = require('node:child_process');
const fs = require('node:fs'), os = require('node:os'), path = require('node:path');
const ROOT = path.join(__dirname, '..');

const test = base.extend({
  lib: [async ({ browser }, use, info) => {
    const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'pinakes-e2e-')), port = +(process.env.E2E_PORT || 8420) + info.parallelIndex;
    const exe = path.join(ROOT, 'target', process.env.PROFILE || 'debug', 'pinakes-devserver' + (process.platform === 'win32' ? '.exe' : ''));
    const p = spawn(exe, [port, dir, path.join(ROOT, 'ui')], { env: { ...process.env, PINAKES_CALIBRE: '/nessuno', PINAKES_DISKS: path.join(dir, 'dischi'), PINAKES_FIXTURES: path.join(ROOT, 'core/tests/fixtures') } });
    await new Promise((ok, no) => { p.stdout.on('data', d => /ready/.test(d) && ok()); p.stderr.on('data', d => no(new Error(String(d)))); p.on('exit', c => no(new Error('devserver ' + c))); });
    const url = `http://127.0.0.1:${port}/`;
    const api = async (method, p, body) => { const r = await fetch(url + 'api' + p, { method, body: body && JSON.stringify(body) }); const v = await r.json(); if (!r.ok) throw new Error(`${method} ${p}: ${JSON.stringify(v)}`); return v; };
    if (!info.project.name.startsWith('languages')) await api('PUT', '/settings', { lingua: 'it' });
    await use({ url, api, dir });
    p.removeAllListeners('exit'); p.kill();
    fs.rmSync(dir, { recursive: true, force: true, maxRetries: 5 });
  }, { scope: 'worker' }],
  // a page that writes an error in the console fails its test
  app: async ({ page, lib }, use) => {
    const wrong = [];
    // a page left while it loads aborts its requests: not a defect. WebKit calls a request cut short one refused «due to access control checks», which nothing can refuse to a page asking its own address,
    // and says it as an error of the page: at times of a request that never left, and late on a busy computer. So it is known by the address it names, not by when it comes
    let leaving = false;
    const own = new URL(lib.url).host, cutShort = s => /due to access control checks/.test(s) && s.includes(own);
    page.on('pageerror', e => cutShort(e.message) || wrong.push(e.message));
    page.on('console', m => m.type() === 'error' && !/Failed to load resource/.test(m.text()) && !/ApiError/.test(m.text())
      // the tools of the tests put listeners of their own in the frame of a book, where nothing runs
      && !/Blocked script execution in 'about:srcdoc'/.test(m.text()) && !(leaving && /Failed to fetch|La biblioteca non risponde/.test(m.text())) && !cutShort(m.text()) && wrong.push(m.text()));
    // the long pages are tried with everything open, as they were before their sections closed: the tests of what closes ask for it themselves
    await page.addInitScript(() => { try { if (localStorage.getItem('pinakes-tutto-aperto') == null) localStorage.setItem('pinakes-tutto-aperto', '1'); } catch { /* a blank page keeps nothing */ } });
    page.open = async h => { leaving = true; await page.goto('about:blank'); leaving = false; await page.goto(lib.url + '#' + h); await expect(page.locator('main h1').first()).toBeVisible(); };
    const again = page.reload.bind(page);
    page.reload = async o => { leaving = true; const r = await again(o); leaving = false; return r; };
    page.toast = t => expect(page.locator('#toasts')).toContainText(t);
    page.save_ = async f => { const [d] = await Promise.all([page.waitForEvent('download', { timeout: 15000 }), f()]); return fs.readFileSync(await d.path()); };
    await use(page);
    expect(wrong).toEqual([]);
  },
});
/** How many times lighter one colour is than the other, as WCAG counts it. */
const contrast = (...two) => {
  const [a, b] = two.map(c => c.match(/[\d.]+/g).slice(0, 3).map(v => v / 255).map(v => v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4).reduce((s, v, i) => s + v * [0.2126, 0.7152, 0.0722][i], 0)).sort((x, y) => y - x);
  return (a + 0.05) / (b + 0.05);
};
const sheet = n => path.join(ROOT, 'core/tests/fixtures', n);
/** The engine Playwright has for Linux without a window leaves the box of a date empty: the one of the program is tried by the CI in a window. */
const writesDates = (browserName, headless) => test.skip(browserName === 'webkit' && process.platform === 'linux' && headless, 'no parts of a date to write in');
module.exports = { test, expect, contrast, sheet, writesDates };
