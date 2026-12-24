import { $, $$, api, by, count, cover, day, fail, get, h, icon, put, setLocale, t, toast } from './lib.js';
import * as books from './books.js';
import * as rest from './rest.js';

const MENU = () => [
  ['/', 'casa', t('Panoramica'), t('Letture e novità')], ['/libri', 'libri', t('Collezione'), t('Libri, dischi e film')], ['/aggiungi', 'piu', t('Aggiungi'), t('Codice, titolo o a mano')],
  ['/desideri', 'cuore', t('Desideri'), t('Da comprare')], ['/prestiti', 'mano', t('Prestiti'), t('Chi ha i tuoi libri')], null,
  ['/archivio', 'gente', t('Archivio'), t('Autori, editori, generi, collane')], ['/scaffali', 'luogo', t('Scaffali'), t('Dove sta ogni libro')], ['/statistiche', 'grafico', t('Statistiche'), t('Letture e collezione')], null,
  ['/scambio', 'file', t('Importa ed esporta'), t('File, copie, Pinakes web')], ['/impostazioni', 'ruota', t('Impostazioni'), t('Lingua, cataloghi, cestino')],
];

function side() {
  put($('#side'), h`<div class="brand"><a href="#/"><img src="logo.png" alt="Pinakes"></a><button id="menu" class="b ico" aria-label="${t('Menu')}" aria-expanded="false">${icon('menu')}</button></div>
    ${MENU().map(m => m ? h`<a class="voce" href="#${m[0]}">${icon(m[1])}<span>${m[2]}<small>${m[3]}</small></span>${m[0] === '/prestiti' ? h`<span class="n" id="late"></span>` : ''}</a>` : h`<hr>`)}`);
  $('#side').setAttribute('aria-label', t('Menu'));
  $('#menu').onclick = () => $('#menu').setAttribute('aria-expanded', String($('#side').classList.toggle('aperto')));
}
export async function late() {
  const n = (await get('/loans', { stato: 'scaduti' })).items.length;
  if ($('#late')) { $('#late').textContent = n || ''; $('#late').title = n ? t('Prestiti scaduti: {n}', { n }) : ''; }
}

async function home(el) {
  const [s, reading, last, out] = await Promise.all([get('/stats'), get('/books', { stato: 'in_lettura', desiderata: 0, per: 12 }), get('/books', { desiderata: 0, per: 12 }), get('/loans', { stato: 'aperti' })]);
  const T = s.totali;
  if (!T.libri && !s.desiderata) {
    return put(el, h`<div class="testa"><div><h1>${t('La tua biblioteca')}</h1></div></div>
      <div class="vuoto"><h2>${t('Lo scaffale è ancora vuoto')}</h2><p>${t('Aggiungi il primo libro con il codice ISBN che trovi sul retro, oppure importa un elenco che hai già.')}</p>
      <div class="azioni"><a class="b p" href="#/aggiungi">${icon('piu')}${t('Aggiungi un libro')}</a><a class="b" href="#/scambio">${t('Importa un file')}</a></div></div>`);
  }
  put(el, h`<div class="testa"><div><h1>${t('La tua biblioteca')}</h1></div><a class="b p" href="#/aggiungi">${icon('piu')}${t('Aggiungi un libro')}</a></div>
    <ul class="cifre"><li><a href="#/libri"><b>${count(T.libri)}</b>${t('titoli')}</a></li><li><a href="#/libri?stato=letto"><b>${count(T.letti)}</b>${t('letti')}</a></li><li><a href="#/libri?stato=da_leggere"><b>${count(T.da_leggere)}</b>${t('da leggere')}</a></li><li><a href="#/prestiti"><b>${count(s.prestati)}</b>${t('in prestito')}</a></li><li><a href="#/desideri"><b>${count(s.desiderata)}</b>${t('desideri')}</a></li></ul>
    ${reading.items.length ? h`<section><h2>${t('In lettura')}</h2><br><div class="lettura">${reading.items.map(b => h`<article data-id="${b.id}"><a href="#/libro/${b.id}">${cover(b, true)}</a><div><a href="#/libro/${b.id}">${b.titolo}</a><p>${by(b)}</p>
      ${b.numero_pagine ? h`<progress max="${b.numero_pagine}" value="${b.pagina_corrente ?? 0}" aria-label="${t('Avanzamento')}"></progress>` : ''}
      <form><input name="p" type="number" min="0" ${b.numero_pagine ? h`max="${b.numero_pagine}"` : ''} value="${b.pagina_corrente ?? ''}" aria-label="${t('Pagina')}" placeholder="${t('Pagina')}"><button class="b">${t('Segna')}</button></form></div></article>`)}</div></section>` : ''}
    <section class="sez"><div class="testa"><h2>${t('Ultimi arrivi')}</h2><a class="link" href="#/libri">${t('Vedi tutti')}</a></div>${books.shelfGrid(last.items)}</section>
    ${out.items.length ? h`<section class="sez"><div class="testa"><h2>${t('Fuori casa')}</h2><a class="link" href="#/prestiti">${t('Vedi tutti')}</a></div>${rest.loanTable(out.items.slice(0, 6), true)}</section>` : ''}`);
  $$('.lettura form', el).forEach(f => f.onsubmit = async e => {
    e.preventDefault();
    const id = f.closest('article').dataset.id, b = reading.items.find(x => x.id == id), p = +f.p.value;
    try {
      const end = b.numero_pagine && p >= b.numero_pagine;
      await api('PUT', `/books/${id}`, { pagina_corrente: f.p.value, ...(end ? { stato_lettura: 'letto' } : {}) });
      toast(end ? t('Libro finito.') : t('Segnalibro salvato.')); home(el);
    } catch (x) { fail(x); }
  });
}

const ROUTES = [
  [/^\/$/, home], [/^\/libri$/, books.list], [/^\/desideri$/, (el, m, q) => books.list(el, m, q, true)], [/^\/aggiungi$/, books.add], [/^\/libro\/(\d+)$/, books.show], [/^\/libro\/(\d+)\/modifica$/, books.edit], [/^\/nuovo$/, books.create],
  [/^\/prestiti$/, rest.loans], [/^\/archivio(?:\/(\w+))?$/, rest.archive], [/^\/scaffali$/, rest.shelves], [/^\/scaffali\/(\d+)$/, rest.oneShelf], [/^\/statistiche$/, rest.stats], [/^\/scambio$/, rest.files], [/^\/impostazioni$/, rest.settings], [/^\/cestino$/, rest.trash],
];
let here = null, shown = 0;
export async function render() {
  const target = location.hash.slice(1) || '/';
  if (books.dirty() && target !== here && !await books.leave()) { history.replaceState(null, '', '#' + here); return; }
  const same = here?.split('?')[0] === target.split('?')[0];
  here = target;
  const [path, qs] = target.split('?');
  const el = document.createElement('div'), me = ++shown;
  $$('#side a.voce').forEach(a => {
    const p = a.getAttribute('href').slice(1);
    const on = p === '/' ? path === '/' : path.startsWith(p) || (p === '/libri' && path.startsWith('/libro/')) || (p === '/aggiungi' && path === '/nuovo') || (p === '/impostazioni' && path === '/cestino');
    on ? a.setAttribute('aria-current', 'page') : a.removeAttribute('aria-current');
  });
  $('#side').classList.remove('aperto');
  const hit = ROUTES.find(([r]) => r.test(path));
  try {
    if (hit) await hit[1](el, path.match(hit[0]), new URLSearchParams(qs));
    else put(el, h`<div class="vuoto"><h2>${t('Pagina non trovata')}</h2><p></p><a class="b" href="#/">${t('Panoramica')}</a></div>`);
  } catch (e) {
    if (me === shown) put(el, h`<div class="vuoto"><h2>${e.message}</h2><p></p><a class="b" href="#/">${t('Panoramica')}</a></div>`);
    console.error(e);
  }
  if (me !== shown) return;
  const top = $('#main').scrollTop;
  $('#main').replaceChildren(el);
  $('#main').scrollTop = same ? top : 0;
  document.title = ($('h1', el)?.textContent ? $('h1', el).textContent + ' · ' : '') + 'Pinakes Desktop';
  if (!same) { ($('[autofocus]', el) ?? $('#main')).focus({ preventScroll: true }); }
  late().catch(() => {});
}
export const go = p => { if (location.hash === '#' + p) render(); else location.hash = p; };

const LANGS = [['it', 'Italiano'], ['en', 'English'], ['fr', 'Français'], ['de', 'Deutsch'], ['da', 'Dansk']];
async function start() {
  const s = await get('/settings');
  if (!s.lingua) {
    const guess = navigator.language.slice(0, 2);
    await setLocale(LANGS.some(l => l[0] === guess) ? guess : 'en');
    document.body.className = 'solo';
    put($('#main'), h`<div class="benvenuto"><img src="logo.png" alt="Pinakes"><h1>${t('La tua biblioteca, sul tuo computer')}</h1><p class="sotto">${t('Scegli la lingua. I dati restano in questo computer.')}</p><div class="lingue">${LANGS.map(([k, l]) => h`<button class="b" lang="${k}" data-l="${k}">${l}</button>`)}</div></div>`);
    $$('[data-l]').forEach(b => b.onclick = async () => { try { await api('PUT', '/settings', { lingua: b.dataset.l }); document.body.className = ''; await start(); } catch (e) { fail(e); } });
    return;
  }
  await setLocale(s.lingua);
  $('#side').hidden = false;
  side();
  window.onhashchange = render;
  await render();
}
export const restart = start;
document.addEventListener('keydown', e => {
  if (e.metaKey || e.ctrlKey || e.altKey || e.target.closest?.('input,textarea,select,dialog') || $('dialog[open]') || $('#side').hidden) return;
  if (e.key === '/') { e.preventDefault(); const s = $('.cerca input'); if (s) s.focus(); else { go('/libri'); setTimeout(() => $('.cerca input')?.focus(), 200); } }
  if (e.key === '?') {
    e.preventDefault();
    const d = put(document.createElement('dialog'), h`<h2>${t('Tasti rapidi')}</h2><dl class="tasti"><dt><kbd>/</kbd></dt><dd>${t('Cerca nella collezione')}</dd><dt><kbd>n</kbd></dt><dd>${t('Aggiungi un libro')}</dd><dt><kbd>?</kbd></dt><dd>${t('Mostra questo elenco')}</dd><dt><kbd>Esc</kbd></dt><dd>${t('Chiudi')}</dd></dl><div class="azioni"><button class="b p">${t('Chiudi')}</button></div>`);
    document.body.append(d); d.showModal(); d.onclose = () => d.remove(); $('button', d).onclick = () => d.close();
  }
  if (e.key === 'n') { e.preventDefault(); go('/aggiungi'); }
});
window.addEventListener('beforeunload', e => { if (books.dirty()) e.preventDefault(); });
start().catch(e => put($('#main'), h`<div class="vuoto"><h2>${e.message}</h2></div>`));
export { day };
