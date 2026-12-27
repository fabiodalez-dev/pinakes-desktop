import { $, $$, api, ask, by, checkbox, chooseFolder, count, cover, day, fail, field, genreOptions, genreSearch, get, h, HALVES, HOUSE, icon, inside, kindName, kindOptions, locale, MAKER, money, names, native, openLink, pager, people, place, put, rating, remoteCover, ROLES, save, scanButton, shelf, showError, shown, shows, starry, stars, state, STATES, statesOf, suggest, sure, t, toast, today, TYPES, upload, values, waitFocus, wireStars } from './lib.js';
import { go, render } from './app.js';
import { compareDialog, replaceDialog } from './changes.js';
import { historyDialog, lendDialog, loanTable, wireLoans } from './rest.js';
import { elsewhere, numberFields, showNumbers, takeNumbers, wireElsewhere, worldcat } from './services.js';
import { dropPhotos, waiting } from './camera.js';
import { copySection, wireCopies } from './exemplars.js';
import { nearby } from './emeroteca.js';
import { groupSection, putDialog, seriesPutDialog, wireGroups } from './groups.js';
import { digitalSection, wireDigital } from './digital.js';
import { queue, wireQueue } from './loans.js';
import { GAPS } from './figures.js';
import { attachSection, ownBox, ownFilters, ownInputs, ownRows, ownValues, tagDialog, tagLine, wireAttachments } from './mine.js';
import { heading } from './names.js';
import { pickBox, wirePicks } from './pick.js';
import { classFields, detailFields, detailRows, takeDetails, wireClass } from './classify.js';
import { diarySections, photoField, sendPhotos, suggestCondition, wireDiary } from './diary.js';
import { showSpecifics, specificRows, specifics } from './special.js';
import { afterSave } from './metadata.js';
import { propose, tell, teller } from './linked.js';
import { cardDialog, pictureDialog } from './share.js';
import { whoSees } from './readers.js';
import { howLong, point, sittings, unitField, wireSittings } from './sessions.js';

/** Covers and rows lead to the page to work on an item; in the area to look at things, to the one to look at it. */
/** What is written under a cover, as chosen in the settings. */
export const UNDER = () => [['autore', t('Autore'), b => h`<span class="a">${by(b)}</span>`], ['editore', t('Editore'), b => b.editori[0] && h`<span class="a">${b.editori[0].nome}</span>`], ['anno', t('Anno'), b => b.anno_pubblicazione && h`<span class="a">${b.anno_pubblicazione}</span>`],
  ['pagine', t('Pagine'), b => b.numero_pagine && h`<span class="a">${t('{n} pagine', { n: count(b.numero_pagine) })}</span>`], ['posizione', t('Posizione'), b => b.posizione && h`<span class="a">${place(b)}</span>`], ['stato', t('Stato'), b => h`${state(b)} `], ['voto', t('Voto'), b => rating(b.rating)]];
const under = b => UNDER().filter(([k]) => window.aspetto.sotto(k)).map(([, , f]) => f(b) || '');
export const shelfGrid = (items, pick, to = 'libro') => h`<ul class="scaffale">${items.map(b => h`<li class="volume"><a href="#/${to}/${b.id}">${cover(b)}<b>${b.titolo}</b>${under(b)}</a>${pick ? h`<label class="sel"><input type="checkbox" value="${b.id}" ${pick.has(b.id) ? h`checked` : ''}><span class="sr">${t('Seleziona')} ${b.titolo}</span></label>` : ''}</li>`)}</ul>`;
export const table = (items, pick, to = 'libro') => h`<div class="tabw"><table class="tab"><thead><tr>${pick ? h`<th><span class="sr">${t('Seleziona')}</span></th>` : ''}<th><span class="sr">${t('Copertina')}</span></th><th>${t('Titolo')}</th><th>${t('Editore')}</th><th>${t('Anno')}</th><th>${t('Posizione')}</th><th>${t('Stato')}</th><th>${t('Voto')}</th></tr></thead><tbody>${items.map(b => h`<tr>${pick ? h`<td><input type="checkbox" value="${b.id}" ${pick.has(b.id) ? h`checked` : ''} aria-label="${t('Seleziona')} ${b.titolo}"></td>` : ''}<td><div class="cop-elenco" aria-hidden="true">${cover(b)}</div></td><td><a href="#/${to}/${b.id}">${b.titolo}</a><br>${by(b)}</td><td>${b.editori[0]?.nome}</td><td>${b.anno_pubblicazione}</td><td>${place(b)}</td><td>${state(b)}</td><td>${rating(b.rating)}</td></tr>`)}</tbody></table></div>`;

/** Under what a search found, and apart from it: the titles and the authors written almost so. Only where there is little to see; quotes ask for just that. */
export async function nearly(box, p, to, list) {
  const r = p.q ? await get('/books/near', p).catch(() => null) : null;
  if (!r?.items.length && !r?.autori.length) return;
  put(box, h`<section class="sez" id="simili" aria-labelledby="simili-t"><div class="testa"><div><h2 id="simili-t">${t('Forse cercavi')}</h2><p role="status">${t('Non è scritto proprio “{q}”, ma quasi.', { q: p.q })}</p></div></div>
    ${r.autori.length ? h`<div class="chips">${r.autori.map(a => h`<a class="chip" href="#${to({ q: '', autore: a.id })}">${icon('gente')}${a.nome} <small>${count(a.n)}</small></a>`)}</div>` : ''}${r.items.length ? list(r.items) : ''}</section>`);
}

const picked = new Set();
export const views = (active, manage = false) => h`<div class="viste" role="group" aria-label="${t('Vista del catalogo')}">
  ${[['scaffale', t('Mostra scaffale')], ['griglia', t('Mostra copertine')], ['schede', t('Mostra schede')], ['lista', t('Mostra elenco')]].filter(([key]) => !manage || key === 'griglia' || key === 'lista').map(([key, label]) => h`<button type="button" class="b ico" data-vista="${key}" aria-label="${label}" title="${label}" aria-pressed="${String(active === key)}">${icon(key === 'scaffale' ? 'libri' : key)}</button>`)}
</div>`;

export let view = 'griglia';
export const setView = v => { view = ['lista', 'schede', 'scaffale'].includes(v) ? v : 'griglia'; };
export async function switchView(el, redraw, vista) {
  if (vista === view) return;
  const buttons = $$('[data-vista]', el);
  buttons.forEach(b => { b.disabled = true; });
  try {
    await api('PUT', '/settings', { vista });
    setView(vista);
    if (el.isConnected) redraw();
  } catch (e) { buttons.forEach(b => { b.disabled = false; }); fail(e); }
}
const FILTERS = ['stato', 'genere', 'media', 'lingua', 'posizione', 'collana', 'raccolta', 'tag', 'autore', 'editore', 'voto', 'anno_da', 'anno_a', 'dewey', 'ore', 'preferiti', 'disponibili', 'prestati', 'senza_copertina', 'senza_posizione', 'da_ricontrollare', 'posto', 'entrati_da', 'entrati_a', ...Object.keys(GAPS), 'con_prezzo'];

export async function list(el, _m, q, wish) {
  const layout = localStorage.getItem('pinakes-vista-gestione') === 'lista' ? 'lista' : 'griglia';
  const p = Object.fromEntries([...q].filter(([, v]) => v !== ''));
  const ask_ = { per: layout === 'lista' ? 60 : 48, ...p, desiderata: wish ? (p.casa ? 'casa' : 1) : p.desiderata ?? 0 };
  const [r, genres, shelves, opt, { items: tags }, { items: own }] = await Promise.all([get('/books', ask_), get('/genres'), get('/shelves'), get('/options'), get('/tags'), get('/fields')]), mine = ownFilters(own, p);
  const names_ = {};
  await Promise.all([['autore', 'authors'], ['editore', 'publishers'], ['collana', 'series'], ['raccolta', 'collections']].filter(([k]) => p[k]).map(async ([k, e]) => { names_[k] = (await get(`/${e}/${p[k]}`).catch(() => ({}))).nome; }));
  const base = wish ? '/desideri' : '/libri', press = wish ? '' : await nearby(p, '');
  const set = (o, keep) => { const n = { ...p, ...(keep ? {} : { page: '' }), ...o }; go(base + '?' + new URLSearchParams(Object.entries(n).filter(([, v]) => v !== '' && v != null))); };
  const active = [...FILTERS, ...mine.keys].filter(k => p[k]);
  const label = { ...mine.said, tag: v => tags.find(x => x.id == v)?.nome, stato: v => t(STATES[v] || v), genere: v => genres.items.find(g => g.id == v)?.nome, media: kindName, lingua: v => v, posizione: v => { const s = shelves.items.find(x => x.id == v); return s && shelf(s); }, voto: v => t('Almeno {n} stelle', { n: count(+v) }), anno_da: v => t('Dal {n}', { n: v }), anno_a: v => t('Fino al {n}', { n: v }), dewey: v => 'Dewey ' + v, ore: v => t('Entro {n} ore', { n: v }), preferiti: () => t('Preferiti'), da_ricontrollare: () => t('Da ricontrollare'), disponibili: () => t('Disponibili in casa'), prestati: () => t('In prestito'), senza_copertina: () => t('Senza copertina'), senza_posizione: () => t('Senza posizione'), posto: v => { const s = shelves.items.find(x => x.id == v); return s && t('Posizione: {n}', { n: shelf(s) }); }, entrati_da: v => t('Entrati dal {d}', { d: day(v) }), entrati_a: v => t('Entrati fino al {d}', { d: day(v) }), con_prezzo: () => t('Con un prezzo'), ...Object.fromEntries(Object.entries(GAPS).map(([k, l]) => [k, () => t(l)])) };
  const who = await heading(p, false, wish);
  put(el, h`<div class="testa"><div><h1>${wish ? t('Desideri') : t('Collezione')}</h1><p>${wish ? t('Titoli da acquistare, esclusi dai conteggi della collezione.') : ''} ${t('Risultati: {n}', { n: count(r.total) })}</p></div>
      <div class="azioni"><a class="b p" href="#/aggiungi${wish ? '?desiderio=1' : ''}">${icon('piu')}${wish ? t('Aggiungi un desiderio') : t('Aggiungi un libro')}</a>${wish ? h`<a class="b" href="#/catalogo/tasca">${icon('telefono')}${t('In tasca')}</a>` : ''}</div></div>
    ${wish && inside.house.length ? h`<div class="chips">${[['', t('Miei')], [1, t('Di tutta la casa')]].map(([k, l]) => h`<a class="b ${k == (p.casa ?? '') ? 'p' : ''}" href="#/desideri${k ? '?casa=1' : ''}" ${k == (p.casa ?? '') ? h`aria-current="true"` : ''}>${l}</a>`)}</div>` : ''}${who?.html ?? ''}
    <form class="barra" role="search"><label class="cerca">${icon('cerca')}<span class="sr">${t('Cerca')}</span><input type="search" name="q" value="${p.q}" placeholder="${t('Titolo, autore, ISBN, parola chiave')}" aria-describedby="virg"></label>${scanButton('cerca')}
      <button type="button" class="b" id="filt" aria-expanded="false" aria-controls="filtri">${icon('filtro')}${t('Filtri')}${active.length ? h` (${active.length})` : ''}</button>
      <label><span class="sr">${t('Ordina per')}</span><select name="sort">${[['', t('Ultimi aggiunti')], ['titolo', t('Titolo')], ['autore', t('Autore')], ['anno', t('Anno')], ['collana', t('Collana')], ['voto', t('Voto')], ['letto', t('Data di lettura')], ['posizione', t('Posizione')], ...(p.media === 'dvd' || p.sort === 'imdb' ? [['imdb', t('Voto su IMDb')]] : []), ...own.map(x => ['campo_' + x.id, x.nome])].map(([k, l]) => h`<option value="${k}" ${k === (p.sort || '') ? h`selected` : ''}>${l}</option>`)}</select></label>
      ${p.sort ? h`<button type="button" class="b ico" id="dir" aria-label="${p.dir === 'desc' ? t('Ordine decrescente') : t('Ordine crescente')}">${p.dir === 'desc' ? '↓' : '↑'}</button>` : ''}
      ${views(layout, true)}</form>
    <div class="tendine" role="group" aria-label="${t('Autore, editore e genere')}">${pickBox('autore', t(MAKER[p.media] ?? 'Autore'), p.autore)}${pickBox('editore', t(HOUSE[p.media] ?? 'Editore'), p.editore)}${pickBox('genere', t('Genere'), p.genere)}</div>
    <p class="nota" id="virg">${t('Tra virgolette cerchi le parole esatte, accenti compresi.')}</p>
    <form class="filtri" id="filtri" hidden><div class="griglia">
      ${field('stato', t('Lettura'), p.stato, { options: [['', t('Tutti')], ...Object.entries(STATES).map(([k, l]) => [k, t(l)])] })}
      ${field('genere', t('Genere'), p.genere, { options: genreOptions(genres.items, t('Tutti')) })}
      ${field('media', t('Tipo'), p.media, { options: [['', t('Tutti')], ...kindOptions()] })}
      ${tags.length ? field('tag', t('Tag'), p.tag, { options: [['', t('Tutti')], ...tags.map(x => [x.id, x.nome])] }) : ''}
      ${field('lingua', t('Lingua'), p.lingua, { options: [['', t('Tutte')], ...[...new Set(opt.lingue_usate.flatMap(l => l.nome.split(', ')))].map(l => [l, l])] })}
      ${field('posizione', t('Posizione'), p.posizione, { options: [['', t('Tutte')], ...shelves.items.map(s => [s.id, shelf(s)])] })}
      ${field('voto', t('Voto minimo'), p.voto, { options: [['', t('Tutti')], ...HALVES.map(n => [n, starry(n)])] })}
      ${field('anno_da', t('Anno, dal'), p.anno_da, { type: 'number' })}${field('anno_a', t('Anno, al'), p.anno_a, { type: 'number' })}${field('ore', t('Si finisce in, ore'), p.ore, { type: 'number', attrs: 'min="0.5" step="0.5"', help: t('Al tuo passo, da dove sei arrivato.') })}${mine.inputs}</div>
      <div class="azioni">${checkbox('preferiti', t('Preferiti'), p.preferiti)}${wish ? '' : checkbox('disponibili', t('Disponibili in casa'), p.disponibili)}${checkbox('prestati', t('In prestito'), p.prestati)}${checkbox('senza_copertina', t('Senza copertina'), p.senza_copertina)}${checkbox('senza_posizione', t('Senza posizione'), p.senza_posizione)}${checkbox('da_ricontrollare', t('Da ricontrollare'), p.da_ricontrollare)}<button class="b p">${t('Applica')}</button></div></form>
    ${active.length ? h`<div class="chips">${active.map(k => h`<button class="chip" data-off="${k}">${names_[k] ?? label[k]?.(p[k]) ?? p[k]}${icon('x')}<span class="sr">${t('Rimuovi')}</span></button>`)}<button class="link" id="azzera">${t('Rimuovi tutti i filtri')}</button></div>` : ''}
    ${press}<div id="esito">${r.items.length ? layout === 'lista' ? table(r.items, picked) : shelfGrid(r.items, picked) : h`<div class="vuoto"><h2>${active.length || p.q ? t('Nessun libro corrisponde') : wish ? t('Nessun desiderio in lista') : t('Lo scaffale è ancora vuoto')}</h2><p>${active.length || p.q ? t('Prova con meno parole o togli qualche filtro.') : t('Bastano un ISBN o un titolo.')}</p><div class="azioni">${active.length || p.q ? h`<a class="b" href="#${base}">${t('Mostra tutto')}</a>` : h`<a class="b p" href="#/aggiungi${wish ? '?desiderio=1' : ''}">${wish ? t('Aggiungi un desiderio') : t('Aggiungi un libro')}</a>`}</div></div>`}</div>
    ${pager(r)}<div class="quasi"></div>
    <button class="b ico cima" hidden aria-label="${t('Torna in cima')}">${icon('sopra')}</button>
    <div class="scelti" hidden></div>`);
  nearly($('.quasi', el), ask_, o => base + '?' + new URLSearchParams(Object.entries({ ...p, page: '', ...o }).filter(([, v]) => v !== '')), l => layout === 'lista' ? table(l) : shelfGrid(l));
  who?.wire(el);
  const bar = $('.barra', el), top = $('.cima', el), main = $('#main');
  top.onclick = () => { main.scrollTo({ top: 0, behavior: matchMedia('(prefers-reduced-motion: reduce)').matches ? 'auto' : 'smooth' }); bar.q.focus({ preventScroll: true }); };
  main.onscroll = () => { top.hidden = main.scrollTop < 500; };
  bar.onsubmit = e => { e.preventDefault(); set({ q: bar.q.value.trim() }); };
  let timer;
  bar.q.oninput = () => { clearTimeout(timer); timer = setTimeout(async () => { if (!bar.isConnected) return; set({ q: bar.q.value.trim() }); waitFocus('.cerca input'); }, 350); };
  bar.sort.onchange = () => set({ sort: bar.sort.value, dir: ['voto', 'letto', 'anno', 'imdb'].includes(bar.sort.value) ? 'desc' : '' });
  $('#dir', el)?.addEventListener('click', () => set({ dir: p.dir === 'desc' ? '' : 'desc' }));
  for (const button of $$('[data-vista]', bar)) button.onclick = () => {
    const mode = button.dataset.vista;
    if (mode === layout) return;
    localStorage.setItem('pinakes-vista-gestione', mode);
    render();
    waitFocus(`[data-vista="${mode}"]`);
  };
  $('#filt', el).onclick = e => { const f = $('#filtri', el); f.hidden = !f.hidden; e.currentTarget.setAttribute('aria-expanded', String(!f.hidden)); };
  const now = () => Object.fromEntries(new URLSearchParams(location.hash.split('?')[1] ?? ''));
  wirePicks(el, { asked: { ...p, desiderata: ask_.desiderata }, now, choose: (k, v) => { set({ [k]: v }); waitFocus(`[data-f=${k}] summary`); } });
  $('#filtri', el).onsubmit = e => { e.preventDefault(); const v = values(e.target); for (const k in v) if (v[k] === 0) v[k] = ''; set(v); };
  $$('[data-off]', el).forEach(b => b.onclick = () => set({ [b.dataset.off]: '' }));
  $('#azzera', el)?.addEventListener('click', () => go(base + (p.q ? '?q=' + encodeURIComponent(p.q) : '')));
  $$('[data-p]', el).forEach(b => b.onclick = () => { set({ page: b.dataset.p }, true); $('#main').scrollTop = 0; });
  const box = $('.scelti', el);
  const draw = () => {
    box.hidden = !picked.size;
    $('#esito', el).classList.toggle('scegli', !!picked.size);
    put(box, h`<span role="status">${t('Selezionati: {n}', { n: picked.size })}</span><button class="b" data-a="tutti">${t('Tutta la pagina')}</button>${r.total > r.items.length ? h`<button class="b" data-a="ogni">${t('Tutti i {n} risultati', { n: count(r.total) })}</button>` : ''}<button class="b" data-a="modifica">${t('Modifica')}</button><button class="b" data-a="raccolta">${t('Metti in una raccolta')}</button><button class="b" data-a="collana">${t('Metti in una collana')}</button><button class="b" data-a="tag">${t('Tag')}</button><button class="b" data-a="completa">${t('Completa i dati')}</button><button class="b" data-a="sostituisci">${t('Sostituisci')}</button><button class="b" data-a="etichette">${t('Etichette')}</button><button class="b" data-a="esporta">${t('Esporta')}</button><button class="b d" data-a="elimina">${t('Elimina')}</button><button class="b" data-a="niente">${t('Annulla')}</button>`);
    $$('[data-a]', box).forEach(b => b.onclick = () => ACT[b.dataset.a]());
  };
  const ACT = {
    tutti: () => { $$('#esito input[type=checkbox]', el).forEach(c => { c.checked = true; picked.add(+c.value); }); draw(); },
    ogni: async () => { const f = Object.fromEntries(Object.entries(ask_).filter(([k]) => !['page', 'per', 'sort', 'dir'].includes(k))); try { (await get('/books/ids', f)).ids.forEach(i => picked.add(i)); $$('#esito input[type=checkbox]', el).forEach(c => { c.checked = picked.has(+c.value); }); draw(); } catch (e) { fail(e); } },
    niente: () => { picked.clear(); $$('#esito input[type=checkbox]', el).forEach(c => { c.checked = false; }); draw(); },
    esporta: () => exportDialog([...picked]), etichette: () => labelDialog({ ids: [...picked] }), completa: () => complete([...picked]),
    raccolta: async () => { if (await putDialog([...picked])) { picked.clear(); render(); } },
    collana: async () => { const r = await seriesPutDialog([...picked]); if (r) { picked.clear(); go(`/serie/${r.id}`); } },
    tag: () => tagDialog([...picked]).then(r => r && bulkDone(r), fail),
    sostituisci: async () => { const n = await replaceDialog([...picked]); if (n !== null) { picked.clear(); await render(); toast(t('Libri modificati: {n}', { n })); } },
    modifica: () => bulkEdit(genres.items, shelves.items),
    elimina: async () => {
      if (!await sure(t('Eliminare i libri selezionati?'), t('Vengono spostati nel cestino e si possono recuperare.'), t('Elimina'))) return;
      await bulkDone(await api('POST', '/books/bulk', { ids: [...picked], elimina: true }));
    },
  };
  $('#esito', el).addEventListener('change', e => { if (e.target.type !== 'checkbox') return; e.target.checked ? picked.add(+e.target.value) : picked.delete(+e.target.value); draw(); });
  draw();
}
// the message comes with the new list, so that nobody ticks books on the old one
async function bulkDone(r) {
  picked.clear(); await render();
  if (r.errori.length) toast(`${t('Libri modificati: {n}', { n: r.fatti })} ${t('Non riusciti: {n}', { n: r.errori.length })}. ${t(r.errori[0].errore)}`, true); else toast(t('Libri modificati: {n}', { n: r.fatti }));
}
async function bulkEdit(genres, shelves) {
  await ask({
    title: t('Modifica i libri selezionati'), ok: t('Applica'),
    body: h`<p>${t('Cambia solo i campi che compili.')}</p>${field('genere_id', t('Genere'), '', { options: genreOptions(genres, t('Non cambiare')) })}${field('posizione_id', t('Posizione'), '', { options: [['', t('Non cambiare')], ...shelves.map(s => [s.id, shelf(s)])] })}${field('stato_lettura', t('Lettura'), '', { options: [['', t('Non cambiare')], ...Object.entries(STATES).map(([k, l]) => [k, t(l)])] })}${field('collana', t('Collana'), '', { sugg: 1 })}${field('autore', t('Aggiungi un autore'), '', { sugg: 1 })}${field('parole', t('Aggiungi parole chiave'), '', { help: t('Separate da virgole') })}`,
    ready: d => { suggest(d.querySelector('[name=collana]'), names('series')); suggest(d.querySelector('[name=autore]'), names('authors')); },
    submit: async v => {
      const set = Object.fromEntries(['genere_id', 'posizione_id', 'stato_lettura', 'collana'].filter(k => v[k]).map(k => [k, k.endsWith('_id') ? +v[k] : v[k]]));
      await bulkDone(await api('POST', '/books/bulk', { ids: [...picked], set, ...(v.autore ? { aggiungi_autori: [{ nome: v.autore, ruolo: 'principale' }] } : {}), ...(v.parole ? { aggiungi_parole: v.parole } : {}) }));
    },
  });
}
/** What each kind of export asks beside the format. */
const ASKS = { csv: ['desideri', 'web'], web: ['desideri', 'web'], completo: ['desideri'], librarything: ['desideri'], pdf: ['ordine', 'copertine', 'desideri'], inventario: ['ordine', 'inventario'], pagina: ['ordine', 'copertine', 'desideri'], markdown: ['markdown', 'desideri'], json: ['json'] };
/** The formats of the extensions start with a plus. */
const asks = f => ASKS[f] ?? ['desideri'];
export async function exportDialog(ids, first = 'csv') {
  const [{ cartella_note }, { esportazioni }] = await Promise.all([get('/settings'), get('/extensions/ways')]);
  await ask({
    title: ids ? t('Esporta i libri selezionati') : t('Esporta la biblioteca'), ok: t('Esporta'),
    body: h`${field('formato', t('Formato'), first, { options: [['csv', t('CSV per Pinakes web')], ['web', t('CSV e dati personali per Pinakes web')], ['completo', t('Foglio completo, con scaffali e note')], ['librarything', 'LibraryThing (TSV)'],
      ['pdf', t('Catalogo da stampare (PDF)')], ['inventario', t('Inventario con i valori (PDF)')], ['pagina', t('Pagina da leggere o stampare (HTML)')], ['markdown', t('Note per Obsidian e simili (Markdown)')], ...(ids ? [] : [['json', t('Tutta la biblioteca (JSON)')]]), ...esportazioni.map(w => ['+' + w.id, `${w.nome} (.${w.file})`])] })}
      <div data-per="ordine">${field('ordine', t('In ordine di'), 'autore', { options: [['autore', t('Autore')], ['posizione', t('Posizione')], ['genere', t('Genere')]] })}</div>
      <div data-per="copertine">${checkbox('copertine', t('Con le copertine'), false)}</div>
      <div data-per="inventario"><p>${t('Una riga per ogni copia, con stato, prezzo e valore, e i totali in fondo. Serve per un’assicurazione.')}</p></div>
      <div data-per="markdown">${field('cartella', t('Cartella'), cartella_note)}${native ? h`<button type="button" class="b" id="scegli">${t('Scegli la cartella')}</button>` : ''}<p>${t('Un file per ogni libro, con la copertina accanto. In una cartella già usata i file vengono aggiornati; il testo aggiunto fuori dai due segni viene conservato.')}</p></div>
      <div data-per="json">${checkbox('immagini', t('Metti nel file anche copertine e foto'), true)}<p>${t('Un file aperto, che anche altri programmi possono leggere: libri, copie, prestiti, letture, note, raccolte e archivio. Le chiavi dei servizi restano fuori.')}</p></div>
      <div data-per="desideri">${checkbox('con_desiderata', t('Includi i desideri'), false)}</div><p data-per="web">${t('Pinakes web riconosce i desideri solo con il suo plugin attivo: senza, li importerebbe come libri posseduti.')}</p><p data-per="web">${t('Pinakes web tiene solo stelle intere: nel suo file la mezza stella si perde e 4,5 diventa 4. Mezza stella da sola diventa una.')}</p>`,
    ready: d => {
      const kind = $('[name=formato]', d), show = () => $$('[data-per]', d).forEach(x => { x.hidden = !asks(kind.value).includes(x.dataset.per); });
      kind.onchange = show; show();
      $('#scegli', d)?.addEventListener('click', async () => { try { const f = await chooseFolder(); if (f) $('[name=cartella]', d).value = f; } catch (x) { fail(x); } });
    },
    submit: async v => {
      const f = v.formato, q = { ...(v.con_desiderata && asks(f).includes('desideri') ? { con_desiderata: 1 } : {}), ...(ids ? { ids: ids.join(',') } : {}) };
      if (f === 'markdown') {
        const r = await api('POST', '/export/markdown', { cartella: v.cartella, con_desiderata: !!v.con_desiderata, ...(ids ? { ids } : {}) });
        return toast(`${t('File nuovi: {n}, aggiornati: {m}, già a posto: {k}.', { n: count(r.nuovi), m: count(r.aggiornati), k: count(r.uguali) })}${r.senza_segni ? ' ' + t('Senza i due segni, quindi con il testo lasciato com’è: {n}.', { n: count(r.senza_segni) }) : ''}`);
      }
      const path = f === 'json' ? '/export/json?' + new URLSearchParams(v.immagini ? { immagini: 1 } : {})
        : ['pdf', 'inventario', 'pagina'].includes(f) ? `/export/${f === 'pagina' ? 'page' : 'pdf'}?` + new URLSearchParams({ ...q, ordine: v.ordine, ...(f === 'inventario' ? { cosa: f } : v.copertine ? { copertine: 1 } : {}) })
          : f[0] === '+' ? '/export/extension?' + new URLSearchParams({ estensione: f.slice(1), ...q })
          : '/export?' + new URLSearchParams({ formato: f, ...q });
      if (await save(path)) toast(t('File esportato.'));
    },
  });
}
/** Asks the catalogues for what is missing, two items at a time; it can be stopped. */
export async function complete(ids, stay) {
  let stop = false, ok = 0, none = 0, bad = 0, at = 0;
  const check = [], said = new Set();
  const d = put(document.createElement('dialog'), h`<h2>${t('Completamento dei dati mancanti')}</h2><p role="status"></p><br><progress max="${ids.length}" value="0" aria-label="${t('Avanzamento')}"></progress><br><div class="azioni"><button class="b">${t('Ferma')}</button></div>`);
  document.body.append(d); d.showModal();
  $('button', d).onclick = () => { stop = true; d.close(); };
  d.oncancel = () => { stop = true; };
  // too many questions, or nobody answers: everybody waits, then the same item is asked again
  let rest = null, silent = 0;
  const pause = secs => rest ??= (async () => {
    for (let s = secs; s > 0 && !stop; s--) { $('p', d).textContent = t('I cataloghi hanno limitato le richieste: la ricerca riprende tra {n} secondi.', { n: s }); await new Promise(ok => setTimeout(ok, 1000)); }
    rest = null;
  })();
  const work = async () => {
    let again = null, tried = 0;
    while (!stop && (again || at < ids.length)) {
      if (rest) { await rest; continue; }
      const id = again ?? ids[at++];
      again = null;
      $('p', d).textContent = t('{n} di {m}', { n: Math.min(at, ids.length), m: ids.length });
      try {
        const r = await api('POST', `/books/${id}/enrich?titolo=1`);
        r.completati.length ? ok++ : none++;
        if (r.avviso) said.add(t(r.avviso));
        silent = tried = 0;
        if (!r.sicuro && r.completati.length) check.push(r.libro);
      } catch (e) {
        if (e.status === 429 && tried++ < 3) { again = id; await pause(e.data?.attesa ?? 60); continue; }
        tried = 0;
        if (![429, 502].includes(e.status)) { none++; silent = 0; } else { bad++; if (++silent >= 6) stop = true; }
      }
      $('progress', d).value = ok + none + bad;
    }
  };
  await Promise.all([work(), work()]);
  d.close(); d.remove();
  const text = `${t('Completati: {n}', { n: ok })}. ${t('Senza novità: {n}', { n: none })}.${bad ? ' ' + t('Cataloghi non raggiungibili: {n}', { n: bad }) + '.' : ''}${[...said].map(x => ' ' + x).join('')}${at < ids.length ? ' ' + t('Restano: {n}. Puoi riprendere quando vuoi.', { n: ids.length - at }) : ''}`;
  // after an import the page keeps saying what came in
  if (!stay) { picked.clear(); render(); }
  if (!check.length) return toast(text, bad > 0);
  const w = put(document.createElement('dialog'), h`<h2>${t('Da ricontrollare')}</h2><p>${text}</p><br><p>${t('Più edizioni hanno lo stesso titolo e manca un codice: controlla che quella trovata sia la tua.')} ${t('Le ritrovi in «Da sistemare».')}</p><ul>${check.slice(0, 200).map(b => h`<li><a href="#/libro/${b.id}">${b.titolo}</a>${b.editori[0] ? ` · ${b.editori[0].nome}` : ''}${b.anno_pubblicazione ? ` · ${b.anno_pubblicazione}` : ''}</li>`)}</ul><div class="azioni"><button class="b p">${t('Ho capito')}</button></div>`);
  document.body.append(w); w.showModal(); w.addEventListener('close', () => w.remove());
  $$('a,button', w).forEach(x => x.addEventListener('click', () => w.close()));
}
/** Labels to print: `ids` of books, or `scaffali` true with the ids of the shelves (none: all), or `tessere` true with the ids of the people. */
export async function labelDialog({ ids = [], scaffali = false, tessere = false, posizione, copia }) {
  const [shapes, s] = await Promise.all([get('/labels/shapes'), get('/settings')]);
  const mm = n => new Intl.NumberFormat(locale).format(n);
  const items = !scaffali && !tessere, KEEP = 'pinakes-etichette', old = JSON.parse(localStorage.getItem(KEEP) || '{}'), on = k => !old.mostra || old.mostra.includes(k);
  const SHOW = [['nome', t('Nome della biblioteca')], ['titolo', t('Titolo')], ['sottotitolo', t('Sottotitolo')], ['autore', t('Autore ed editore')], ['codice', t('Codice a barre')], ['dewey', t('Dewey')], ['posizione', t('Posizione')]];
  const sheets = new Set(shapes.items.filter(x => x.foglio).map(x => x.misura));
  await ask({
    title: tessere ? t('Stampa le tessere') : scaffali ? t('Etichette per gli scaffali') : t('Stampa etichette'), ok: t('Crea il PDF'),
    body: h`${field('misura', t('Misura'), old.misura || (!items ? '70x36' : '25x38'), { options: [...shapes.items.map(x => [x.misura, x.foglio ? t('Foglio A4 da {n}: {l} × {a} mm', { n: x.foglio, l: mm(x.larghezza), a: mm(x.altezza) }) : `${mm(x.larghezza)} × ${mm(x.altezza)} mm`]), ['altra', t('Altra misura')]] })}
      <div class="griglia" data-altra>${field('larghezza', t('Larghezza (mm)'), old.larghezza || 40, { attrs: 'inputmode="decimal"' })}${field('altezza', t('Altezza (mm)'), old.altezza || 30, { attrs: 'inputmode="decimal"' })}</div>
      <div data-foglio>${field('salta', t('Etichette già usate sul foglio'), 0, { type: 'number', attrs: 'min="0" max="64"' })}</div>
      ${field('codice', t('Tipo di codice'), old.tipo || 'barre', { options: [...(scaffali ? [['', t('Nessun codice')]] : []), ['barre', t('Barre')], ['qr', 'QR']], help: t('Il QR apre la pagina sui dispositivi di casa, se quando lo stampi la rete di casa è accesa. Letto da qui, vale quanto le barre.') })}
      ${!items ? '' : h`<div class="spunte">${SHOW.map(([k, l]) => checkbox('m_' + k, l, on(k) && (k !== 'nome' || s.nome)))}</div>${copia ? '' : checkbox('copie', t('Una per ogni copia'), old.copie)}`}<p>${t('Stampa al 100%, senza adattare alla pagina.')}</p>`,
    ready: d => { const f = $('form', d), see = () => { $('[data-altra]', d).hidden = f.misura.value !== 'altra'; $('[data-foglio]', d).hidden = !sheets.has(f.misura.value); }; f.misura.onchange = see; see(); },
    submit: async v => {
      const mostra = SHOW.map(x => x[0]).filter(k => v['m_' + k]);
      const q = { misura: v.misura, codice: v.codice, ...(v.misura === 'altra' ? { larghezza: v.larghezza, altezza: v.altezza } : {}), ...(sheets.has(v.misura) ? { salta: v.salta || 0 } : {}), ...(ids.length ? { ids: ids.join(',') } : {}), ...(posizione ? { posizione, sort: 'posizione' } : {}), ...(!items ? { cosa: tessere ? 'tessere' : 'scaffali' } : { mostra: mostra.join(','), ...(copia ? { copia } : { copie: v.copie }) }) };
      if (await save('/labels?' + new URLSearchParams(q))) { localStorage.setItem(KEEP, JSON.stringify({ misura: v.misura, tipo: v.codice || old.tipo, larghezza: v.larghezza, altezza: v.altezza, ...(!items || copia ? { mostra: old.mostra, copie: old.copie } : { mostra, copie: v.copie }) })); toast(t('Etichette pronte.')); }
    },
  });
}

// ---- one book --------------------------------------------------------------
export const length = m => m < 60 ? t('{n} min', { n: m }) : t('{o} h {n} min', { o: Math.floor(m / 60), n: m % 60 });
/** "A1. So What (9:25)": number, title and time in three columns; a line without a number is a heading. */
export const track = l => { const m = /^(?:([\w-]{1,8})\. )?(.*?)(?: \((\d+(?::\d\d)+)\))?$/.exec(l); return m[1] || m[3] ? h`<li><span>${m[1]}</span><span>${m[2]}</span><span>${m[3]}</span></li>` : h`<li class="lato">${l}</li>`; };
/** What only some kinds have, on the two pages of an item. */
export const special = b => [[t('Piattaforma'), b.piattaforma], [t('Giocatori'), b.giocatori], [t('Arco narrativo'), b.arco], [t('Personaggi'), b.personaggi]];
export async function show(el, m) {
  const id = +m[1], [b, { items: loans }, { items: shelves }, diary, set] = await Promise.all([get(`/books/${id}`), get('/loans', { libro: id }), get('/shelves'), get(`/books/${id}/diary`), get('/settings')]), own = await ownRows(b), conto = await teller(b);
  const link = (k, x) => h`<a class="link" href="#${['autore', 'editore'].includes(k) ? `/libri?${k}=${x.id}` : `/${k}/${x.id}`}">${k === 'autore' ? shown(x) : x.nome}</a>`;
  const join = a => a.map((x, i) => h`${i ? ', ' : ''}${x}`);
  const kind = b.tipo_media, tracks = (b.tracce || '').split('\n').filter(Boolean);
  const rows = [
    ...Object.keys(ROLES).filter(r => r !== 'principale').map(r => [t(ROLES[r]), people(b, r).length ? join(people(b, r).map(a => link('autore', a))) : null]),
    [t(HOUSE[kind] || 'Editore'), b.editori.length ? join(b.editori.map(e => link('editore', e))) : null], [t('Numero di catalogo'), b.numero_catalogo], [t('Paese'), b.paese], [t('Anno'), b.anno_pubblicazione], [t('Luogo di pubblicazione'), b.luogo_pubblicazione], [t('Edizione'), b.edizione],
    [t('Collana'), b.collana ? h`<a class="link" href="#/serie/${b.collana_id}">${b.collana}</a>${b.numero_serie ? ` · ${b.numero_serie}` : ''}` : null],
    [t('Genere'), b.genere_percorso.length ? b.genere_percorso.map((g, i) => h`${i ? ' › ' : ''}<a class="link" href="#/genere/${g.id}">${g.nome}</a>`) : null, b.genere_percorso.length ? h`<button class="b ico" id="gen" aria-label="${t('Cambia genere')}" title="${t('Cambia genere')}">${icon('matita')}</button>` : h`<button class="link" id="gen">${t('Scegli un genere')}</button>`], [t('Lingua'), b.lingua], [t('Lingua originale'), b.original_languages], [t('Pagine'), b.numero_pagine], [t('Formato'), b.formato], [t('Tipo'), b.tipo_media === 'libro' ? null : kindName(b.tipo_media)], ...special(b),
    ['ISBN-13', b.isbn13], ['ISBN-10', b.isbn10], ['EAN', b.ean === b.isbn13 ? null : b.ean], ['ISSN', b.issn], [t('Dewey'), [b.classificazione_dewey, b.dewey_nome].filter(Boolean).join(' · ')], [t('Durata'), b.durata_minuti ? length(b.durata_minuti) : null], [kind === 'disco' ? t('Musicisti e crediti') : kind === 'audiolibro' ? t('Voce narrante') : t('Interpreti'), b.interpreti], [t('Età consigliata'), b.classificazione_eta], [t('Codice regione'), b.codice_regione], [t('Sottotitoli'), b.sottotitoli], [t('Dimensioni'), b.dimensioni], [t('Peso (kg)'), b.peso], ...specificRows(b), ...detailRows(b),
  ].filter(r => r[1] || r[2]);
  const mine = [[t('Copie'), b.is_desiderata ? null : b.copie_totali], [t('Prezzo'), money(b.prezzo)], [t('Valore'), money(b.value)], [t('Acquistato il'), day(b.data_acquisizione)], [t('Provenienza'), b.from_where], [t('Come è arrivato'), b.tipo_acquisizione], [t('Condizioni'), b.condition_lt], [t('Di chi è'), b.proprietario], [t('Copia firmata'), b.firmata ? t('Sì') : null], [t('Dedica'), b.dedica], [t('Prestito'), b.non_prestare ? t('Da non prestare') : null], [t('Pagina pubblica'), b.non_pubblicare ? t('Esclusa') : null], ...own].filter(r => r[1]);
  put(el, h`<div class="scheda"><div>${cover(b, true)}<div class="azioni" style="margin-top:18px"><button class="b" id="cop">${icon('foto')}${b.copertina ? t('Cambia copertina') : t('Aggiungi copertina')}</button></div></div>
    <div><h1>${b.titolo}</h1>${b.sottotitolo ? h`<p class="sotto">${b.sottotitolo}</p>` : ''}
      <p class="firme">${kind === 'dvd' && people(b, 'principale').length ? t('Regia') + ': ' : ''}${join(people(b, 'principale').map(a => link('autore', a)))}</p>
      ${tagLine(b)}${b.da_ricontrollare ? h`<p class="avviso" id="dubbio">${t('Controlla i dati di questa edizione.')} <button type="button" class="link">${t('È la mia edizione')}</button></p>` : ''}
      <div class="azioni" style="margin-top:22px">${b.is_desiderata ? h`<button class="b p" id="preso">${t('L’ho comprato')}</button>${inside.house.length ? h`<button class="b" id="voglio">${b.desidera ? t('Togli dai miei desideri') : t('Aggiungi ai miei desideri')}</button>` : ''}` : h`<button class="b p" id="presta" ${b.prestate >= b.copie_presenti || b.non_prestare ? h`disabled` : ''} ${b.non_prestare ? h`title="${t('Da non prestare')}"` : ''}>${icon('mano')}${t('Presta')}</button>`}<a class="b" href="#/libro/${id}/modifica">${icon('matita')}${t('Modifica')}</a><button class="b" id="pref" aria-pressed="${String(!!b.preferito)}">${icon('cuore')}${b.preferito ? t('Nei preferiti') : t('Preferito')}</button><button class="b" id="compl">${icon('rete')}${t('Completa i dati')}</button><button class="b" id="confr">${icon('spunta')}${t('Confronta')}</button>${b.is_desiderata ? '' : h`<button class="b" id="etic">${icon('tag')}${t('Etichetta')}</button>`}${inside.house.length ? h`<button class="b" id="vede">${icon('gente')}${t('Chi lo vede')}</button>` : ''}<button class="b d" id="canc">${icon('cestino')}${t('Elimina')}</button></div>
      ${b.is_desiderata ? '' : h`<section class="blocco"><h2>${kind === 'disco' ? t('Il mio ascolto') : kind === 'dvd' ? t('La mia visione') : kind === 'videogioco' || kind === 'gioco' ? t('Le mie partite') : t('La mia lettura')}</h2><div class="griglia">${field('stato_lettura', kind === 'libro' ? t('Lettura') : t('Stato'), b.stato_lettura, { options: Object.entries(statesOf(kind)).map(([k, l]) => [k, t(l)]) })}${field('date_started', t('Iniziato il'), b.date_started, { type: 'date' })}${field('date_read', t('Finito il'), b.date_read, { type: 'date' })}${b.stato_lettura === 'in_lettura' && (shows(kind, 'numero_pagine') || kind === 'audiolibro' || b.pagina_corrente) ? h`${field('pagina_corrente', point(b)[0], b.pagina_corrente, { type: 'number', attrs: 'min="0"' })}${unitField(b)}` : ''}<div class="f">${t('Voto')}<br>${stars(b.rating)}</div></div>${howLong(b, diary)}${b.stato_lettura === 'letto' || conto ? h`<div class="azioni" style="margin-top:14px">${b.stato_lettura === 'letto' ? h`<button type="button" class="b" id="immagine">${icon('foto')}${t('Fanne un’immagine')}</button>` : ''}${conto ? h`<button type="button" class="b" id="masto">${icon('rete')}${t('Pubblica su Mastodon')}</button>` : ''}</div>` : ''}
        ${b.review ? h`<br><h3>${t('Recensione')}</h3><p class="testo">${b.review}</p>` : ''}${b.private_comment ? h`<br><h3>${t('Note')}</h3><p class="testo">${b.private_comment}</p>` : ''}</section>`}
      ${b.is_desiderata ? '' : h`<section class="blocco" id="posto"><h2>${t('Dove si trova')}</h2>${b.posizione ? h`<p><a class="link" href="#/scaffali/${b.posizione_id}">${place(b)}</a></p>` : h`<p>${shelves.length ? t('Scegli la mensola dove lo tieni.') : t('Crea il primo posto: stanza, scaffale e mensola.')}</p>`}
        <div class="barra">${shelves.length ? h`<label><span class="sr">${t('Posizione')}</span><select name="posizione_id"><option value="">${t('Nessuna')}</option>${shelves.map(s => h`<option value="${s.id}" ${s.id === b.posizione_id ? h`selected` : ''}>${shelf(s)}</option>`)}</select></label>` : ''}<button class="b" id="npos">${icon('piu')}${t('Nuova posizione')}</button>${b.posizione ? h`<button class="b" id="mpos">${icon('matita')}${t('Modifica posizione')}</button>` : ''}</div></section>`}
      ${copySection(b)}${groupSection(b)}${digitalSection(b)}${attachSection(b)}
      ${sittings(b, diary)}${diarySections(b, diary)}
      ${tracks.length ? h`<section class="blocco"><h2>${t('Tracce')}</h2><ol class="tracce">${tracks.map(track)}</ol></section>` : ''}
      ${b.descrizione || !inside.is ? h`<section class="blocco"><div class="testa"><h2>${t('Descrizione')}</h2>${inside.is ? '' : h`<button type="button" class="b" id="cerca-descrizione">${icon('rete')}${t('Cerca descrizione')}</button>`}</div>${b.descrizione ? h`<p class="testo">${b.descrizione}</p>` : ''}</section>` : ''}
      <section class="blocco"><div class="testa"><h2>${t('Edizione')}</h2><button type="button" class="b" id="copiala">${icon('foglio')}${t('Copia la scheda')}</button></div>${rows.length ? h`<dl>${rows.map(([k, v, more]) => h`<dt>${k}</dt><dd>${v}${more || ''}</dd>`)}</dl>${rows.length === 1 && !rows[0][1] ? h`<p>${t('Nessun dato: aprilo in modifica o completalo dai cataloghi.')}</p>` : ''}` : ''}
        ${b.parole_chiave ? h`<br><div class="chips">${b.parole_chiave.split(',').map(k => k.trim()).filter(Boolean).map(k => h`<a class="chip" href="#/libri?q=${encodeURIComponent(`"${k}"`)}">${k}</a>`)}</div>` : ''}</section>
      ${elsewhere(b, set)}
      ${mine.length ? h`<section class="blocco"><h2>${t('La mia copia')}</h2><dl>${mine.map(([k, v]) => h`<dt>${k}</dt><dd>${v}</dd>`)}</dl></section>` : ''}
      ${loans.length ? h`<section class="blocco"><div class="testa"><h2>${t('Prestiti')}</h2>${inside.is ? '' : h`<button type="button" class="b" id="storico">${icon('file')}${t('Esporta')}</button>`}</div>${loanTable(loans)}</section>` : ''}${b.is_desiderata || b.non_prestare ? '' : h`<section class="blocco" id="attese">${await queue(b)}</section>`}</div></div>`);
  const patch = async (x, msg) => { try { await api('PUT', `/books/${id}`, x); if (msg) toast(msg); render(); if (x.stato_lettura || x.date_read || x.date_started) propose(id, b.stato_lettura); } catch (e) { fail(e); render(); } };
  $$('[name=stato_lettura],[name=date_started],[name=date_read],[name=pagina_corrente],[name=avanzamento_in]', el).forEach(i => i.onchange = async () => {
    if (i.type === 'date' && !i.validity.valid) return;
    if (i.name === 'avanzamento_in' && b.pagina_corrente > 0) {
      const [unit, total] = point({ ...b, avanzamento_in: i.value });
      if (!point(b)[1] || !total) {
        const saved = await ask({
          title: t('Unità di avanzamento'),
          body: h`<p>${point(b)[0]} ${count(b.pagina_corrente)}</p><p>${t('Manca il totale per convertire il segnalibro. Inserisci il valore nella nuova unità.')}</p>
            ${field('pagina_corrente', unit, '', { type: 'number', attrs: `required min="0"${total ? ` max="${+total}"` : ''}` })}`,
          ready: d => { $('form', d).noValidate = false; },
          submit: v => api('PUT', `/books/${id}`, { avanzamento_in: i.value, pagina_corrente: v.pagina_corrente }),
        });
        if (saved) { toast(t('Segnalibro salvato.')); render(); }
        else i.value = b.avanzamento_in || 'pagine';
        return;
      }
    }
    patch({ [i.name]: i.value }, t('Salvato.'));
  });
  $('#masto', el)?.addEventListener('click', () => tell(b, conto));
  wireStars(el, b.rating, n => patch({ rating: n }));
  $('#posto select', el)?.addEventListener('change', e => { patch({ posizione_id: e.target.value ? +e.target.value : null }, t('Salvato.')); waitFocus('#posto select'); });
  $('#npos', el)?.addEventListener('click', async () => { const s = await shelfDialog(); if (s) patch({ posizione_id: s.id }, t('Salvato.')); });
  $('#mpos', el)?.addEventListener('click', async () => { if (await shelfDialog(shelves.find(s => s.id === b.posizione_id))) { toast(t('Salvato.')); render(); } });
  $('#gen', el).onclick = async () => {
    const genre = genreSearch((await get('/genres')).items);
    if (await ask({
      title: t('Cambia genere'), body: field('genere', t('Genere'), genre.label(b.genere_id), { sugg: 1, cls: 'alto', ph: t('Scrivi per cercare'), help: t('Lascia vuoto per toglierlo.') }),
      ready: d => genre.wire(d.querySelector('[name=genere]')), submit: v => api('PUT', `/books/${id}`, { genere_id: genre.id(v.genere) }),
    })) { toast(t('Salvato.')); render(); }
  };
  $('#dubbio button', el)?.addEventListener('click', () => patch({ da_ricontrollare: 0 }, t('Salvato.')));
  $('#pref', el).onclick = () => patch({ preferito: b.preferito ? 0 : 1 });
  $('#preso', el)?.addEventListener('click', () => patch({ is_desiderata: 0, data_acquisizione: today() }, t('Ora è nella tua collezione.')));
  $('#voglio', el)?.addEventListener('click', async () => { try { await api('PUT', `/books/${id}/wish`, { desidera: !b.desidera }); render(); } catch (e) { fail(e); } });
  $('#presta', el)?.addEventListener('click', async () => { if (await lendDialog(b)) render(); });
  $('#storico', el)?.addEventListener('click', () => historyDialog({ libro: id }));
  $('#etic', el)?.addEventListener('click', () => labelDialog({ ids: [id] }));
  $('#cerca-descrizione', el)?.addEventListener('click', async e => {
    const button = e.currentTarget;
    button.disabled = true;
    button.textContent = t('Ricerca in corso…');
    try {
      const result = await get(`/books/${id}/description`);
      if (!el.current()) return;
      if (!result.descrizione) return toast(t('Nessuna descrizione trovata.'));
      if (result.alternative.length < 2 && result.descrizione === result.precedente) return toast(t('La descrizione è già aggiornata.'));
      const changed = await ask({
        title: t('Descrizione'), ok: t('Salva'),
        body: h`${field('scelta', t('Fonte'), '0', { options: result.alternative.map((a, i) => [String(i), [a.fonte, a.titolo].filter(Boolean).join(' · ')]) })}
          <p data-verifica>${t('Verifica che il libro sia quello giusto.')}</p>
          ${result.precedente ? h`<details><summary>${t('Descrizione attuale')}</summary><p class="testo">${result.precedente}</p></details>` : ''}
          ${field('descrizione', t('Descrizione'), result.descrizione, { area: 1, attrs: 'rows="10" required' })}`,
        ready: d => {
          const select = $('[name=scelta]', d), box = $('textarea', d);
          let last = 0;
          $('[data-verifica]', d).hidden = result.sicuro;
          select.onchange = () => {
            result.alternative[last].descrizione = box.value;
            last = +select.value;
            box.value = result.alternative[last].descrizione;
            $('[data-verifica]', d).hidden = result.alternative[last].sicuro;
          };
        },
        submit: v => api('PUT', `/books/${id}/description`, { descrizione: v.descrizione, precedente: result.precedente }),
      });
      if (changed) { toast(t('Salvato.')); render(); }
    } catch (x) { toast(x.message, true); } finally { button.disabled = false; put(button, h`${icon('rete')}${t('Cerca descrizione')}`); }
  });
  $('#compl', el)?.addEventListener('click', async e => {
    const btn = e.currentTarget; btn.disabled = true;
    try { const r = await api('POST', `/books/${id}/enrich?titolo=1`); toast(r.completati.length ? t('Campi completati: {n}', { n: r.completati.length }) + (r.sicuro ? '' : '. ' + t('Controlla che sia la tua edizione.')) : t('I cataloghi non aggiungono nulla di nuovo.')); if (r.avviso) toast(t(r.avviso), true); render(); } catch (x) { fail(x); btn.disabled = false; }
  });
  $('#confr', el).onclick = async e => {
    const btn = e.currentTarget; btn.disabled = true;
    try {
      const r = await compareDialog(b);
      if (r === false) toast(t('I cataloghi non dicono niente di diverso.'));
      if (r) { toast(r.avviso ? t(r.avviso) : t('Campi presi: {n}', { n: r.presi }), !!r.avviso); render(); }
    } catch (x) { fail(x); }
    btn.disabled = false;
  };
  $('#canc', el).onclick = async () => {
    if (!await sure(t('Eliminare questo libro?'), t('Finisce nel cestino: da lì puoi recuperarlo.'), t('Elimina'))) return;
    try { await api('DELETE', `/books/${id}`); go('/libri'); toast(t('Libro nel cestino.'), false, [t('Annulla'), async () => { try { await api('POST', `/books/${id}/restore`); go(`/libro/${id}`); } catch (e) { fail(e); } }]); } catch (e) { fail(e); }
  };
  $('#cop', el).onclick = () => coverDialog(b);
  $('#vede', el)?.addEventListener('click', () => whoSees(b).catch(fail));
  $('#copiala', el).onclick = () => cardDialog(b);
  $('#immagine', el)?.addEventListener('click', () => pictureDialog(b, diary).catch(fail));
  wireCopies(el, b); wireGroups(el, b); wireLoans(el); wireQueue(el, b); wireDiary(el, b, diary); wireSittings(el, b, diary); wireElsewhere(el, b, render); wireDigital(el, b, render); wireAttachments(el, b, render);
  $('#tag button', el).onclick = async () => { try { if (await tagDialog([id], b.tag)) { toast(t('Salvato.')); render(); } } catch (e) { fail(e); } };
}
const coverInputs = () => h`${field('file', t('Immagine dal computer'), '', { type: 'file', attrs: 'accept="image/jpeg,image/png,image/webp,image/gif"' })}<img class="prova" hidden alt="${t('Anteprima')}">${field('url', t('Oppure indirizzo di un’immagine'), '', { ph: 'https://' })}`;
function wireCover(el) {
  const img = $('.prova', el), url = $('[name=url]', el);
  $('[name=file]', el).addEventListener('change', e => {
    const file = e.target.files[0];
    img.hidden = !file;
    url.disabled = !!file;
    if (!file) return;
    const src = URL.createObjectURL(file);
    img.onload = img.onerror = () => URL.revokeObjectURL(src);
    img.src = src;
  });
}
function coverDialog(b) {
  return ask({
    title: t('Copertina'), ok: t('Usa questa'),
    body: h`${coverInputs()}${b.copertina ? h`<button type="button" class="link" id="via">${t('Togli la copertina')}</button>` : ''}`,
    ready: d => {
      wireCover(d);
      $('#via', d)?.addEventListener('click', async () => { try { await api('DELETE', `/books/${b.id}/cover`); d.close(); render(); } catch (e) { fail(e); } });
    },
    submit: async (v, f) => {
      if (f.elements.file.files[0]) await upload(`/books/${b.id}/cover`, f.elements.file.files[0]);
      else if (v.url.trim()) await api('POST', `/books/${b.id}/cover-url`, { url: v.url.trim() });
      else throw new Error(t('Scegli un file o scrivi un indirizzo.'));
      render();
    },
  });
}

// ---- adding ----------------------------------------------------------------
let draft = null;
// the shelf chosen for one item is proposed for the next
const last = { posizione_id: '' };
export async function add(el, _m, q) {
  const wish = q.get('desiderio') === '1', kind = ['disco', 'dvd', 'fumetto', 'videogioco', 'gioco'].includes(q.get('tipo')) ? q.get('tipo') : 'libro';
  const to = k => '#/aggiungi?' + new URLSearchParams({ ...(k === 'libro' ? {} : { tipo: k }), ...(wish ? { desiderio: 1 } : {}) });
  const s = await get('/settings'), hint = kind === 'disco' && !s.discogs_token, film = kind === 'dvd' && !s.tmdb_key, noVine = kind === 'fumetto' && !s.comicvine_key;
  // a comic without the key of Comic Vine is looked for as a book; films and games have no code that a catalogue knows
  const bookish = kind === 'libro' || noVine, coded = !['dvd', 'videogioco', 'gioco'].includes(kind);
  const X = {
    libro: [t('Aggiungi un libro'), t('Scrivi o leggi con un lettore di codici a barre l’ISBN sul retro del libro, oppure cerca il titolo.'), t('ISBN, titolo o autore')],
    disco: [t('Aggiungi un disco'), t('CD, vinili e cassette: il codice a barre, il numero di catalogo sul dorso, oppure artista e titolo.'), t('Codice a barre, catalogo, artista o titolo')],
    dvd: [t('Aggiungi un film'), t('DVD, Blu-ray e VHS: la ricerca per titolo restituisce regia, interpreti e durata.'), t('Titolo del film')],
    fumetto: [t('Aggiungi un fumetto'), t('L’ISBN se ce l’ha, oppure la serie e il numero dell’albo.'), t('ISBN, serie e numero')],
    videogioco: [t('Aggiungi un videogioco'), t('La ricerca per titolo restituisce piattaforme, sviluppatore ed editore.'), t('Titolo del gioco')],
    gioco: [t('Aggiungi un gioco da tavolo'), t('La ricerca per titolo restituisce ideatore, numero di giocatori, durata ed età consigliata.'), t('Titolo del gioco')],
  }[kind];
  put(el, h`<div class="testa"><div><h1>${wish ? t('Aggiungi un desiderio') : X[0]}</h1><p>${X[1]}</p></div><a class="b" href="#/nuovo?${new URLSearchParams({ ...(kind === 'libro' ? {} : { tipo: kind }), ...(wish ? { desiderio: 1 } : {}) })}">${t('Inserisci a mano')}</a></div>
    ${kind === 'libro' && !wish ? h`<p class="raffica-qui"><a class="link" href="#/aggiungi/raffica">${t('Aggiungi molti libri di seguito')}</a> · <a class="link" href="#/aggiungi/scaffale">${t('Da una foto dello scaffale')}</a> · <a class="link" href="#/aggiungi/file">${t('Aggiungi da file digitali')}</a></p>` : ''}<div class="chips">${[['libro', 'libri', t('Libro')], ['disco', 'disco', t('Disco')], ['dvd', 'film', t('Film')], ['fumetto', 'fumetto', t('Fumetto')], ['videogioco', 'pad', t('Videogioco')], ['gioco', 'dado', t('Gioco da tavolo')]].map(([k, i, l]) => h`<a class="b ${k === kind ? 'p' : ''}" href="${to(k)}" ${k === kind ? h`aria-current="true"` : ''}>${icon(i)}${l}</a>`)}${Object.values(TYPES).filter(x => !x.di_serie || ['audiolibro', 'altro'].includes(x.codice)).map(x => h`<a class="b" href="#/nuovo?${new URLSearchParams({ tipo: x.codice, ...(wish ? { desiderio: 1 } : {}) })}">${icon(x.icona)}${kindName(x.codice)}</a>`)}</div>
    <form class="barra"><label class="cerca">${icon('cerca')}<span class="sr">${X[2]}</span><input name="q" data-primo autocomplete="off" placeholder="${X[2]}"></label>${coded ? scanButton('cerca') : ''}<button class="b p">${t('Cerca')}</button></form>${hint ? h`<p>${t('Con un token gratuito, i dischi si cercano prima su Discogs.')} <a href="#/impostazioni">${t('Aggiungi il token')}</a></p>` : film ? h`<p>${t('Con una chiave gratuita di TMDB la ricerca trova più film e serie, con trama e locandina.')} <a href="#/impostazioni">${t('Aggiungi la chiave')}</a></p>` : noVine ? h`<p>${t('Con una chiave gratuita di Comic Vine la ricerca include i singoli albi, con autori e personaggi.')} <a href="#/impostazioni">${t('Aggiungi la chiave')}</a></p>` : ''}<div id="ris" aria-live="polite"></div>`);
  const f = $('form', el), box = $('#ris', el);
  let run = 0, asking = null;
  // one code in the pictures is looked for here; several go to the page that adds many
  if (coded) dropPhotos(el, all => { if (!all.length) toast(t('Nessun codice trovato in questa foto. Prova più da vicino, con le barre a fuoco.'), true); else if (all.length === 1 || wish) { f.q.value = all[0]; lookup(all[0]); } else { waiting.push(...all); go('/aggiungi/raffica'); } });
  const lookup = async (code, rif) => {
    // a barcode reader, or an impatient finger, presses Enter twice
    const what = rif || code;
    if (asking === what) return;
    asking = what;
    try { await ask_(code, rif); } finally { if (asking === what) asking = null; }
  };
  const ask_ = async (code, rif) => {
    const me = ++run;
    put(box, h`<p class="attesa">${t('Interrogazione dei cataloghi…')}</p>`);
    try {
      const [r, shelves] = await Promise.all([get('/lookup', rif ? { rif } : { isbn: code, tipo: kind }), get('/shelves')]);
      if (me !== run) return;
      const b = { ...r.libro, ...(kind === 'fumetto' ? { tipo_media: kind } : {}) }, seen = { ...b, autori: b.autori || [] };
      put(box, h`<div class="trovato">${cover(seen)}<div><h2>${b.titolo || t('Titolo da scrivere')}</h2>${b.titolo ? '' : h`<p>${t('Trovati altri dati, ma non il titolo.')}</p>`}${b.sottotitolo ? h`<p>${b.sottotitolo}</p>` : ''}<p>${by(seen)}</p><p>${[b.editori?.[0], b.anno_pubblicazione, b.formato, b.numero_pagine ? t('{n} pagine', { n: b.numero_pagine }) : '', b.durata_minuti ? length(b.durata_minuti) : '', b.piattaforma, b.giocatori && t('Giocatori: {n}', { n: b.giocatori })].filter(Boolean).join(' · ')}</p>${b.interpreti && kind === 'dvd' ? h`<p>${b.interpreti}</p>` : ''}${b.tracce ? h`<p>${t('Tracce: {n}', { n: b.tracce.split('\n').length })}</p>` : ''}<p>${t('Fonti')}: ${r.fonti.map(f => f === 'Fonte personale' ? t('Fonte personale') : f).join(', ')}</p>
        ${r.posseduto ? h`<p class="avviso">${r.posseduto.is_desiderata ? t('È già nei tuoi desideri.') : t('Ce l’hai già.')} <a href="#/libro/${r.posseduto.id}">${r.posseduto.titolo}</a></p>` : ''}
        ${r.posseduto || !b.titolo || wish ? '' : h`<details id="subito"><summary>${t('Aggiungi subito qualche dettaglio')}</summary><div class="griglia">${field('posizione_id', t('Posizione'), last.posizione_id, { options: [['', t('Nessuna')], ...shelves.items.map(s => [s.id, shelf(s)])] })}${field('stato_lettura', t('Stato'), 'da_leggere', { options: Object.entries(statesOf(kind)).map(([k, l]) => [k, t(l)]) })}${field('from_where', t('Provenienza'), '', { ph: t('Libreria, regalo, mercatino') })}${field('data_acquisizione', t('Acquistato il'), '', { type: 'date' })}${field('private_comment', t('Note'), '', { cls: 'due', area: 1 })}</div>${photoField(t('Foto di questa copia'))}</details>`}
        <br><div class="azioni">${r.posseduto ? '' : !b.titolo ? h`<button class="b p" id="rivedi">${t('Scrivi il titolo')}</button>` : h`<button class="b p" id="ok">${wish ? t('Aggiungi ai desideri') : t('Aggiungi alla biblioteca')}</button><button class="b" id="rivedi">${t('Controlla prima')}</button>`}</div></div></div>`);
      const book = { ...b, is_desiderata: wish ? 1 : 0 };
      // a second Enter meant for the search lands here: what has just appeared nobody has read yet
      const drawn = performance.now(), early = e => !e.detail && performance.now() - drawn < 500;
      $('#ok', box)?.addEventListener('click', async e => {
        if (early(e)) return;
        e.currentTarget.disabled = true;
        const box_ = $('#subito', box), more = box_ ? Object.fromEntries($$('[name]:not([type=file])', box_).filter(i => i.value).map(i => [i.name, i.value])) : {}, pics = box_ ? [...$('[name=foto]', box_)?.files ?? []] : [];
        last.posizione_id = more.posizione_id || '';
        try { const s = await api('POST', '/books', { ...book, ...more }); await sendPhotos(s.id, pics); toast(t('Aggiunto: {t}', { t: s.titolo }) + (s.avviso ? '. ' + t(s.avviso) : ''), false, [t('Apri'), () => go(`/libro/${s.id}`)]); put(box, ''); f.q.value = ''; f.q.focus(); } catch (x) { fail(x); }
      });
      $('#rivedi', box)?.addEventListener('click', e => { if (early(e)) return; draft = book; go('/nuovo'); });
      ($('#ok', box) || $('#rivedi', box))?.focus();
    } catch (e) {
      if (me !== run) return;
      const d = e.data || {};
      put(box, h`<div class="avviso"><p>${e.message}</p><br><button class="b" id="mano">${t('Inserisci a mano')}</button> ${code && e.status === 404 ? worldcat(code) : ''}</div>`);
      $('#mano', box).onclick = () => { const n = String(code || '').replace(/[\s-]/g, ''); draft = { isbn10: d.isbn10, isbn13: d.isbn13, ...(kind === 'libro' ? {} : { tipo_media: kind }), ...(!d.isbn10 && !d.isbn13 && /^\d{12,13}$/.test(n) ? { ean: n } : {}), is_desiderata: wish ? 1 : 0 }; go('/nuovo'); };
    }
  };
  f.onsubmit = async e => {
    e.preventDefault();
    const s = f.q.value.trim();
    if (!s) { put(box, h`<p class="avviso male">${t('Scrivi un codice o qualche parola da cercare.')}</p>`); f.q.focus(); return; }
    if (coded && /^(isbn[\s:-]*)?[\d\s.\-–]{8,}x?$/i.test(s)) return lookup(s);
    // "SHVL 804": letters and digits, one number, no more than a spine holds
    if (kind === 'disco' && s.length < 20 && /^[a-z]{1,6}[\s-]?\d[\d\s-]*$/i.test(s)) return lookup(s);
    const me = ++run;
    put(box, h`<p class="attesa">${t('Interrogazione dei cataloghi…')}</p>`);
    try {
      const r = await get('/lookup/search', { q: s, tipo: kind });
      if (me !== run) return;
      const last = bookish ? ['ISBN', x => x.isbn] : kind === 'disco' ? [t('Formato'), x => [x.formato, x.paese, x.numero_catalogo].filter(Boolean).join(' · ')] : null;
      put(box, h`${r.avviso ? h`<p class="avviso male">${t(r.avviso)}</p>` : ''}${r.items.length ? h`<div class="tabw"><table class="tab"><thead><tr><th>${t('Titolo')}</th>${kind === 'fumetto' && !bookish ? '' : h`<th>${t(MAKER[kind] ?? 'Autore')}</th>`}${!bookish && kind !== 'disco' ? '' : h`<th>${t(HOUSE[kind] || 'Editore')}</th>`}<th>${t('Anno')}</th>${last ? h`<th>${last[0]}</th>` : ''}</tr></thead><tbody>${r.items.map((x, i) => h`<tr><td><button class="link" data-i="${i}">${x.titolo}</button>${x.posseduto ? h` <span class="chip">${t('Ce l’hai già')}</span>` : ''}</td>${kind === 'fumetto' && !bookish ? '' : h`<td>${x.autore}</td>`}${!bookish && kind !== 'disco' ? '' : h`<td>${x.editore}</td>`}<td>${x.anno}</td>${last ? h`<td>${last[1](x)}</td>` : ''}</tr>`)}</tbody></table></div>` : h`<div class="vuoto"><h2>${t('Nessun risultato')}</h2><p>${t('Prova con altre parole, oppure inserisci i dati a mano.')}</p><p>${worldcat(s)}</p></div>`}`);
      $$('[data-i]', box).forEach(b => b.onclick = () => { const x = r.items[b.dataset.i]; if (x.rif) return lookup('', x.rif); f.q.value = x.isbn; lookup(x.isbn); });
    } catch (x) { if (me === run) put(box, h`<p class="avviso male">${x.message}</p>`); }
  };
  const code = q.get('codice');
  if (code && /^(?:\d{9}[\dX]|\d{12,13})$/.test(code)) f.q.value = code;
}

// ---- form ------------------------------------------------------------------
let form = null, changed = false;
export const dirty = () => changed && !!form?.isConnected;
/** Another page with something in it that is not saved yet. */
export const unsaved = el => { form = el; changed = true; };
export const saved = () => { changed = false; };
export const leave = async () => { const ok = await sure(t('Uscire senza salvare?'), t('Le modifiche a questo libro andranno perse.'), t('Esci')); if (ok) changed = false; return ok; };
export const create = (el, _m, q) => { const d = draft; draft = null; return editor(el, { titolo: '', autori: [], editori: [], tipo_media: TYPES[q.get('tipo')] ? q.get('tipo') : 'libro', copie_totali: 1, is_desiderata: q.get('desiderio') === '1' ? 1 : 0, ...d }); };
export const edit = async (el, m) => editor(el, await get(`/books/${m[1]}`));

async function editor(el, b) {
  const isNew = !b.id;
  const [genres, shelves, opt, { items: own }] = await Promise.all([get('/genres'), get('/shelves'), get('/options'), get('/fields')]), genre = genreSearch(genres.items);
  const pers = a => h`<div class="persona"><span class="sugg"><input data-nome value="${a.nome}" data-id="${a.id}" data-old="${a.nome}" aria-label="${t('Nome')}" placeholder="${t('Nome e cognome')}"></span><select data-ruolo aria-label="${t('Ruolo')}">${Object.entries(ROLES).map(([k, l]) => h`<option value="${k}" ${k === a.ruolo ? h`selected` : ''}>${t(l)}</option>`)}</select><button type="button" class="b ico" data-via aria-label="${t('Rimuovi')}">${icon('x')}</button></div>`;
  put(el, h`<div class="testa"><h1>${t('Modifica')}</h1></div><form novalidate>
    <fieldset><legend>${t('Titolo e autori')}</legend><div class="griglia">${field('titolo', t('Titolo'), b.titolo, { cls: 'due', attrs: 'required' + (isNew ? ' data-primo' : '') })}${field('sottotitolo', t('Sottotitolo'), b.sottotitolo, { cls: 'due' })}
      <div class="f due" id="persone"><span>${t('Autori e collaboratori')}</span>${(b.autori?.length ? b.autori : [{ nome: '', ruolo: 'principale' }]).map(pers)}<button type="button" class="b q" id="altra">${icon('piu')}${t('Aggiungi una persona')}</button></div>
      ${field('tipo_media', t('Tipo'), b.tipo_media, { options: kindOptions() })}${field('ean', t('Codice a barre (EAN)'), b.ean, { scan: 1 })}${field('isbn13', 'ISBN-13', b.isbn13, { cls: 'carta' })}${field('isbn10', 'ISBN-10', b.isbn10, { cls: 'carta' })}</div>
      <label class="check"><input type="checkbox" id="tutti-campi"> ${t('Mostra anche i campi degli altri tipi')}</label></fieldset>
    <fieldset><details id="immagine-copertina" ${b.copertina_url ? h`open` : ''}><summary>${t('Copertina')}</summary>
      ${b.copertina_url || b.copertina ? h`<div style="width:130px">${cover(b)}</div>` : ''}
      ${b.copertina_url ? checkbox('usa_cop', t('Salva questa copertina'), true) : ''}
      <div class="griglia">${coverInputs()}</div>
    </details></fieldset>
    ${classFields(b, genre)}
    <fieldset><legend>${t('Edizione')}</legend><div class="griglia">${field('editore', t('Editore'), (b.editori || []).map(e => e.nome ?? e).join('; '), { sugg: 1, help: t('Più editori: separali con un punto e virgola') })}${field('anno_pubblicazione', t('Anno'), b.anno_pubblicazione, { type: 'number' })}${field('luogo_pubblicazione', t('Luogo di pubblicazione'), b.luogo_pubblicazione, { attrs: 'maxlength="255"' })}${field('edizione', t('Edizione'), b.edizione)}${field('lingua', t('Lingua'), b.lingua, { sugg: 1 })}${field('original_languages', t('Lingua originale'), b.original_languages, { sugg: 1 })}${field('numero_pagine', t('Pagine'), b.numero_pagine, { type: 'number', attrs: 'min="0"', cls: 'carta' })}${field('formato', t('Formato'), b.formato, { sugg: 1 })}${field('issn', 'ISSN', b.issn, { cls: 'carta' })}${field('dimensioni', t('Dimensioni'), b.dimensioni)}</div></fieldset>
    <fieldset id="film"><legend>${t('Film e audio')}</legend><div class="griglia">${field('numero_catalogo', t('Numero di catalogo'), b.numero_catalogo, { ph: 'SHVL 804' })}${field('paese', t('Paese'), b.paese)}${field('durata_minuti', t('Durata (minuti)'), b.durata_minuti, { type: 'number', attrs: 'min="1" max="65535"' })}${field('interpreti', t('Interpreti'), b.interpreti)}${field('piattaforma', t('Piattaforma'), b.piattaforma, { ph: 'Nintendo Switch' })}${field('giocatori', t('Giocatori'), b.giocatori, { ph: '2-4' })}${field('arco', t('Arco narrativo'), b.arco)}${field('personaggi', t('Personaggi'), b.personaggi, { cls: 'due', help: t('Separati da virgole') })}${field('sottotitoli', t('Sottotitoli'), b.sottotitoli)}${field('classificazione_eta', t('Età consigliata'), b.classificazione_eta)}${field('codice_regione', t('Codice regione'), b.codice_regione)}${field('tracce', t('Tracce'), b.tracce, { cls: 'due', area: 1, help: t('Una per riga, per esempio: A1. So What (9:25)') })}</div></fieldset>
    ${specifics(b)}
    ${numberFields(b)}
    <fieldset><legend>${t('Contenuto')}</legend><div class="griglia">${field('tag', t('I miei tag'), (b.tag || []).map(x => x.nome).join('; '), { sugg: 1, cls: 'due', help: t('Separati da un punto e virgola') })}${field('descrizione', t('Descrizione'), b.descrizione, { cls: 'due', area: 1 })}</div></fieldset>
    ${ownInputs(own, b)}
    <fieldset><legend>${t('La mia copia')}</legend>${checkbox('is_desiderata', t('Non ce l’ho ancora: è un desiderio'), b.is_desiderata)}<div class="griglia"><div>${field('posizione_id', t('Posizione'), b.posizione_id, { options: [['', t('Nessuna')], ...shelves.items.map(s => [s.id, shelf(s)])] })}<button type="button" class="b q" id="npos">${icon('piu')}${t('Nuova posizione')}</button><button type="button" class="b q" id="cons" hidden></button></div>${field('copie_totali', t('Copie'), b.is_desiderata ? 1 : b.copie_totali, { type: 'number', attrs: 'min="1" max="2000"' })}${field('prezzo', t('Prezzo'), b.prezzo, { attrs: 'inputmode="decimal"' })}${field('value', t('Valore'), b.value, { attrs: 'inputmode="decimal"' })}${field('data_acquisizione', t('Acquistato il'), b.data_acquisizione, { type: 'date' })}${field('from_where', t('Provenienza'), b.from_where, { ph: t('Libreria, regalo, mercatino') })}${field('tipo_acquisizione', t('Come è arrivato'), b.tipo_acquisizione, { sugg: 1 })}${field('posizione_progressiva', t('Posto sulla mensola'), b.posizione_progressiva, { type: 'number', attrs: 'min="1"' })}${field('condition_lt', t('Condizioni'), b.condition_lt, { sugg: 1 })}${field('proprietario', t('Di chi è'), b.proprietario, { ph: t('Se in casa siete in più') })}${field('dedica', t('Dedica'), b.dedica, { ph: t('Che cosa c’è scritto, e di chi') })}</div>${checkbox('da_ricontrollare', t('Da ricontrollare'), b.da_ricontrollare)}${checkbox('firmata', t('Copia firmata'), b.firmata)}${checkbox('non_prestare', t('Da non prestare'), b.non_prestare)}${checkbox('non_pubblicare', t('Fuori dalla pagina pubblica'), b.non_pubblicare)}${photoField(t('Foto di questa copia'))}</fieldset>
    <fieldset><legend>${t('Per me')}</legend>
      ${checkbox('preferito', t('Preferito'), b.preferito)}
      ${inside.house.length ? checkbox('desidera', t('Aggiungi ai miei desideri'), !b.is_desiderata || isNew || b.desidera) : ''}
      <div class="griglia">${field('stato_lettura', t('Stato'), b.stato_lettura || 'da_leggere', { options: Object.entries(statesOf(b.tipo_media)).map(([k, l]) => [k, t(l)]) })}${field('date_started', t('Iniziato il'), b.date_started, { type: 'date' })}${field('date_read', t('Finito il'), b.date_read, { type: 'date' })}${field('pagina_corrente', t('Dove sono arrivato'), b.pagina_corrente, { type: 'number', attrs: 'min="0"' })}${unitField(b)}${field('rating', t('Voto'), b.rating, { options: [['', t('Nessuno')], ...[...HALVES].reverse().map(n => [n, starry(n)])] })}${field('review', t('Recensione'), b.review, { cls: 'due', area: 1 })}${field('private_comment', t('Note'), b.private_comment, { cls: 'due', area: 1 })}${isNew ? h`${field('appunto', t('Prima nota o citazione'), '', { cls: 'due', area: 1, help: t('Con la data di oggi. Le altre le aggiungi dalla scheda.') })}` : ''}</div></fieldset>
    ${detailFields(b)}
    <div class="azioni"><button class="b p">${isNew ? t('Aggiungi alla biblioteca') : t('Salva')}</button><a class="b" href="${isNew ? '#/aggiungi' : `#/libro/${b.id}`}">${t('Annulla')}</a></div></form>`);
  form = $('form', el); changed = false;
  wireCover(form);
  const F = form.elements;
  const markChanged = e => { if (e.target.id !== 'tutti-campi') changed = true; };
  form.addEventListener('input', markChanged);
  form.addEventListener('change', markChanged);
  const wire = r => { const i = $('[data-nome]', r); suggest(i, names('authors'), x => { i.dataset.id = x.id; i.dataset.old = i.value; }); $('[data-via]', r).onclick = () => { r.remove(); changed = true; }; };
  $$('.persona', form).forEach(wire);
  $('#altra', form).onclick = e => { const r = put(document.createElement('div'), pers({ nome: '', ruolo: 'principale' })).firstElementChild; e.currentTarget.before(r); wire(r); film(); $('input', r).focus(); };
  const last = kind => async q => { const p = q.split(';'); const x = p.pop().trim(); return (await names(kind)(x)).map(i => ({ ...i, value: [...p.map(s => s.trim()), i.value].join('; ') })); };
  suggest(F.editore, last('publishers')); suggest(F.tag, last('tags')); suggest(F.collana, names('series'));
  const fixed = l => async q => l.filter(x => x.toLowerCase().includes(q.toLowerCase())).map(x => ({ label: x }));
  suggest(F.lingua, fixed(opt.lingue)); suggest(F.original_languages, fixed(opt.lingue));
  suggest(F.formato, fixed(['Brossura', 'Rilegato', 'Tascabile', 'eBook', 'Audiolibro', 'CD', 'LP', '45 giri', 'Musicassetta', 'DVD', 'Blu-ray', 'VHS'].map(x => t(x))));
  suggest(F.tipo_acquisizione, fixed([t('Acquisto'), t('Regalo'), t('Scambio'), t('Eredità'), t('Abbonamento')]));
  wireClass(form, genres.items, genre);
  const film = () => {
    const k = F.tipo_media.value, name = (n, l) => { $('label', F[n].closest('.f')).textContent = l; };
    if (isNew) $('h1', el).textContent = { libro: t('Nuovo libro'), disco: t('Nuovo disco'), dvd: t('Nuovo film'), fumetto: t('Nuovo fumetto'), videogioco: t('Nuovo videogioco'), gioco: t('Nuovo gioco da tavolo') }[k] || t('Nuovo: {t}', { t: kindName(k) });
    // Keep imported data and values typed before a change of kind editable.
    const all = $('#tutti-campi', form).checked;
    $$('.carta, #film .f', form).forEach(x => {
      const i = $('[name]', x), key = i.name.startsWith('isbn') ? 'isbn' : i.name;
      const visible = key === 'issn' ? shows(k, 'isbn') || shows(k, 'numero_pagine') : shows(k, key);
      x.hidden = !all && !visible && !i.value;
    });
    $('#film', form).hidden = !$('#film .f:not([hidden])', form);
    $('#film legend', form).textContent = ['dvd', 'disco', 'audiolibro'].includes(k) ? t('Film e audio') : t('Dettagli');
    ownBox(form, own, k);
    Object.entries(statesOf(k)).forEach(([v, l]) => { $(`option[value=${v}]`, F.stato_lettura).textContent = t(l); });
    showSpecifics(form, k, all);
    showNumbers(form, k, all);
    name('editore', t(HOUSE[k] || 'Editore')); name('interpreti', k === 'disco' ? t('Musicisti e crediti') : k === 'audiolibro' ? t('Voce narrante') : t('Interpreti'));
    $$('[data-ruolo] option[value=principale]', form).forEach(o => { o.textContent = t(MAKER[k] ?? 'Autore'); });
  };
  // the shelf set aside for this genre, or where the others like it are
  const advise = async () => {
    const b = $('#cons', form); b.hidden = true;
    let g = null; try { g = genre.id(F.genere.value); } catch { /* not a genre yet: saving says so */ }
    if (!g || F.posizione_id.value) return;
    const s = (await get('/shelves/suggest', { genere: g }).catch(() => ({}))).posizione;
    if (!s || F.posizione_id.value) return;
    b.hidden = false; b.textContent = t('Metti in {t}', { t: shelf(s) });
    b.onclick = () => { F.posizione_id.value = s.id; b.hidden = true; changed = true; };
  };
  genre.wire(F.genere); F.genere.addEventListener('change', advise); F.posizione_id.addEventListener('change', advise); advise();
  $('#tutti-campi', form).addEventListener('change', film);
  F.tipo_media.addEventListener('change', film); film(); suggestCondition(F.condition_lt);
  const wish = () => {
    F.copie_totali.disabled = F.is_desiderata.checked;
    if (F.desidera) F.desidera.closest('label').hidden = !F.is_desiderata.checked;
  };
  F.is_desiderata.addEventListener('change', wish); wish();
  $('#npos', form).onclick = async () => { const s = await shelfDialog(); if (s) { F.posizione_id.append(new Option(shelf(s), s.id, true, true)); changed = true; } };
  // Enter after a name or a publisher ends the name, not the book
  form.addEventListener('keydown', e => { if (e.key === 'Enter' && e.target.matches('.sugg input')) e.preventDefault(); });
  form.onsubmit = async e => {
    e.preventDefault();
    const v = values(form), btn = $('button.p', form);
    const pics = [...F.foto?.files ?? []], first = (v.appunto || '').trim();
    if (!v.is_desiderata) delete v.desidera;
    // The API derives the matching ISBN. Don't submit the old edition's other code.
    if (b.isbn13 && b.isbn10 && v.isbn13 && v.isbn10) {
      if (v.isbn13 !== b.isbn13 && v.isbn10 === b.isbn10) delete v.isbn10;
      else if (v.isbn10 !== b.isbn10 && v.isbn13 === b.isbn13) delete v.isbn13;
    }
    v.identificatori = takeNumbers(v, b); v.extra = takeDetails(v, b);
    v.campi = ownValues(v, own); v.tag = v.tag.split(';').map(s => s.trim()).filter(Boolean);
    // another shelf gives its own place, unless one was written here too
    if (v.posizione_id !== String(b.posizione_id ?? '') && v.posizione_progressiva === String(b.posizione_progressiva ?? '')) delete v.posizione_progressiva;
    delete v.editore; delete v.usa_cop; delete v.foto; delete v.appunto;
    v.autori = $$('.persona', form).map(r => { const i = $('[data-nome]', r), ruolo = $('[data-ruolo]', r).value; return i.dataset.id && i.value === i.dataset.old ? { id: +i.dataset.id, ruolo } : { nome: i.value, ruolo }; }).filter(a => a.id || a.nome.trim());
    v.editori = F.editore.value.split(';').map(s => s.trim()).filter(Boolean);
    const image = F.file.files[0], url = F.url.value.trim() || (F.usa_cop?.checked && b.copertina_url);
    delete v.file; delete v.url;
    if (!image && url) v.copertina_url = url;
    btn.disabled = true;
    try {
      v.genere_id = genre.id(v.genere); delete v.genere;
      const s = await api(isNew ? 'POST' : 'PUT', isNew ? '/books' : `/books/${b.id}`, v);
      changed = false; toast(s.avviso ? t(s.avviso) : t('Salvato.'));
      // the item is safe: what comes after is said, never asked for again
      if (image) await upload(`/books/${s.id}/cover`, image).catch(fail);
      if (first) await api('POST', `/books/${s.id}/notes`, { testo: first }).catch(fail);
      await sendPhotos(s.id, pics);
      const path = `/libro/${s.id}`;
      go(path);
      // A slow catalogue must never keep a saved form open or redirect a reader.
      afterSave(s.id).then(filled => {
        if (filled && location.hash === '#' + path && !$('dialog[open]')) return render();
      }).catch(fail);
      propose(s.id, isNew ? 'da_leggere' : b.stato_lettura);
    } catch (x) {
      btn.disabled = false; showError(form, x);
      if (x.data?.id) toast(x.data.titolo, true, [t('Apri'), () => go(`/libro/${x.data.id}`)]);
    }
  };
}
/** A place told by its name, what it is and what it stands in: for a house, a box, or a shelf that is moved. */
async function placeDialog(s, up) {
  const [{ items: all }, genres] = await Promise.all([get('/shelves'), get('/genres')]), genre = genreSearch(genres.items);
  const below = new Set(s ? [s.id] : []); all.forEach(x => { if (below.has(x.parent_id)) below.add(x.id); });
  return ask({
    title: s ? t('Modifica posizione') : t('Nuova posizione'),
    body: h`${field('nome', t('Nome'), s?.nome, { attrs: 'required' })}${field('tipo', t('Tipo'), s?.tipo ?? (up ? { casa: 'stanza', stanza: 'scaffale', scaffale: 'mensola' }[up.tipo] ?? 'scatola' : 'stanza'), { options: Object.entries(PLACES()) })}${field('parent_id', t('Dentro'), s ? s.parent_id : up?.id, { options: [['', t('Da nessuna parte: sta da sé')], ...all.filter(x => !below.has(x.id)).map(x => [x.id, shelf(x)])], help: s ? t('Se cambi, si sposta con tutto quello che contiene.') : '' })}${field('genere', t('Riservato al genere'), genre.label(s?.genere_id), { sugg: 1, cls: 'su', ph: t('Scrivi per cercare'), help: t('Viene suggerito quando si aggiunge un libro di quel genere.') })}`,
    ready: d => genre.wire(d.querySelector('[name=genere]')),
    submit: async ({ genere, ...v }) => api(s ? 'PUT' : 'POST', s ? `/shelves/${s.id}` : '/shelves', { ...v, parent_id: v.parent_id ? +v.parent_id : null, genere_id: genre.id(genere) }),
  });
}
/** What a place can be. */
export const PLACES = () => ({ casa: t('Casa'), stanza: t('Stanza'), scaffale: t('Scaffale'), mensola: t('Mensola'), scatola: t('Scatola') });
/** Room, bookcase and shelf are asked together, as long as that is all there is; `up` is the place the new one stands in. */
export async function shelfDialog(s, up) {
  // three names tell it whole only when each of them is one place
  if (up || (s && (!['scaffale', 'mensola'].includes(s.tipo) || !s.scaffale || [s.stanza, s.scaffale, s.mensola].filter(Boolean).join(' · ') !== shelf(s) || shelf(s).includes(' › ')))) return placeDialog(s, up);
  const [{ items: all }, genres] = await Promise.all([get('/shelves'), get('/genres')]), uniq = k => async q => [...new Set(all.map(x => x[k]).filter(Boolean))].filter(x => x.toLowerCase().includes(q.toLowerCase())).map(x => ({ label: x }));
  const genre = genreSearch(genres.items);
  let other = false;
  const r = await ask({
    title: s ? t('Modifica posizione') : t('Nuova posizione'),
    body: h`${field('stanza', t('Stanza'), s?.stanza, { sugg: 1, ph: t('Soggiorno') })}${field('scaffale', t('Scaffale'), s?.scaffale, { sugg: 1, attrs: 'required', ph: t('Libreria grande') })}${field('mensola', t('Mensola'), s?.mensola, { ph: t('Terza dall’alto') })}${field('genere', t('Riservato al genere'), genre.label(s?.genere_id), { sugg: 1, cls: 'su', ph: t('Scrivi per cercare'), help: t('Viene suggerito quando si aggiunge un libro di quel genere.') })}<p><button type="button" class="link" data-altro>${s ? t('Mettila dentro un altro posto') : t('Una casa, una scatola o un posto dentro un altro')}</button></p>`,
    ready: d => { d.querySelector('[data-altro]').onclick = () => { other = true; d.close(); }; suggest(d.querySelector('[name=stanza]'), uniq('stanza')); suggest(d.querySelector('[name=scaffale]'), uniq('scaffale')); genre.wire(d.querySelector('[name=genere]')); },
    submit: async ({ genere, ...v }) => api(s ? 'PUT' : 'POST', s ? `/shelves/${s.id}` : '/shelves', { ...v, genere_id: genre.id(genere) }),
  });
  return other ? placeDialog(s) : r;
}
export { openLink, locale, remoteCover };
