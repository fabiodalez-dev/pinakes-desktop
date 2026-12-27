const { defineConfig } = require('@playwright/test');
const files = require('node:fs').readdirSync(__dirname + '/e2e').filter(f => f.endsWith('.spec.js'));
// A project per file: workers are not shared between projects, so what a file leaves behind is never seen by the next.
// Each file opens a library of its own on its own port, so files can run together.
// On a Mac and on Linux the window is a WebKit one: the pages with most in them are tried there too.
const mac = ['languages', 'access', 'fill', 'books', 'kinds', 'diary', 'home', 'catalogue', 'view', 'menu', 'services', 'groups', 'archives', 'emeroteca', 'network', 'reading', 'share', 'look', 'series', 'loans', 'figures', 'readers', 'borrow', 'linked', 'pocket', 'site', 'digital', 'reader', 'player', 'calibre', 'followed', 'file', 'edit', 'program', 'ereaders', 'news', 'year'].map(n => ({ name: n + '-webkit', testMatch: n + '.spec.js', use: { browserName: 'webkit' } }));
module.exports = defineConfig({ testDir: 'e2e', projects: [...files.map(f => ({ name: f.replace('.spec.js', ''), testMatch: f })), ...mac], workers: process.env.CI ? 3 : 5, timeout: 30000, expect: { timeout: 10000 }, forbidOnly: !!process.env.CI, reporter: 'list', use: { viewport: { width: 1280, height: 860 }, locale: 'it-IT', acceptDownloads: true, trace: 'retain-on-failure' } });
