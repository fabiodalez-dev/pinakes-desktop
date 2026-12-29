// Small helpers shared by every screen: safe HTML, calls to the library, translations, dialogs.
const TAURI = window.__TAURI__;
class Html { constructor(s) { this.s = s; } }
const ESC = { '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' };
const val = v => v == null || v === false || v === true ? '' : v instanceof Html ? v.s : Array.isArray(v) ? v.map(val).join('') : String(v).replace(/[&<>"']/g, c => ESC[c]);
/** Every interpolated value is escaped unless it is itself an h`` template. */
export const h = (s, ...v) => new Html(s.reduce((o, x, i) => o + x + (i < v.length ? val(v[i]) : ''), ''));
export const put = (el, x) => {
  el.innerHTML = val(x);
  // on a narrow window a row with buttons is a card: each cell carries the name of its column
  for (const tb of $$('.tabw>.tab', el)) if ($('td .azioni', tb)) {
    const names = $$('thead th', tb).map(c => $('.sr', c) || [t('Titolo'), t('Nome')].includes(c.textContent) ? '' : c.textContent);
    tb.classList.add('schede');
    for (const r of $$('tbody tr', tb)) [...r.children].forEach((c, i) => { if ($('.azioni', c)) c.classList.add('fai'); else if ($('input', c)) c.classList.add('scegli'); else if (names[i] && c.textContent.trim()) c.dataset.nome = names[i]; });
  }
  // a year has four digits: without a limit Chromium takes six, and a date with one too many passes for a whole one
  for (const i of $$('input[type=date]:not([max])', el)) i.max = '9999-12-31';
  for (const c of $$('.cop', el)) c.classList.toggle('con-foto', !!$(':scope>img', c));
  level(el);
  return el;
};
const SHAPES = ['quadra', 'larga', 'rivista'], shape = c => SHAPES.find(k => c.classList.contains(k)) ?? 'alta';
/** The covers of a shelf stand on the same line also when they are of several shapes. It is written here and not asked
 *  with `:has()`, which WebKit now and then leaves unanswered when a whole page comes in at once. */
export const level = el => {
  for (const s of [el, ...$$('.scaffale', el)]) if (s.classList?.contains('scaffale')) {
    s.classList.toggle('misto', new Set($$('.cop', s).map(shape)).size > 1);
    for (const v of $$('.volume', s)) { const c = $('.cop', v); if (c) v.dataset.forma = shape(c); }
  }
};
export const $ = (s, e = document) => e.querySelector(s);
export const $$ = (s, e = document) => [...e.querySelectorAll(s)];

let words = {};
export let locale = 'it';
export const LANGS = [['it', 'Italiano'], ['en', 'English'], ['fr', 'Français'], ['es', 'Español'], ['de', 'Deutsch'], ['ar', 'العربية'], ['zh', '简体中文'], ['ca', 'Català'], ['da', 'Dansk']];
/** The languages written from right to left: the page turns with them. */
const RTL = ['ar', 'he', 'fa', 'ur', 'yi', 'ps', 'sd', 'ug', 'dv', 'ckb'];
export const direction = l => RTL.includes(l.split('-')[0]) ? 'rtl' : 'ltr';
export const rtl = () => document.documentElement.dir === 'rtl';
/** -1 for the arrow that goes back, 1 for the one that goes on: they change place in a page that turns. */
export const arrow = e => ({ ArrowLeft: -1, ArrowRight: 1 }[e.key] ?? 0) * (rtl() ? -1 : 1);
export async function setLocale(l) {
  // one that comes from an extension is with the library: who is still at the door reads English
  const own = LANGS.some(x => x[0] === l) ? null : await get('/words').catch(() => { l = 'en'; });
  words = own || (l === 'it' ? {} : await (await fetch(`i18n/${l}.json`)).json());
  locale = l;
  document.documentElement.lang = l;
  document.documentElement.dir = direction(l);
}
export const t = (s, p) => (words[s] || s).replace(/\{(\w+)\}/g, (m, k) => p?.[k] ?? m);
const cases = {};
/** The sentence for `n` things. `one` and `many` are the two Italian ones, with `{n}` where the number goes. A language that tells more cases apart (Arabic: none, two, a few, many) has them in its file as `many` followed by ` [zero]`, ` [two]`, ` [few]`, ` [many]`: docs/TRANSLATING.md. */
export const plural = (n, one, many, p) => {
  const c = (cases[locale] ??= new Intl.PluralRules(locale)).select(n ?? 0), own = `${many} [${c}]`;
  return t(c === 'one' ? one : words[own] ? own : many, { ...p, n: count(n) });
};
export const day = s => s ? new Date(s.slice(0, 10) + 'T12:00').toLocaleDateString(locale, { day: 'numeric', month: 'short', year: 'numeric' }) : '';
export const moment = s => new Date(s).toLocaleString(locale, { dateStyle: 'medium', timeStyle: 'short' });
export const money = n => n == null ? '' : new Intl.NumberFormat(locale, { minimumFractionDigits: 2, maximumFractionDigits: 2 }).format(n);
export const count = n => new Intl.NumberFormat(locale).format(n ?? 0);
export const today = () => { const d = new Date(); return new Date(d - d.getTimezoneOffset() * 6e4).toISOString().slice(0, 10); };

/** `is`: the page is open in another device of the house, and has been let in. `looks`: only to look, or with `lends` also to lend. `name`: of whom it is, when invited by name. `house`: at the computer, the other people at home. */
export const inside = { is: false, looks: false, lends: false, name: '', house: [] };
export class ApiError extends Error {
  constructor(status, b) { super(t(b?.error || 'Operazione non riuscita.')); this.status = status; this.data = b?.data; }
}
/** The window is behind its lock, and whoever asked has just been told so: the screen of the lock is drawn (lock.js). */
const shut = () => window.dispatchEvent(new Event('pinakes-blocco'));
const check = (status, body) => {
  // from a phone at home: this device was taken off the list
  if (status === 401 && inside.is) location.reload();
  if (status === 423) shut();
  if (status >= 400) throw new ApiError(status, body); return body; };
/** A command of the window. One refused by the lock says so as the library does. */
const invoke = (what, a, o) => TAURI.core.invoke(what, a, o).catch(e => { if (e?.status !== 423) throw e; shut(); throw new ApiError(423, e); });
/** From a browser the library may not be there at all: it is said in the words of the program, not in those of the browser («Failed to fetch», «Load failed»), and `away` says that asking again is worth it. */
async function reach(path, o) {
  try { const r = await fetch('/api' + path, o); return [r.status, await r.json()]; }
  catch { throw Object.assign(new Error(t('La biblioteca non risponde: è spenta, o non è raggiungibile da qui.')), { away: true }); }
}
/** `last`: the page may be closing, and the request goes on without it. */
export async function api(method, path, body, last = false) {
  if (TAURI) { const r = await invoke('api', { method, path: '/api' + path, body }); return check(r.status, r.body); }
  return check(...await reach(path, { method, body: body === undefined ? undefined : JSON.stringify(body), keepalive: last }));
}
export const get = (p, q) => api('GET', p + (q ? '?' + new URLSearchParams(q) : ''));
export async function upload(path, file) {
  const buf = await file.arrayBuffer();
  if (TAURI) { const r = await invoke('upload', new Uint8Array(buf), { headers: { 'x-path': '/api' + path } }); return check(r.status, r.body); }
  return check(...await reach(path, { method: 'POST', body: buf }));
}
/** Saves a file made by the library. Resolves to false when the person cancels. */
export async function save(path) {
  if (TAURI) return !!await invoke('save', { path: '/api' + path }).catch(e => { throw e instanceof ApiError ? e : new Error(t(String(e))); });
  const a = Object.assign(document.createElement('a'), { href: '/api' + path, download: '' });
  document.body.append(a); a.click(); a.remove();
  return true;
}
/** The same for a file the library makes from what is sent to it: from the browser only, the application writes straight to the disk. */
async function saveSent(path, body) {
  const r = await fetch('/api' + path, { method: 'POST', body: JSON.stringify(body) }).catch(() => { throw new Error(t('La biblioteca non risponde: è spenta, o non è raggiungibile da qui.')); });
  if (!r.ok) throw new ApiError(r.status, await r.json());
  const a = Object.assign(document.createElement('a'), { href: URL.createObjectURL(await r.blob()), download: /filename="([^"]+)"/.exec(r.headers.get('content-disposition') ?? '')?.[1] ?? '' });
  document.body.append(a); a.click(); a.remove(); setTimeout(() => URL.revokeObjectURL(a.href), 60_000);
  return true;
}
/** Saves a picture drawn by the page. Resolves to false when the person cancels. */
export async function savePicture(blob, name) {
  name = name.replace(/[^\p{L}\p{N} -]+/gu, '').trim().slice(0, 80) + '.png';
  if (TAURI) return !!await invoke('save_picture', new Uint8Array(await blob.arrayBuffer()), { headers: { 'x-name': encodeURIComponent(name) } }).catch(e => { throw e instanceof ApiError ? e : new Error(t(String(e))); });
  const a = Object.assign(document.createElement('a'), { href: URL.createObjectURL(blob), download: name });
  document.body.append(a); a.click(); a.remove(); setTimeout(() => URL.revokeObjectURL(a.href), 60_000);
  return true;
}
export const call = (what, a) => invoke(what, a).catch(e => { throw e instanceof ApiError ? e : e?.error ? new ApiError(500, e) : new Error(t(String(e))); });
/** Whether this is the application, with its windows for files and folders, or the page the tests open. */
export const native = !!TAURI;
/** The whole library, written straight to the disk: null when the person cancels. `parola`: the copy is sealed with it.
 * In the application it is an argument of the command; from the page the tests open it travels in what is sent, to this computer only. */
export const backup = (files, parola) => TAURI ? call('backup', { parola }) : parola ? saveSent('/backup', { digitali: !!files, parola }) : save('/backup' + (files ? '?digitali=1' : ''));
/** `o.parola`: of a sealed copy, asked for when the answer says so. `o.prova`: nothing is replaced, the copy is only opened as a restore would.
 * From the page the tests open the file is all that is sent, so the two go beside the address: it is this computer's own, and no log keeps it. */
export const restoreFrom = (file, o = {}) => TAURI ? call('restore', o) : upload('/restore?' + new URLSearchParams(Object.entries(o).map(([k, v]) => [k, v === true ? 1 : v])), file);
export const chooseFolder = () => call('choose_folder');
export const openFolder = () => call('open_folder');
export const openSite = () => call('open_site');
export const openLink = url => TAURI ? invoke('open_link', { url }) : window.open(url, '_blank', 'noopener');
/** The address of what the digital files hold, as the page shows it: `digital/5/file`. */
export const inBook = path => (TAURI ? TAURI.core.convertFileSrc('', 'libro') : '/api/') + path;
const base = TAURI ? TAURI.core.convertFileSrc('', 'cover') : '/api/covers/';
export const remoteCover = u => `${base}remote?url=${encodeURIComponent(u)}`;

const P = {
  orologio: 'M12 21a8 8 0 1 0 0-16 8 8 0 0 0 0 16zM12 9v4l3 2M10 2h4',
  spunta: 'M4 6h9M4 12h6M4 18h6M13 16l3 3 5-7',
  casa: 'M3 10.5 12 3l9 7.5V20a1 1 0 0 1-1 1h-5v-6H9v6H4a1 1 0 0 1-1-1z', libri: 'M4 4h4v16H4zM8 4h4v16H8zM13.5 5l3.8-1 4 15.4-3.9 1z', piu: 'M12 5v14M5 12h14',
  cuore: 'M12 20.5 4.2 12.8a5 5 0 0 1 7.1-7l.7.7.7-.7a5 5 0 0 1 7.1 7z', mano: 'M4 8h13l-3-3M20 16H7l3 3', gente: 'M9 11a4 4 0 1 0 0-8 4 4 0 0 0 0 8zM2 21c0-4 3-6.500 7-6.500s7 2.500 7 6.500M16 3.500a4 4 0 0 1 0 7M18 15c2.500.8 4 3 4 6',
  luogo: 'M4 3v18M20 3v18M4 8h16M4 15h16M8 8V5M11 8V4M15 15v-4', grafico: 'M4 20V10M10 20V4M16 20v-7M22 20H2', file: 'M12 3v12M7 10l5 5 5-5M4 20h16', ruota: 'M4 7h10M18 7h2M4 17h2M10 17h10M16 5v4M8 15v4',
  cestino: 'M4 7h16M9 7V4h6v3M6 7l1 13h10l1-13', cerca: 'M11 18a7 7 0 1 0 0-14 7 7 0 0 0 0 14zM20 20l-4-4', matita: 'M4 20l1-4L16 5l3 3L8 19z', x: 'M6 6l12 12M18 6 6 18', filtro: 'M3 5h18l-7 8v6l-4-2v-4z',
  cuffie: 'M4 15v-3a8 8 0 0 1 16 0v3M4 14h3.500v6H4zM16.500 14H20v6h-3.500z', scatola: 'M4 8l8-4 8 4v8.500l-8 4-8-4zM4 8l8 4 8-4M12 12v8.500',
  esci: 'M14 4h5v16h-5M10 8l-4 4 4 4M6 12h9',
  foglio: 'M6 3h8l4 4v14H6zM14 3v4h4M9 12h6M9 16h6',
  puntini: 'M5 12h.01M12 12h.01M19 12h.01', casa_editrice: 'M4 21V6l8-3 8 3v15M2 21h20M9 21v-5h6v5M8 9h2M14 9h2M8 12.500h2M14 12.500h2', albero: 'M9 3h6v5H9zM3 16h6v5H3zM15 16h6v5h-6zM12 8v4M6 16v-4h12v4',
  collane: 'M4 4h4v16H4zM8 4h4v16H8zM13.2 5.2l3.8-1 3.9 14.6-3.8 1z', pila: 'M5 4h14M4 8h16M3 12h18v8H3z', carte: 'M4 8h16v12H4zM3 4h18v4H3zM10 12h4', camera: 'M4 7V4h3M17 4h3v3M20 17v3h-3M7 20H4v-3M7 8v8M10 8v8M13 8v8M17 8v8', telefono: 'M7 3h10v18H7zM11 18h2',
  giornale: 'M4 5h13v14H6a2 2 0 0 1-2-2zM17 9h3v8a2 2 0 0 1-2 2M7 8h7M7 12h3v4H7zM12.500 12H14M12.500 15.500H14',
  schede: 'M3 4h18v16H3zM10 4v16M13 9h5m-5 4h4',
  barra: 'M4 5h16v14H4zM9.5 5v14', pannello: 'M4 5h16v14H4zM14.5 5v14', griglia: 'M4 4h6v6H4zM14 4h6v6h-6zM4 14h6v6H4zM14 14h6v6h-6z', lista: 'M4 6h16M4 12h16M4 18h16', rete: 'M4 12a8 8 0 0 1 14-5l2 2M20 4v5h-5M20 12a8 8 0 0 1-14 5l-2-2M4 20v-5h5', menu: 'M4 7h16M4 12h16M4 17h16', giu: 'M9 6l6 6-6 6', su: 'M15 6l-6 6 6 6', foto: 'M4 7h4l2-3h4l2 3h4v13H4zM12 17a4 4 0 1 0 0-8 4 4 0 0 0 0 8z', tag: 'M4 12V4h8l8 8-8 8zM8 8h.01', disco: 'M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18zM12 14a2 2 0 1 0 0-4 2 2 0 0 0 0 4z', film: 'M4 5h16v14H4zM8 5v14M16 5v14M4 9.500h4M4 14.500h4M16 9.500h4M16 14.500h4', fumetto: 'M4 4h16v12h-8l-5 5v-5H4zM8 8h8M8 12h5', pad: 'M7 8h10a5 5 0 0 1 4.800 6.400l-.8 2.800a2 2 0 0 1-3.500.7L15 15H9l-2.500 2.900a2 2 0 0 1-3.500-.7l-.8-2.800A5 5 0 0 1 7 8zM8 10v3M6.500 11.500h3M15.500 10.500h.01M17.500 12.500h.01', dado: 'M4 4h16v16H4zM8.500 8.500h.01M15.500 8.500h.01M12 12h.01M8.500 15.500h.01M15.500 15.500h.01',
  bollo: 'M5 4h14v16H5zM8 7h8v7H8zM8 17h5', moneta: 'M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18zM14.500 9a3.500 3.500 0 1 0 0 6', mappa: 'M3 6l6-2 6 2 6-2v14l-6 2-6-2-6 2zM9 4v14M15 6v14', attrezzo: 'M14.500 6a4 4 0 0 1 5-3L17 5.500 18.500 7 21 4.500a4 4 0 0 1-5 5l-9 10a2 2 0 0 1-3-3z',
  meno: 'M5 12h14', suona: 'M8 5v14l11-7z', pausa: 'M8 5v14M16 5v14', segnalibro: 'M6 3h12v18l-6-4.500L6 21z', voce: 'M4 9v6h4l5 4V5L8 9zM16.500 9a4 4 0 0 1 0 6M19 6.500a8 8 0 0 1 0 11', lettera: 'M3 19 8.500 5h1L15 19M5 14.500h8M21 19v-8M21 13.500a3 3 0 1 0 0 4', intero: 'M4 9V4h5M15 4h5v5M20 15v5h-5M9 20H4v-5',
  campana: 'M6 17v-6a6 6 0 0 1 12 0v6l1.500 2h-15zM10 21h4', lucchetto: 'M6 11h12v9H6zM8.5 11V8a3.5 3.5 0 0 1 7 0v3M12 14.5v2', vassoio: 'M3 5h18v14H3zM3 9.5h18M17.5 7.25h.01',
  sopra: 'M6 15l6-6 6 6', sotto: 'M6 9l6 6 6-6', unisci: 'M6 3v5c0 4 6 4 6 8v5M18 3v5c0 4-6 4-6 8',
  annulla: 'M9 14 4 9l5-5M4 9h10.500a5.500 5.500 0 0 1 0 11H11', tasti: 'M3 6h18v12H3zM7 10h.01M11 10h.01M15 10h.01M7 14h10', sole: 'M12 16a4 4 0 1 0 0-8 4 4 0 0 0 0 8zM12 3v2M12 19v2M3 12h2M19 12h2M5.600 5.600 7 7M17 17l1.400 1.400M18.400 5.600 17 7M7 17l-1.400 1.400', luna: 'M20 14.500A8 8 0 0 1 9.500 4a8 8 0 1 0 10.500 10.500z', lampo: 'M13 3 5 13.500h6L10 21l8-10.500h-6z',
};
/** After a choice the page is drawn again: the keyboard stays on the same field of the new one. */
export function waitFocus(where) {
  const old = $(where); let n = 0;
  // who has gone on since the page was drawn again keeps the keyboard there: to another control of the page, or to a field outside it, as the search at the top or one of a dialog.
  // The first field of a page is not a choice: the page itself goes there
  const elsewhere = x => {
    const now = document.activeElement, main = $('#main');
    if (!now || now === x || now === main || now.matches('[data-primo]')) return false;
    return main?.contains(now) ? now.matches('input,select,textarea,button,summary,a[href]') : writing(now);
  };
  // a field one was writing in has already been given its text and its caret by the page that took its place
  const i = setInterval(() => { const x = $(where), at = old?.selectionStart; if (x && x !== old) { clearInterval(i); if (x === document.activeElement || elsewhere(x)) return; x.focus({ preventScroll: true }); if (at != null) x.setSelectionRange(at, at); } else if (++n > 60) clearInterval(i); }, 20);
}
// the drawings that point to a side
const SIDE = ['giu', 'su', 'esci', 'pannello'];
export const icon = n => new Html(`<svg class="i${SIDE.includes(n) ? ' lato' : ''}" viewBox="0 0 24 24" aria-hidden="true"><path d="${P[n]}"/></svg>`);
const STAR = new Html('<svg viewBox="0 0 24 24" aria-hidden="true"><path d="m12 2.500 2.900 6.200 6.700.8-5 4.600 1.300 6.700L12 17.500l-5.900 3.300 1.300-6.700-5-4.600 6.700-.8z"/></svg>');
/** The stars to press: the left half of one gives half of it, and so does the last button, for who has no mouse. */
export const stars = n => h`<div class="stelle" role="group" aria-label="${t('Valutazione')}">${[1, 2, 3, 4, 5].map(i => h`<button type="button" data-voto="${i}" class="${i <= n ? 'on' : i - 0.5 === n ? 'mezza' : ''}" aria-pressed="${String(i === n)}" aria-label="${t('{n} su 5', { n: i })}" title="${t('{n} su 5', { n: i })}">${STAR}${i - 0.5 === n ? STAR : ''}</button>`)}<button type="button" data-mezza aria-pressed="${String(n % 1 > 0)}" aria-label="${t('Mezza stella in meno')}" title="${t('Mezza stella in meno')}">½</button></div>`;
/** Hands `give` the vote pressed; the one already given is taken away. */
export const wireStars = (el, now, give) => {
  $$('[data-voto]', el).forEach(b => b.onclick = e => { const r = b.getBoundingClientRect(), n = +b.dataset.voto - (e.detail && (rtl() ? r.right - e.clientX : e.clientX - r.left) < r.width * 0.45 ? 0.5 : 0); give(n === now ? null : n); });
  $$('[data-mezza]', el).forEach(b => b.onclick = () => give(!now ? 0.5 : now % 1 ? now + 0.5 : now - 0.5));
};
export const HALVES = [5, 4.5, 4, 3.5, 3, 2.5, 2, 1.5, 1, 0.5];
export const starry = n => '★'.repeat(n) + (n % 1 ? '½' : '');
export const rating = n => n ? h`<span class="voto" role="img" aria-label="${t('{n} su 5', { n: count(n) })}">${starry(n)}</span>` : '';

export const people = (b, r) => b.autori.filter(a => a.ruolo === r);
/** Pen name first, as Pinakes shows it. */
export const shown = a => a.pseudonimo ? `${a.pseudonimo} (${a.nome})` : a.nome;
export const by = b => { const m = people(b, 'principale'); return (m.length ? m : ['co-autore', 'sceneggiatore', 'disegnatore'].map(r => people(b, r)).find(l => l.length) ?? []).map(a => a.pseudonimo || a.nome).join(', '); };
// Original jackets for titles without a picture. The illustration occupies the
// bottom of the jacket so it never sits behind the title or the author's name.
const prints = [
  h`<circle cx="69" cy="27" r="20" fill="#ffb562"/><path fill="#638e83" d="M0 19L27 36 42 23 100 48V80H0Z"/><path fill="#193f46" d="M0 54L39 35 62 47 100 24V80H0Z"/><path fill="#101e2c" d="M0 47L100 69V80H0Z"/>`,
  h`<circle cx="51" cy="48" r="37" fill="#ff845e"/><path fill="#f2bc86" d="M0 42L24 25V80H0ZM30 54L58 34V80H30ZM64 26L89 9V80H64Z"/><path fill="#74314a" d="M24 25L48 39V80H24ZM58 34L75 43V80H58ZM89 9L100 16V80H89Z"/><path fill="#291e3c" d="M0 80V60L38 44V80ZM48 80V63L100 37V80Z"/>`,
  h`<circle cx="36" cy="26" r="20" fill="#ffdb99"/><path fill="#69bbb5" d="M0 44Q25 23 50 42T100 40V80H0Z"/><path fill="#236887" d="M0 40Q28 64 51 46T100 42V80H0Z"/><path fill="#102f52" d="M0 60Q25 40 56 60T100 53V80H0Z"/>`,
  h`<path fill="#e9a23c" d="M10 80V48a40 40 0 0 1 80 0v32"/><path fill="#702b34" d="M23 80V48a27 27 0 0 1 54 0v32"/><path fill="#f6dbac" d="M35 80V48a15 15 0 0 1 30 0v32"/><path fill="#ac4235" d="M0 80L65 52V80Z"/>`,
  h`<g fill="#eab3b2"><ellipse cx="46" cy="39" rx="13" ry="38" transform="rotate(-40 46 39)"/><ellipse cx="67" cy="38" rx="11" ry="34" transform="rotate(23 67 38)"/></g><path fill="#ef6544" d="M58 76Q10 82 0 47Q47 37 58 76M58 76Q65 33 100 32Q97 66 58 76"/><circle cx="57" cy="61" r="12" fill="#ffcf83"/>`,
  h`<circle cx="65" cy="34" r="29" fill="#d45743"/><g transform="rotate(-26 50 40)" fill="none" stroke="#f4d493" stroke-width="1.5">${[9,15,21,27,33].map(r => h`<ellipse cx="48" cy="45" rx="59" ry="${r}"/>`)}</g><circle cx="22" cy="42" r="10" fill="#f8ead2"/>`,
];
/** A number that a text always gives, whatever list it is in: the same title has the same drawn cover everywhere. */
const mark = s => { let x = 2166136261; for (const c of s.normalize('NFKC').toLowerCase().replace(/\s+/g, ' ').trim()) x = Math.imul(x ^ c.codePointAt(0), 16777619); return (x ^ x >>> 15) >>> 0; };
const bare = b => {
  const title = b.titolo || '', author = b.autori ? by(b) : '';
  const k = mark(title), n = k % prints.length;
  return h`<div class="senza stampa${n}${k & 64 ? ' volta' : ''}"><span class="${title.length > 32 ? 'lungo' : ''}">${title}</span><small>${author}</small>${b.copertina || b.copertina_url ? '' : h`<svg aria-hidden="true" viewBox="0 0 100 80" preserveAspectRatio="xMidYMax slice">${prints[n]}</svg>`}</div>`;
};
// the drawn cover lies under the picture: it is what stays when the picture does not arrive
export const cover = (b, eager) => h`<div class="cop ${TYPES[b.tipo_media]?.forma ?? ''}">${bare(b)}${b.copertina ? h`<img src="${base}${b.id}?v=${b.copertina}${eager ? '' : '&mini=1'}" alt="" ${eager ? '' : new Html('loading="lazy"')}>` : b.copertina_url ? h`<img src="${remoteCover(b.copertina_url)}" alt="">` : ''}</div>`;
export const coverUrl = (b, small) => `${base}${b.id}?v=${b.copertina}${small ? '&mini=1' : ''}`;
/** A photograph of a copy at home, whole or small. */
export const photoUrl = (f, small) => `${base}f${f.libro_id}?v=${f.file}${small ? '&mini=1' : ''}`;
/** The face of a person. */
export const faceUrl = p => `${base}p${p.id}?v=${p.foto}&mini=1`;
/** The portrait keeps the name it was born with, also when its author has become another one. */
export const portrait = a => a.ritratto ? `${base}${a.ritratto.split('-')[0]}?v=${a.ritratto}` : '';
/** A picture of an archive. */
export const fileUrl = (f, small) => `${base}a${f.unita_id}?v=${f.file}${small ? '&mini=1' : ''}`;
/** A picture of a periodical: the first two letters of its name say whether of a masthead or of an issue. */
export const issueUrl = (file, small) => `${base}${file.split('-')[0]}?v=${file}${small ? '&mini=1' : ''}`;
/** Opens a file of an archive with the program this computer uses for it. */
/** The frame of the window goes with the pages. */
export const frameTheme = tema => native && call('set_theme', { tema });
export const openFile = id => call('open_file', { id });
/** The PDF of an issue (`p`) or of an article (`a`). */
export const openPdf = (what, id) => call('open_pdf', { what, id });
export const openAttachment = id => call('open_attachment', { id });
// WebKit does not hold a year to the limit of its box: the fifth digit is not taken, before any page hears of it
document.addEventListener('input', e => { const i = e.target; if (i.type === 'date' && /^\d{5}/.test(i.value)) i.value = i.value.replace(/^(\d{4})\d+/, '$1'); }, true);
document.addEventListener('error', e => { if (e.target.matches?.('.cop img')) { e.target.closest('.cop').classList.remove('con-foto'); e.target.remove(); } }, true);
export const mini = b => b.copertina ? h`<img class="mini" src="${base}${b.id}?v=${b.copertina}&mini=1" alt="" loading="lazy">` : h`<div class="mini k${(b.titolo ? mark(b.titolo) : b.id ?? 0) % 5}"></div>`;

export const STATES = { da_leggere: 'Da leggere', in_lettura: 'In lettura', letto: 'Letto', abbandonato: 'Abbandonato' };
const WORDS = { disco: { da_leggere: 'Da ascoltare', in_lettura: 'In ascolto', letto: 'Ascoltato' }, dvd: { da_leggere: 'Da vedere', in_lettura: 'In visione', letto: 'Visto' }, videogioco: { da_leggere: 'Da giocare', in_lettura: 'In gioco', letto: 'Giocato' }, gioco: { da_leggere: 'Da giocare', in_lettura: 'In gioco', letto: 'Giocato' } };
/** The states of an item in its own words: a record is heard, a film is seen. */
export const statesOf = kind => ({ ...STATES, ...WORDS[kind] });
export const MEDIA = { libro: 'Libro', disco: 'Disco', audiolibro: 'Audiolibro', dvd: 'Film', fumetto: 'Fumetto', videogioco: 'Videogioco', gioco: 'Gioco da tavolo', altro: 'Altro' };
/** Every kind of item, those made at home too, as the library tells them when the program starts. */
export const TYPES = {};
export async function loadTypes() { const { items } = await get('/types'); Object.keys(TYPES).forEach(k => delete TYPES[k]); items.forEach(x => { TYPES[x.codice] = x; }); }
/** The name of a kind: one made at home is called as its owner wrote it, in every language. */
export const kindName = k => TYPES[k] && !TYPES[k].di_serie ? TYPES[k].nome : t(MEDIA[k] || k);
export const kindOptions = () => Object.keys(TYPES).map(k => [k, kindName(k)]);
/** Whether a kind has one of the fields that only some have. */
export const shows = (k, what) => !!TYPES[k]?.mostra.includes(what);
/** What the first author of an item is called: an artist, a director. */
export const MAKER = { disco: 'Artista', dvd: 'Regia', audiolibro: 'Autore', libro: 'Autore', altro: 'Autore', videogioco: 'Sviluppatore', gioco: 'Ideatore' };
export const HOUSE = { disco: 'Etichetta discografica', dvd: 'Produzione' };
export const ROLES = { principale: 'Autore', 'co-autore': 'Co-autore', traduttore: 'Traduttore', illustratore: 'Illustratore', curatore: 'Curatore', sceneggiatore: 'Sceneggiatore', disegnatore: 'Disegnatore', inchiostratore: 'Inchiostratore', colorista: 'Colorista', letterista: 'Letterista' };
export const state = b => b.prestate ? h`<span class="stato fuori">${t('In prestito')}</span>` : b.is_desiderata ? h`<span class="stato">${t('Desiderato')}</span>` : h`<span class="stato ${b.stato_lettura}">${t(statesOf(b.tipo_media)[b.stato_lettura])}</span>`;

/** `action` and `more` are `[words, what to do]`: the buttons of a notice, which then stays long enough to reach them. */
export function toast(msg, bad, action, more) {
  const el = put(document.createElement('div'), h`<span>${msg}</span>${action ? h`${[action, more].map(a => a ? h`<button type="button">${a[0]}</button>` : '')}<button type="button" class="via" aria-label="${t('Chiudi l’avviso')}">${icon('x')}</button>` : ''}`);
  if (bad) el.className = 'male';
  if (more) el.classList.add('due');
  // what can be undone stays long enough to be read and reached, and waits for whoever is on it with the pointer or the keyboard
  let left = action ? 15000 : bad ? 9000 : 4000, since, timer, over = false, within = false;
  const run = () => { since = Date.now(); timer = setTimeout(() => el.remove(), left); };
  const held = (o, w) => {
    const was = over || within; over = o; within = w;
    if (!was && (o || w)) { clearTimeout(timer); left = Math.max(2000, left - (Date.now() - since)); } else if (was && !o && !w && el.isConnected) run();
  };
  el.addEventListener('pointerenter', () => held(true, within)); el.addEventListener('pointerleave', () => held(false, within));
  el.addEventListener('focusin', () => held(over, true)); el.addEventListener('focusout', e => held(over, el.contains(e.relatedTarget)));
  el.born = Date.now();
  if (action) {
    // the next one takes its place
    $$('#toasts .via').forEach(x => x.parentNode.remove());
    const does = $$('button', el), close = does.pop();
    // the keyboard does not stay on a button that is no longer there
    const leave = () => { const mine = el.contains(document.activeElement); el.remove(); if (mine) $('#main')?.focus({ preventScroll: true }); };
    [action, more].forEach((a, i) => { if (a) does[i].onclick = () => { leave(); a[1](); }; });
    close.onclick = leave;
  }
  run();
  $('#toasts').append(el);
}
/** The page has changed: its notices go with it. One just said belongs to the page that comes, and an error is not taken away before it could be read. */
export const sweep = () => $$('#toasts > div').forEach(x => { if (Date.now() - x.born > (x.classList.contains('male') ? 4000 : 1000)) x.remove(); });

// ---- What was done and can be taken back: said in a notice, and kept for Cmd/Ctrl+Z and for «Ultime operazioni».
const UNDO = 'pinakes-annulla', afters = new Map();
/** The last twenty, the latest last. Plain data, kept with the window: they outlive a reload of the page, not the end of the session. */
let done = [];
try { done = JSON.parse(sessionStorage.getItem(UNDO)) || []; } catch { /* a window that keeps nothing starts as new */ }
const kept = () => { try { sessionStorage.setItem(UNDO, JSON.stringify(done)); } catch { /* as above */ } };
let redraw = () => {};
/** What follows an undo that brings no `after` of its own: the application draws the page again. */
export const afterUndo = f => { redraw = f; };
/** «Annulla», said of something already done. Italian has one word where most languages have two (Undo, Cancel): theirs is under the longer sentence. */
export const undoWord = () => locale === 'it' ? t('Annulla') : t('Annulla l’operazione');
/**
 * Something was done that can be taken back. Says it in a notice with «Annulla», as `toast` does, and keeps it among the last operations.
 * `label`: what was done, already translated: `t('Tolto dalla collana.')`, `t('Spostato: {t}', { t: b.titolo })`.
 * `calls`: `[[method, path, body], …]`, the requests that undo it, sent in this order through `api()`. Only data: they are written down.
 * `after`: optional, run once it is undone, in place of drawing the page again; it does not outlive a reload of the page.
 * `more`: optional, `[words, what to do]`, another thing to do from the same notice.
 *
 *   undoable(t('Tolto dalla collana.'), [['PUT', `/series/${id}/books/${book}`, { numero_serie }]]);
 */
export function undoable(label, calls, after, more) {
  const e = { id: `${Date.now()}-${++seq}`, label, calls, at: Date.now() }, back = [undoWord(), () => undo(e.id)];
  done = [...done, e].slice(-20); kept();
  if (after) afters.set(e.id, after);
  toast(label, false, more ?? back, more && back);
  return e;
}
/** Takes back the latest thing done, or the one named. The entry is gone either way: when a request fails the thing has changed meanwhile, and it is said. */
export async function undo(id) {
  const e = id ? done.find(x => x.id === id) : done.at(-1);
  if (!e) { if (!id) toast(t('Niente da annullare.')); return false; }
  done = done.filter(x => x !== e); kept();
  const after = afters.get(e.id) ?? redraw; afters.delete(e.id);
  try { for (const [method, path, body] of e.calls) await api(method, path, body ?? undefined); }
  catch (x) { toast(`${t('Non si può più annullare: {t}', { t: e.label })} ${x.message}`, true); redraw(); return false; }
  toast(t('Annullato: {t}', { t: e.label }));
  after();
  return true;
}
/** What can still be undone, the latest first. */
export const operations = () => [...done].reverse();
/** Another library, or another person in front of it: what was done before is no longer theirs to undo. */
export const forget = () => { done = []; afters.clear(); kept(); };
/** Where the keys are for writing: there Cmd/Ctrl+Z belongs to the field. */
export const writing = el => !!el?.closest?.('textarea,[contenteditable]:not([contenteditable=false]),input:not([type=checkbox],[type=radio],[type=button],[type=submit],[type=reset],[type=range],[type=file],[type=color],[type=image])');
/**
 * A record was changed in the fields of `x`, and `b` is how it was. Where putting the old value back is all an undo takes, it is said with «Annulla»;
 * elsewhere `msg` alone, if there is one: a reading that begins or ends writes in the diary too, and the old state would not take that back.
 */
export function quick(b, x, msg) {
  const k = Object.keys(x), one = k.length === 1 && k[0], old = f => b[f] ?? null;
  const label = one === 'rating' ? t('Voto cambiato: {t}', { t: b.titolo }) : one === 'preferito' ? x.preferito ? t('Aggiunto ai preferiti: {t}', { t: b.titolo }) : t('Tolto dai preferiti: {t}', { t: b.titolo }) : one === 'posizione_id' ? t('Spostato: {t}', { t: b.titolo }) : '';
  if (label) undoable(label, [['PUT', `/books/${b.id}`, { [one]: old(one), ...(one === 'posizione_id' ? { posizione_progressiva: old('posizione_progressiva') } : {}) }]]); else if (msg) toast(msg);
}
// a field filled in wrong is no fault of the program
/** Text to be pasted elsewhere: from the element that shows it, where the window gives no clipboard. */
export async function copy(el, said) { try { await navigator.clipboard.writeText(el.textContent); } catch { getSelection().selectAllChildren(el); document.execCommand('copy'); } toast(said); }
export const fail = e => {
  // the screen of the lock is already saying it
  if (e.status === 423) return;
  if (!e.data?.field && !e.away) console.error(e); toast(e.message || String(e), true);
};

/** Opens a dialog with a form. `submit` receives the values; an error it throws stays in the dialog. */
export function ask({ title, body, ok = t('Salva'), danger, submit, ready }) {
  return new Promise(done => {
    const d = put(document.createElement('dialog'), h`<h2 id="dt">${title}</h2><form novalidate>${body}<p class="avviso male" role="alert" hidden></p><div class="azioni"><button type="button" class="b" data-no>${t('Annulla')}</button><button class="b ${danger ? 'd' : 'p'}">${ok}</button></div></form>`);
    d.setAttribute('aria-labelledby', 'dt');
    document.body.append(d);
    let out = null;
    $('[data-no]', d).onclick = () => d.close();
    d.addEventListener('close', () => { d.remove(); done(out); });
    $('form', d).onsubmit = async e => {
      e.preventDefault();
      // the buttons of the dialog are the last row of its form: what it shows may have rows of buttons of its own
      const b = $('form > .azioni:last-child > .b:last-child', d);
      b.disabled = true;
      try { out = submit ? await submit(values(e.target), e.target) ?? true : true; d.close(); }
      catch (x) { const p = $('form > [role=alert]', d); p.hidden = false; p.textContent = x.message; b.disabled = false; }
    };
    d.showModal();
    ready?.(d);
  });
}
export const sure = (title, text, ok) => ask({ title, body: h`<p>${text}</p>`, ok, danger: true });
export const values = f => { const o = Object.fromEntries(new FormData(f)); $$('input[type=checkbox][name]', f).forEach(c => { o[c.name] = c.checked ? 1 : 0; }); return o; };

/** The button that stands next to a field for a code. `how`: "cerca" sends the form, "molti" keeps reading, "scrivi" only fills the field. */
export const scanButton = (how, name = 'q') => h`<button type="button" class="b ico" data-scan="${how}" data-nome="${name}" aria-label="${t('Leggi un codice con la fotocamera')}" title="${t('Leggi un codice con la fotocamera')}">${icon('camera')}</button>`;
let seq = 0;
export function field(name, label, v, o = {}) {
  const id = `f${++seq}`;
  const at = new Html(`id="${id}" name="${val(name)}"${o.ph ? ` placeholder="${val(o.ph)}"` : ''}${o.type ? ` type="${o.type}"` : ''}${o.attrs ? ' ' + o.attrs : ''}`);
  const el = o.options ? h`<select ${at}>${o.options.map(([k, l]) => h`<option value="${k}" ${new Html(String(k) === String(v ?? '') ? 'selected' : '')}>${l}</option>`)}</select>`
    : o.area ? h`<textarea ${at}>${v ?? ''}</textarea>` : h`<input ${at} value="${v ?? ''}">`;
  return h`<div class="f ${o.cls || ''}"><label for="${id}">${label}</label>${o.sugg ? h`<span class="sugg">${el}</span>` : o.scan ? h`<span class="colto">${el}${scanButton('scrivi', name)}</span>` : el}${o.help ? h`<small>${o.help}</small>` : ''}</div>`;
}
export const checkbox = (name, label, on) => h`<label class="check"><input type="checkbox" name="${name}" ${new Html(on ? 'checked' : '')}> ${label}</label>`;

/** Suggestions under a text input. What is typed is always accepted: suggestions only help. */
export function suggest(input, source, pick) {
  const box = input.closest('.sugg'), ul = document.createElement('ul');
  let n = 0, sel = -1, items = [], timer, leaving;
  ul.role = 'listbox'; ul.hidden = true; ul.id = `s${++seq}`; box.append(ul);
  Object.entries({ role: 'combobox', autocomplete: 'off', 'aria-expanded': 'false', 'aria-controls': ul.id, 'aria-autocomplete': 'list' }).forEach(([k, v]) => input.setAttribute(k, v));
  const close = () => { clearTimeout(timer); n++; ul.hidden = true; sel = -1; input.setAttribute('aria-expanded', 'false'); input.removeAttribute('aria-activedescendant'); };
  const choose = i => { const x = items[i]; input.value = x.value ?? x.label; close(); pick?.(x); input.dispatchEvent(new Event('change', { bubbles: true })); };
  const mark = () => $$('li', ul).forEach((l, i) => { l.setAttribute('aria-selected', i === sel); if (i === sel) { input.setAttribute('aria-activedescendant', l.id); l.scrollIntoView({ block: 'nearest' }); } });
  const look = async () => {
    const me = ++n, q = input.value.trim();
    let r = []; try { r = await source(q); } catch { /* suggestions are optional */ }
    if (me !== n || document.activeElement !== input) return;
    items = r.slice(0, 12); sel = -1;
    // the whole name is written: a list would only cover what comes next
    if (items.length === 1 && (items[0].value ?? items[0].label).toLowerCase() === q.toLowerCase()) items = [];
    put(ul, items.map((x, i) => h`<li role="option" id="${ul.id}-${i}" aria-selected="false" data-i="${i}"><span>${x.label}</span>${x.note ? h`<small>${x.note}</small>` : ''}</li>`));
    ul.hidden = !items.length; input.setAttribute('aria-expanded', String(!!items.length));
  };
  input.addEventListener('input', () => { clearTimeout(timer); timer = setTimeout(look, 120); });
  // who comes back before the list has closed keeps it: closing would also stop the search just begun
  input.addEventListener('focus', () => { clearTimeout(leaving); if (!input.value) look(); });
  input.addEventListener('blur', () => { clearTimeout(leaving); leaving = setTimeout(close, 120); });
  input.addEventListener('keydown', e => {
    if (ul.hidden) return;
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') { e.preventDefault(); sel = (sel + (e.key === 'ArrowDown' ? 1 : items.length + (sel < 0))) % items.length; mark(); }
    else if (e.key === 'Enter' && sel >= 0) { e.preventDefault(); e.stopPropagation(); choose(sel); }
    else if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); close(); }
  });
  ul.addEventListener('mousedown', e => { const li = e.target.closest('li'); if (li) { e.preventDefault(); choose(+li.dataset.i); } });
}
export const names = kind => async q => (await get('/' + kind, { q, solo: 'nome' })).items.map(x => ({ label: kind === 'authors' ? shown(x) : x.nome, value: x.nome, note: x.libri ? count(x.libri) : '', id: x.id }));

/** Marks the field the library refused and says why next to it. */
export function showError(form, e) {
  $$('[aria-invalid]', form).forEach(x => { x.removeAttribute('aria-invalid'); $('.err', x.closest('.f'))?.remove(); });
  const el = e.data?.field && form.elements[e.data.field];
  if (el?.closest) {
    el.setAttribute('aria-invalid', 'true');
    el.closest('.f').append(put(document.createElement('small'), h`${e.message}`));
    el.closest('.f').lastChild.className = 'err';
    el.focus();
  }
  fail(e);
}
export function genreTree(list) {
  const kids = {}; list.forEach(g => (kids[g.parent_id ?? 0] ??= []).push(g));
  const walk = (p, path) => (kids[p] || []).flatMap(g => [{ ...g, path: [...path, g.nome] }, ...walk(g.id, [...path, g.nome])]);
  return { kids, flat: walk(0, []) };
}
/** A genre written and chosen from suggestions: `label` is the text of an id, `id` the id of what is written. */
export function genreSearch(list) {
  const plain = s => s.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase().trim();
  const read = l => genreTree(l).flat.map(g => ({ id: g.id, label: g.path.join(' › '), name: plain(g.nome), text: plain(g.path.join(' › ')) }));
  let all = read(list);
  // every word somewhere in the path; the genres whose own name begins so come first
  const find = q => { const p = plain(q), w = p.split(/[\s›]+/).filter(Boolean), late = x => +!x.name.startsWith(p); return all.filter(x => w.every(k => x.text.includes(k))).sort((a, b) => late(a) - late(b)); };
  // two genres may be called the same: the one that was there, or was picked, stays
  let now = null;
  return {
    source: async q => find(q),
    /** The list has changed: a genre was made meanwhile. */
    renew(l) { all = read(l); },
    label: id => (now = all.find(x => x.id === id))?.label ?? '',
    /** Suggestions under the field, which is selected as one enters it: writing replaces what was there. */
    wire(input) { suggest(input, q => this.source(q), x => { now = x; }); input.addEventListener('focus', () => input.select()); if (document.activeElement === input) input.select(); },
    id(q) {
      const p = plain(q); if (!p) return null;
      if (now?.text === p) return now.id;
      const same = all.filter(x => x.text === p), named = all.filter(x => x.name === p), near = find(q);
      const hit = [same, named, near].find(l => l.length === 1);
      if (!hit) throw Object.assign(new Error(t('Scegli un genere dall’elenco.')), { data: { field: 'genere' } });
      return hit[0].id;
    },
  };
}
export const genreOptions = (list, none) => [['', none], ...genreTree(list).flat.map(g => [g.id, g.path.join(' › ')])];
export const place = b => b.posizione && b.posizione_progressiva ? `${b.posizione} · ${b.posizione_progressiva}` : b.posizione;
/** The way to a place, from the house down. */
export const shelf = p => p.percorso ?? [p.stanza, p.scaffale, p.mensola].filter(Boolean).join(' · ');
/** The buttons under a list that has more than one page. */
export function pager(r) {
  const pages = Math.ceil(r.total / r.per);
  return pages > 1 ? h`<nav class="pagine" aria-label="${t('Pagine')}"><button class="b ico" data-p="${r.page - 1}" ${r.page < 2 ? h`disabled` : ''} aria-label="${t('Pagina precedente')}">${icon('su')}</button><span>${t('Pagina {n} di {m}', { n: r.page, m: pages })}</span><button class="b ico" data-p="${r.page + 1}" ${r.page >= pages ? h`disabled` : ''} aria-label="${t('Pagina successiva')}">${icon('giu')}</button></nav>` : '';
}
