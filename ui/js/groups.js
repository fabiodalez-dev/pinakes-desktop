// Collections made by hand and series: to look at in the one area, to put in order in the other.
import { $, $$, api, ask, by, checkbox, count, cover, fail, field, get, h, icon, mini, names, put, rating, state, suggest, sure, t, toast } from './lib.js';
import { go, render } from './app.js';
import { arrows, sortable } from './rest.js';

export const SERIES = { collana: 'Collana', serie: 'Serie', universo: 'Universo', ciclo: 'Ciclo', stagione: 'Stagione', spin_off: 'Spin-off', arco: 'Arco narrativo', opera: 'Opera in più volumi', altro: 'Altro' };
const front = () => location.hash.startsWith('#/catalogo/'), at = () => front() ? '#/catalogo' : '#';
/** Up to four covers, one behind the other: the face of a group. */
const faces = l => h`<span class="mazzo" aria-hidden="true">${l.length ? l.map(b => cover({ ...b, autori: [] })) : h`<i></i>`}</span>`;
const card = (x, to, more) => h`<li class="gruppo"><a href="${to}">${faces(x.facce)}<b>${x.nome}</b><span>${more}</span></a></li>`;
const inside = x => [x.tipo && x.tipo !== 'collana' ? t(SERIES[x.tipo]) : '', x.libri === 1 ? t('1 elemento') : t('{n} elementi', { n: count(x.libri) })].filter(Boolean).join(', ');

export async function groups(el) {
  const [{ items }, { items: series }] = await Promise.all([get('/collections'), get('/series/tree')]), look = front();
  put(el, h`<div class="${look ? 'corpo' : ''}"><div class="testa"><div><h1>${t('Raccolte')}</h1><p>${t('Quelle che fai tu, nell’ordine che vuoi, e le collane con quello che contengono.')}</p></div>${look ? '' : h`<div class="azioni">${items.length > 1 ? h`<button type="button" class="b" id="riordina">${t('Riordina')}</button>` : ''}<button type="button" class="b p" id="n">${icon('piu')}${t('Nuova raccolta')}</button></div>`}</div>
    ${items.length ? h`<ul class="gruppi">${items.map(x => card(x, `${at()}/raccolta/${x.id}`, inside(x)))}</ul>` : h`<div class="vuoto"><h2>${t('Nessuna raccolta')}</h2><p>${t('I libri per l’estate, i film da rivedere, i regali ricevuti: scegli tu che cosa sta insieme.')}</p></div>`}
    <section class="sez"><div class="testa"><h2>${t('Collane e serie')}</h2>${look ? '' : h`<button type="button" class="b" id="ns">${icon('piu')}${t('Nuova collana')}</button>`}</div>
    ${series.length ? h`<ul class="gruppi">${series.map(x => card(x, `${at()}/serie/${x.id}`, inside(x)))}</ul>` : h`<p>${t('Nessuna collana: nascono da sole quando la scrivi nella scheda di un libro.')}</p>`}</section></div>`);
  $('#n', el)?.addEventListener('click', async () => { const r = await groupDialog(); if (r) go(`/raccolta/${r.id}`); });
  $('#ns', el)?.addEventListener('click', async () => { const r = await seriesDialog(); if (r) go(`/serie/${r.id}`); });
  $('#riordina', el)?.addEventListener('click', () => ask({ title: t('Riordina'), body: h`<table class="tab"><tbody>${items.map(x => h`<tr data-id="${x.id}"><td>${x.nome}</td><td><div class="azioni" style="justify-content:flex-end">${arrows(x.nome)}</div></td></tr>`)}</tbody></table>`, ready: d => { $$('[data-su],[data-giu]', d).forEach(b => { b.type = 'button'; }); sortable($('tbody', d), () => {}); }, submit: (_v, f) => api('PUT', '/collections/order', { ids: $$('tr', f).map(r => +r.dataset.id) }) }).then(o => { if (o) render(); }));
}
/** The series: what each one is, how many of its volumes are at home and how many are missing. */
export async function seriesList(el, _m, q) {
  const { items } = await get('/series/tree'), look = front(), kinds = [...new Set(items.map(x => x.tipo))], p = { q: q.get('q') || '', tipo: q.get('tipo') || '', sort: q.get('sort') || '' };
  const have = x => [inside(x), x.volumi ? t('su {n} volumi', { n: count(x.volumi) }) : ''].filter(Boolean).join(', '), gap = x => x.mancano_n ? h`<br>${x.mancano_n === 1 ? t('ne manca 1') : t('ne mancano {n}', { n: count(x.mancano_n) })}` : '';
  put(el, h`<div class="${look ? 'corpo' : ''}"><div class="testa"><div><h1>${t('Collane')}</h1><p>${t('Serie, cicli, universi e opere in più volumi, con i numeri che ti mancano.')}</p></div>${look ? '' : h`<div class="azioni">${items.length ? h`<a class="b" href="#/archivio/collane">${icon('unisci')}${t('Elenco e unione')}</a>` : ''}<button type="button" class="b p" id="ns">${icon('piu')}${t('Nuova collana')}</button></div>`}</div>
    ${items.length ? h`<form class="barra" role="search"><label class="cerca">${icon('cerca')}<span class="sr">${t('Cerca')}</span><input type="search" name="q" value="${p.q}" placeholder="${t('Nome della collana')}"></label>
      ${kinds.length > 1 ? h`<label><span class="sr">${t('Tipo')}</span><select name="tipo"><option value="">${t('Tutte')}</option>${kinds.map(k => h`<option value="${k}" ${k === p.tipo ? h`selected` : ''}>${t(SERIES[k])}</option>`)}</select></label>` : ''}
      <label><span class="sr">${t('Ordina per')}</span><select name="sort">${[['', t('Nome')], ['libri', t('Quanti volumi ho')], ['mancano', t('Quanti ne mancano')]].map(([k, l]) => h`<option value="${k}" ${k === p.sort ? h`selected` : ''}>${l}</option>`)}</select></label></form><p role="status"></p><div id="esito"></div>`
    : h`<div class="vuoto"><h2>${t('Nessuna collana')}</h2><p>${t('Nascono da sole quando la scrivi nella scheda di un libro, oppure falla tu.')}</p></div>`}</div>`);
  $('#ns', el)?.addEventListener('click', async () => { const r = await seriesDialog(); if (r) go(`/serie/${r.id}`); });
  const bar = $('.barra', el); if (!bar) return;
  const plain = s => s.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase();
  const draw = () => {
    const f = plain(bar.q.value.trim()), l = items.filter(x => plain(x.nome).includes(f) && (!bar.tipo?.value || x.tipo === bar.tipo.value)), by_ = { libri: 'libri', mancano: 'mancano_n' }[bar.sort.value];
    if (by_) l.sort((a, b) => b[by_] - a[by_]);
    $('[role=status]', el).textContent = t('Risultati: {n}', { n: count(l.length) });
    put($('#esito', el), l.length ? h`<ul class="gruppi">${l.map(x => card(x, `${at()}/serie/${x.id}`, h`${have(x)}${gap(x)}`))}</ul>` : h`<div class="vuoto"><h2>${t('Nessuna collana corrisponde')}</h2><p></p></div>`);
  };
  const keep = () => { draw(); const u = new URLSearchParams(Object.entries({ q: bar.q.value.trim(), tipo: bar.tipo?.value, sort: bar.sort.value }).filter(([, v]) => v)).toString(); history.replaceState(history.state, '', location.hash.split('?')[0] + (u ? '?' + u : '')); };
  bar.oninput = keep; bar.onsubmit = e => e.preventDefault();
  draw();
}
const groupDialog = x => ask({ title: x ? t('Modifica') : t('Nuova raccolta'), body: h`${field('nome', t('Nome'), x?.nome, { attrs: 'required maxlength="200"', ph: t('Da leggere quest’estate') })}${field('nota', t('Nota'), x?.nota, { area: 1 })}`, submit: async v => { const r = await api(x ? 'PUT' : 'POST', '/collections' + (x ? '/' + x.id : ''), v); toast(t('Salvato.')); return r; } });
/** Everything that is in a list, page after page. */
export async function whole(q) { let l = [], r; do { r = await get('/books', { ...q, per: 200, page: r ? r.page + 1 : 1 }); l = l.concat(r.items); } while (l.length < r.total && r.items.length); return l; }
/** Chooses items one after the other, by title. */
function pickItems(title, done) {
  const ids = new Map();
  return ask({
    title, ok: t('Aggiungi'), body: h`${field('q', t('Titolo, autore o codice'), '', { sugg: 1, cls: 'alto' })}<div class="chips" id="presi"></div>`,
    ready: d => {
      const f = $('form', d), draw = () => put($('#presi', d), [...ids].map(([i, n]) => h`<button type="button" class="chip" data-via="${i}">${n}${icon('x')}</button>`));
      suggest(f.q, async q => q ? (await get('/books', { q, per: 12 })).items.filter(x => !ids.has(x.id)).map(x => ({ label: x.titolo, note: by(x), id: x.id })) : [], x => { ids.set(x.id, x.label); f.q.value = ''; draw(); });
      $('#presi', d).onclick = e => { const b = e.target.closest('[data-via]'); if (b) { ids.delete(+b.dataset.via); draw(); } };
    },
    submit: () => { if (!ids.size) throw new Error(t('Scegli almeno un elemento.')); return done([...ids.keys()]); },
  });
}
const covers = (items, tail) => h`<ul class="scaffale">${items.map(b => h`<li class="volume"><a href="#/scheda/${b.id}">${cover(b)}<b>${b.titolo}</b><span class="a">${by(b)}</span>${state(b)} ${rating(b.rating)}</a>${tail(b)}</li>`)}</ul>`;

export async function group(el, m) {
  const id = +m[1], [x, items] = await Promise.all([get(`/collections/${id}`), whole({ raccolta: id, sort: 'raccolta' })]), look = front();
  put(el, h`<div class="${look ? 'corpo' : ''}"><nav class="dove"><a href="${at()}/raccolte">${icon('su')}${t('Raccolte')}</a></nav><div class="testa"><div><h1>${x.nome}</h1>${x.nota ? h`<p class="testo">${x.nota}</p>` : ''}<p>${items.length === 1 ? t('1 elemento') : t('{n} elementi', { n: count(items.length) })}</p></div>${look ? '' : h`<div class="azioni"><button type="button" class="b p" id="agg">${icon('piu')}${t('Aggiungi')}</button><button type="button" class="b" id="mod">${icon('matita')}${t('Modifica')}</button><button type="button" class="b d" id="via">${icon('cestino')}${t('Elimina')}</button></div>`}</div>
    ${!items.length ? h`<div class="vuoto"><h2>${t('Qui non c’è ancora niente')}</h2><p>${look ? '' : t('Aggiungi da qui, dalla scheda di un libro o selezionandone più d’uno nella collezione.')}</p></div>` : look ? covers(items, b => x.note[b.id] ? h`<p class="testo">${x.note[b.id]}</p>` : '')
    : h`<div class="tabw"><table class="tab"><thead><tr><th><span class="sr">${t('Copertina')}</span></th><th>${t('Titolo')}</th><th>${t('Nota')}</th><th><span class="sr">${t('Azioni')}</span></th></tr></thead><tbody>${items.map(b => h`<tr data-id="${b.id}"><td>${mini(b)}</td><td><a href="#/libro/${b.id}">${b.titolo}</a><br>${by(b)}</td><td>${x.note[b.id]}</td><td><div class="azioni" style="justify-content:flex-end">${arrows(b.titolo)}<button type="button" class="b ico" data-nota="${b.id}" aria-label="${t('Nota')}: ${b.titolo}">${icon('matita')}</button><button type="button" class="b ico" data-togli="${b.id}" aria-label="${t('Togli dalla raccolta')}: ${b.titolo}">${icon('x')}</button></div></td></tr>`)}</tbody></table></div>`}</div>`);
  if (look) return;
  const done = p => p.then(render, fail);
  $('#mod', el).onclick = async () => { if (await groupDialog(x)) render(); };
  $('#via', el).onclick = async () => { if (await sure(t('Eliminare «{t}»?', { t: x.nome }), t('I libri restano nella collezione.'), t('Elimina'))) try { await api('DELETE', `/collections/${id}`); toast(t('Eliminato.')); go('/raccolte'); } catch (e) { fail(e); } };
  $('#agg', el).onclick = async () => { const r = await pickItems(t('Aggiungi a «{t}»', { t: x.nome }), ids => api('POST', `/collections/${id}/books`, { ids })); if (r) { toast(t('Aggiunti: {n}', { n: r.aggiunti })); render(); } };
  if ($('tbody', el)) sortable($('tbody', el), () => api('PUT', `/collections/${id}/order`, { ids: $$('tbody tr', el).map(r => +r.dataset.id) }).catch(fail));
  $$('[data-togli]', el).forEach(b => b.onclick = () => done(api('DELETE', `/collections/${id}/books/${b.dataset.togli}`)));
  $$('[data-nota]', el).forEach(b => b.onclick = async () => { if (await ask({ title: t('Nota'), body: field('nota', t('Perché sta qui'), x.note[b.dataset.nota], { area: 1 }), submit: v => api('PUT', `/collections/${id}/books/${b.dataset.nota}`, v) })) render(); });
}

// ---- series ----------------------------------------------------------------
async function seriesDialog(x, parent) {
  const { items } = await get('/series'), kids = {}; items.forEach(s => (kids[s.parent_id ?? 0] ??= []).push(s));
  // neither itself nor what stands inside it
  const walk = (p, deep) => (kids[p] || []).filter(s => s.id !== x?.id).flatMap(s => [[s.id, '\u2003'.repeat(deep) + s.nome], ...walk(s.id, deep + 1)]);
  return ask({
    title: x ? t('Modifica') : t('Nuova collana'),
    body: h`${field('nome', t('Nome'), x?.nome, { attrs: 'required' })}<div class="griglia">${field('tipo', t('Che cos’è'), x?.tipo ?? 'collana', { options: Object.entries(SERIES).map(([k, l]) => [k, t(l)]) })}${field('volumi', t('Quanti volumi ha in tutto'), x?.volumi, { type: 'number', attrs: 'min="1" max="9999"', help: t('Se lo sai: ti dico quali mancano.') })}</div>${field('parent_id', t('Dentro'), x ? x.parent_id : parent, { options: [['', t('Sta da sola')], ...walk(0, 0)] })}${field('descrizione', t('Descrizione'), x?.descrizione, { area: 1 })}`,
    submit: async v => { const r = await api(x ? 'PUT' : 'POST', '/series' + (x ? '/' + x.id : ''), { ...v, parent_id: v.parent_id ? +v.parent_id : null, volumi: v.volumi || null }); toast(t('Salvato.')); return r; },
  });
}
const numberDialog = (id, b, n) => ask({ title: b.titolo, body: field('numero_serie', t('Numero nella collana'), n), submit: v => api('PUT', `/series/${id}/books/${b.id}`, v) });
export async function serie(el, m) {
  const id = +m[1], [x, all] = await Promise.all([get(`/series/${id}/inside`), whole({ collana: id, sort: 'collana' })]), look = front();
  const at_ = Object.fromEntries(all.map(b => [b.id, b])), items = x.elementi.map(e => ({ ...at_[e.id], numero: e.numero_serie })).filter(b => b.id);
  put(el, h`<div class="${look ? 'corpo' : ''}"><nav class="dove"><a href="${at()}/collane">${icon('su')}${t('Collane')}</a>${x.sopra.map(s => h`<a href="${at()}/serie/${s.id}">${s.nome}</a>`)}</nav><div class="testa"><div><h1>${x.nome}</h1><p>${inside(x)}${x.volumi ? h`, ${t('su {n} volumi', { n: count(x.volumi) })}` : ''}</p>${x.descrizione ? h`<p class="testo">${x.descrizione}</p>` : ''}</div>${look ? '' : h`<div class="azioni"><button type="button" class="b p" id="agg">${icon('piu')}${t('Aggiungi')}</button><button type="button" class="b" id="sotto">${icon('piu')}${t('Collana al suo interno')}</button><button type="button" class="b" id="mod">${icon('matita')}${t('Modifica')}</button><button type="button" class="b d" id="via">${icon('cestino')}${t('Elimina')}</button></div>`}</div>
    ${x.dentro.length ? h`<section><h2 class="sr">${t('Al suo interno')}</h2><ul class="gruppi">${x.dentro.map(s => card(s, `${at()}/serie/${s.id}`, inside(s)))}</ul></section>` : ''}
    ${x.mancano.length ? h`<p class="avviso" id="mancano">${x.mancano_n === 1 ? t('Manca il numero {l}.', { l: x.mancano[0] }) : t('Mancano {n} numeri: {l}', { n: count(x.mancano_n), l: ranges(x.mancano) + (x.mancano_n > x.mancano.length ? '…' : '') })}</p>` : ''}
    ${items.length ? h`<section class="${x.dentro.length ? 'sez' : ''}">${look ? covers(items, b => b.numero ? h`<span class="numero">${b.numero}</span>` : '') : h`<div class="tabw"><table class="tab"><thead><tr><th class="num">${t('N.')}</th><th><span class="sr">${t('Copertina')}</span></th><th>${t('Titolo')}</th><th>${t('Stato')}</th><th><span class="sr">${t('Azioni')}</span></th></tr></thead><tbody>${items.map(b => h`<tr><td class="num">${b.numero}</td><td>${mini(b)}</td><td><a href="#/libro/${b.id}">${b.titolo}</a><br>${by(b)}</td><td>${state(b)}</td><td><div class="azioni" style="justify-content:flex-end"><button type="button" class="b ico" data-num="${b.id}" aria-label="${t('Numero nella collana')}: ${b.titolo}">${icon('matita')}</button><button type="button" class="b ico" data-togli="${b.id}" aria-label="${t('Togli dalla collana')}: ${b.titolo}">${icon('x')}</button></div></td></tr>`)}</tbody></table></div>`}</section>` : x.dentro.length ? '' : h`<div class="vuoto"><h2>${t('Qui non c’è ancora niente')}</h2><p></p></div>`}</div>`);
  if (look) return;
  $('#mod', el).onclick = async () => { const r = await seriesDialog(x); if (r) r.id && r.id !== id ? go(`/serie/${r.id}`) : render(); };
  $('#sotto', el).onclick = async () => { if (await seriesDialog(null, id)) render(); };
  $('#via', el).onclick = async () => { if (await sure(t('Eliminare «{t}»?', { t: x.nome }), t('I libri restano, senza collana.'), t('Elimina'))) try { await api('DELETE', `/series/${id}`); toast(t('Eliminato.')); go('/collane'); } catch (e) { fail(e); } };
  $('#agg', el).onclick = async () => { const r = await pickItems(t('Aggiungi a «{t}»', { t: x.nome }), async ids => { for (const i of ids) await api('PUT', `/series/${id}/books/${i}`, {}); }); if (r) { toast(t('Salvato.')); render(); } };
  $$('[data-num]', el).forEach(b => b.onclick = async () => { const o = items.find(i => i.id == b.dataset.num); if (await numberDialog(id, o, o.numero)) render(); });
  $$('[data-togli]', el).forEach(b => b.onclick = () => api('DELETE', `/series/${id}/books/${b.dataset.togli}`).then(render, fail));
}
/** 1, 2, 3, 7 -> "1–3, 7" */
const ranges = l => l.reduce((a, n) => { const z = a.at(-1); z && z[1] === n - 1 ? z[1] = n : a.push([n, n]); return a; }, []).map(([a, z]) => a === z ? a : `${a}–${z}`).join(', ');

// ---- on the page of an item ------------------------------------------------
export const groupSection = b => h`<section class="blocco" id="gruppi"><div class="testa"><h2>${t('Raccolte e altre collane')}</h2><div class="azioni"><button type="button" class="b" data-raccolte>${t('Metti in una raccolta')}</button><button type="button" class="b" data-collana>${t('Aggiungi a una collana')}</button></div></div>
  ${b.raccolte.length || b.altre_collane.length ? h`<div class="chips">${b.raccolte.map(r => h`<a class="chip" href="#/raccolta/${r.id}">${r.nome}</a>`)}${b.altre_collane.map(s => h`<a class="chip" href="#/serie/${s.id}">${s.nome}${s.numero_serie ? ` · ${s.numero_serie}` : ''}</a>`)}</div>` : h`<p>${t('In nessuna, per ora.')}</p>`}</section>`;
/** Ticks the collections; a new one can be named on the spot. `now`: the ones already ticked, null when adding many items at once. */
export async function putDialog(ids, now) {
  const { items } = await get('/collections');
  return ask({
    title: t('Metti in una raccolta'), body: h`${items.length ? h`<div class="spunte">${items.map(x => checkbox('r' + x.id, x.nome, now?.includes(x.id)))}</div>` : ''}${field('nuova', t('Oppure in una nuova'), '', { ph: t('Da leggere quest’estate') })}`,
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
  $('[data-raccolte]', el).onclick = async () => { try { if (await putDialog([b.id], b.raccolte.map(x => x.id))) render(); } catch (e) { fail(e); } };
  $('[data-collana]', el).onclick = async () => {
    if (await ask({ title: t('Aggiungi a una collana'), body: h`${field('nome', t('Collana'), '', { sugg: 1, cls: 'alto', attrs: 'required' })}${field('numero', t('Numero nella collana'), '')}`, ready: d => suggest($('[name=nome]', d), names('series')),
      submit: async v => { if (!v.nome.trim()) throw new Error(t('Scrivi il nome della collana.')); const s = (await get('/series', { q: `"${v.nome.trim()}"` })).items.find(x => x.nome.toLowerCase() === v.nome.trim().toLowerCase()) ?? await api('POST', '/series', { nome: v.nome }); await api('PUT', `/series/${s.id}/books/${b.id}`, { numero_serie: v.numero }); } })) { toast(t('Salvato.')); render(); }
  };
}
