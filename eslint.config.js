// Only what breaks a page: a name that was never imported, a value never used by mistake.
const globals = require('globals');
module.exports = [
  { files: ['ui/js/**/*.js'], languageOptions: { sourceType: 'module', globals: { ...globals.browser } }, rules: { 'no-undef': 'error', 'no-unused-vars': ['error', { args: 'none', caughtErrors: 'none' }], 'no-dupe-keys': 'error', 'no-unreachable': 'error', 'no-const-assign': 'error' } },
];
