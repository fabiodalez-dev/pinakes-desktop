// Collections made by hand and series: to look at in the one area, to put in order in the other.
import { $, $$, api, ask, by, checkbox, count, cover, fail, field, get, h, icon, inside as door, locale, mini, names, plural, put, rating, state, suggest, sure, t, toast, undoable, values } from './lib.js';
import { go, render } from './app.js';
import { batchButton, onlineInfo, wireBatch, wireIndex } from './series-index.js';
import { arrows, sortable } from './rest.js';
import { followButton, followState, wireFollow } from './releases.js';

export const SERIES = { collana: 'Collana', serie: 'Serie', universo: 'Universo', ciclo: 'Ciclo', stagione: 'Stagione', spin_off: 'Spin-off', arco: 'Arco narrativo', opera: 'Opera in più volumi', altro: 'Altro' };
const front = () => location.hash.startsWith('#/catalogo/'), at = () => front() ? '#/catalogo' : '#';
/** Up to four covers, one behind the other: the face of a group. */
const faces = l => h`<span class="mazzo" aria-hidden="true">${l.length ? l.map(b => cover({ ...b, autori: [] })) : h`<i></i>`}</span>`;
// Only the management area uses the overlapping stack. In the catalogue every cover is whole.
const display = x => h`<span class="ripiano tinta${x.id % 5}" aria-hidden="true">
  ${x.facce?.length ? x.facce.map(b => cover(b)) : icon('libri')}
</span>`;
const card = (x, to, more) => front() ? h`<li class="gruppo vetrina"><a href="${to}">
  ${display(x)}<span class="dati-gruppo"><b>${x.nome}</b><span>${more}</span>${x.nota ? h`<span class="nota-gruppo">${x.nota}</span>` : ''}</span>${icon('giu')}
</a></li>` : h`<li class="gruppo"><a href="${to}">${faces(x.facce)}<b>${x.nome}</b><span>${more}</span></a></li>`;
const inside = x => [x.tipo && x.tipo !== 'collana' ? t(SERIES[x.tipo]) : '', x.dinamica ? t('Dinamica') : '', plural(x.libri, '{n} elemento', '{n} elementi')].filter(Boolean).join(', ');

const plain = s => s.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase();
// Keep the filters in the address, so Back restores the list without a request per keystroke.
function localFilters(bar, draw) {
  const update = () => {
    const params = Object.fromEntries(Object.entries(values(bar)).map(([k, v]) => [k, v.trim()]).filter(([, v]) => v));
    const query = new URLSearchParams(params).toString();
    history.replaceState(history.state, '', location.hash.split('?')[0] + (query ? '?' + query : ''));
    draw();
  };
  bar.oninput = update;
  bar.onsubmit = e => e.preventDefault();
  draw();
}

async function collections(el, q) {
  const { items } = await get('/collections');
  put(el, h`<div class="corpo indice-consulta raccolte">
    <div class="testa"><div><h1>${t('Raccolte')}</h1><p role="status"></p></div></div>
    <form class="barra" role="search" aria-label="${t('Raccolte')}">
      <label class="cerca">${icon('cerca')}<span class="sr">${t('Cerca')}</span><input type="search" name="q" value="${q.get('q')}" placeholder="${t('Nome o nota della raccolta')}"></label>
      <label><span class="sr">${t('Ordina per')}</span><select name="sort">
        <option value="">${t('Ordine della raccolta')}</option>
        <option value="nome">${t('Nome')}</option><option value="libri">${t('Più presenti')}</option>
      </select></label>
    </form>
    <div id="esito"></div>
    <a class="altre-serie" href="#/catalogo/collane">${t('Collane e serie')} ${icon('giu')}</a>
  </div>`);
  const bar = $('.barra', el);
  if (['libri', 'nome'].includes(q.get('sort'))) bar.sort.value = q.get('sort');
  localFilters(bar, () => {
    const term = plain(bar.q.value.trim());
    const list = items.filter(x => plain([x.nome, x.nota].join(' ')).includes(term));
    if (bar.sort.value === 'nome') list.sort((a, b) => a.nome.localeCompare(b.nome, locale));
    if (bar.sort.value === 'libri') list.sort((a, b) => b.libri - a.libri);
    $('[role=status]', el).textContent = t('Risultati: {n}', { n: count(list.length) });
    put($('#esito', el), list.length ? h`<ul class="gruppi">${list.map(x => card(x, `#/catalogo/raccolta/${x.id}`, inside(x)))}</ul>`
      : h`<div class="vuoto"><h2>${items.length ? t('Nessun risultato') : t('Nessuna raccolta')}</h2></div>`);
  });
}

export async function groups(el, _m, q) {
  if (front()) return collections(el, q);
  const [{ items }, { items: series }] = await Promise.all([get('/collections'), get('/series/tree')]);
  put(el, h`<div><div class="testa"><div><h1>${t('Raccolte')}</h1><p>${t('Elenchi personali, nell’ordine scelto, e collane con il loro contenuto.')}</p></div><div class="azioni">${items.length > 1 ? h`<button type="button" class="b" id="riordina">${t('Riordina')}</button>` : ''}<button type="button" class="b" id="nd">${icon('filtro')}${t('Nuova raccolta dinamica')}</button><button type="button" class="b p" id="n">${icon('piu')}${t('Nuova raccolta')}</button></div></div>
    ${items.length ? h`<ul class="gruppi">${items.map(x => card(x, `${at()}/raccolta/${x.id}`, inside(x)))}</ul>` : h`<div class="vuoto"><h2>${t('Nessuna raccolta')}</h2><p>${t('Raggruppa titoli a scelta: libri per l’estate, film da rivedere, regali ricevuti.')}</p></div>`}
    <section class="sez"><div class="testa"><h2>${t('Collane e serie')}</h2><button type="button" class="b" id="ns">${icon('piu')}${t('Nuova collana')}</button></div>
    ${series.length ? h`<ul class="gruppi">${series.map(x => card(x, `${at()}/serie/${x.id}`, inside(x)))}</ul>` : h`<p>${t('Nessuna collana. Una collana si crea anche indicandola nella scheda di un libro.')}</p>`}</section></div>`);
  $('#n', el)?.addEventListener('click', async () => { const r = await groupDialog(); if (r) go(`/raccolta/${r.id}`); });
  $('#nd', el).onclick = async () => { try { const r = await dynamicDialog(items); if (r) go(r.id ? `/raccolta/${r.id}` : '/libri'); } catch (e) { fail(e); } };
  $('#ns', el)?.addEventListener('click', async () => { const r = await seriesDialog(); if (r) go(`/serie/${r.id}`); });
  $('#riordina', el)?.addEventListener('click', () => ask({ title: t('Riordina'), body: h`<table class="tab"><tbody>${items.map(x => h`<tr data-id="${x.id}"><td>${x.nome}</td><td><div class="azioni" style="justify-content:flex-end">${arrows(x.nome)}</div></td></tr>`)}</tbody></table>`, ready: d => { $$('[data-su],[data-giu]', d).forEach(b => { b.type = 'button'; }); sortable($('tbody', d), () => {}); }, submit: (_v, f) => api('PUT', '/collections/order', { ids: $$('tr', f).map(r => +r.dataset.id) }) }).then(o => { if (o) render(); }));
}
/** How much of a series is at home and how much of it is read: the numbers it has, when they are known, or else its items. */
const meter = (max, n, words) => max ? h`<span class="misura"><progress max="${max}" value="${n}" aria-hidden="true"></progress><small>${words}</small></span>` : '';
const progress = x => h`${x.stima_fino_a ? h`<small>${t('{n} su {m} in casa', { n: count(x.numeri_stimati - x.mancano_n), m: count(x.numeri_stimati) })} · ${t('Stima')}</small>` : ''}${x.numeri ? meter(x.numeri, x.presenti, t('{n} su {m} in casa', { n: count(x.presenti), m: count(x.numeri) })) : ''}${meter(x.in_casa, x.finiti, t('{n} su {m} finiti', { n: count(x.finiti), m: count(x.in_casa) }))}`;
/** Where a series stands among the others: its group and its cycle. */
const world = x => [x.gruppo, x.ciclo && x.ordine_ciclo != null ? `${x.ordine_ciclo}. ${x.ciclo}` : x.ciclo].filter(Boolean).join(' · ');
const HOW = { incomplete: [() => t('Con volumi mancanti'), x => x.mancano_n > 0], complete: [() => t('Senza mancanze'), x => x.numeri && !x.parziale && !x.mancano_n], leggere: [() => t('Con volumi da finire'), x => x.finiti < x.in_casa], finite: [() => t('Finite'), x => x.in_casa && x.finiti === x.in_casa], concluse: [() => t('Concluse dall’editore'), x => x.conclusa], corso: [() => t('In corso di pubblicazione'), x => !x.conclusa] };
/** The series: what each one is, how many of its volumes are at home and how many are missing. */
export async function seriesList(el, _m, q) {
  const { items } = await get('/series/tree', { tutte: 1 }), look = front(), kinds = [...new Set(items.map(x => x.tipo))], worlds = [...new Set(items.map(x => x.gruppo).filter(Boolean))].sort((a, b) => a.localeCompare(b)), p = Object.fromEntries(['q', 'tipo', 'gruppo', 'stato', 'sort'].map(k => [k, q.get(k) || '']));
  const have = x => look ? t(SERIES[x.tipo] ?? 'Collana') : [inside(x), x.volumi ? t('su {n} volumi', { n: count(x.volumi) }) : ''].filter(Boolean).join(', '), gap = x => x.mancano_n ? h`${look ? ' · ' : h`<br>`}${x.mancano_n === 1 ? t('ne manca 1') : t('ne mancano {n}', { n: count(x.mancano_n) })}` : '';
  const pick = (name, label, all, l) => h`<label><span class="sr">${label}</span><select name="${name}">${all ? h`<option value="">${all}</option>` : ''}${l.map(([k, n]) => h`<option value="${k}" ${k === p[name] ? h`selected` : ''}>${n}</option>`)}</select></label>`;
  put(el, h`<div class="${look ? 'corpo indice-consulta collane' : ''}"><div class="testa"><div><h1>${t('Collane')}</h1>${look ? h`<p role="status"></p>` : h`<p>${t('Serie, cicli, universi e opere in più volumi, con i numeri che ti mancano.')}</p>`}</div>${look ? '' : h`<div class="azioni">${batchButton(items)}${items.length ? h`<a class="b" href="#/archivio/collane">${icon('unisci')}${t('Elenco e unione')}</a>` : ''}<button type="button" class="b p" id="ns">${icon('piu')}${t('Nuova collana')}</button></div>`}</div>
    ${items.length ? h`<form class="barra" role="search" aria-label="${t('Collane')}"><label class="cerca">${icon('cerca')}<span class="sr">${t('Cerca')}</span><input type="search" name="q" value="${p.q}" placeholder="${t('Nome della collana')}"></label>
      ${kinds.length > 1 ? pick('tipo', t('Tipo'), t('Tutte'), kinds.map(k => [k, t(SERIES[k])])) : ''}${worlds.length ? pick('gruppo', t('Gruppo'), t('Tutti i gruppi'), worlds.map(w => [w, w])) : ''}${pick('stato', t('Stato'), t('Tutti gli stati'), Object.entries(HOW).map(([k, [name]]) => [k, name()]))}
      ${pick('sort', t('Ordina per'), '', [['', t('Nome')], ['libri', t('Volumi posseduti')], ['mancano', t('Quanti ne mancano')], ['letti', t('Percentuale di volumi finiti')]])}</form>${look ? '' : h`<p role="status"></p>`}<div id="esito"></div>`
    : h`<div class="vuoto"><h2>${t('Nessuna collana')}</h2><p>${t('Una collana si crea indicandola nella scheda di un libro, oppure da qui.')}</p></div>`}</div>`);
  $('#ns', el)?.addEventListener('click', async () => { const r = await seriesDialog(); if (r) go(`/serie/${r.id}`); });
  const bar = $('.barra', el); if (!bar) return;
  wireBatch(el, items);
  if (q.get('stato') === 'incomplete') bar.elements.stato.value = 'incomplete';
  const draw = () => {
    const v = values(bar), f = plain(v.q.trim()), some = f || v.tipo || v.gruppo || v.stato;
    // the ones inside others are in the page of those, and here as soon as something is looked for
    const l = items.filter(x => (some || x.parent_id == null) && plain([x.nome, x.gruppo, x.ciclo].join(' ')).includes(f) && (!v.tipo || x.tipo === v.tipo) && (!v.gruppo || x.gruppo === v.gruppo) && (!v.stato || HOW[v.stato]?.[1](x)));
    const order = { libri: x => x.libri, mancano: x => x.mancano_n, letti: x => x.in_casa ? x.finiti / x.in_casa : -1 }[v.sort];
    if (order) l.sort((a, b) => order(b) - order(a));
    $('[role=status]', el).textContent = t('Risultati: {n}', { n: count(l.length) });
    put($('#esito', el), l.length ? h`<ul class="gruppi">${l.map(x => card(x, `${at()}/serie/${x.id}`, h`${some && x.sopra_nome ? h`${t('Dentro {n}', { n: x.sopra_nome })}<br>` : ''}${world(x) ? h`${world(x)}<br>` : ''}${have(x)}${gap(x)}${progress(x)}`))}</ul>` : h`<div class="vuoto"><h2>${t('Nessuna collana corrisponde')}</h2><p></p></div>`);
  };
  localFilters(bar, draw);
}
const groupDialog = x => ask({ title: x ? t('Modifica') : t('Nuova raccolta'), body: h`${field('nome', t('Nome'), x?.nome, { attrs: 'required maxlength="200"', ph: t('Da leggere quest’estate') })}${field('nota', t('Nota'), x?.nota, { area: 1 })}`, submit: async v => { const r = await api(x ? 'PUT' : 'POST', '/collections' + (x ? '/' + x.id : ''), v); toast(t('Salvato.')); return r; } });
/** Everything that is in a list, page after page. */
export async function whole(q) { let l = [], r; do { r = await get('/books', { ...q, per: 200, page: r ? r.page + 1 : 1 }); l = l.concat(r.items); } while (l.length < r.total && r.items.length); return l; }
/** Chooses items one after the other, by title. */
function pickItems(title, done, more = '') {
  const ids = new Map();
  return ask({
    title, ok: t('Aggiungi'), body: h`${field('q', t('Titolo, autore o codice'), '', { sugg: 1, cls: 'alto' })}<div class="chips" id="presi"></div>${more}`,
    ready: d => {
      const f = $('form', d), draw = () => put($('#presi', d), [...ids].map(([i, n]) => h`<button type="button" class="chip" data-via="${i}">${n}${icon('x')}</button>`));
      suggest(f.q, async q => q ? (await get('/books', { q, per: 12 })).items.filter(x => !ids.has(x.id)).map(x => ({ label: x.titolo, note: by(x), id: x.id })) : [], x => { ids.set(x.id, x.label); f.q.value = ''; draw(); });
      $('#presi', d).onclick = e => { const b = e.target.closest('[data-via]'); if (b) { ids.delete(+b.dataset.via); draw(); } };
    },
    submit: v => { if (!ids.size) throw new Error(t('Scegli almeno un elemento.')); return done([...ids.keys()], v); },
  });
}
const volume = (b, tail) => h`<li class="volume"><a href="#/scheda/${b.id}">${cover(b)}<b>${b.titolo}</b><span class="a">${by(b)}</span>${state(b)} ${rating(b.rating)}</a>${tail}</li>`;
const covers = (items, tail) => h`<ul class="scaffale">${items.map(b => volume(b, tail(b)))}</ul>`;

export async function group(el, m) {
  const id = +m[1], [x, items] = await Promise.all([get(`/collections/${id}`), whole({ raccolta: id, sort: 'raccolta' })]), look = front(), ruled = !!x.dinamica;
  // a dynamic one is not changed by hand: the page says why, and what can be done instead
  const tools = ruled ? h`<button type="button" class="b p" id="regole">${icon('filtro')}${t('Modifica le regole')}</button><button type="button" class="b" id="fissa">${t('Trasforma in raccolta fissa')}</button>` : h`<button type="button" class="b p" id="agg">${icon('piu')}${t('Aggiungi')}</button>`;
  const why = !ruled || look ? '' : h`${x.rotte?.length ? h`<p class="avviso male" id="rotta">${t('Una regola indica qualcosa che non c’è più ({t}): così la raccolta non trova niente. Con «Modifica le regole» si toglie quel filtro o se ne sceglie un altro.', { t: gone(x.rotte) })}</p>` : ''}<p class="avviso" id="dinamica">${t('Raccolta dinamica: contiene i titoli che corrispondono alle sue regole e si aggiorna da sola. Per questo qui i titoli non si aggiungono, non si tolgono e non si riordinano a mano.')} <a class="link" href="#/libri?${shown(x.regole)}">${t('Vedi le regole nella collezione')}</a></p>`;
  put(el, h`<div class="${look ? 'corpo dettaglio-raccolta' : ''}"><nav class="dove"><a href="${at()}/raccolte">${icon('su')}${t('Raccolte')}</a></nav><div class="testa"><div><h1>${x.nome}</h1>${x.nota ? h`<p class="testo">${x.nota}</p>` : ''}<p>${plural(items.length, '{n} elemento', '{n} elementi')}</p></div>${look ? '' : h`<div class="azioni">${tools}<button type="button" class="b" id="mod">${icon('matita')}${t('Modifica')}</button><button type="button" class="b d" id="via">${icon('cestino')}${t('Elimina')}</button></div>`}</div>${why}
    ${!items.length ? h`<div class="vuoto"><h2>${t('Qui non c’è ancora niente')}</h2><p>${look ? '' : ruled ? t('Nessun titolo corrisponde alle regole, per ora.') : t('Aggiungi da qui, dalla scheda di un libro o selezionandone più d’uno nella collezione.')}</p></div>` : look ? covers(items, b => x.note[b.id] ? h`<p class="testo">${x.note[b.id]}</p>` : '')
    : ruled ? h`<div class="tabw"><table class="tab"><thead><tr><th><span class="sr">${t('Copertina')}</span></th><th>${t('Titolo')}</th></tr></thead><tbody>${items.map(b => h`<tr data-id="${b.id}"><td>${mini(b)}</td><td><a href="#/libro/${b.id}">${b.titolo}</a><br>${by(b)}</td></tr>`)}</tbody></table></div>`
    : h`<div class="tabw"><table class="tab"><thead><tr><th><span class="sr">${t('Copertina')}</span></th><th>${t('Titolo')}</th><th>${t('Nota')}</th><th><span class="sr">${t('Azioni')}</span></th></tr></thead><tbody>${items.map(b => h`<tr data-id="${b.id}"><td>${mini(b)}</td><td><a href="#/libro/${b.id}">${b.titolo}</a><br>${by(b)}</td><td>${x.note[b.id]}</td><td><div class="azioni" style="justify-content:flex-end">${arrows(b.titolo)}<button type="button" class="b ico" data-nota="${b.id}" aria-label="${t('Nota')}: ${b.titolo}">${icon('matita')}</button><button type="button" class="b ico" data-togli="${b.id}" aria-label="${t('Togli dalla raccolta')}: ${b.titolo}">${icon('x')}</button></div></td></tr>`)}</tbody></table></div>`}</div>`);
  if (look) return;
  $('#mod', el).onclick = async () => { if (await groupDialog(x)) render(); };
  $('#via', el).onclick = async () => { if (await sure(t('Eliminare «{t}»?', { t: x.nome }), t('I libri restano nella collezione.'), t('Elimina'))) try { await api('DELETE', `/collections/${id}`); toast(t('Eliminato.')); go('/raccolte'); } catch (e) { fail(e); } };
  if (ruled) {
    $('#regole', el).onclick = () => { sessionStorage.setItem(RULES, JSON.stringify({ id, nome: x.nome, rotte: x.rotte?.length ? gone(x.rotte) : '' })); go('/libri?' + shown(x.regole)); };
    $('#fissa', el).onclick = async () => {
      if (!await ask({ title: t('Trasformare «{t}» in una raccolta fissa?', { t: x.nome }), ok: t('Trasforma'), body: h`<p>${t('Restano i titoli che contiene adesso, in quest’ordine: {n}. Le regole vengono dimenticate e la raccolta non si aggiorna più da sola; da quel momento i titoli si aggiungono, si tolgono e si riordinano a mano.', { n: count(items.length) })}</p>`, submit: () => api('POST', `/collections/${id}/fix`) })) return;
      toast(t('Ora è una raccolta fissa.')); render();
    };
    return;
  }
  $('#agg', el).onclick = async () => { const r = await pickItems(t('Aggiungi a «{t}»', { t: x.nome }), ids => api('POST', `/collections/${id}/books`, { ids })); if (r) { toast(t('Aggiunti: {n}', { n: r.aggiunti })); render(); } };
  if ($('tbody', el)) sortable($('tbody', el), () => api('PUT', `/collections/${id}/order`, { ids: $$('tbody tr', el).map(r => +r.dataset.id) }).catch(fail));
  // with the item go its place and its note: «Annulla» puts back all three
  $$('[data-togli]', el).forEach(b => b.onclick = async () => {
    const book = +b.dataset.togli, nota = x.note[book], was = $$('tbody tr', el).map(r => +r.dataset.id);
    try { await api('DELETE', `/collections/${id}/books/${book}`); undoable(t('Tolto dalla raccolta.'), [['POST', `/collections/${id}/books`, { ids: [book] }], ...(nota ? [['PUT', `/collections/${id}/books/${book}`, { nota }]] : []), ['PUT', `/collections/${id}/order`, { ids: was }]]); render(); } catch (e) { fail(e); }
  });
  $$('[data-nota]', el).forEach(b => b.onclick = async () => { if (await ask({ title: t('Nota'), body: field('nota', t('Perché sta qui'), x.note[b.dataset.nota], { area: 1 }), submit: v => api('PUT', `/collections/${id}/books/${b.dataset.nota}`, v) })) render(); });
}

// ---- dynamic collections -----------------------------------------------------
// The rules of a dynamic collection are the filters, the search and the order of the page of the collection: they are chosen there,
// with its own controls. While they are, this remembers for which collection; it ends with the tab, or on leaving those pages.
const RULES = 'pinakes-regole';
const editing = () => { try { return JSON.parse(sessionStorage.getItem(RULES)); } catch { return null; } };
addEventListener('hashchange', () => { if (!/^#\/(libri(\?|$)|libro\/\d+$)/.test(location.hash)) sessionStorage.removeItem(RULES); });
const NAMED = { autore: 'Autore', editore: 'Editore', collana: 'Collana', posizione: 'Posizione', posto: 'Posizione', raccolta: 'Raccolta', tag: 'Tag', genere: 'Genere' };
const gone = l => [...new Set(l.map(k => t(NAMED[k] ?? 'Campo personale')))].join(', ');
/** Rules as the address of the page of the collection shows them: it lists what is owned by itself. */
const shown = rule => { const q = new URLSearchParams(rule); if (q.get('desiderata') === '0') q.delete('desiderata'); return String(q); };
/** What the page of the collection is showing now, as rules: not the page one is on; only what is owned, as there. Nothing without a filter or a search. */
function rulesNow() {
  const q = new URLSearchParams(location.hash.split('?')[1] ?? '');
  q.delete('page');
  if (![...q.keys()].some(k => !['sort', 'dir', 'desiderata'].includes(k))) return '';
  if (!q.has('desiderata')) q.set('desiderata', '0');
  return String(q);
}
const WHAT = () => t('Una raccolta dinamica contiene sempre i titoli che corrispondono ai filtri e alla ricerca scelti: si aggiorna da sola.');
const nameField = v => field('nome', t('Nome'), v, { attrs: 'required maxlength="200"', ph: t('Da leggere in sala') });
/** A new dynamic collection: from a search saved in the catalogue, or from filters still to choose on the page of the collection. */
async function dynamicDialog(all) {
  // the saved searches are of who sits here
  const views = door.is && !door.name ? [] : (await get('/browse').catch(() => ({}))).views ?? [];
  return ask({
    title: t('Nuova raccolta dinamica'), ok: t('Continua'),
    body: h`<p>${WHAT()}</p>${nameField('')}${views.length ? field('da', t('Regole'), '', { options: [['', t('Filtri da scegliere nella collezione')], ...views.map(([n], i) => [i, t('La ricerca salvata «{t}»', { t: n })])] }) : h`<p>${t('I filtri si scelgono nella pagina della collezione, che si apre adesso.')}</p>`}`,
    submit: async v => {
      const nome = v.nome.trim();
      if (!nome) throw new Error(t('Il nome è obbligatorio.'));
      if (v.da) {
        // the order made by hand of the collection a search was saved in is of that collection only
        const q = new URLSearchParams(views[+v.da][1]);
        if (q.get('sort') === 'raccolta') { q.delete('sort'); q.delete('dir'); }
        if (!q.has('desiderata')) q.set('desiderata', '0');
        return api('POST', '/collections', { nome, regole: String(q) });
      }
      // said now, not after the filters have been chosen
      if (all.some(x => x.nome.toLowerCase() === nome.toLowerCase())) throw new Error(t('Esiste già un elemento con questo nome.'));
      sessionStorage.setItem(RULES, JSON.stringify({ nome }));
      return {};
    },
  });
}
/** On the page of the collection: «Salva come raccolta dinamica» when something is filtered or searched for; and, while the rules of a collection are being chosen, what they are for and how to save them. */
export function dynamicBar(el, _p, wish) {
  const found = $('[data-trovati]', el), now = editing();
  if (wish || door.looks || !found) return;
  if (now) {
    const bar = put(document.createElement('div'), h`<p><b>${now.id ? t('Regole di «{t}»', { t: now.nome }) : t('Nuova raccolta dinamica «{t}»', { t: now.nome })}</b><br>${t('Scegli i filtri, la ricerca e l’ordine: la raccolta conterrà sempre i titoli che questa pagina trova.')}${now.rotte ? h`<br>${t('Non c’è più: {t}. Togli quel filtro o scegline un altro.', { t: now.rotte })}` : ''}</p><div class="azioni"><button type="button" class="b p" data-salva>${t('Salva le regole')}</button><button type="button" class="b" data-lascia>${t('Annulla')}</button></div>`);
    bar.className = 'avviso'; bar.id = 'regole';
    $('.testa', el).after(bar);
    $('[data-lascia]', bar).onclick = () => { sessionStorage.removeItem(RULES); go(now.id ? `/raccolta/${now.id}` : '/raccolte'); };
    $('[data-salva]', bar).onclick = async () => {
      const regole = rulesNow();
      if (!regole) return toast(t('Scegli almeno un filtro o una ricerca.'), true);
      try {
        const r = now.id ? await api('PUT', `/collections/${now.id}`, { regole }).then(() => now) : await api('POST', '/collections', { nome: now.nome, regole });
        sessionStorage.removeItem(RULES); toast(t('Regole salvate.')); go(`/raccolta/${r.id}`);
      } catch (e) { fail(e); }
    };
    return;
  }
  const b = put(document.createElement('button'), t('Salva come raccolta dinamica')), chips = $('#azzera', el)?.parentElement, own = chips ? null : document.createElement('div');
  b.type = 'button'; b.className = 'link'; b.id = 'dinamica';
  if (own) { own.className = 'chips'; found.before(own); }
  (chips ?? own).append(b);
  // a search is typed without drawing the page again: only the results change, and the address
  const see = () => { b.hidden = !rulesNow(); if (own) own.hidden = b.hidden; };
  new MutationObserver(see).observe(found, { childList: true });
  see();
  b.onclick = async () => {
    const regole = rulesNow(), r = await ask({ title: t('Salva come raccolta dinamica'), body: h`<p>${WHAT()}</p>${nameField('')}${field('nota', t('Nota'), '', { area: 1 })}`, submit: v => api('POST', '/collections', { ...v, regole }) });
    if (r) { toast(t('Raccolta dinamica salvata.')); go(`/raccolta/${r.id}`); }
  };
}

// ---- series ----------------------------------------------------------------
async function seriesDialog(x, parent) {
  const { items } = await get('/series/tree', { tutte: 1 }), kids = {}, worlds = [...new Set(items.map(s => s.gruppo).filter(Boolean))]; items.forEach(s => (kids[s.parent_id ?? 0] ??= []).push(s));
  // neither itself nor what stands inside it
  const walk = (p, deep) => (kids[p] || []).filter(s => s.id !== x?.id).flatMap(s => [[s.id, '\u2003'.repeat(deep) + s.nome], ...walk(s.id, deep + 1)]);
  return ask({
    title: x ? t('Modifica') : t('Nuova collana'),
    body: h`${field('nome', t('Nome'), x?.nome, { attrs: 'required' })}<div class="griglia">${field('tipo', t('Che cos’è'), x?.tipo ?? 'collana', { options: Object.entries(SERIES).map(([k, l]) => [k, t(l)]) })}${field('volumi', t('Quanti volumi ha in tutto'), x?.volumi, { type: 'number', attrs: 'min="1" max="9999"', help: t('Facoltativo: serve a indicare i numeri mancanti.') })}</div>${field('indice_volumi', t('Indice dei volumi'), x?.indice_volumi, { area: 1, ph: '1. …\n2. …', help: t('Una riga per volume, per esempio «2. Le due torri». Con il totale vuoto contano solo i numeri elencati. Scrivi «-4» per escludere il numero 4.') })}${field('parent_id', t('Dentro'), x ? x.parent_id : parent, { options: [['', t('Sta da sola')], ...walk(0, 0)] })}<div class="griglia">${field('gruppo', t('Gruppo'), x?.gruppo, { sugg: 1, ph: t('Mondo Disco'), help: t('Le collane dello stesso gruppo sono collegate tra loro.') })}${field('ciclo', t('Ciclo o stagione'), x?.ciclo, { ph: t('Le guardie') })}${field('ordine_ciclo', t('Posto del ciclo'), x?.ordine_ciclo, { type: 'number', attrs: 'min="0" max="65535"' })}</div>${checkbox('conclusa', t('È conclusa: non usciranno altri volumi'), x?.conclusa)}${field('descrizione', t('Descrizione'), x?.descrizione, { area: 1 })}`,
    ready: d => suggest($('[name=gruppo]', d), async q => worlds.filter(w => w.toLowerCase().includes(q.toLowerCase())).map(label => ({ label }))),
    submit: async v => { const r = await api(x ? 'PUT' : 'POST', '/series' + (x ? '/' + x.id : ''), { ...v, parent_id: v.parent_id ? +v.parent_id : null, volumi: v.volumi || null }); toast(t('Salvato.')); return r; },
  });
}
const numberDialog = (id, b, n) => ask({ title: b.titolo, body: field('numero_serie', t('Numero nella collana'), n), submit: v => api('PUT', `/series/${id}/books/${b.id}`, v) });
/** The order and the numbers of a whole series at once. Moving an item gives it the number of the place it goes to. */
const orderDialog = (id, items) => ask({
  title: t('Ordina e numera'), body: h`<p>${t('Sposta con le frecce o trascinando: ogni volume prende il numero del posto dove arriva. Oppure scrivi i numeri a mano.')}</p><div class="barra">${field('da', t('Primo numero'), 1, { type: 'number', attrs: 'min="0" max="9999"' })}<button type="button" class="b" id="fila">${t('Numera in quest’ordine')}</button></div>
    <div class="tabw"><table class="tab" id="ordine"><thead><tr><th>${t('N.')}</th><th>${t('Titolo')}</th><th><span class="sr">${t('Azioni')}</span></th></tr></thead><tbody>${items.map(b => h`<tr data-id="${b.id}"><td><input name="n${b.id}" value="${b.numero}" aria-label="${t('Numero nella collana')}: ${b.titolo}" maxlength="50"></td><td>${b.titolo}</td><td><div class="azioni">${arrows(b.titolo)}</div></td></tr>`)}</tbody></table></div>`,
  ready: d => {
    const body = $('tbody', d), all = () => $$('input', body);
    let places = all().map(i => i.value);
    $$('[data-su],[data-giu]', d).forEach(b => { b.type = 'button'; });
    sortable(body, () => all().forEach((i, n) => { i.value = places[n]; }));
    body.oninput = () => { places = all().map(i => i.value); };
    $('#fila', d).onclick = () => { const from = +$('[name=da]', d).value || 0; all().forEach((i, n) => { i.value = from + n; }); places = all().map(i => i.value); };
  },
  submit: (_v, f) => api('PUT', `/series/${id}/numbers`, { numeri: $$('tbody tr', f).map(r => [+r.dataset.id, $('input', r).value]) }),
});
/** Two series that are one: the volumes go to the one that stays. */
const joinDialog = x => ask({
  title: t('Unisci a un’altra collana'), ok: t('Unisci'), body: h`${field('altra', t('L’altra collana'), '', { sugg: 1, attrs: 'required' })}${field('tieni', t('Nome da tenere'), 'questa', { options: [['questa', x.nome], ['altra', t('Nome dell’altra collana')]] })}<p>${t('I volumi, le collane al suo interno e i dati che mancano passano a quella che resta.')}</p>`,
  ready: d => { const i = $('[name=altra]', d); suggest(i, async q => (await names('series')(q)).filter(s => s.id !== x.id), s => { i.dataset.id = s.id; i.dataset.v = i.value; }); },
  submit: async (v, f) => {
    const i = f.altra, name = v.altra.trim().toLowerCase(), other = i.value === i.dataset.v ? +i.dataset.id : (await get('/series')).items.find(s => s.nome.toLowerCase() === name && s.id !== x.id)?.id;
    if (!other) throw new Error(t('Scegli una collana che c’è già.'));
    const keep = v.tieni === 'altra' ? other : x.id;
    await api('POST', '/series/merge', { tieni: keep, altri: [keep === x.id ? other : x.id] });
    return { id: keep };
  },
});
/** Many items into a series, from the collection. */
export const seriesPutDialog = ids => ask({
  title: t('Metti in una collana'), body: h`${field('nome', t('Collana'), '', { sugg: 1, cls: 'alto', attrs: 'required' })}${field('da', t('Numera a partire da'), '', { type: 'number', attrs: 'min="0" max="9999"', help: t('Lascia vuoto per non toccare i numeri.') })}`,
  ready: d => suggest($('[name=nome]', d), names('series')),
  submit: async v => { const s = await named(v.nome), r = await api('POST', `/series/${s.id}/books`, { ids, da: v.da === '' ? null : +v.da }); toast(t('Aggiunti: {n}', { n: count(r.aggiunti) })); return s; },
});
/** The series with that name, made now if there is none. */
async function named(name) {
  name = name.trim();
  if (!name) throw new Error(t('Scrivi il nome della collana.'));
  return (await get('/series', { q: `"${name}"` })).items.find(x => x.nome.toLowerCase() === name.toLowerCase()) ?? await api('POST', '/series', { nome: name });
}
const HOLES = 60;
export async function serie(el, m) {
  const id = +m[1], [x, all, seen] = await Promise.all([get(`/series/${id}/inside`), whole({ collana: id, sort: 'collana' }), front() ? null : followState({ collana: id })]), look = front();
  const at_ = Object.fromEntries(all.map(b => [b.id, b])), items = x.elementi.map(e => ({ ...at_[e.id], numero: e.numero_serie, dedotto: e.numero_dedotto })).filter(b => b.id);
  // the empty places stand among the volumes; a wish already stands in its own
  const open = x.mancano.filter(n => !x.desiderati.includes(n)), holes = open.slice(0, HOLES), first = b => parseInt(b.numero?.match(/\d+/)?.[0]), next = items.find(b => b.id === x.prossimo);
  const row = []; let k = 0;
  for (const b of items) { while (k < holes.length && !(first(b) <= holes[k])) row.push({ manca: holes[k++] }); row.push(b); }
  row.push(...holes.slice(k).map(manca => ({ manca })));
  const wishes = open.length ? h` <button type="button" class="link" id="desidera">${t('Aggiungi ai desideri i numeri mancanti')}${open.length > 200 ? ' · ' + t('Mostrati i primi {n}.', { n: 200 }) : ''}</button>` : '', to = b => look ? `#/scheda/${b.id}` : `#/libro/${b.id}`;
  put(el, h`<div class="${look ? 'corpo dettaglio-collana' : ''}"><nav class="dove"><a href="${at()}/collane">${icon('su')}${t('Collane')}</a>${x.sopra.map(s => h`<a href="${at()}/serie/${s.id}">${s.nome}</a>`)}</nav><div class="testa"><div><h1>${x.nome}</h1><p>${inside(x)}${x.volumi ? h` ${t('su {n} volumi', { n: count(x.volumi) })}` : ''}${x.conclusa ? h`, ${t('conclusa')}` : ''}</p>${world(x) ? h`<p>${x.gruppo ? h`<a class="link" href="${at()}/collane?gruppo=${encodeURIComponent(x.gruppo)}">${x.gruppo}</a>` : ''}${x.gruppo && x.ciclo ? ' · ' : ''}${x.ciclo ? world({ ...x, gruppo: '' }) : ''}</p>` : ''}</div>${look ? '' : h`<div class="azioni"><button type="button" class="b p" id="agg">${icon('piu')}${t('Aggiungi')}</button>${items.length > 1 ? h`<button type="button" class="b" id="ordina">${icon('lista')}${t('Ordina e numera')}</button>` : ''}<button type="button" class="b" id="sotto">${icon('piu')}${t('Collana al suo interno')}</button>${followButton(seen)}<button type="button" class="b" id="mod">${icon('matita')}${t('Modifica')}</button><button type="button" class="b" id="fondi">${icon('unisci')}${t('Unisci')}</button><button type="button" class="b d" id="via">${icon('cestino')}${t('Elimina')}</button></div>`}</div>
    ${onlineInfo(x, look)}
    ${x.in_casa ? h`<div class="punto">${progress(x)}${next ? h`<a class="prossimo" href="${to(next)}">${cover({ ...next, autori: [] })}<span><small>${next.stato_lettura === 'in_lettura' ? t('In lettura') : t('Prossimo da leggere')}</small><b>${next.titolo}</b>${next.numero ? h`<small>${t('Numero {n}', { n: next.numero })}</small>` : ''}</span></a>` : ''}</div>` : ''}
    ${x.dentro.length ? h`<section><h2 class="${look ? 'sottoserie' : 'sr'}">${t('Al suo interno')}</h2><ul class="gruppi">${x.dentro.map(s => card(s, `${at()}/serie/${s.id}`, h`${world(s) ? h`${world(s)}<br>` : ''}${inside(s)}${progress(s)}`))}</ul></section>` : ''}
    <p class="criterio-serie">${x.parziale ? t('Confronto con i numeri trovati online. Il totale pubblicato non è confermato.') : x.stima ? x.stima_fino_a ? t('Totale sconosciuto. Stima fino al numero {n} in catalogo.', { n: x.ultimo_numero }) : t('Totale sconosciuto. Per individuare i mancanti inserisci il totale o l’indice in Gestisci.') : x.volumi ? t('Confronto con il totale indicato di {n} volumi.', { n: x.volumi }) : t('Confronto con l’indice dei volumi inserito in Gestisci.')}</p>
    ${x.mancano.length ? h`<p class="avviso" id="mancano">${x.mancano_n === 1 ? t('Manca il numero {l}.', { l: x.mancano[0] }) : t('Mancano {n} numeri: {l}', { n: count(x.mancano_n), l: ranges(x.mancano.slice(0, 200)) + (x.mancano_n > 200 ? '…' : '') })}${look ? '' : wishes}</p>` : ''}
    ${x.doppi.length && !look ? h`<p class="avviso" id="doppi">${t('Numeri presenti più volte: {l}. Possono essere edizioni diverse o errori.', { l: x.doppi.join(', ') })}</p>` : ''}
    ${row.length ? h`<section class="${x.dentro.length ? 'sez' : ''}">${look ? h`<ul class="scaffale">${row.map(b => b.manca ? h`<li class="volume"><div class="cop posto-vuoto"><span>${b.manca}</span></div><b>${x.titoli_mancanti[b.manca] || t('Manca')}</b></li>` : volume(b, b.numero ? h`<span class="numero">${b.dedotto ? h`<span title="${t('Stima')}">≈</span>` : ''}${b.numero}</span>` : ''))}</ul>` : h`<div class="tabw"><table class="tab volumi"><thead><tr><th class="num">${t('N.')}</th><th><span class="sr">${t('Copertina')}</span></th><th>${t('Titolo')}</th><th>${t('Stato')}</th><th><span class="sr">${t('Azioni')}</span></th></tr></thead><tbody>${row.map(b => b.manca ? h`<tr class="manca"><td class="num">${b.manca}</td><td><div class="mini"></div></td><td>${x.titoli_mancanti[b.manca] || t('Manca')}</td><td></td><td><div class="azioni" style="justify-content:flex-end"><button type="button" class="b" data-voglio="${b.manca}">${icon('cuore')}${t('Aggiungi ai desideri')}<span class="sr"> ${b.manca}</span></button></div></td></tr>` : h`<tr><td class="num">${b.dedotto ? h`<span title="${t('Stima')}">≈</span>` : ''}${b.numero}</td><td>${mini(b)}</td><td><a href="#/libro/${b.id}">${b.titolo}</a><br>${by(b)}</td><td>${state(b)}</td><td><div class="azioni" style="justify-content:flex-end"><button type="button" class="b ico" data-num="${b.id}" aria-label="${t('Numero nella collana')}: ${b.titolo}">${icon('matita')}</button><button type="button" class="b ico" data-togli="${b.id}" aria-label="${t('Togli dalla collana')}: ${b.titolo}">${icon('x')}</button></div></td></tr>`)}</tbody></table></div>`}</section>` : x.dentro.length ? '' : h`<div class="vuoto"><h2>${t('Qui non c’è ancora niente')}</h2><p></p></div>`}
    ${x.accanto.length ? h`<section class="sez" id="accanto"><h2>${x.gruppo ? t('Dello stesso gruppo') : t('Allo stesso livello')}</h2><br><ul class="gruppi">${x.accanto.map(s => card(s, `${at()}/serie/${s.id}`, h`${world(s) ? h`${world(s)}<br>` : ''}${inside(s)}`))}</ul></section>` : ''}</div>`);
  wireIndex(el, x, look);
  if (look) return;
  wireFollow(el, seen, { collana_id: id }, x.nome);
  const want = numeri => api('POST', `/series/${id}/wishes`, { numeri }).then(r => { toast(r.ids.length === 1 ? t('Aggiunto ai desideri.') : t('Aggiunti ai desideri: {n}', { n: count(r.ids.length) })); render(); }, fail);
  $('#desidera', el)?.addEventListener('click', () => want(open.slice(0, 200)));
  $$('[data-voglio]', el).forEach(b => b.onclick = () => { b.disabled = true; want([+b.dataset.voglio]); });
  $('#ordina', el)?.addEventListener('click', async () => { if (await orderDialog(id, items)) { toast(t('Salvato.')); render(); } });
  $('#fondi', el).onclick = async () => { const r = await joinDialog(x); if (r) { toast(t('Collane unite.')); r.id === id ? render() : go(`/serie/${r.id}`); } };
  $('#mod', el).onclick = async () => { const r = await seriesDialog(x); if (r) r.id && r.id !== id ? go(`/serie/${r.id}`) : render(); };
  $('#sotto', el).onclick = async () => { if (await seriesDialog(null, id)) render(); };
  $('#via', el).onclick = async () => { if (await sure(t('Eliminare «{t}»?', { t: x.nome }), t('I libri restano, senza collana.'), t('Elimina'))) try { await api('DELETE', `/series/${id}`); toast(t('Eliminato.')); go('/collane'); } catch (e) { fail(e); } };
  $('#agg', el).onclick = async () => { const r = await pickItems(t('Aggiungi a «{t}»', { t: x.nome }), (ids, v) => api('POST', `/series/${id}/books`, { ids, da: v.da === '' ? null : +v.da }), field('da', t('Numera a partire da'), '', { type: 'number', attrs: 'min="0" max="9999"', help: t('Lascia vuoto per non toccare i numeri.') })); if (r) { toast(t('Salvato.')); render(); } };
  $$('[data-num]', el).forEach(b => b.onclick = async () => { const o = items.find(i => i.id == b.dataset.num); if (await numberDialog(id, o, o.numero)) render(); });
  // the number written for it goes with the item (one only worked out is not written): «Annulla» puts both back
  $$('[data-togli]', el).forEach(b => b.onclick = async () => {
    const o = items.find(i => i.id == b.dataset.togli), numero_serie = o.dedotto ? '' : o.numero ?? '';
    try { await api('DELETE', `/series/${id}/books/${o.id}`); undoable(t('Tolto dalla collana.'), [['PUT', `/series/${id}/books/${o.id}`, { numero_serie }]]); render(); } catch (e) { fail(e); }
  });
}
/** 1, 2, 3, 7 -> "1–3, 7" */
const ranges = l => l.reduce((a, n) => { const z = a.at(-1); z && z[1] === n - 1 ? z[1] = n : a.push([n, n]); return a; }, []).map(([a, z]) => a === z ? a : `${a}–${z}`).join(', ');

// ---- on the page of an item ------------------------------------------------
export const groupSection = b => h`<section class="blocco" id="gruppi"><div class="testa"><h2>${t('Raccolte e altre collane')}</h2><div class="azioni"><button type="button" class="b" data-raccolte>${t('Metti in una raccolta')}</button><button type="button" class="b" data-collana>${t('Aggiungi a una collana')}</button></div></div>
  ${b.raccolte.length || b.altre_collane.length ? h`<div class="chips">${b.raccolte.map(r => h`<a class="chip" href="#/raccolta/${r.id}">${r.nome}</a>`)}${b.altre_collane.map(s => h`<a class="chip" href="#/serie/${s.id}">${s.nome}${s.numero_serie ? ` · ${s.numero_serie}` : ''}</a>`)}</div>` : h`<p>${t('In nessuna, per ora.')}</p>`}</section>`;
/** Ticks the collections; a new one can be named on the spot. `now`: the ones already ticked, null when adding many items at once. */
export async function putDialog(ids, now) {
  // in a dynamic one the rules put the items, not a tick
  const all = (await get('/collections')).items, items = all.filter(x => !x.dinamica);
  return ask({
    title: t('Metti in una raccolta'), body: h`${items.length ? h`<div class="spunte">${items.map(x => checkbox('r' + x.id, x.nome, now?.includes(x.id)))}</div>` : ''}${field('nuova', t('Oppure in una nuova'), '', { ph: t('Da leggere quest’estate') })}${all.length > items.length ? h`<p class="nota">${t('Le raccolte dinamiche non sono in questo elenco: i loro titoli li scelgono le regole.')}</p>` : ''}`,
    submit: async v => {
      const on = items.filter(x => v['r' + x.id]).map(x => x.id);
      if (v.nuova.trim()) on.push((await api('POST', '/collections', { nome: v.nuova })).id);
      if (now) await api('PUT', `/books/${ids[0]}/collections`, { ids: on });
      else { if (!on.length) throw new Error(t('Scegli una raccolta.')); for (const r of on) await api('POST', `/collections/${r}/books`, { ids }); }
      toast(t('Salvato.'));
    },
  });
}
export function wireGroups(el, b) {
  $('[data-raccolte]', el).onclick = async () => { try { if (await putDialog([b.id], b.raccolte.filter(x => !x.dinamica).map(x => x.id))) render(); } catch (e) { fail(e); } };
  $('[data-collana]', el).onclick = async () => {
    if (await ask({ title: t('Aggiungi a una collana'), body: h`${field('nome', t('Collana'), '', { sugg: 1, cls: 'alto', attrs: 'required' })}${field('numero', t('Numero nella collana'), '')}`, ready: d => suggest($('[name=nome]', d), names('series')),
      submit: async v => { const s = await named(v.nome); await api('PUT', `/series/${s.id}/books/${b.id}`, { numero_serie: v.numero }); } })) { toast(t('Salvato.')); render(); }
  };
}
