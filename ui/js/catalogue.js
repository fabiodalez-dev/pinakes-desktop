// The front page of the area to look at things: the covers in front, then the whole collection with every filter one click away.
import { $, $$, by, count, cover, fail, get, h, HALVES, HOUSE, icon, inside, level, MAKER, place, plural, put, rating, shelf, state, statesOf, t, waitFocus } from './lib.js';
import { suggestions } from './phrases.js';
import { controls, folder, jackets, saveButton, wireFolder, wireWall } from './shelf.js';
import { mayMark } from './marks.js';
import { parade } from './motion.js';
import { go, KINDS } from './app.js';
import { nearly, shelfGrid, table, view, views, switchView } from './books.js';
import { heading } from './names.js';
import { pickBox, wirePicks } from './pick.js';
import { nearby } from './emeroteca.js';
import { inBooks } from './fulltext.js';

const LONG = { autore: 'authors', editore: 'publishers', collana: 'series', genere: 'genres', raccolta: 'collections', tag: 'tags' }, PER = 60;
const FLAGS = ['preferiti', 'disponibili', 'prestati'], PICKS = ['q', 'stato', ...Object.keys(LONG), 'posizione', 'lingua', 'anno_da', 'anno_a', 'voto', 'ore', ...FLAGS];
export const catalogueKeys = ['media', 'sort', 'dir', ...PICKS];
let seen = {};
// where one was: opening an item and coming back shows the same covers at the same height
const fresh = () => ({ at: '', pages: 1, top: 0, ids: [], more: false, selection: {} });
let left = fresh();
export function resetCatalogue() { left = fresh(); seen = {}; }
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

// Show the details already returned with the page, without requesting each title separately.
const records = items => h`<ul class="schede-lettura">${items.map(b => h`<li class="volume"><a href="#/scheda/${b.id}">
  ${cover(b)}<div class="sommario">
    <h2>${b.titolo}</h2>${by(b) ? h`<p class="firma">${by(b)}</p>` : ''}
    <p>${[b.editori[0]?.nome, b.anno_pubblicazione, b.genere].filter(Boolean).join(' · ')}</p>
    ${b.descrizione ? h`<p class="assaggio">${b.descrizione}</p>` : ''}
    <div class="stato-scheda">${state(b)} ${rating(b.rating)}</div>
    ${b.posizione ? h`<p class="posto">${icon('luogo')}${place(b)}</p>` : ''}
  </div></a></li>`)}</ul>`;

export async function catalogue(el, _m, q) {
  const p = Object.fromEntries([...q].filter(([k, v]) => v !== '' && catalogueKeys.includes(k)));
  const at = new URLSearchParams(p).toString(), pages = left.at === at ? left.pages : 1;
  const load = page => get('/books', { ...query(at), page });
  const named = async k => (await get(`/${LONG[k]}/${p[k]}`).catch(() => null))?.nome ?? p[k];
  const [o, names, who, archive, quotes, press, first, ...rest] = await Promise.all([
    get('/overview', p), Promise.all(Object.keys(LONG).filter(k => p[k]).map(async k => [k, await named(k)])),
    heading(p, true), p.q ? get('/archives/units', { q: p.q, per: 1, pubblici: 1 }) : null,
    p.q?.length >= 3 && (!inside.is || inside.name) ? get('/browse/quotes', { q: p.q, conta: 1 }).catch(() => null) : null,
    Promise.all([nearby(p, '/catalogo'), inBooks(p.q, '/catalogo')]), ...Array.from({ length: pages }, (_, i) => load(i + 1)),
  ]);
  const name = Object.fromEntries(names), papers = archive?.total;
  const items = [first, ...rest].flatMap(r => r.items);
  const T = o.totali, media = p.media ?? '', kinds = KINDS(), words = statesOf(media), chosen = PICKS.filter(k => p[k] && k !== 'anno_a');
  const to = n => { const u = new URLSearchParams(Object.entries({ ...p, ...n }).filter(([, v]) => v !== '' && v != null)).toString(); return '/catalogo' + (u ? '?' + u : ''); };
  const all = o.tipi.reduce((a, x) => a + x.n, 0), here = Object.fromEntries(o.tipi.map(x => [x.id, x.n]));
  const years = n => `${n}–${+n + 9}`;
  // short lists come with the page, long ones when their box is opened
  const SHORT = {
    posizione: [t('Posizione'), o.posizioni.map(x => [x.id, shelf(x), x.n])], lingua: [t('Lingua'), o.lingue.map(x => [x.id, x.nome, x.n])],
    anno_da: [t('Epoca'), o.epoche.map(x => [x.id, years(x.id), x.n])], stato: [{ disco: t('Ascolto'), dvd: t('Visione') }[media] ?? t('Stato'), Object.keys(words).map(k => o.stati.find(x => x.id === k)).filter(Boolean).map(x => [x.id, t(words[x.id]), x.n])],
    voto: [t('Voto'), HALVES.map(n => [n, plural(n, 'Almeno {n} stella', 'Almeno {n} stelle')])],
    ...(inside.looks && !inside.name ? {} : { ore: [t('Tempo'), [1, 2, 3, 5, 8, 12, 20].map(n => [n, plural(n, 'Entro {n} ora', 'Entro {n} ore')])] }),
  };
  const said = { ...name, ore: p.ore && plural(+p.ore, 'Entro {n} ora', 'Entro {n} ore'), voto: p.voto && plural(+p.voto, 'Almeno {n} stella', 'Almeno {n} stelle'), anno_da: p.anno_da && (p.anno_a === p.anno_da ? p.anno_da : years(p.anno_da)), stato: p.stato && t(words[p.stato] ?? p.stato), lingua: p.lingua, q: p.q && `“${p.q}”`, preferiti: t('Preferiti'), disponibili: t('Disponibili in casa'), prestati: t('In prestito'), posizione: SHORT.posizione[1].find(x => String(x[0]) === p.posizione)?.[1] ?? t('Posizione') };
  const box = (k, label, list) => pickBox(k, label, p[k], list);
  const flag = (k, l, n) => n || p[k] ? h`<button type="button" class="chip" data-flag="${k}" aria-pressed="${String(!!p[k])}">${l} <small>${count(n)}</small></button>` : '';
  // a list of one's own that is still empty says how to fill it
  const own = chosen.length === 1 && !media && mayMark({}) && (p.preferiti ? [t('Ancora nessun preferito'), t('Il tasto «Preferito», nella pagina di ogni libro, lo aggiunge qui.')] : p.stato === 'in_lettura' ? [t('Nessun libro in lettura'), t('Il tasto «In lettura», nella pagina di ogni libro, lo aggiunge qui.')] : null);
  const [empty, hint] = own || (chosen.length || media ? [t('Nessun libro corrisponde'), t('Prova con meno parole o togli qualche filtro.')] : [t('Lo scaffale è ancora vuoto'), t('Bastano un ISBN o un titolo.')]);
  const none = h`<div class="vuoto"><h2>${empty}</h2><p>${hint}</p><div class="azioni">${chosen.length || media ? h`<a class="b" href="#/catalogo">${t('Mostra tutto')}</a>` : inside.looks ? '' : h`<a class="b p" href="#/aggiungi">${t('Aggiungi un libro')}</a>`}</div></div>`;
  const wall = view === 'scaffale';
  // on the shelf the tabs of the kinds are folded away with the boxes: the kind chosen is said with the rest
  const shown = wall && media ? ['media', ...chosen] : chosen;
  said.media = kinds[media]?.[0];
  const draw = wall ? jackets : view === 'schede' ? records : view === 'lista' ? l => table(l, null, 'scheda') : l => shelfGrid(l, null, 'scheda');
  // A small library needs one place for the first book, not two copies of its cover.
  const only = first.total === 1 && !chosen.length && !media && !p.sort && view === 'griglia' ? items[0] : null;
  const single = b => h`<article class="volume unico"><a href="#/scheda/${b.id}">
    ${cover(b, true)}<div><h2>${b.titolo}</h2><p class="chi">${by(b)}</p>
    <p>${[b.editori[0]?.nome, b.anno_pubblicazione].filter(Boolean).join(' · ')}</p>
    <p class="dove">${state(b)} ${rating(b.rating)}${b.posizione ? h`<span>${icon('luogo')}${place(b)}</span>` : ''}</p>
    ${b.descrizione ? h`<p class="estratto">${b.descrizione}</p>` : ''}
    <span class="b p">${t('Apri scheda')}${icon('giu')}</span></div></a></article>`;
  // The default order already has the newest items. No second catalogue request.
  const front = chosen.length || p.sort || first.total < 2 || view !== 'griglia' ? [] : items.slice(0, 11);
  // Only the page that wins the navigation race may change the carousel and scroll history.
  const proposal = await suggestions(p.q, to, !first.total);
  if (!el.current()) return;
  put(el, h`<h1 class="sr">${t('Catalogo')}</h1>
    ${front.length ? h`<section class="palco" aria-label="${t('Ultimi arrivi')}"><div class="dentro"><div class="insegna"></div><div class="giostra">${front.map(b => h`<a href="#/scheda/${b.id}" title="${b.titolo}">${cover(b, true)}</a>`)}</div></div></section>` : ''}
    <div class="corpo">${who?.html ?? ''}<nav class="generi-cat" aria-label="${t('Tipo')}">${Object.entries(kinds).filter(([k]) => k === '' || k === media || o.tipi_presenti.includes(k)).map(([k, [n, i]]) => h`<a href="#${to({ media: k })}" data-tipo="${k}" ${k === media ? h`aria-current="true"` : ''}>${icon(i)}<span>${k ? n : t('Tutti')}</span><b>${count(k ? here[k] ?? 0 : all)}</b></a>`)}</nav>
    <div class="cat-filtri"><div class="tendine" role="group" aria-label="${t('Filtri')}">${box('autore', t(MAKER[media] ?? 'Autore'))}${box('editore', t(HOUSE[media] ?? 'Editore'))}${o.generi.length || p.genere ? box('genere', t('Genere')) : ''}${T.in_collana || p.collana ? box('collana', t('Collana')) : ''}${T.in_raccolta || p.raccolta ? box('raccolta', t('Raccolta')) : ''}${T.con_tag || p.tag ? box('tag', t('Tag')) : ''}${Object.entries(SHORT).filter(([k, [, l]]) => l.length || p[k]).map(([k, [l, list]]) => box(k, l, list))}${flag('preferiti', t('Preferiti'), T.preferiti)}${flag('disponibili', t('Disponibili in casa'), T.disponibili)}${flag('prestati', t('In prestito'), T.prestati)}</div>
      <div class="fila"><div class="chips">${folder()}<p class="esiti" role="status">${proposal.hits ? t('Risultati suggeriti: {n}', { n: count(proposal.hits) }) : t('Risultati: {n}', { n: count(first.total) })}</p>${shown.length ? h`<span class="attivi">${icon('filtro')}${t('Filtri attivi')}</span>` : ''}${shown.map(k => h`<button type="button" class="chip attivo" data-off="${k}" title="${t('Togli il filtro')}">${said[k]}${icon('x')}<span class="sr">${t('Rimuovi')}</span></button>`)}${shown.length ? h`<a class="link" href="#/catalogo${media && !wall ? '?media=' + media : ''}">${t('Rimuovi tutti i filtri')}</a>` : ''}${chosen.length || media || p.sort ? saveButton() : ''}</div>
      <form class="barra"><label><span class="sr">${t('Ordina per')}</span><select name="sort">${[['', t('Ultimi aggiunti')], ['titolo', t('Titolo')], ['autore', t('Autore')], ['anno', t('Anno')], ['collana', t('Collana')], ['voto', t('Voto')], ['letto', t('Data di lettura')], ['posizione', t('Posizione')], ...(p.raccolta ? [['raccolta', t('Ordine della raccolta')]] : []), ...(media === 'dvd' || p.sort === 'imdb' ? [['imdb', t('Voto su IMDb')]] : [])].map(([k, l]) => h`<option value="${k}" ${k === (p.sort || '') ? h`selected` : ''}>${l}</option>`)}</select></label>
      ${p.sort ? h`<button type="button" class="b ico" id="dir" aria-label="${p.dir === 'desc' ? t('Ordine crescente') : t('Ordine decrescente')}">${icon(p.dir === 'desc' ? 'sotto' : 'sopra')}</button>` : ''}
      ${wall ? controls() : ''}${views(view)}</form></div></div>
    ${proposal.html || ''}
    ${quotes?.total ? h`<p class="rimando-frasi"><a class="link" href="#/catalogo/citazioni?q=${encodeURIComponent(p.q)}">${t('Citazioni')} · ${count(quotes.total)}</a></p>` : ''}
    ${papers ? h`<p><a class="link" id="negli-archivi" href="#/catalogo/archivi?q=${encodeURIComponent(p.q)}">${t('Negli archivi: {n}', { n: count(papers) })}</a></p>` : ''}${press}
    ${wall ? h`<aside class="ispettore" aria-label="${t('Dettagli')}" hidden></aside>` : ''}
    ${items.length ? '' : h`<div class="quasi"></div>`}<div id="esito">${only ? single(only) : items.length ? draw(items) : proposal.hits ? '' : none}</div>
    <div class="altri" ${items.length < first.total ? '' : h`hidden`}><button type="button" class="b">${t('Mostra altri')}</button></div>${items.length ? h`<div class="quasi"></div>` : ''}</div>`);
  nearly($('.quasi', el), query(at), to, draw);
  who?.wire(el);
  const selection = left.at === at ? left.selection : {};
  wireFolder(el);
  wireWall(el, items, p, selection);
  if (front.length) {
    const key = front.map(b => b.id).join(), at0 = seen.key === key ? seen.on : Math.min(2, Math.floor((front.length - 1) / 2));
    const step = parade(el, front, at0, (b, i) => {
      seen = { key, on: i };
      put($('.insegna', el), h`<h2><a href="#/scheda/${b.id}">${b.titolo}</a></h2>${by(b) ? h`<p class="chi">${by(b)}</p>` : ''}<p class="quando">${[b.anno_pubblicazione, b.editori[0]?.nome].filter(Boolean).join(', ')}</p><p class="dove">${state(b)} ${rating(b.rating)}${b.posizione ? h`<span>${icon('luogo')}${place(b)}</span>` : ''}</p>
        <div class="passi"><a class="b p" href="#/scheda/${b.id}">${t('Apri scheda')}${icon('giu')}</a>
        ${front.length > 1 ? h`<button type="button" class="b ico" data-giro="-1" aria-label="${t('Precedente')}" ${i ? '' : h`disabled`}>${icon('su')}</button><button type="button" class="b ico" data-giro="1" aria-label="${t('Successivo')}" ${i < front.length - 1 ? '' : h`disabled`}>${icon('giu')}</button>` : ''}<span>${t('Ultimi arrivi')} · ${i + 1} / ${front.length}</span></div>`);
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
  $('#dir', el)?.addEventListener('click', () => set({ dir: p.dir === 'desc' ? '' : 'desc' }, '#dir'));
  for (const button of $$('[data-vista]', bar)) {
    const mode = button.dataset.vista;
    button.onclick = () => switchView(el, () => set({}, `[data-vista="${mode}"]`), mode);
  }
  $$('[data-flag]', el).forEach(b => b.onclick = () => set({ [b.dataset.flag]: now()[b.dataset.flag] ? '' : 1 }, `[data-flag=${b.dataset.flag}]`));
  $$('.generi-cat a', el).forEach(a => a.onclick = e => { e.preventDefault(); set({ media: a.dataset.tipo }, `.generi-cat [data-tipo="${a.dataset.tipo}"]`); });
  $$('[data-off]', el).forEach(b => b.onclick = () => set({ [b.dataset.off]: '', ...(b.dataset.off === 'anno_da' ? { anno_a: '' } : {}) }, '#trova [name=q]'));

  wirePicks(el, { asked: p, now, choose: (k, v) => set({ [k]: v, ...(k === 'anno_da' ? { anno_a: v && +v + 9 } : {}) }, `[data-f=${k}] summary`) });

  // the rest arrives while one scrolls
  if (!el.current()) return;
  left = { at, pages, selection, top: left.at === at ? left.top : 0, ids: items.map(x => x.id), more: items.length < first.total };
  const mine = left;
  el.dataset.top = mine.top;
  const scroll = () => { if (el.isConnected) mine.top = main.scrollTop; };
  main.addEventListener('scroll', scroll);
  const more = $('.altri', el), list = view === 'lista' ? '#esito tbody' : '#esito ul';
  let busy = false;
  const next = async () => {
    if (busy || more.hidden) return;
    busy = true;
    const r = await load(mine.pages + 1).catch(e => { if (el.isConnected) fail(e); });
    busy = false;
    if (!r || !el.isConnected) return;
    if (wall) {
      items.push(...r.items);
      if (r.items.length && $('[data-action=dopo]', el) && items.at(-r.items.length - 1)?.id == $('.parete [aria-current]', el)?.dataset.libro) $('[data-action=dopo]', el).disabled = false;
    }
    mine.pages++; mine.ids.push(...r.items.map(x => x.id));
    $(list, el).append(...$(list.slice(7), put(document.createElement('div'), draw(r.items))).children);
    level($(list, el));
    more.hidden = !r.items.length || mine.pages * PER >= r.total; mine.more = !more.hidden;
    watch.unobserve(more); if (!more.hidden) watch.observe(more);
  };
  const watch = new IntersectionObserver(x => { if (x[0].isIntersecting) next(); }, { root: main, rootMargin: '900px' });
  $('button', more).onclick = next;
  if (!more.hidden) watch.observe(more);
  el.dispose = () => { watch.disconnect(); main.removeEventListener('scroll', scroll); };
}
/** The arrows of the keyboard turn the covers in front. */
document.addEventListener('keydown', e => {
  const way = { ArrowLeft: -1, ArrowRight: 1 }[e.key], page = $('#main').firstElementChild;
  if (!way || !page?.giro || e.metaKey || e.ctrlKey || e.altKey || e.shiftKey || e.target.closest?.('input,select,details') || $('dialog[open]')) return;
  e.preventDefault(); page.giro(way);
});
