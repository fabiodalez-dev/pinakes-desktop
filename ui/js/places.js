// Where things stand: a tree of places, the page of each one, and putting things on them by reading codes.
import { $, $$, api, ask, by, count, fail, field, get, h, icon, mini, put, save, shelf, t, toast, waitFocus } from './lib.js';
import { go, render } from './app.js';
import { labelDialog, PLACES, shelfDialog } from './books.js';
import { arrows, remove, sortable } from './rest.js';
import { scan } from './camera.js';
import { copyName } from './exemplars.js';

export async function shelves(el) {
  const [{ items }, genres] = await Promise.all([get('/shelves'), get('/genres')]), kinds = PLACES(), depth = {};
  // each one follows what it stands in
  items.forEach(s => { depth[s.id] = s.parent_id ? depth[s.parent_id] + 1 : 0; });
  put(el, h`<div class="testa"><div><h1>${t('Scaffali')}</h1><p>${t('Stanza, scaffale e mensola di ogni libro.')}</p></div><div class="azioni">${items.length ? h`<a class="b" href="#/scaffali/sposta">${icon('camera')}${t('Sposta leggendo i codici')}</a><button class="b" id="et">${icon('tag')}${t('Etichette')}</button>` : ''}<a class="b" href="#/libri?senza_posizione=1">${t('Libri senza posto')}</a><button class="b p" id="n">${icon('piu')}${t('Nuova posizione')}</button></div></div>
    ${items.length ? h`<div class="tabw"><table class="tab" id="posti"><thead><tr><th>${t('Posto')}</th><th>${t('Tipo')}</th><th>${t('Genere')}</th><th class="num">${t('Libri')}</th><th><span class="sr">${t('Azioni')}</span></th></tr></thead><tbody>${items.map(s => h`<tr data-id="${s.id}" data-dentro="${s.parent_id ?? ''}"><td style="padding-left:${depth[s.id] * 24}px"><a href="#/scaffali/${s.id}">${s.nome}</a></td><td>${kinds[s.tipo]}</td><td>${genres.items.find(g => g.id === s.genere_id)?.nome}</td><td class="num">${count(s.libri)}</td><td><div class="azioni" style="justify-content:flex-end">${arrows(shelf(s))}<button class="b ico q" data-in="${s.id}" aria-label="${t('Aggiungi un posto dentro {t}', { t: shelf(s) })}">${icon('piu')}</button><button class="b ico" data-mod="${s.id}" aria-label="${t('Modifica')} ${shelf(s)}">${icon('matita')}</button><button class="b ico" data-del="${s.id}" aria-label="${t('Elimina')} ${shelf(s)}">${icon('cestino')}</button></div></td></tr>`)}</tbody></table></div>` : h`<div class="vuoto"><h2>${t('Nessuno scaffale')}</h2><p>${t('Crea il primo, poi assegna i libri dalla loro scheda o selezionandoli nell’elenco.')}</p></div>`}`);
  $('#n', el).onclick = async () => { if (await shelfDialog()) render(); };
  $('#et', el)?.addEventListener('click', () => labelDialog({ scaffali: true }));
  const body = $('tbody', el); if (!body) return;
  // an arrow goes past the neighbour in the same place, whatever stands inside it; then the page is drawn again, with everything behind its own
  const beside = (r, up) => { const l = $$('tr', body).filter(x => x.dataset.dentro === r.dataset.dentro); return l[l.indexOf(r) + (up ? -1 : 1)]; };
  sortable(body, async () => {
    const b = document.activeElement?.closest('[data-su],[data-giu]'), at = b && `#posti [data-id="${b.closest('tr').dataset.id}"] [data-${'su' in b.dataset ? 'su' : 'giu'}]`;
    try { await api('PUT', '/shelves/order', { ids: $$('tr', body).map(r => +r.dataset.id) }); } catch (e) { fail(e); }
    render(); if (at) waitFocus(at);
  }, beside);
  const of = (k, f) => $$(`[data-${k}]`, el).forEach(b => b.onclick = () => f(items.find(s => s.id == b.dataset[k])));
  of('in', async s => { if (await shelfDialog(null, s)) render(); });
  of('mod', async s => { if (await shelfDialog(s)) render(); });
  of('del', s => remove('shelves', { ...s, nome: shelf(s) }, items.some(x => x.parent_id === s.id) ? t('I libri restano, senza posizione. I posti al suo interno salgono di un livello.') : t('I libri restano, senza posizione.')));
}

/** One shelf, with its books in the order they stand. */
export async function oneShelf(el, m) {
  const id = +m[1], [s, all] = await Promise.all([get(`/shelves/${id}`), get('/shelves')]), q = { posto: id, sort: 'posizione', per: 200 }, inner = all.items.filter(x => x.parent_id === id);
  let items = [], r;
  do { r = await get('/books', { ...q, page: r ? r.page + 1 : 1 }); items = items.concat(r.items); } while (items.length < r.total && r.items.length);
  // labels and inventory take in what stands inside it too, as the filter does
  const full = all.items.find(x => x.id === id)?.libri;
  // the other copies kept here follow no order of their own: they are said apart
  const others = items.filter(b => b.posizione_id !== id);
  items = items.filter(b => b.posizione_id === id);
  const also = others.length ? h`<section class="sez" id="altre-copie"><h2>${t('Altre copie che stanno qui')}</h2><ul class="righe">${others.map(b => h`<li><div><a href="#/libro/${b.id}"><b>${b.titolo}</b></a><br><small>${by(b)}</small></div></li>`)}</ul></section>` : '';
  const inside_ = inner.length ? h`<section class="sez" id="dentro"><div class="testa"><h2>${t('Qui dentro')}</h2><a class="link" href="#/libri?posizione=${id}">${t('Vedi tutto quello che contiene')}</a></div><div class="chips">${inner.map(x => h`<a class="chip" href="#/scaffali/${x.id}">${x.nome} <small>${count(x.libri)}</small></a>`)}</div></section>` : '';
  put(el, h`<div class="testa"><div><h1>${shelf(s)}</h1><p>${t('Risultati: {n}', { n: count(items.length || full || 0) })}${items.length || !inner.length ? h`. ${t('Trascina le righe per metterle nell’ordine in cui stanno sullo scaffale.')}` : ''}</p></div><div class="azioni"><a class="b" href="#/scaffali">${t('Tutti gli scaffali')}</a><a class="b" href="#/scaffali/sposta?posto=${id}">${icon('camera')}${t('Riempi leggendo i codici')}</a><button class="b" id="etp">${icon('tag')}${t('Etichetta del posto')}</button>${full ? h`<button class="b" id="et">${icon('tag')}${t('Etichette')}</button><button class="b" id="inv">${icon('file')}${t('Inventario')}</button>` : ''}</div></div>
    ${items.length ? h`<div class="barra"><span>${t('Riordina per')}</span>${[['autore', t('Autore')], ['titolo', t('Titolo')], ['anno', t('Anno')], ['dewey', t('Dewey')]].map(([k, l]) => h`<button class="b" data-per="${k}">${l}</button>`)}</div>
    <div class="tabw"><table class="tab"><thead><tr><th class="num">${t('N.')}</th><th><span class="sr">${t('Copertina')}</span></th><th>${t('Titolo')}</th><th>${t('Dewey')}</th><th><span class="sr">${t('Azioni')}</span></th></tr></thead><tbody>${items.map((b, i) => h`<tr data-id="${b.id}"><td class="num">${i + 1}</td><td>${mini(b)}</td><td><a href="#/libro/${b.id}">${b.titolo}</a><br>${by(b)}</td><td>${b.classificazione_dewey}</td><td><div class="azioni" style="justify-content:flex-end">${arrows(b.titolo)}</div></td></tr>`)}</tbody></table></div>` : inner.length ? '' : h`<div class="vuoto"><h2>${t('Lo scaffale è ancora vuoto')}</h2><p>${t('Assegna i libri dalla loro scheda, o selezionali nell’elenco e scegli Modifica.')}</p><div class="azioni"><a class="b" href="#/libri?senza_posizione=1">${t('Libri senza posto')}</a></div></div>`}${inside_}${also}`);
  $('#etp', el).onclick = () => labelDialog({ scaffali: true, ids: [id] });
  $('#et', el)?.addEventListener('click', () => labelDialog({ posizione: id }));
  $('#inv', el)?.addEventListener('click', () => save('/export?' + new URLSearchParams({ formato: 'completo', posizione: id, sort: 'posizione' })).then(ok => ok && toast(t('File esportato.'))).catch(fail));
  const body = $('tbody', el);
  if (!body) return;
  sortable(body, () => { const rows = $$('tr', body); rows.forEach((r, i) => { r.cells[0].textContent = i + 1; }); api('PUT', `/shelves/${id}/order`, { ids: rows.map(r => +r.dataset.id) }).catch(fail); });
  $$('[data-per]', el).forEach(b => b.onclick = async () => { try { await api('PUT', `/shelves/${id}/order`, { per: b.dataset.per }); toast(t('Scaffale riordinato.')); render(); } catch (e) { fail(e); } });
}

// ---- by reading codes --------------------------------------------------------
/** Which copy: asked only when the code does not say it. */
export async function whichCopy(copies) {
  const many = new Set(copies.map(k => k.libro_id)).size > 1;
  const r = await ask({ title: t('Quale copia?'), ok: t('Questa'), body: field('copia', many ? t('Più schede hanno questo codice') : copies[0].titolo, copies[0].copia_id, { options: copies.map(k => [k.copia_id, [many && k.titolo, copyName(k), k.codice, k.percorso, k.persona && t('Da {p}', { p: k.persona })].filter(Boolean).join(' · ')]) }), submit: v => +v.copia });
  return r;
}
/** A field where codes arrive one after the other, from the keys, a reader or the camera. They are done in the order they came. */
export function reader(form, take) {
  let last = Promise.resolve(), was = '', when = 0;
  const next = c => {
    // a reader that beeps twice on the same code would lend a thing and take it back at once
    const again = c === was && Date.now() - when < 1500; was = c; when = Date.now();
    return again ? last : (last = last.then(() => take(c)).catch(e => { fail(e); return e.message; }));
  };
  form.onsubmit = e => { e.preventDefault(); const c = form.codice.value.trim(); form.codice.value = ''; form.codice.focus(); if (c) next(c); };
  $('[data-leggi]', form).onclick = () => scan({ many: true, got: next });
}
/** The camera button of such a field. */
export const readButton = () => h`<button type="button" class="b" data-leggi>${icon('camera')}${t('Fotocamera')}</button>`;

// what was moved stays until one says it is done: a page left by mistake does not lose the way back
let moves = [];
export async function move(el, _m, q) {
  const { items } = await get('/shelves');
  let here = items.find(s => s.id == q.get('posto')), said = '';
  put(el, h`<div class="testa"><div><h1>${t('Sposta leggendo i codici')}</h1><p>${t('Leggi l’etichetta di uno scaffale, poi i codici dei titoli: vengono spostati lì, nell’ordine di lettura.')}</p></div><div class="azioni"><a class="b" href="#/scaffali">${t('Tutti gli scaffali')}</a></div></div>
    <form id="lettura" class="barra"><label class="cerca">${icon('cerca')}<span class="sr">${t('Codice dello scaffale o del titolo')}</span><input name="codice" autocomplete="off" spellcheck="false" data-primo placeholder="${t('Codice dello scaffale o del titolo')}"></label>${readButton()}<button class="b">${t('Registra')}</button></form>
    ${field('posto', t('Destinazione'), here?.id, { options: [['', t('Nessuno scaffale, per ora')], ...items.map(s => [s.id, shelf(s)])] })}
    <p class="avviso" role="status"></p><section class="sez" id="mosse"></section>`);
  const form = $('#lettura', el), pick = $('[name=posto]', el), list = $('#mosse', el);
  const way = x => x.percorso ? x.progressiva ? `${x.percorso} · ${x.progressiva}` : x.percorso : t('senza posto');
  const undo = async l => { try {
    const r = await api('POST', '/moves/undo', { mosse: l });
    moves = moves.filter(m => !l.includes(m)); see(t('Rimessi dov’erano: {n}.', { n: count(r.rimessi) }) + (r.lasciati.length ? ' ' + t('Lasciati dove sono, perché spostati ancora: {t}.', { t: r.lasciati.join(', ') }) : ''));
  } catch (e) { fail(e); } };
  const see = text => {
    said = text ?? said ?? '';
    $('[role=status]', el).textContent = said || (here ? t('Leggi il codice del primo titolo da spostare in {t}.', { t: shelf(here) }) : t('Leggi l’etichetta di uno scaffale, o scegline uno.'));
    put(list, moves.length ? h`<div class="testa"><h2>${t('Spostati: {n}', { n: count(moves.length) })}</h2><div class="azioni"><button type="button" class="b" data-ultimo>${t('Annulla l’ultimo')}</button><button type="button" class="b" data-tutto>${t('Annulla tutto')}</button><button type="button" class="b p" data-fine>${t('Ho finito')}</button></div></div>
      <div class="tabw"><table class="tab"><thead><tr><th>${t('Titolo')}</th><th>${t('Era in')}</th><th>${t('Ora è in')}</th></tr></thead><tbody>${[...moves].reverse().map(m => h`<tr><td><a href="#/libro/${m.libro_id}">${m.titolo}</a>${m.copie_totali > 1 ? h`<br><small>${copyName(m)}</small>` : ''}</td><td>${way(m.da)}</td><td>${way(m.a)}</td></tr>`)}</tbody></table></div>` : '');
    if (!moves.length) return;
    $('[data-ultimo]', list).onclick = () => undo(moves.slice(-1)); $('[data-tutto]', list).onclick = () => undo([...moves]);
    $('[data-fine]', list).onclick = () => { moves = []; go(here ? `/scaffali/${here.id}` : '/scaffali'); };
  };
  const to = s => { here = s; pick.value = s?.id ?? ''; said = ''; see(); };
  pick.onchange = () => { to(items.find(s => s.id == pick.value)); form.codice.focus(); };
  const take = async (codice, copia_id) => {
    const r = await api('POST', '/moves', { codice, copia_id, posizione_id: here?.id });
    if (r.tipo === 'posto') { to(items.find(s => s.id === r.posto.id)); return $('[role=status]', el).textContent; }
    if (r.tipo === 'ignoto') { see(t('Nessuna scheda ha il codice {c}.', { c: r.codice })); return said; }
    if (r.tipo === 'scegli') { const k = await whichCopy(r.copie); return k ? take('', k) : ''; }
    moves.push(r.mossa); see(t('«{t}» ora è in {p}.', { t: r.mossa.titolo, p: way(r.mossa.a) })); return said;
  };
  reader(form, c => take(c));
  see();
}
