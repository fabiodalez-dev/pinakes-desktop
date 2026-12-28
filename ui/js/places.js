// Where things stand: a tree of places, the page of each one, and putting things on them by reading codes.
import { $, $$, api, ask, by, count, day, fail, field, get, h, icon, inside, locale, mini, plural, put, save, shelf, sure, t, toast, undoWord, undoable, waitFocus } from './lib.js';
import { go, render } from './app.js';
import { labelDialog, PLACES, shelfDialog } from './books.js';
import { arrows, remove, sortable } from './rest.js';
import { scan } from './camera.js';
import { copyName } from './exemplars.js';
import { boxing } from './moving.js';

export async function shelves(el) {
  const [{ items }, genres] = await Promise.all([get('/shelves'), get('/genres')]), kinds = PLACES(), depth = {};
  // each one follows what it stands in
  items.forEach(s => { depth[s.id] = s.parent_id ? depth[s.parent_id] + 1 : 0; });
  put(el, h`<div class="testa"><div><h1>${t('Scaffali')}</h1><p>${t('Stanza, scaffale e mensola di ogni libro.')}</p></div><div class="azioni">${items.length ? h`<a class="b" href="#/scaffali/sposta">${icon('camera')}${t('Sposta leggendo i codici')}</a><button class="b" id="et">${icon('tag')}${t('Etichette')}</button>` : ''}<a class="b" href="#/libri?senza_posizione=1">${t('Libri senza posto')}</a><a class="b" href="#/trasloco">${icon('scatola')}${t('Trasloco')}</a><button class="b p" id="n">${icon('piu')}${t('Nuova posizione')}</button></div></div>
    ${items.length ? h`<div class="tabw"><table class="tab" id="posti"><thead><tr><th>${t('Posto')}</th><th>${t('Tipo')}</th><th>${t('Genere')}</th><th class="num">${t('Libri')}</th><th><span class="sr">${t('Azioni')}</span></th></tr></thead><tbody>${items.map(s => h`<tr data-id="${s.id}" data-dentro="${s.parent_id ?? ''}"><td style="padding-left:${depth[s.id] * 24}px"><a href="#/scaffali/${s.id}">${s.nome}</a>${s.riscontro_il ? h`<br><small>${t('Riscontro: {d}', { d: day(s.riscontro_il) })}</small>` : ''}</td><td>${kinds[s.tipo]}</td><td>${genres.items.find(g => g.id === s.genere_id)?.nome}</td><td class="num">${count(s.libri)}</td><td><div class="azioni" style="justify-content:flex-end">${arrows(shelf(s))}<button class="b ico q" data-in="${s.id}" aria-label="${t('Aggiungi un posto dentro {t}', { t: shelf(s) })}">${icon('piu')}</button><button class="b ico" data-mod="${s.id}" aria-label="${t('Modifica')} ${shelf(s)}">${icon('matita')}</button><button class="b ico" data-del="${s.id}" aria-label="${t('Elimina')} ${shelf(s)}">${icon('cestino')}</button></div></td></tr>`)}</tbody></table></div>` : h`<div class="vuoto"><h2>${t('Nessuno scaffale')}</h2><p>${t('Crea il primo, poi assegna i libri dalla loro scheda o selezionandoli nell’elenco.')}</p></div>`}`);
  $('#n', el).onclick = async () => { if (await placeWithWidth()) render(); };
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
  of('in', async s => { if (await placeWithWidth(null, s)) render(); });
  of('mod', async s => { if (await placeWithWidth(s)) render(); });
  of('del', s => remove('shelves', { ...s, nome: shelf(s) }, items.some(x => x.parent_id === s.id) ? t('I libri restano, senza posizione. I posti al suo interno salgono di un livello.') : t('I libri restano, senza posizione.')));
}
const WIDE = s => !['casa', 'stanza'].includes(s?.tipo);
const widthField = s => field('larghezza_cm', t('Larghezza utile, in centimetri'), s?.larghezza_cm, { type: 'number', attrs: 'min="1" max="10000" step="0.1" inputmode="decimal"', help: t('Lo spazio per i dorsi, da un fianco all’altro: serve a stimare quanto posto resta. Facoltativa.') });
/** The dialog of a place is made elsewhere, and sends whatever its form holds: where places are looked after, the width is added to it. */
async function placeWithWidth(s, up) {
  const seen = new MutationObserver(() => {
    const f = $('dialog form');
    if (!f || f.larghezza_cm || !(f.nome || f.scaffale)) return;
    ($('[data-altro]', f)?.parentElement ?? $('.avviso', f)).before(put(document.createElement('div'), widthField(s)).firstElementChild);
    // a house and a room hold bookcases, not spines
    const show = () => { const w = f.larghezza_cm.closest('.f'); w.hidden = !WIDE({ tipo: f.tipo.value }); if (w.hidden) f.larghezza_cm.value = ''; };
    if (f.tipo) { f.tipo.addEventListener('change', show); show(); }
  });
  seen.observe(document.body, { childList: true });
  try { return await shelfDialog(s, up); } finally { seen.disconnect(); }
}
/** What a check found, as it was written on the place when it was concluded. */
function outcome(s) {
  let o; try { o = JSON.parse(s.riscontro_esito); } catch { return ''; }
  const more = [[o.mancanti, n => plural(n, '{n} mancante', '{n} mancanti')], [o.in_prestito, n => t('{n} in prestito', { n: count(n) })], [o.fuori_posto, n => t('{n} fuori posto', { n: count(n) })], [o.sconosciuti, n => plural(n, '{n} codice sconosciuto', '{n} codici sconosciuti')]].filter(x => x[0] > 0).map(([n, f]) => f(n));
  return t('Riscontrato il {d}: {l}.', { d: day(s.riscontro_il), l: new Intl.ListFormat(locale, { type: 'conjunction' }).format([t('{n} a posto', { n: count(o.giusti) }), ...more]) });
}
const cm = n => count(Math.round(n));
/** About how full a place is: a quiet bar, one line, and on what the estimate stands. */
const space = r => !r?.larghezza_cm ? '' : h`<div class="misura" id="spazio"><progress max="${r.larghezza_cm}" value="${Math.min(r.occupati_cm, r.larghezza_cm)}" aria-hidden="true"></progress>
  <small>${r.liberi_cm < 0 ? t('circa {n} cm occupati su {m} · circa {l} cm in più del posto', { n: cm(r.occupati_cm), m: count(r.larghezza_cm), l: cm(-r.liberi_cm) }) : t('circa {n} cm occupati su {m} · circa {l} cm liberi', { n: cm(r.occupati_cm), m: count(r.larghezza_cm), l: cm(r.liberi_cm) })}</small>
  <small>${r.copie ? h`${plural(r.copie, 'Stima su {n} copia', 'Stima su {n} copie')}: ${t('{a} con le misure scritte nella scheda, {b} dalle pagine, {c} dal tipo di oggetto.', { a: count(r.misurate), b: count(r.dalle_pagine), c: count(r.dal_tipo) })}` : ''} ${r.periodici ? t('I periodici che stanno qui non sono contati: {n}.', { n: count(r.periodici) }) : ''}</small></div>`;

/** One shelf, with its books in the order they stand. */
export async function oneShelf(el, m) {
  const id = +m[1], [s, all] = await Promise.all([get(`/shelves/${id}`), get('/shelves')]), q = { posto: id, sort: 'posizione', per: 200 }, inner = all.items.filter(x => x.parent_id === id);
  const room = WIDE(s) ? await get(`/shelves/${id}/room`) : null;
  let items = [], r;
  do { r = await get('/books', { ...q, page: r ? r.page + 1 : 1 }); items = items.concat(r.items); } while (items.length < r.total && r.items.length);
  // labels and inventory take in what stands inside it too, as the filter does
  const full = all.items.find(x => x.id === id)?.libri;
  // the other copies kept here follow no order of their own: they are said apart
  const others = items.filter(b => b.posizione_id !== id);
  items = items.filter(b => b.posizione_id === id);
  const also = others.length ? h`<section class="sez" id="altre-copie"><h2>${t('Altre copie che stanno qui')}</h2><ul class="righe">${others.map(b => h`<li><div><a href="#/libro/${b.id}"><b>${b.titolo}</b></a><br><small>${by(b)}</small></div></li>`)}</ul></section>` : '';
  const inside_ = inner.length ? h`<section class="sez" id="dentro"><div class="testa"><h2>${t('Qui dentro')}</h2><a class="link" href="#/libri?posizione=${id}">${t('Vedi tutto quello che contiene')}</a></div><div class="chips">${inner.map(x => h`<a class="chip" href="#/scaffali/${x.id}">${x.nome} <small>${count(x.libri)}</small></a>`)}</div></section>` : '';
  put(el, h`<div class="testa"><div><h1>${shelf(s)}</h1><p>${t('Risultati: {n}', { n: count(items.length || full || 0) })}${items.length || !inner.length ? h`. ${t('Trascina le righe per metterle nell’ordine in cui stanno sullo scaffale.')}` : ''}</p></div><div class="azioni"><a class="b" href="#/scaffali">${t('Tutti gli scaffali')}</a><a class="b" href="#/scaffali/sposta?posto=${id}">${icon('camera')}${t('Riempi leggendo i codici')}</a><a class="b" href="#/scaffali/${id}/riscontro">${icon('spunta')}${t('Riscontro')}</a>${room ? h`<button class="b" id="larg">${t('Larghezza')}</button>` : ''}<button class="b" id="etp">${icon('tag')}${t('Etichetta del posto')}</button>${full ? h`<button class="b" id="et">${icon('tag')}${t('Etichette')}</button><button class="b" id="inv">${icon('file')}${t('Inventario')}</button>` : ''}</div></div>
    ${s.riscontro_il ? h`<p class="nota" id="riscontrato">${outcome(s)}</p>` : ''}${space(room)}
    ${items.length ? h`<div class="barra"><span>${t('Riordina per')}</span>${[['autore', t('Autore')], ['titolo', t('Titolo')], ['anno', t('Anno')], ['dewey', t('Dewey')]].map(([k, l]) => h`<button class="b" data-per="${k}">${l}</button>`)}</div>
    <div class="tabw"><table class="tab"><thead><tr><th class="num">${t('N.')}</th><th><span class="sr">${t('Copertina')}</span></th><th>${t('Titolo')}</th><th>${t('Dewey')}</th><th><span class="sr">${t('Azioni')}</span></th></tr></thead><tbody>${items.map((b, i) => h`<tr data-id="${b.id}"><td class="num">${i + 1}</td><td>${mini(b)}</td><td><a href="#/libro/${b.id}">${b.titolo}</a><br>${by(b)}</td><td>${b.classificazione_dewey}</td><td><div class="azioni" style="justify-content:flex-end">${arrows(b.titolo)}</div></td></tr>`)}</tbody></table></div>` : inner.length ? '' : h`<div class="vuoto"><h2>${t('Lo scaffale è ancora vuoto')}</h2><p>${t('Assegna i libri dalla loro scheda, o selezionali nell’elenco e scegli Modifica.')}</p><div class="azioni"><a class="b" href="#/libri?senza_posizione=1">${t('Libri senza posto')}</a></div></div>`}${inside_}${also}`);
  $('#etp', el).onclick = () => labelDialog({ scaffali: true, ids: [id] });
  $('#larg', el)?.addEventListener('click', async () => { if (await ask({ title: t('Larghezza di {t}', { t: shelf(s) }), body: widthField(room), submit: v => api('PUT', `/shelves/${id}/width`, v) })) { toast(t('Salvato.')); render(); } });
  // while a move is going on, what stands here can go into its boxes
  boxing(el, id);
  $('#et', el)?.addEventListener('click', () => labelDialog({ posizione: id }));
  $('#inv', el)?.addEventListener('click', () => save('/export?' + new URLSearchParams({ formato: 'completo', posizione: id, sort: 'posizione' })).then(ok => ok && toast(t('File esportato.'))).catch(fail));
  const body = $('tbody', el);
  if (!body) return;
  sortable(body, () => { const rows = $$('tr', body); rows.forEach((r, i) => { r.cells[0].textContent = i + 1; }); api('PUT', `/shelves/${id}/order`, { ids: rows.map(r => +r.dataset.id) }).catch(fail); });
  // the order made by hand is the one on the page: one click gives it back
  $$('[data-per]', el).forEach(b => b.onclick = async () => { const was = $$('tr', body).map(r => +r.dataset.id); try { await api('PUT', `/shelves/${id}/order`, { per: b.dataset.per }); undoable(t('Scaffale riordinato.'), [['PUT', `/shelves/${id}/order`, { ids: was }]]); render(); } catch (e) { fail(e); } });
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

// ---- checking a shelf ----------------------------------------------------------
const READ = id => `pinakes-riscontro-${id}`;
/** What was read at a place so far: it outlives a page loaded again, and ends with the tab, with «Concludi» or when one says so. */
const readSoFar = id => { try { const l = JSON.parse(sessionStorage.getItem(READ(id))); return Array.isArray(l) ? l.filter(c => typeof c === 'string') : []; } catch { return []; } };
const keep = (id, l) => l.length ? sessionStorage.setItem(READ(id), JSON.stringify(l)) : sessionStorage.removeItem(READ(id));
/** Where the program thinks a missing copy is; marking it as lost is asked for here, and then once more. */
function whereIs(k) {
  return new Promise(done => {
    const others = k.altre.map(o => h`<li>${[o.codice, o.percorso ?? t('senza posto'), o.stato === 'persa' ? t('Persa') : '', o.letta ? t('letta qui adesso') : ''].filter(Boolean).join(' · ')}</li>`);
    const d = put(document.createElement('dialog'), h`<h2 id="dt">${k.titolo}</h2><form method="dialog">
      ${k.prestito ? h`<p>${k.persona ? t('Risulta in prestito a {p}.', { p: k.persona }) : t('Risulta in prestito.')} ${k.data_scadenza ? t('Rientro previsto: {d}.', { d: day(k.data_scadenza) }) : ''} <a class="link" href="#/prestiti/${k.prestito}">${t('Apri il prestito')}</a></p>` : ''}
      ${others.length ? h`<p>${t('Le altre copie:')}</p><ul>${others}</ul>` : ''}
      ${k.prestito || others.length ? '' : h`<p>${t('Non risulta in prestito e non ce ne sono altre copie: il programma non sa dove possa essere.')}</p>`}
      <p><a class="link" href="#/libro/${k.libro_id}">${t('Apri la scheda')}</a></p>
      <div class="azioni"><button type="button" class="b" data-no autofocus>${t('Chiudi')}</button>${k.prestito ? '' : h`<button type="button" class="b d" data-persa>${t('Segna come persa')}</button>`}</div></form>`);
    let lost = false;
    d.setAttribute('aria-labelledby', 'dt');
    document.body.append(d);
    d.addEventListener('close', () => { d.remove(); done(lost); });
    d.addEventListener('click', e => { if (e.target.closest('a')) d.close(); });
    $('[data-no]', d).onclick = () => d.close();
    $('[data-persa]', d)?.addEventListener('click', () => { lost = true; d.close(); });
    d.showModal();
  });
}
/** What stands in a place against what should: codes are read one at a time, and nothing is written until one says so. */
export async function check(el, m) {
  const id = +m[1], [first, queue] = await Promise.all([api('POST', `/shelves/${id}/check`, { codici: readSoFar(id) }), inside.is ? null : get('/scan/queue').catch(() => null)]);
  let codes = readSoFar(id), r = first, said = '', bad = false;
  const waiting = new Set(queue?.items ?? []);
  put(el, h`<div class="testa" data-sopra="/scaffali/${id}"><div><h1>${t('Riscontro di {t}', { t: r.posto.percorso })}</h1><p>${t('Leggi i codici di quello che sta qui, uno alla volta: ISBN, codice a barre o etichetta. La pagina dice che cosa è a posto, che cosa manca e che cosa è di un altro posto. Finché non si conclude, niente viene scritto.')}</p></div>
      <div class="azioni"><a class="b" href="#/scaffali/${id}">${t('Torna al posto')}</a><button type="button" class="b" id="azzera-letture">${t('Azzera le letture')}</button><button type="button" class="b p" id="concludi">${t('Concludi')}</button></div></div>
    <form id="lettura" class="barra"><label class="cerca">${icon('cerca')}<span class="sr">${t('Codice letto')}</span><input name="codice" autocomplete="off" spellcheck="false" data-primo placeholder="${t('ISBN, codice a barre o etichetta')}"></label>${readButton()}<button class="b">${t('Registra')}</button></form>
    <p class="avviso" role="status" id="letto"></p><div id="esito-riscontro"></div>`);
  const form = $('#lettura', el), out = $('#esito-riscontro', el);
  const about = (k, ...more) => [k.autore, k.copie_totali > 1 ? copyName(k) : '', k.codice, ...more].filter(Boolean).join(' · ');
  const row = (k, small, tools = '') => h`<li><div><a href="#/libro/${k.libro_id}"><b>${k.titolo}</b></a><br><small>${small}</small></div>${tools ? h`<div class="azioni">${tools}</div>` : ''}</li>`;
  const part = (key, name, rows, more = '', note = '') => h`<section class="sez" id="r-${key}"><div class="testa"><h2>${name}: ${count(rows.length)}</h2>${more}</div>${note}${rows.length ? h`<ul class="righe">${rows}</ul>` : ''}</section>`;
  const again = async () => { r = await api('POST', `/shelves/${id}/check`, { codici: codes }); draw(); };
  const draw = () => {
    const say = $('#letto', el);
    say.textContent = said || (codes.length ? t('Codici letti finora: {n}.', { n: count(codes.length) }) : t('Niente di letto, per ora: tutto quello che sta qui è ancora da trovare.'));
    say.classList.toggle('male', bad);
    put(out, h`${part('mancanti', t('Mancanti'), r.mancanti.map(k => row(k, about(k, k.prestito ? k.persona ? t('Da {p}', { p: k.persona }) : t('In prestito') : ''), h`<button type="button" class="b" data-cerca="${k.copia_id}">${t('Cerca')}</button>`)), '', r.conti.in_prestito ? h`<p>${t('Di questi, in prestito: {n}.', { n: count(r.conti.in_prestito) })}</p>` : '')}
      ${part('fuori', t('Fuori posto'), r.fuori_posto.map(k => row(k, about(k, k.percorso ? t('il suo posto è {p}', { p: k.percorso }) : t('senza posto')), h`<button type="button" class="b" data-qui="${k.copia_id}">${t('Sposta qui')}</button>`)), r.fuori_posto.length > 1 ? h`<button type="button" class="b" id="tutti-qui">${t('Sposta qui tutti')}</button>` : '')}
      ${part('sconosciuti', t('Sconosciuti'), r.sconosciuti.map(u => h`<li><div><b>${u.codice}</b><br><small>${[u.isbn ? t('ISBN valido, non in biblioteca') : u.da_aggiungere ? t('Codice a barre non in biblioteca') : t('Non è un codice della biblioteca'), u.volte > 1 ? t('letto {n} volte', { n: count(u.volte) }) : ''].filter(Boolean).join(' · ')}</small></div>
        <div class="azioni">${!queue || !u.da_aggiungere ? '' : waiting.has(u.da_aggiungere) ? h`<a class="link" href="#/aggiungi/raffica">${t('In attesa di essere aggiunto')}</a>` : h`<button type="button" class="b" data-aggiungi="${u.da_aggiungere}">${t('Aggiungi')}</button>`}<button type="button" class="b ico" data-via="${u.codice}" aria-label="${t('Togli la lettura')}: ${u.codice}">${icon('x')}</button></div></li>`))}
      ${r.doppi.length ? part('doppi', t('Letti più volte'), r.doppi.map(k => row(k, [t('letto {n} volte', { n: count(k.volte) }), plural(k.copie_totali, '{n} copia in biblioteca', '{n} copie in biblioteca')].join(' · ')))) : ''}
      ${part('giusti', t('Al loro posto'), r.giusti.map(k => row(k, about(k))))}`);
    const copy = (l, i) => l.find(k => k.copia_id == i);
    $$('[data-cerca]', out).forEach(b => b.onclick = () => lose(copy(r.mancanti, b.dataset.cerca)).catch(fail));
    $$('[data-qui]', out).forEach(b => b.onclick = () => here([copy(r.fuori_posto, b.dataset.qui)]));
    $('#tutti-qui', out)?.addEventListener('click', () => here(r.fuori_posto));
    $$('[data-aggiungi]', out).forEach(b => b.onclick = () => later(b.dataset.aggiungi).catch(fail));
    $$('[data-via]', out).forEach(b => b.onclick = () => { codes = codes.filter(c => c.toLowerCase() !== b.dataset.via.toLowerCase()); keep(id, codes); said = ''; bad = false; again().catch(fail); });
  };
  // each of these can be taken back with what the library answered
  const here = async list => {
    const done = [];
    try { for (const k of list) { const x = await api('POST', '/moves', { codice: '', copia_id: k.copia_id, posizione_id: id }); if (x.mossa) done.push(x.mossa); } } catch (e) { fail(e); }
    if (done.length) undoable(done.length === 1 ? t('«{t}» ora sta qui.', { t: done[0].titolo }) : t('Spostati qui: {n}', { n: count(done.length) }), [['POST', '/moves/undo', { mosse: done }]], () => el.isConnected && again().catch(fail));
    await again().catch(fail);
  };
  const lose = async k => {
    if (!await whereIs(k) || !await sure(t('Segnare come persa questa copia di «{t}»?', { t: k.titolo }), t('Non verrà più cercata in questo posto né contata tra quello che vi sta. La scheda resta, e la scelta si può annullare.'), t('Segna come persa'))) return;
    await api('PUT', `/exemplars/${k.copia_id}`, { stato: 'persa' });
    undoable(t('Copia segnata come persa.'), [['PUT', `/exemplars/${k.copia_id}`, { stato: k.stato }]], () => el.isConnected && again().catch(fail));
    await again();
  };
  const later = async code => {
    await api('PUT', '/scan/queue', { action: 'add', codes: [code] }); waiting.add(code);
    undoable(t('Messo tra i codici da aggiungere.'), [['PUT', '/scan/queue', { action: 'remove', codes: [code] }]], () => { waiting.delete(code); if (el.isConnected) draw(); });
    draw();
  };
  /** One code more: what it was is said at once, in words and in colour. */
  const take = async code => {
    const was = r, fresh = (now, old, key) => now.find(x => !old.some(o => o[key] === x[key]));
    try { r = await api('POST', `/shelves/${id}/check`, { codici: [...codes, code] }); } catch (e) { said = e.message; bad = true; draw(); throw e; }
    codes.push(code); keep(id, codes);
    const ok = fresh(r.giusti, was.giusti, 'copia_id'), away = fresh(r.fuori_posto, was.fuori_posto, 'copia_id'), unknown = fresh(r.sconosciuti, was.sconosciuti, 'codice');
    said = ok ? t('A posto: «{t}».', { t: ok.titolo }) : away ? away.percorso ? t('Fuori posto: «{t}», il suo posto è {p}.', { t: away.titolo, p: away.percorso }) : t('Fuori posto: «{t}», che non ha un posto.', { t: away.titolo })
      : unknown ? unknown.isbn ? t('Nessuna scheda ha il codice {c}: è un ISBN valido.', { c: code }) : t('Nessuna scheda ha il codice {c}.', { c: code }) : t('Già letto: {c}.', { c: code });
    bad = !ok;
    draw();
    return said;
  };
  reader(form, take);
  $('#azzera-letture', el).onclick = () => {
    const was = codes;
    if (!was.length) return;
    codes = []; keep(id, codes); said = ''; bad = false; again().catch(fail);
    toast(t('Letture azzerate.'), false, [undoWord(), () => { codes = was; keep(id, codes); if (el.isConnected) again().catch(fail); }]);
  };
  $('#concludi', el).onclick = async () => {
    try {
      const x = await api('PUT', `/shelves/${id}/check`, { codici: codes }), was = codes;
      keep(id, []);
      undoable(t('Riscontro concluso.'), [['PUT', `/shelves/${id}/check`, { ripristina: x.prima }]], () => { keep(id, was); render(); });
      go(`/scaffali/${id}`);
    } catch (e) { fail(e); }
  };
  draw();
}

// ---- where a thing fits ----------------------------------------------------------
// The place of an item is chosen in more than one form, none of them made here: on the pages of an item this finds that choice and puts
// under it the places with room enough. Nothing at all, not even a line, until some place has a width.
const ITEM = /^#\/(?:libro\/(\d+)(?:\/modifica)?|nuovo|aggiungi)(?:\?|$)/, WHY = () => ({ genere: t('riservato al suo genere'), collana: t('con la sua collana'), autore: t('con lo stesso autore') });
const KNOWN = { numero_pagine: 'numero_pagine', formato: 'formato', dimensioni: 'dimensioni', tipo_media: 'tipo_media', genere_id: 'genere' };
async function whereFits(pick) {
  const f = pick.form, book = ITEM.exec(location.hash)?.[1], line = document.createElement('p'), at = location.hash;
  const what = () => book ? { libro: book } : Object.fromEntries(Object.entries(KNOWN).map(([k, to]) => [to, f?.elements[k]?.value ?? '']).filter(x => x[1]));
  const ask_ = async () => {
    const r = await get('/shelves/fit', what()).catch(() => null), now = pick.value;
    if (!pick.isConnected || location.hash !== at) return;
    // a file takes no room: nothing to say of it
    if (!r?.larghezze || !r.cm) { line.remove(); return; }
    const l = r.items.filter(x => String(x.id) !== now);
    put(line, h`<span>${t('Dove ci sta (circa {n} cm)', { n: count(r.cm) })}:</span> ${l.length ? h`${l.slice(0, 4).map(x => h`<button type="button" class="chip" data-posto="${x.id}">${x.percorso} <small>${[t('circa {n} cm liberi', { n: cm(x.liberi_cm) }), WHY()[x.perche] ?? ''].filter(Boolean).join(' · ')}</small></button>`)}${l.length > 4 ? h` <small>${t('e altri {n}', { n: count(l.length - 4) })}</small>` : ''}` : h`<small>${t('nessun posto misurato ha abbastanza spazio.')}</small>`}`);
    if (!line.isConnected) (pick.closest('.f, .barra') ?? pick).after(line);
  };
  line.className = 'chips'; line.dataset.doveCiSta = '';
  line.onclick = e => { const b = e.target.closest('[data-posto]'); if (!b) return; pick.value = b.dataset.posto; pick.dispatchEvent(new Event('change', { bubbles: true })); ask_(); };
  // what is known of a thing not saved yet changes while it is written
  if (!book) f?.addEventListener('change', e => { if (e.target !== pick && e.target.name in KNOWN) ask_(); });
  pick.addEventListener('change', () => { if (line.isConnected) ask_(); });
  await ask_();
}
new MutationObserver(() => {
  if (inside.looks || !ITEM.test(location.hash)) return;
  const pick = $('#main select[name=posizione_id]:not([data-ci-sta])');
  if (pick) { pick.dataset.ciSta = ''; whereFits(pick); }
}).observe(document.documentElement, { childList: true, subtree: true });
