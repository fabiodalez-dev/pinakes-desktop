// One field to go anywhere: every page, a few things done at once, and what the library holds. With it the keys of the whole program, which
// are one table with the help that lists them, and the panel of what was done and can still be taken back.
import { $, $$, api, backup, by, count, fail, frameTheme, get, h, icon, inside, locale, operations, plural, put, shelf, t, today, toast, undo, undoWord, writing } from './lib.js';

/** The key that goes with K and Z, as the keyboard one is at has it. */
export const MAC = /Mac|iP(hone|ad|od)/.test(navigator.platform), MOD = MAC ? '⌘' : 'Ctrl+';
let app = null;
/** What the application lends: its table of pages, its menu, and how it goes from one page to another. */
export const setup = a => { app = a; };
const here = () => location.hash.slice(1).split('?')[0] || '/', front = () => app.looks(here()), reading = () => document.body.classList.contains('leggi');

const extra = new Map();
/**
 * Adds something to do to the palette. Any module calls it once, when it is read.
 * `id`: a name of its own, by which a recent choice is remembered. `title`: what is read in the list. `hint`: a few words beside it, optional.
 * `words`: other words it is found by, optional. The three are texts or, better, functions that give them: a module is read before the language is known.
 * `run`: what it does once chosen, with the palette already closed. `when`: optional, `({ consulta }) => true` where it is offered;
 * without it, in Gestisci alone and only to who may change the library.
 *
 *   command({ id: 'resoconto', title: () => t('Resoconto'), hint: () => t('Statistiche'), words: () => t('anno riepilogo'), run: () => go('/statistiche/resoconto') });
 */
export function command({ id, title, hint, words, run, when }) { extra.set(id, { id, title, hint, words, run, when }); }
const said = x => typeof x === 'function' ? x() : x ?? '';

// ---- The pages. They come from the table of the routes, so that a new one is listed by itself; here is only how each is called.

/** The addresses a route answers without being told a number or a name: what can be opened from anywhere. */
function ways(source) {
  let i = 0; const s = source.replace(/^\^/, '').replace(/\$$/, '');
  const seq = () => {
    let out = [''];
    while (i < s.length && s[i] !== '|' && s[i] !== ')') {
      let part;
      if (s[i] === '(') { i++; if (s.startsWith('?:', i)) i += 2; part = alt(); i++; }
      else if (s[i] === '\\' && s[i + 1] === '/') { part = ['/']; i += 2; }
      else if (/[\w-]/.test(s[i])) part = [s[i++]];
      // anything else stands for what is not known beforehand: this branch is no address
      else { part = []; i += s[i] === '\\' ? 2 : 1; if (s[i - 1] === '[') while (i < s.length && s[i - 1] !== ']') i++; }
      if (s[i] === '?') { i++; part = ['', ...part]; } else if (s[i] === '+' || s[i] === '*') { i++; part = []; }
      out = out.flatMap(a => part.map(b => a + b));
    }
    return out;
  };
  const alt = () => { const l = [...seq()]; while (s[i] === '|') { i++; l.push(...seq()); } return l; };
  return alt();
}
const paths = () => [...new Set(app.routes.flatMap(([r]) => ways(r.source)))];
/**
 * The name of each page, as its own title says it, and other words it is looked for by. The third is the page it stands under, where the menu does not say.
 * A page added to the routes and not here is listed under its address: `e2e/palette.spec.js` names the ones that are missing.
 */
const PAGES = () => ({
  '/': [t('Panoramica'), t('inizio home riepilogo')], '/libri': [t('Collezione'), t('titoli elenco tutto')], '/desideri': [t('Desideri'), t('acquisti regali lista')],
  '/aggiungi': [t('Aggiungi'), t('nuovo inserire ISBN')], '/aggiungi/raffica': [t('Aggiungi a raffica'), t('molti codici di seguito')], '/aggiungi/scaffale': [t('Da una foto dello scaffale'), t('dorsi fotografia')],
  '/aggiungi/file': [t('Aggiungi da file digitali'), 'ebook epub pdf mp3'], '/aggiungi/calibre': [t('Importa da Calibre'), '', '/scambio'], '/aggiungi/cartelle': [t('Cartelle seguite'), '', '/scambio'], '/nuovo': [t('Inserisci a mano'), t('nuova scheda senza codice')],
  '/aggiungi/evidenziazioni': [t('Evidenziazioni da Kindle o Kobo'), 'highlights clippings', '/scambio'], '/testo': [t('Nel testo dei libri'), 'epub pdf'],
  '/raccolte': [t('Raccolte'), t('elenchi liste')], '/collane': [t('Collane'), t('saghe volumi')], '/archivio/collane': [t('Elenco e unione'), t('doppioni unire')],
  '/prestiti': [t('Prestiti'), t('prestati scadenze restituzioni')], '/prestiti/attese': [t('Prenotazioni'), t('attese code')], '/prestiti/calendario': [t('Calendario dei prestiti'), t('mese scadenze')], '/prestiti/presi': [t('Ricevuti in prestito'), t('presi da altri')],
  '/persone': [t('Persone'), t('amici contatti')], '/banco': [t('Presta e riprendi'), t('codici prestare restituire')], '/amici': [t('Biblioteche di amici'), '', '/prestiti'],
  '/archivi': [t('Archivi'), t('fondi lettere')], '/archivi/soggetti': [t('Persone ed enti'), ''], '/archivi/attivita': [t('Attività'), ''], '/archivi/luoghi': [t('Luoghi'), ''], '/archivi/nuova': [t('Nuovo fondo'), ''],
  '/emeroteca': [t('Emeroteca'), t('periodici testate fascicoli')], '/emeroteca/articoli': [t('Articoli'), ''], '/emeroteca/mancano': [t('Mancano'), t('fascicoli mancanti lacune')], '/emeroteca/abbonamenti': [t('Abbonamenti'), ''],
  '/emeroteca/nuova': [t('Nuova testata'), ''], '/emeroteca/fascicolo/nuovo': [t('Nuovo fascicolo'), ''], '/emeroteca/articolo/nuovo': [t('Nuovo articolo'), ''],
  '/archivio/autori': [t('Autori'), t('scrittori nomi')], '/archivio/editori': [t('Editori'), ''], '/archivio/generi': [t('Generi'), t('categorie classificazione')], '/archivio/tag': [t('Tag'), t('etichette parole chiave'), '/archivio/generi'],
  '/scaffali': [t('Scaffali'), t('posti stanze mensole')], '/scaffali/sposta': [t('Sposta leggendo i codici'), t('spostare trasloco')], '/trasloco': [t('Trasloco'), t('scatole traslocare casa nuova'), '/scaffali'], '/trasloco/arrivo': [t('Giorno dell’arrivo'), t('scatole arrivate'), '/scaffali'], '/sistemare': [t('Da sistemare'), t('copertine incompleti')],
  '/statistiche': [t('Statistiche'), t('numeri grafici conteggi')], '/statistiche/letture': [t('Letture'), ''], '/statistiche/resoconto': [t('Resoconto'), t('anno riepilogo')], '/statistiche/arrivi': [t('Arrivi e spese'), ''], '/statistiche/spesa': [t('Spesa e budget'), t('soldi acquisti mese anno negozi')],
  '/statistiche/prestiti': [t('Prestiti'), ''], '/statistiche/collane': [t('Collane'), ''], '/statistiche/schede': [t('Schede da completare'), ''],
  '/scambio': [t('Importa ed esporta'), t('CSV copia di sicurezza backup ripristino')], '/pagina': [t('La pagina pubblica'), t('sito vetrina pubblicare'), '/scambio'],
  '/avvisi': [t('Avvisi'), t('scadenze promemoria notifiche')], '/novita': [t('Novità'), t('uscite titoli nuovi autori collane seguiti'), '/archivio/autori'],'/impostazioni': [t('Impostazioni'), t('preferenze opzioni tema')], '/cestino': [t('Cestino'), t('eliminati recuperare')], '/usciti': [t('Usciti'), t('venduti regalati donati persi')], '/tipi': [t('Tipi e campi'), t('campi personalizzati')], '/estensioni': [t('Estensioni'), 'plugin', '/impostazioni'],
  '/collegati': [t('Servizi collegati'), 'mastodon jellyfin', '/impostazioni'], '/collegati/jellyfin': [t('Confronto con Jellyfin'), '', '/impostazioni'], '/notizie': [t('Notizie'), 'feed rss', '/impostazioni'], '/dispositivi': [t('Lettori e dispositivi'), 'e-reader kindle kobo', '/impostazioni'],
  '/catalogo': [t('Catalogo'), t('scaffale copertine sfogliare')], '/catalogo/desideri': [t('Desideri'), ''], '/catalogo/tasca': [t('In tasca'), t('telefono copia da portare')],
  '/catalogo/prossimi': [t('Prossime letture'), t('coda da leggere')], '/catalogo/citazioni': [t('Citazioni'), t('frasi sottolineature')], '/catalogo/pausa': [t('In pausa'), ''], '/catalogo/scopri': [t('Scopri'), t('suggerimenti cosa leggere')],
});
/** What stays with the computer of the library: files, keys, copies and what it calls with them (`core/src/home.rs` shuts them to the network). */
const COMPUTER = ['/impostazioni', '/cestino', '/tipi', '/scambio', '/pagina', '/amici', '/estensioni', '/collegati', '/collegati/jellyfin', '/notizie', '/dispositivi', '/aggiungi/calibre', '/aggiungi/cartelle', '/aggiungi/evidenziazioni', '/testo', '/catalogo/testo', '/avvisi', '/novita'];
/** The page of the small window of the icon (quick.js): it stands without the menu, and is not a place to go to from here. */
const SMALL = '/rapida';
/** Pages that are there only for somebody: as the header of Consulta decides them. */
const personal = () => !inside.is || !!inside.name, FOR = { '/catalogo/desideri': () => inside.looks && !!inside.name, '/catalogo/tasca': () => inside.is, '/catalogo/prossimi': personal, '/catalogo/citazioni': personal, '/catalogo/pausa': personal, '/catalogo/scopri': personal };
/** The same list in the other area, where there is one. */
const twin = p => p.startsWith('/catalogo/') ? p.slice(9).replace(/^\/(autori|editori|generi)$/, '/archivio/$1') : '';
const named = (names, p) => names[p] ?? names[twin(p)];
/** The pages that have no name yet: for the test that keeps the table whole. */
export const unnamed = () => { const names = PAGES(); return paths().filter(p => p !== '/archivio' && p !== SMALL && !named(names, p)); };

/** The pages one may open from where one is. In Consulta the ones of Consulta; in Gestisci its own, and what only Consulta has. */
function pages(look) {
  const names = PAGES(), all = paths(), menu = app.menu().filter(Boolean), parts = app.parts();
  const open = p => p !== '/archivio' && p !== SMALL && app.allowed(p) && !(inside.is && COMPUTER.includes(p)) && (FOR[p]?.() ?? true);
  const shown = p => {
    if (!open(p)) return false;
    // the header of Consulta leaves out what has nothing in it
    if (look) { const part = p.match(/^\/catalogo\/(autori|editori|generi|raccolte|collane|archivi|emeroteca)/)?.[1]; return app.looks(p) && (!part || !!parts[part]); }
    return !app.looks(p) || !(all.includes(twin(p)) && open(twin(p)));
  };
  const entry = p => {
    const n = named(names, p), at = menu.find(m => m[0] === p), up = n?.[2] ?? menu.find(m => app.under(m[0], p))?.[0];
    const hint = app.looks(p) ? (FOR[p] === personal ? t('Lettura') : t('Consulta')) : at ? at[3] : up ? names[up]?.[0] ?? '' : t('Gestisci');
    return { id: 'p:' + p, title: n?.[0] ?? p.slice(1).split('/').map(w => w[0].toUpperCase() + w.slice(1)).join(' · '), hint, words: n?.[1] ?? '', ic: menu.find(m => app.under(m[0], n?.[2] ?? p))?.[1] ?? 'giu', run: () => app.go(p) };
  };
  // as the menu has them, then the others
  const order = p => { const i = menu.findIndex(m => m[0] === p); return i < 0 ? menu.length : i; };
  return all.filter(shown).sort((a, b) => order(a) - order(b)).map(entry);
}

// ---- What is done at once.

/** A code read from the back of a book: the page that adds takes it as if it had been written there. */
async function addByCode(c) {
  const at = () => $('#main form.barra input[name=q][data-primo]');
  let f = location.hash === '#/aggiungi' ? at() : null;
  if (!f) { const old = at(); app.go('/aggiungi'); for (let n = 0; n < 150 && !((f = at()) && f !== old && location.hash === '#/aggiungi'); n++) await new Promise(r => setTimeout(r, 20)); }
  if (f) { f.value = c; f.form.requestSubmit(); }
}
/** The whole library in one file, now: in the folder of the copies when there is one, or else where the person says. */
async function copyNow() {
  try {
    const [own, s] = await Promise.all([get('/digital'), get('/settings')]);
    if (s.cartella_copie) await api('POST', '/copies/external', { ora: true });
    else { if (!await backup(own.file && s.copia_digitali !== 'no')) return; await api('PUT', '/settings', { ultimo_backup: today() }); }
    toast(t('Copia salvata.'));
    if (['/', '/scambio'].includes(here())) app.redraw();
  } catch (e) { fail(e); }
}
async function theme(tema) {
  try {
    await api('PUT', '/settings', { tema }); window.aspetto(await get('/settings'));
    // the frame of the window is not the library: if it does not follow, the choice is kept all the same
    await Promise.resolve(frameTheme(tema)).catch(e => console.error(e));
    if (here() === '/impostazioni') app.redraw();
  } catch (e) { fail(e); }
}
const CODE = /^[\dXx][\dXx\s-]{6,16}$/;
function actions(look, q) {
  const manages = !inside.looks, own = !inside.is, l = [], add = (id, title, hint, words, ic, run) => l.push({ id: id && 'a:' + id, title, hint, words, ic, run });
  if (!look && manages) {
    // what was written is a code: nothing else is meant by it
    if (CODE.test(q)) { const c = q.replace(/[\s-]/g, ''); add('', t('Aggiungi con il codice {c}', { c }), '', c + ' ' + q, 'piu', () => addByCode(c)); }
    const last = operations()[0];
    if (last) add('', t('Annulla: {t}', { t: last.label }), `${MOD}Z`, t('annullare tornare indietro'), 'annulla', () => { undo(); });
    const kinds = Object.entries(app.kinds()).filter(([k]) => k), one = ([k, [name, ic, title]]) => add('aggiungi:' + k, title, title === t('Aggiungi') ? name : '', name, ic, () => app.go(['libro', 'disco', 'dvd', 'fumetto', 'videogioco', 'gioco'].includes(k) ? '/aggiungi' + (k === 'libro' ? '' : '?tipo=' + k) : '/nuovo?tipo=' + k));
    // books first, as everywhere; the other kinds of item close the list
    kinds.slice(0, 1).forEach(one);
    add('codice', t('Aggiungi con un codice'), 'ISBN, EAN', t('barre lettore fotocamera'), 'camera', () => app.go('/aggiungi'));
    if (own) add('copia', t('Fai una copia adesso'), t('Copia di sicurezza'), t('backup salvare tutto'), 'file', copyNow);
    if (own) for (const [v, name, ic] of [['scuro', t('Scuro'), 'luna'], ['chiaro', t('Chiaro'), 'sole'], ['', t('Come il sistema'), 'sole']]) add('tema:' + v, `${t('Tema')}: ${name}`, '', t('aspetto colori notte giorno'), ic, () => theme(v));
    add('ultime', t('Ultime operazioni'), '', t('annullare cronologia'), 'annulla', () => lastOperations());
    kinds.slice(1).forEach(one);
  }
  const other = $(`#aree:not([hidden]) a[data-area="${look ? 'gestione' : 'consulta'}"]`);
  if (other) add('area', look ? t('Vai a Gestisci') : t('Vai a Consulta'), '', t('area cambiare'), 'giu', () => other.click());
  add('tasti', t('Tasti rapidi'), '?', t('tastiera scorciatoie aiuto'), 'tasti', () => help());
  for (const c of extra.values()) if (c.when ? c.when({ consulta: look }) : !look && manages) l.push({ id: 'c:' + c.id, title: said(c.title), hint: said(c.hint), words: said(c.words), ic: 'lampo', run: c.run });
  return l;
}

// ---- What the library holds: asked only once something is written, and a few of each kind.

const fold = s => String(s ?? '').normalize('NFD').replace(/\p{M}/gu, '').toLowerCase(), wordsOf = s => fold(s).split(/[^\p{L}\p{N}]+/u).filter(Boolean);
async function library(q, look) {
  const tokens = wordsOf(q), has = name => { const n = fold(name); return tokens.every(k => n.includes(k)); }, to = (path, k, v) => `${path}?${k}=${encodeURIComponent(v)}`, list = look ? '/catalogo' : '/libri';
  const titles = n => plural(n, '{n} titolo', '{n} titoli'), few = (l, n = 3) => l.slice(0, n);
  // a kind that does not answer leaves the others where they are
  const group = (name, asked, all) => asked.then(([items, more]) => ({ name, items: [...items.map(x => ({ ...x, lib: true, run: () => app.go(x.to) })), ...(more && all ? [{ title: t('Vedi tutti'), hint: '', ic: 'cerca', lib: true, run: () => app.go(all) }] : [])] }), () => ({ name, items: [] }));
  const names = (kind, k, ic) => get('/' + kind, { q, solo: 'nome' }).then(r => { const l = few(r.items.filter(x => x.in_casa)); return [l.map(x => ({ id: `${k}:${x.id}`, title: x.pseudonimo || x.nome, hint: titles(x.in_casa), to: to(list, k, x.id), ic })), r.items.length > l.length && !look || r.items.filter(x => x.in_casa).length > l.length]; });
  const asks = [
    group(t('Titoli'), get('/books', { q, desiderata: 0, per: 4 }).then(r => [r.items.map(b => ({ id: 'libro:' + b.id, title: b.titolo, hint: [by(b), b.anno_pubblicazione].filter(Boolean).join(' · '), to: (look ? '/scheda/' : '/libro/') + b.id, ic: 'libri' })), r.total > r.items.length]), to(list, 'q', q)),
    group(t('Autori'), names('authors', 'autore', 'gente'), to(look ? '/catalogo/autori' : '/archivio/autori', 'q', q)),
    group(t('Editori'), names('publishers', 'editore', 'casa_editrice'), to(look ? '/catalogo/editori' : '/archivio/editori', 'q', q)),
    group(t('Collane'), get('/series/tree', { tutte: 1 }).then(r => { const l = r.items.filter(x => has(x.nome) && (!look || x.in_casa)); return [few(l).map(x => ({ id: 'serie:' + x.id, title: x.nome, hint: x.sopra_nome ?? '', to: (look ? '/catalogo' : '') + '/serie/' + x.id, ic: 'collane' })), l.length > 3]; }), to(look ? '/catalogo/collane' : '/collane', 'q', q)),
    group(t('Raccolte'), get('/collections').then(r => { const l = r.items.filter(x => has(x.nome)); return [few(l, look ? 3 : 6).map(x => ({ id: 'raccolta:' + x.id, title: x.nome, hint: '', to: (look ? '/catalogo' : '') + '/raccolta/' + x.id, ic: 'pila' })), l.length > 3]; }), look ? to('/catalogo/raccolte', 'q', q) : ''),
  ];
  // places and tags are not told to who only looks; people are of who lends
  if (!inside.looks) asks.push(group(t('Scaffali'), get('/shelves', { q, solo: 'nome' }).then(r => [few(r.items, 4).map(x => ({ id: 'posto:' + x.id, title: shelf(x), hint: '', to: look ? to('/catalogo', 'posizione', x.id) : '/scaffali/' + x.id, ic: 'luogo' })), false]), ''));
  if (!look && (!inside.looks || inside.lends)) asks.push(group(t('Persone'), get('/people', { q }).then(r => [few(r.items).map(x => ({ id: 'persona:' + x.id, title: x.nome, hint: '', to: '/persone/' + x.id, ic: 'gente' })), r.items.length > 3]), to('/persone', 'q', q)));
  if (!look && !inside.looks) asks.push(group(t('Tag'), get('/tags', { q }).then(r => [few(r.items).map(x => ({ id: 'tag:' + x.id, title: x.nome, hint: '', to: to('/libri', 'tag', x.id), ic: 'tag' })), r.items.length > 3]), to('/archivio/tag', 'q', q)));
  return Promise.all(asks);
}

// ---- Finding by what is written: no accents, no capitals, the words in any order; a letter wrong does not hide a page.

/** How far two words are: letters changed, missing, added or swapped with the next. */
function far(a, b) {
  let two = [], one = Array.from({ length: b.length + 1 }, (_, j) => j);
  for (let i = 1; i <= a.length; i++) {
    const row = [i];
    for (let j = 1; j <= b.length; j++) row[j] = Math.min(one[j] + 1, row[j - 1] + 1, one[j - 1] + (a[i - 1] !== b[j - 1]), i > 1 && j > 1 && a[i - 1] === b[j - 2] && a[i - 2] === b[j - 1] ? two[j - 2] + 1 : Infinity);
    two = one; one = row;
  }
  return one[b.length];
}
/** One letter wrong in a word of four, two in a longer one; and the word may still be half written. */
const near = (k, w) => k.length >= 4 && [k.length - 1, k.length, k.length + 1].some(n => far(k, w.slice(0, n)) <= (k.length >= 7 ? 2 : 1));
/** One or two letters of an alphabet: «il», «di», «a». Where every sign is a word, as in Chinese, two of them are already a name. */
const brief = k => k.length < 3 && !/[\p{Script=Han}\p{Script=Hiragana}\p{Script=Katakana}\p{Script=Hangul}]/u.test(k);
/** How well an entry answers the words: nothing if one of them is nowhere in it. The title counts more than what stands beside it. */
function score(all, e) {
  const title = wordsOf(e.title), rest = wordsOf(`${e.hint} ${e.words}`), whole = fold(`${e.title} ${e.hint} ${e.words}`);
  // the little words are in every title and say nothing: beside longer ones they are left out, alone they are the beginning of a word being written
  const long = all.filter(k => !brief(k)), tokens = long.length ? long : all, begun = (l, k) => l.some(w => !brief(w) && w.startsWith(k));
  let sum = 0;
  for (const k of tokens) {
    const s = brief(k) ? begun(title, k) ? 5 : begun(rest, k) ? 3 : 0 : title.includes(k) ? 6 : title.some(w => w.startsWith(k)) ? 5 : rest.some(w => w.startsWith(k)) ? 3 : whole.includes(k) ? 2 : [...title, ...rest].some(w => near(k, w)) ? 1 : 0;
    if (!s) return 0;
    sum += s;
  }
  return sum + (title[0]?.startsWith(tokens[0]) ? 1 : 0);
}

// ---- What was chosen lately comes first, while nothing is written.

const RECENT = 'pinakes-recenti';
const recent = () => { try { return JSON.parse(localStorage.getItem(RECENT)) || []; } catch { return []; } };
function remember(e) {
  if (!e.id) return;
  // a page or an action is known by its name alone, and says its words in the language of the day; a title of the library is kept as it was read
  const r = e.lib ? { id: e.id, title: e.title, hint: e.hint, ic: e.ic, to: e.to, look: front() } : { id: e.id };
  try { localStorage.setItem(RECENT, JSON.stringify([r, ...recent().filter(x => x.id !== e.id)].slice(0, 8))); } catch { /* a window that keeps nothing */ }
}
/** Another library, or another person in front of it: what was chosen before says nothing of them. */
export const forgetRecent = () => { try { localStorage.removeItem(RECENT); } catch { /* as above */ } };

/** The groups that need no answer from the library, for what is written: recent choices and everything when it is nothing. */
function local(q, look) {
  const tokens = wordsOf(q), p = pages(look), a = actions(look, q.trim());
  if (!tokens.length) {
    const all = [...p, ...a], last = recent().map(r => r.to ? r.look === look && app.allowed(r.to.split('?')[0]) ? { ...r, lib: true, run: () => app.go(r.to) } : null : all.find(e => e.id === r.id)).filter(Boolean).slice(0, 5), rest = l => l.filter(e => !last.includes(e));
    return [{ name: t('Recenti'), items: last }, { name: t('Azioni'), items: rest(a) }, { name: t('Pagine'), items: rest(p) }];
  }
  const best = (l, n) => l.map(e => [score(tokens, e), e]).filter(x => x[0]).sort((x, y) => y[0] - x[0]).slice(0, n), top = l => l[0]?.[0] ?? 0;
  const bp = best(p, 7), ba = best(a, 6), groups = [[t('Pagine'), bp], [t('Azioni'), ba]];
  // the better answer first; a code is an action before it is anything else
  if (top(ba) > top(bp) || ba.length && CODE.test(q.trim())) groups.reverse();
  return groups.map(([name, l]) => ({ name, items: l.map(x => x[1]) }));
}

/** A dialog made when it is wanted, which leaves nothing behind; the keyboard goes back where it was. */
function modal(d, from = document.activeElement) {
  document.body.append(d);
  // the event of closing comes a moment late: by then the keyboard may be in another dialog, or in the first field of the page just opened
  d.addEventListener('close', () => { d.remove(); if (document.activeElement === document.body) (from?.isConnected && from !== document.body ? from : $('#main'))?.focus({ preventScroll: true }); });
  d.showModal();
  return d;
}
/** The dialog of that name, if it is open. One that is closing is no longer there for who asks again at once. */
const live = id => { const d = $('#' + id); if (d && !d.open) d.remove(); return d?.open ? d : null; };

/** Opens the palette, or closes it if it is open. `from`: the button that was pressed, which a WebKit window does not give the keyboard to by itself. */
export function palette(from) {
  if (!app) return;
  const old = live('tavolozza');
  if (old) return old.close();
  const look = front(), words = t('Cerca o vai a…');
  const d = put(document.createElement('dialog'), h`<div class="tv-campo">${icon('cerca')}<input type="text" role="combobox" aria-label="${words}" placeholder="${words}" aria-expanded="true" aria-controls="tv-lista" aria-autocomplete="list" aria-haspopup="listbox" autocomplete="off" autocapitalize="off" spellcheck="false" enterkeyhint="go"><button type="button" class="b q ico" aria-label="${t('Chiudi')}" title="${t('Chiudi')} (Esc)">${icon('x')}</button></div>
    <div id="tv-lista" role="listbox" aria-label="${words}"></div><p class="tv-niente" hidden>${t('Nessun risultato')}</p><p class="sr" role="status"></p>
    <p class="tv-piede" aria-hidden="true"><span><kbd>↑</kbd><kbd>↓</kbd>${t('Scegli')}</span><span><kbd>↵</kbd>${t('Apri')}</span><span><kbd>Esc</kbd>${t('Chiudi')}</span></p>`);
  d.id = 'tavolozza'; d.setAttribute('aria-label', words);
  const field = $('input', d), list = $('#tv-lista', d), none = $('.tv-niente', d), status = $('[role=status]', d);
  let groups = [], found = [], flat = [], on = 0, turn = 0, timer = 0, waiting = null, ask = null;
  const mark = follow => {
    $$('[role=option]', list).forEach((o, i) => o.setAttribute('aria-selected', String(i === on)));
    if (flat.length) field.setAttribute('aria-activedescendant', 'tv-o' + on); else field.removeAttribute('aria-activedescendant');
    // the first one is shown with the name of its group above it
    if (follow) { if (on) $('#tv-o' + on, list)?.scrollIntoView({ block: 'nearest' }); else list.scrollTop = 0; }
  };
  /** `settled`: nothing more is on its way, and how many there are can be said. */
  const draw = settled => {
    const shown = [...groups, ...found].filter(g => g.items.length); let n = 0;
    flat = shown.flatMap(g => g.items); on = Math.min(on, Math.max(0, flat.length - 1));
    put(list, shown.map((g, i) => h`<div role="group" aria-labelledby="tv-g${i}"><div class="capo" id="tv-g${i}">${g.name}</div>${g.items.map(e => h`<div role="option" id="tv-o${n++}" aria-selected="false">${icon(e.ic)}<span>${e.title}</span>${e.hint ? h`<small>${e.hint}</small>` : ''}</div>`)}</div>`));
    list.hidden = !flat.length; field.setAttribute('aria-expanded', String(!!flat.length)); list.setAttribute('aria-busy', String(!settled));
    none.hidden = !settled || !!flat.length;
    if (settled) status.textContent = flat.length ? t('Risultati: {n}', { n: count(flat.length) }) : t('Nessun risultato');
    mark(true);
  };
  const search = () => {
    const q = field.value.trim(), me = ++turn;
    groups = local(q, look); on = 0; clearTimeout(timer); ask = null;
    if (fold(q).replace(/[^\p{L}\p{N}]/gu, '').length < 2) { found = []; waiting = null; return draw(true); }
    // what was found for the words of before stays in its place until the new answer: nothing jumps while one writes
    draw(false);
    waiting = new Promise(done => {
      // an answer that comes after another question was asked is of no use
      ask = () => { ask = null; clearTimeout(timer); library(q, look).then(r => { if (me === turn && d.isConnected) { found = r; waiting = null; draw(true); } done(); }); };
      timer = setTimeout(() => ask?.(), 180);
    });
  };
  const run = async () => {
    // what is on the list of the library may still be of the words of before: Enter waits for the answer rather than open the wrong thing
    if (waiting && (!flat[on] || flat[on].lib)) { ask?.(); await waiting; }
    const e = flat[on];
    if (!e || !d.isConnected) return;
    remember(e); d.close();
    try { await e.run(); } catch (x) { fail(x); }
  };
  field.oninput = search;
  field.onkeydown = e => {
    const to = { ArrowDown: on + 1, ArrowUp: on - 1, Home: 0, End: flat.length - 1 }[e.key];
    if (e.key === 'Enter') { e.preventDefault(); run(); }
    else if (to !== undefined && flat.length && !e.altKey && !e.metaKey && !e.ctrlKey && !e.shiftKey) { e.preventDefault(); on = (to + flat.length) % flat.length; mark(true); }
  };
  // the keyboard stays in the palette: the field and the button that closes it
  d.addEventListener('keydown', e => { if (e.key === 'Tab') { e.preventDefault(); (document.activeElement === field ? $('button', d) : field).focus(); } });
  list.addEventListener('pointermove', e => { const i = $$('[role=option]', list).indexOf(e.target.closest('[role=option]')); if (i >= 0 && i !== on) { on = i; mark(false); } });
  // a press on the list must not take the keyboard away from the field
  list.addEventListener('mousedown', e => e.preventDefault());
  list.addEventListener('click', e => { const i = $$('[role=option]', list).indexOf(e.target.closest('[role=option]')); if (i >= 0) { on = i; run(); } });
  $('button', d).onclick = () => d.close();
  // a press outside the palette closes it
  d.addEventListener('click', e => { const r = d.getBoundingClientRect(); if (e.target === d && (e.clientX < r.left || e.clientX > r.right || e.clientY < r.top || e.clientY > r.bottom)) d.close(); });
  d.addEventListener('close', () => { turn++; clearTimeout(timer); });
  modal(d, from);
  search();
  field.focus();
}

/** What was done and can still be taken back, the latest first: each with the time and its own «Annulla». */
export function lastOperations(from) {
  if (live('operazioni')) return;
  const l = operations(), hour = at => new Date(at).toLocaleTimeString(locale, { hour: '2-digit', minute: '2-digit' });
  const d = put(document.createElement('dialog'), h`<h2 id="op-t">${t('Ultime operazioni')}</h2>
    ${l.length ? h`<p>${t('Le ultime modifiche fatte in questa finestra, che si possono ancora annullare.')}</p><ul class="fatte">${l.map(e => h`<li><span><b>${e.label}</b><small><time datetime="${new Date(e.at).toISOString()}">${hour(e.at)}</time></small></span><button type="button" class="b" data-id="${e.id}">${undoWord()}<span class="sr"> ${e.label}</span></button></li>`)}</ul>` : h`<p>${t('Niente da annullare.')}</p>`}
    <div class="azioni"><button type="button" class="b p" data-chiudi>${t('Chiudi')}</button></div>`);
  d.id = 'operazioni'; d.setAttribute('aria-labelledby', 'op-t');
  $('[data-chiudi]', d).onclick = () => d.close();
  // the notice of what was undone is read on the page, not under a dialog
  $$('[data-id]', d).forEach(b => b.onclick = () => { d.close(); undo(b.dataset.id); });
  modal(d, from);
}

// ---- The keys. One table: what is pressed, what it does, and for the keys of the whole program when they answer and how. The help is drawn from it.

const chord = (e, k) => (MAC ? e.metaKey && !e.ctrlKey : e.ctrlKey && !e.metaKey) && !e.altKey && !e.shiftKey && e.key.toLowerCase() === k;
/** A key alone, pressed where nothing is being written. */
const free = (e, k) => e.key === k && !e.metaKey && !e.ctrlKey && !e.altKey && !e.target.closest?.('input,textarea,select,dialog,[contenteditable]:not([contenteditable=false])');
const manage = () => !front() && !reading();
const KEYS = [
  [() => t('Ovunque'), null, [
    [[`${MOD}K`], () => t('Cerca o vai a…'), e => chord(e, 'k'), () => palette()],
    [[`${MOD}Z`], () => t('Annulla l’ultima operazione'), e => chord(e, 'z') && !writing(e.target), () => { undo(); }],
    [[MAC ? '⌘[' : 'Alt+←'], () => t('Torna alla pagina di prima'), e => (e.metaKey && e.key === '[' || e.altKey && !e.metaKey && !e.ctrlKey && e.key === 'ArrowLeft' && !e.target.closest?.('input,textarea,select')) && !!$('#indietro'), () => app.back()],
    [['?'], () => t('Mostra questo elenco'), e => free(e, '?'), () => help()],
    [['Esc'], () => t('Chiudi')],
  ]],
  [() => t('Gestisci'), () => !inside.looks || inside.lends, [
    [['/'], () => t('Cerca nella collezione'), e => free(e, '/') && manage(), () => { const s = $('.cerca input'); if (s) s.focus(); else { app.go('/libri'); setTimeout(() => $('.cerca input')?.focus(), 200); } }],
    [['n'], () => t('Aggiungi un libro'), e => free(e, 'n') && manage() && app.allowed('/aggiungi'), () => app.go('/aggiungi')],
    [['m'], () => t('Menu con i nomi o solo icone'), e => free(e, 'm') && manage() && !!$('#stringi').getClientRects().length, () => app.fold()],
  ]],
  [() => t('Catalogo'), null, [
    [['/', `${MOD}F`], () => t('Cerca nella collezione'), e => free(e, '/') && front(), () => $('#trova input').focus()],
    [['←', '→'], () => t('Titolo precedente o successivo')],
    [['←', '→', '↑', '↓'], () => t('Da un titolo all’altro nello scaffale')],
    [[() => t('Spazio')], () => t('Seleziona')], [['↵'], () => t('Apri')],
  ]],
  [() => t('Scheda'), null, [[['←', '→'], () => t('Titolo precedente o successivo')], [['Esc'], () => t('Torna al catalogo')]]],
  [() => t('Lettore'), null, [
    [['→', 'PgDn', () => t('Spazio')], () => t('Pagina successiva')], [['←', 'PgUp', () => `⇧ ${t('Spazio')}`], () => t('Pagina precedente')],
    [['↑', '↓'], () => t('Scorri di una riga')], [['Home', 'End'], () => t('Inizio o fine')], [['+'], () => t('Testo più grande')], [['-'], () => t('Testo più piccolo')],
    [['f'], () => t('Schermo intero')], [['b'], () => t('Aggiungi un segnalibro')], [[`${MOD}F`], () => t('Cerca nel libro')],
  ]],
];
/** The keys of the whole program. A dialog in front keeps its own; the palette alone is closed by the key that opens it. */
export function key(e) {
  // behind the screen of the lock no key of the program answers
  if (!app || $('#side').hidden || $('#lucchetto')) return;
  const open = $('dialog[open]');
  if (open && !(open.id === 'tavolozza' && chord(e, 'k'))) return;
  for (const [, , rows] of KEYS) for (const [, , answers, run] of rows) if (answers?.(e)) { e.preventDefault(); run(e); return; }
}
/** The keys there are, page by page. */
export function help() {
  if (live('tasti')) return;
  const d = put(document.createElement('dialog'), h`<h2 id="tasti-t">${t('Tasti rapidi')}</h2><div class="tasti-corpo" role="group" aria-labelledby="tasti-t" tabindex="0">${KEYS.filter(g => g[1]?.() ?? true).map(([name, , rows]) => h`<section><h3>${name()}</h3><dl class="tasti">${rows.map(([keys, does]) => h`<dt>${keys.map(k => h`<kbd>${said(k)}</kbd>`)}</dt><dd>${does()}</dd>`)}</dl></section>`)}</div><div class="azioni"><button type="button" class="b p" autofocus>${t('Chiudi')}</button></div>`);
  d.id = 'tasti'; d.setAttribute('aria-labelledby', 'tasti-t');
  $('.azioni button', d).onclick = () => d.close();
  modal(d);
}
