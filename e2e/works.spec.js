// One work in more than one edition: said while one is added, shown on the page of each, and the person has the last word.
const { AxeBuilder } = require('@axe-core/playwright');
const { test, expect } = require('./lib.js');
test.describe.configure({ mode: 'serial' });
const box = (p, l) => p.getByLabel(l, { exact: true });
const by = nome => [{ nome }];
const ids = {};
/** What a page has in the way of who reads it with a screen reader or sees little, in light and in dark. */
async function clear(app, to) {
  for (const colorScheme of ['dark', 'light']) {
    await app.emulateMedia({ colorScheme });
    await app.open(to);
    // the entrance fades in: half drawn, the colours are not the real ones
    await app.waitForTimeout(150);
    await app.waitForFunction(() => document.getAnimations().every(a => a.playState !== 'running' || a.effect.getComputedTiming().iterations === Infinity));
    const found = (await new AxeBuilder({ page: app }).withTags(['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22aa', 'best-practice']).disableRules(['region']).analyze()).violations;
    expect(found.map(v => `${v.id}: ${v.nodes.slice(0, 3).map(n => n.target.join(' ')).join(' | ')}`), `${to}, ${colorScheme}`).toEqual([]);
  }
}

test('a work that is already here is said while another edition is added, and stops nobody', async ({ app, lib }) => {
  ids.old = (await lib.api('POST', '/books', { titolo: 'Il fu Mattia Pascal', autori: by('Luigi Pirandello'), editori: ['Mondadori'], anno_pubblicazione: 1988 })).id;
  await lib.api('POST', `/books/${ids.old}/readings`, { inizio: '2019-03-01', fine: '2019-03-20' });
  await app.open('/aggiungi');
  await box(app, 'ISBN, titolo o autore').fill('9788807900389');
  await app.keyboard.press('Enter');
  // a quiet line: another edition is a good reason to add, so the button is still there
  await expect(app.locator('.trovato .gia-opera')).toHaveText('Hai già quest’opera: Il fu Mattia Pascal, Mondadori 1988');
  await expect(app.locator('.trovato .gia-opera a')).toHaveAttribute('href', `#/libro/${ids.old}`);
  await expect(app.locator('.trovato')).not.toContainText('Ce l’hai già');
  await app.getByRole('button', { name: 'Aggiungi alla biblioteca' }).click();
  await app.toast('Aggiunto: Il fu Mattia Pascal');
  ids.new = (await lib.api('GET', '/books?q=9788807900389')).items[0].id;
  expect(ids.new).not.toBe(ids.old);
});

test('by hand too: the title and the author are enough, and another title says nothing', async ({ app }) => {
  await app.open('/nuovo');
  await box(app, 'Titolo').fill('Il fu Mattia Pascal');
  // the name written the other way round is the same author
  await app.getByLabel('Nome', { exact: true }).first().fill('Pirandello, Luigi');
  await box(app, 'Sottotitolo').focus();
  await expect(app.locator('form .gia-opera')).toContainText('Hai già quest’opera: Il fu Mattia Pascal, Mondadori 1988 · Altre edizioni: 1');
  await box(app, 'Titolo').fill('Uno, nessuno e centomila');
  await box(app, 'Sottotitolo').focus();
  await expect(app.locator('form .gia-opera')).toHaveCount(0);
});

test('each edition shows the others, where one manages and where one looks; what was read in one is said on the other', async ({ app }) => {
  await app.open(`/libro/${ids.new}`);
  const sec = app.locator('#altre-edizioni');
  await expect(sec.locator('.edizioni li')).toHaveCount(1);
  await expect(sec.locator('.edizioni li')).toContainText('Luigi Pirandello · Mondadori · 1988');
  await expect(sec.locator('.edizioni li .stato')).toHaveText('Letto · 2019');
  await expect(sec.locator('.gia-opera')).toHaveText('Letto in un’altra edizione nel 2019');
  await expect(sec.locator('.edizioni a')).toHaveAttribute('href', `#/libro/${ids.old}`);
  await clear(app, `/libro/${ids.new}`);
  // the edition that was read does not say it of itself
  await app.open(`/libro/${ids.old}`);
  await expect(app.locator('#altre-edizioni .edizioni li')).toHaveCount(1);
  await expect(app.locator('#altre-edizioni .gia-opera')).toHaveCount(0);
  await app.open(`/scheda/${ids.new}`);
  await expect(app.locator('.segni')).toContainText('Letto in un’altra edizione nel 2019');
  const side = app.locator('#s-altre-edizioni');
  await expect(side.getByRole('heading', { name: 'Altre edizioni' })).toBeVisible();
  await expect(side.locator('.edizioni a')).toHaveAttribute('href', `#/scheda/${ids.old}`);
  await clear(app, `/scheda/${ids.new}`);
  // the one that was read shows the other, and says nothing of another reading
  await app.open(`/scheda/${ids.old}`);
  await expect(app.locator('#s-altre-edizioni .edizioni a')).toHaveAttribute('href', `#/scheda/${ids.new}`);
  await expect(app.locator('.dire .stati [aria-pressed=true]')).toHaveText('Letto');
  await expect(app.locator('.palco .dire')).not.toContainText('in un’altra edizione');
});

test('«Non è la stessa opera» parts them, «È la stessa opera di…» joins two that no title would, and both are taken back', async ({ app, lib }) => {
  await app.open(`/libro/${ids.new}`);
  const menu = app.getByRole('group', { name: 'Altro' });
  await app.locator('#altro').click();
  await menu.getByRole('button', { name: 'Non è la stessa opera' }).click();
  await app.toast('Separata dalle altre edizioni: Il fu Mattia Pascal');
  await expect(app.locator('#altre-edizioni .edizioni li')).toHaveCount(0);
  await expect(app.locator('#altre-edizioni')).toContainText('Separata a mano dalle altre edizioni.');
  expect((await lib.api('GET', `/books/${ids.old}/editions`)).items).toEqual([]);
  // with nothing to be parted from, the menu does not offer it
  await app.locator('#altro').click();
  await expect(menu.getByRole('button', { name: 'Non è la stessa opera' })).toHaveCount(0);
  await app.keyboard.press('Escape');
  await app.locator('#toasts').getByRole('button', { name: 'Annulla', exact: true }).click();
  await expect(app.locator('#altre-edizioni .edizioni li')).toHaveCount(1);
  // a translation: nothing in it says it is the same work
  ids.en = (await lib.api('POST', '/books', { titolo: 'The Late Mattia Pascal', autori: by('Luigi Pirandello'), lingua: 'English' })).id;
  await app.open(`/libro/${ids.en}`);
  await expect(app.locator('#altre-edizioni .edizioni li')).toHaveCount(0);
  await app.locator('#altro').click();
  await menu.getByRole('button', { name: 'È la stessa opera di…' }).click();
  const d = app.locator('dialog');
  // nothing chosen: it says so and stays
  await d.getByRole('button', { name: 'Sono la stessa opera' }).click();
  await expect(d.locator('[role=alert]')).toHaveText('Scegli un’altra scheda.');
  await d.getByLabel('Titolo, autore o codice').fill('fu mattia');
  await d.getByRole('option').filter({ hasText: 'Mondadori' }).click();
  await expect(d.locator('#scelta')).toContainText('Il fu Mattia Pascal');
  await d.getByRole('button', { name: 'Sono la stessa opera' }).click();
  await app.toast('Stessa opera: Il fu Mattia Pascal');
  await expect(app.locator('#altre-edizioni .edizioni li')).toHaveCount(2);
  await expect(app.locator('#altre-edizioni')).toContainText('Riunite a mano.');
  // it outlives a change of the item
  await lib.api('PUT', `/books/${ids.en}`, { sottotitolo: 'A novel' });
  expect((await lib.api('GET', `/books/${ids.en}/editions`)).items.map(e => e.id).sort()).toEqual([ids.old, ids.new].sort());
  await app.locator('#toasts').getByRole('button', { name: 'Annulla', exact: true }).click();
  await expect(app.locator('#altre-edizioni .edizioni li')).toHaveCount(0);
  expect((await lib.api('GET', `/books/${ids.new}/editions`)).items.map(e => e.id)).toEqual([ids.old]);
});

test('in «Da sistemare» two editions are not offered to be merged: the question is whether they are one work', async ({ app, lib }) => {
  const a = (await lib.api('POST', '/books', { titolo: 'Il barone rampante', autori: by('Italo Calvino'), editori: ['Einaudi'], anno_pubblicazione: 1957 })).id;
  const b = (await lib.api('POST', '/books', { titolo: 'Il barone rampante', autori: by('Italo Calvino'), editori: ['Mondadori'], anno_pubblicazione: 1993 })).id;
  for (const editori of [['Garzanti'], ['Feltrinelli']]) await lib.api('POST', '/books', { titolo: 'Marcovaldo', autori: by('Italo Calvino'), editori });
  await lib.api('PUT', `/books/${ids.new}/work`, { sola: true });
  await app.open('/sistemare');
  await expect(app.getByRole('heading', { name: 'Stessa opera, edizioni diverse: 2' })).toBeVisible();
  await expect(app.locator('#doppioni')).toHaveCount(0);
  const barone = app.locator('#stesse-opere .doppi').filter({ hasText: 'barone' });
  await expect(barone.locator('li')).toHaveCount(2);
  await expect(barone.getByRole('button')).toHaveText(['È la stessa opera', 'Non è la stessa opera']);
  await clear(app, '/sistemare');
  await barone.getByRole('button', { name: 'È la stessa opera', exact: true }).click();
  await app.toast('Stessa opera: Il barone rampante');
  await expect(app.locator('#stesse-opere .doppi')).toHaveCount(1);
  expect((await lib.api('GET', `/books/${a}/editions`)).fissa).toBe('unita');
  // the other pair is two works: neither shows the other again, and the page has nothing left to ask
  await app.locator('#stesse-opere .doppi').getByRole('button', { name: 'Non è la stessa opera' }).click();
  await app.toast('Opere diverse: Marcovaldo');
  await expect(app.locator('#stesse-opere')).toHaveCount(0);
  expect((await lib.api('GET', `/books/${b}/editions`)).items.map(e => e.id)).toEqual([a]);
  // taken back, the question is there again
  await app.locator('#toasts').getByRole('button', { name: 'Annulla', exact: true }).click();
  await expect(app.getByRole('heading', { name: 'Stessa opera, edizioni diverse: 1' })).toBeVisible();
});

test('read one after the other, a code whose work is here says so beside it', async ({ app, lib }) => {
  await lib.api('PUT', `/books/${ids.new}/work`, { ripristina: [{ id: ids.new, opera_fissa: null }] });
  await lib.api('DELETE', `/books/${ids.new}`);
  await app.open('/aggiungi/raffica');
  const code = app.getByLabel('Codice', { exact: true });
  await code.fill('9788807900389'); await code.press('Enter');
  await expect(app.locator('.letti .ok')).toHaveCount(1);
  await expect(app.locator('.letti .gia-opera')).toContainText('Hai già quest’opera: Il fu Mattia Pascal, Mondadori 1988');
});
