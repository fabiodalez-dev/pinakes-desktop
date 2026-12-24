const { defineConfig } = require('@playwright/test');
// Each file opens a library of its own on its own port, so files can run together.
module.exports = defineConfig({ testDir: 'e2e', testMatch: '*.spec.js', workers: 3, timeout: 30000, forbidOnly: !!process.env.CI, reporter: 'list', use: { viewport: { width: 1280, height: 860 }, locale: 'it-IT', acceptDownloads: true, trace: 'retain-on-failure' } });
