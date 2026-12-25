// The front page of the area to look at things: the covers in front, then the whole collection with every filter one click away.
import { $, $$, api, by, count, cover, get, h, HALVES, HOUSE, icon, inside, MAKER, put, rating, shelf, state, statesOf, t, waitFocus } from './lib.js';
import { parade } from './motion.js';
import { go, KINDS } from './app.js';
import { nearly, shelfGrid, table } from './books.js';
import { nearby } from './emeroteca.js';

const LONG = { autore: 'authors', editore: 'publishers', collana: 'series', genere: 'genres', raccolta: 'collections', tag: 'tags' }, PER = 60;
const FLAGS = ['preferiti', 'prestati'], PICKS = ['q', 'stato', ...Object.keys(LONG), 'posizione', 'lingua', 'anno_da', 'anno_a', 'voto', 'ore', ...FLAGS];
let view = null, seen = {};
// where one was: opening an item and coming back shows the same covers at the same height
let left = { at: '', pages: 1, top: 0, ids: [], more: false };
const query = at => ({ ...Object.fromEntries(new URLSearchParams(at)), desiderata: 0, per: PER });
/** What comes before and after an item, in the order the catalogue was last seen in. */
export async function neighbours(id) {
  const mine = left, i = mine.ids.indexOf(id);
  if (i >= 0 && i === mine.ids.length - 1 && mine.more) {
    const r = await get('/books', { ...query(mine.at), page: mine.pages + 1 }).catch(() => null);
    if (r && mine.ids.length - 1 === i) { mine.ids.push(...r.items.map(x => x.id)); mine.pages++; mine.more = r.items.length > 0 && mine.pages * PER < r.total; }
  }
  return { at: mine.at, before: i > 0 ? mine.ids[i - 1] : null, after: i >= 0 ? mine.ids[i + 1] ?? null : null };
}

export async function catalogue(el, _m, q) {
  view ??= (await get('/settings')).vista || 'griglia';
  const p = Object.fromEntries([...q].filter(([k, v]) => v !== '' && ['media', 'sort', 'dir', ...PICKS].includes(k)));
  const at = new URLSearchParams(p).toString(), pages = left.at === at ? left.pages : 1;
  const load = page => get('/books', { ...query(at), page });
  const named = async k => (await get(`/${LONG[k]}/${p[k]}`).catch(() => null))?.nome ?? p[k];
  const [o, first, ...rest] = await Promise.all([get('/overview', p), ...Array.from({ length: pages }, (_, i) => load(i + 1))]);
  const name = Object.fromEntries(await Promise.all(Object.keys(LONG).filter(k => p[k]).map(async k => [k, await named(k)])));
  const items = [first, ...rest].flatMap(r => r.items);
  const T = o.totali, media = p.media ?? '', kinds = KINDS(), words = statesOf(media), chosen = PICKS.filter(k => p[k] && k !== 'anno_a');
  const to = n => { const u = new URLSearchParams(Object.entries({ ...p, ...n }).filter(([, v]) => v !== '' && v != null)).toString(); return '/catalogo' + (u ? '?' + u : ''); };
  const all = o.tipi.reduce((a, x) => a + x.n, 0), here = Object.fromEntries(o.tipi.map(x => [x.id, x.n]));
  const years = n => `${n}–${+n + 9}`;
  // short lists come with the page, long ones when their box is opened
  const SHORT = {
    posizione: [t('Posizione'), o.posizioni.map(x => [x.id, shelf(x), x.n])], lingua: [t('Lingua'), o.lingue.map(x => [x.id, x.nome, x.n])],
    anno_da: [t('Epoca'), o.epoche.map(x => [x.id, years(x.id), x.n])], stato: [{ disco: t('Ascolto'), dvd: t('Visione'), videogioco: t('Stato'), gioco: t('Stato') }[media] ?? t('Lettura'), Object.keys(words).map(k => o.stati.find(x => x.id === k)).filter(Boolean).map(x => [x.id, t(words[x.id]), x.n])],
    voto: [t('Voto'), HALVES.map(n => [n, t('Almeno {n} stelle', { n: count(n) })])],
    ...(inside.looks ? {} : { ore: [t('Tempo'), [1, 2, 3, 5, 8, 12, 20].map(n => [n, t('Entro {n} ore', { n })])] }),
  };
  const said = { ...name, ore: p.ore && t('Entro {n} ore', { n: p.ore }), voto: p.voto && t('Almeno {n} stelle', { n: count(+p.voto) }), anno_da: p.anno_da && years(p.anno_da), stato: p.stato && t(words[p.stato] ?? p.stato), lingua: p.lingua, q: p.q && `“${p.q}”`, preferiti: t('Preferiti'), prestati: t('In prestito'), posizione: SHORT.posizione[1].find(x => String(x[0]) === p.posizione)?.[1] ?? t('Posizione') };
  const rows = (k, list) => list.map(([id, label, n, over]) => h`<li><button type="button" data-k="${k}" data-v="${id}" aria-pressed="${String(String(id) === p[k])}"><span>${over ? h`<small>${over}</small>` : ''}${label}</span>${n == null ? '' : h`<b>${count(n)}</b>`}</button></li>`);
  const box = (k, label, list) => h`<details class="tendina" data-f="${k}"><summary class="${p[k] ? 'on' : ''}">${label}${icon('sotto')}</summary><div>${list ? '' : h`<label class="cerca">${icon('cerca')}<span class="sr">${t('Cerca nell’elenco')}</span><input type="search" placeholder="${t('Cerca nell’elenco')}"></label>`}<ul>${list ? rows(k, list) : ''}</ul></div></details>`;
  const flag = (k, l, n) => n || p[k] ? h`<button type="button" class="chip" data-flag="${k}" aria-pressed="${String(!!p[k])}">${l} <small>${count(n)}</small></button>` : '';
  const none = h`<div class="vuoto"><h2>${chosen.length || media ? t('Nessun libro corrisponde') : t('Lo scaffale è ancora vuoto')}</h2><p>${chosen.length || media ? t('Prova con meno parole o togli qualche filtro.') : t('Bastano un ISBN o un titolo.')}</p><div class="azioni">${chosen.length || media ? h`<a class="b" href="#/catalogo">${t('Mostra tutto')}</a>` : inside.looks ? '' : h`<a class="b p" href="#/aggiungi">${t('Aggiungi un libro')}</a>`}</div></div>`;
  const draw = l => view === 'lista' ? table(l, null, 'scheda') : shelfGrid(l, null, 'scheda');
  const papers = p.q ? (await get('/archives/units', { q: p.q, per: 1, pubblici: 1 })).total : 0, press = await nearby(p, '/catalogo');
  // with nothing chosen, the last arrivals stand in front; a search or a filter goes straight to what it finds
  const faces = chosen.length || !items.length ? [] : (await get('/books', { desiderata: 0, per: 24, ...(media ? { media } : {}) })).items;
  const front = [...faces.filter(b => b.copertina), ...faces.filter(b => !b.copertina)].slice(0, 11);
  put(el, h`<h1 class="sr">${t('Catalogo')}</h1>
    ${front.length ? h`<section class="palco" aria-label="${t('Ultimi arrivi')}"><div class="dentro"><div class="insegna"></div><div class="giostra">${front.map(b => h`<a href="#/scheda/${b.id}">${cover(b, true)}</a>`)}</div></div></section>` : ''}
    <div class="corpo"><nav class="generi-cat" aria-label="${t('Tipo')}">${Object.entries(kinds).filter(([k]) => k === '' || k === media || o.tipi_presenti.includes(k)).map(([k, [n, i]]) => h`<a href="#${to({ media: k })}" data-tipo="${k}" ${k === media ? h`aria-current="true"` : ''}>${icon(i)}<span>${k ? n : t('Tutti')}</span><b>${count(k ? here[k] ?? 0 : all)}</b></a>`)}</nav>
    <div class="cat-filtri"><div class="tendine" role="group" aria-label="${t('Filtri')}">${box('autore', t(MAKER[media] ?? 'Autore'))}${box('editore', t(HOUSE[media] ?? 'Editore'))}${o.generi.length || p.genere ? box('genere', t('Genere')) : ''}${T.in_collana || p.collana ? box('collana', t('Collana')) : ''}${T.in_raccolta || p.raccolta ? box('raccolta', t('Raccolta')) : ''}${T.con_tag || p.tag ? box('tag', t('Tag')) : ''}${Object.entries(SHORT).filter(([k, [, l]]) => l.length || p[k]).map(([k, [l, list]]) => box(k, l, list))}${flag('preferiti', t('Preferiti'), T.preferiti)}${flag('prestati', t('In prestito'), T.prestati)}</div>
      <div class="fila"><div class="chips"><p class="esiti" role="status">${t('Risultati: {n}', { n: count(first.total) })}</p>${chosen.map(k => h`<button type="button" class="chip" data-off="${k}">${said[k]}${icon('x')}<span class="sr">${t('Rimuovi')}</span></button>`)}${chosen.length ? h`<a class="link" href="#/catalogo${media ? '?media=' + media : ''}">${t('Rimuovi tutti i filtri')}</a>` : ''}</div>
      <form class="barra"><label><span class="sr">${t('Ordina per')}</span><select name="sort">${[['', t('Ultimi aggiunti')], ['titolo', t('Titolo')], ['autore', t('Autore')], ['anno', t('Anno')], ['collana', t('Collana')], ['voto', t('Voto')], ['letto', t('Data di lettura')], ['posizione', t('Posizione')], ...(p.raccolta ? [['raccolta', t('Ordine della raccolta')]] : []), ...(media === 'dvd' || p.sort === 'imdb' ? [['imdb', t('Voto su IMDb')]] : [])].map(([k, l]) => h`<option value="${k}" ${k === (p.sort || '') ? h`selected` : ''}>${l}</option>`)}</select></label>
      <button type="button" class="b ico" id="vista" aria-label="${view === 'lista' ? t('Mostra copertine') : t('Mostra elenco')}">${icon(view === 'lista' ? 'griglia' : 'lista')}</button></form></div></div>
    ${papers ? h`<p><a class="link" id="negli-archivi" href="#/catalogo/archivi?q=${encodeURIComponent(p.q)}">${t('Negli archivi: {n}', { n: count(papers) })}</a></p>` : ''}${press}
    <div id="esito">${items.length ? draw(items) : none}</div>
    <div class="altri" ${items.length < first.total ? '' : h`hidden`}><button type="button" class="b">${t('Mostra altri')}</button></div><div class="quasi"></div></div>`);
  nearly($('.quasi', el), query(at), to, draw);
  if (front.length) {
    const key = front.map(b => b.id).join(), at0 = seen.key === key ? seen.on : Math.min(2, Math.floor((front.length - 1) / 2));
    const step = parade(el, front, at0, (b, i) => {
      seen = { key, on: i };
      put($('.insegna', el), h`<h2><a href="#/scheda/${b.id}">${b.titolo}</a></h2>${by(b) ? h`<p class="chi">${by(b)}</p>` : ''}<p class="quando">${[b.anno_pubblicazione, b.editori[0]?.nome].filter(Boolean).join(', ')}</p><p>${state(b)} ${rating(b.rating)}</p>
        ${front.length > 1 ? h`<div class="passi"><button type="button" class="b ico" data-giro="-1" aria-label="${t('Precedente')}" ${i ? '' : h`disabled`}>${icon('su')}</button><button type="button" class="b ico" data-giro="1" aria-label="${t('Successivo')}" ${i < front.length - 1 ? '' : h`disabled`}>${icon('giu')}</button></div>` : ''}`);
    });
    el.addEventListener('click', e => {
      const g = e.target.closest('[data-giro]')?.dataset.giro;
      if (!g) return;
      step(+g);
      ($(`[data-giro="${g}"]:not(:disabled)`, el) ?? $('[data-giro]:not(:disabled)', el))?.focus();
    });
    el.giro = step;
  }

  // from where the address is now: a second click may come before the page of the first is drawn
  const now = () => Object.fromEntries(new URLSearchParams(location.hash.split('?')[1] ?? ''));
  const set = (n, focus) => { go(to({ ...Object.fromEntries(Object.keys(p).map(k => [k, ''])), ...now(), ...n })); if (focus) waitFocus(focus); };
  const bar = $('.barra', el), main = $('#main');
  bar.onsubmit = e => e.preventDefault();
  bar.sort.onchange = () => set({ sort: bar.sort.value, dir: ['voto', 'letto', 'anno', 'imdb'].includes(bar.sort.value) ? 'desc' : '' }, '.cat-filtri [name=sort]');
  $('#vista', el).onclick = async () => { view = view === 'lista' ? 'griglia' : 'lista'; await api('PUT', '/settings', { vista: view }); set({}, '#vista'); };
  $$('[data-flag]', el).forEach(b => b.onclick = () => set({ [b.dataset.flag]: now()[b.dataset.flag] ? '' : 1 }, `[data-flag=${b.dataset.flag}]`));
  $$('.generi-cat a', el).forEach(a => a.onclick = e => { e.preventDefault(); set({ media: a.dataset.tipo }, `.generi-cat [data-tipo="${a.dataset.tipo}"]`); });
  $$('[data-off]', el).forEach(b => b.onclick = () => set({ [b.dataset.off]: '', ...(b.dataset.off === 'anno_da' ? { anno_a: '' } : {}) }, '#trova [name=q]'));

  // one box open at a time; Esc or a click elsewhere closes it
  const boxes = $$('.tendina', el), fill = async (d, nome) => {
    const k = d.dataset.f, r = await get('/overview/' + k, { ...p, nome });
    if (!d.isConnected || $('input', d).value.trim() !== nome) return;
    put($('ul', d), r.items.length ? h`${rows(k, r.items.map(x => [x.id, x.pseudonimo ? `${x.pseudonimo} (${x.nome})` : x.nome, x.n, x.sopra]))}${r.total > r.items.length ? h`<li class="nota">${t('Altri {n}: scrivi per trovarli.', { n: count(r.total - r.items.length) })}</li>` : ''}` : h`<li class="nota">${t('Nessuna voce.')}</li>`);
  };
  const shut = () => boxes.forEach(b => { b.open = false; });
  boxes.forEach(d => {
    const input = $('input', d);
    d.ontoggle = () => {
      if (!d.open) return;
      boxes.forEach(b => { if (b !== d) b.open = false; });
      // it never goes past the right edge of the window
      const panel = $('summary + div', d);
      panel.style.left = Math.min(0, document.documentElement.clientWidth - 16 - d.getBoundingClientRect().left - panel.offsetWidth) + 'px';
      // the arrows may already have gone into the list; one already there is still right: any choice draws the page again
      if (input) { if (!$('ul', d).contains(document.activeElement)) input.focus(); if (!$('li', d)) fill(d, input.value.trim()); }
    };
    let wait;
    if (input) input.oninput = () => { clearTimeout(wait); wait = setTimeout(() => fill(d, input.value.trim()), 150); };
    d.onkeydown = e => {
      if (e.key === 'Escape') { e.preventDefault(); d.open = false; $('summary', d).focus(); }
      const list = $$('li button', d), i = list.indexOf(document.activeElement);
      if (e.key === 'ArrowDown' || e.key === 'ArrowUp') { e.preventDefault(); d.open = true; const n = i + (e.key === 'ArrowDown' ? 1 : -1); (n < 0 ? input ?? $('summary', d) : list[Math.min(n, list.length - 1)])?.focus(); }
    };
    d.onclick = e => {
      const b = e.target.closest('[data-k]');
      if (!b) return;
      const k = b.dataset.k, v = b.dataset.v === now()[k] ? '' : b.dataset.v;
      d.open = false;
      set({ [k]: v, ...(k === 'anno_da' ? { anno_a: v && +v + 9 } : {}) }, `[data-f=${k}] summary`);
    };
  });
  el.addEventListener('click', e => { if (!e.target.closest('.tendina')) shut(); });

  // the rest arrives while one scrolls
  left = { at, pages, top: left.at === at ? left.top : 0, ids: items.map(x => x.id), more: items.length < first.total };
  const mine = left;
  el.dataset.top = mine.top;
  main.onscroll = () => { if (el.isConnected) mine.top = main.scrollTop; };
  const more = $('.altri', el), list = view === 'lista' ? '#esito tbody' : '#esito ul';
  let busy = false;
  const next = async () => {
    if (busy || more.hidden) return;
    busy = true;
    const r = await load(mine.pages + 1).catch(() => null);
    busy = false;
    if (!r || !el.isConnected) return;
    mine.pages++; mine.ids.push(...r.items.map(x => x.id));
    $(list, el).append(...$(list.slice(7), put(document.createElement('div'), draw(r.items))).children);
    more.hidden = !r.items.length || mine.pages * PER >= r.total; mine.more = !more.hidden;
    watch.unobserve(more); if (!more.hidden) watch.observe(more);
  };
  const watch = new IntersectionObserver(x => { if (x[0].isIntersecting) next(); }, { root: main, rootMargin: '900px' });
  $('button', more).onclick = next;
  if (!more.hidden) watch.observe(more);
}
/** The arrows of the keyboard turn the covers in front. */
document.addEventListener('keydown', e => {
  const way = { ArrowLeft: -1, ArrowRight: 1 }[e.key], page = $('#main').firstElementChild;
  if (!way || !page?.giro || e.metaKey || e.ctrlKey || e.altKey || e.shiftKey || e.target.closest?.('input,select,details') || $('dialog[open]')) return;
  e.preventDefault(); page.giro(way);
});
