// From a wish to a purchase: ordered, on its way, arrived. The state of an order on the page of the wishes and on the one of an item,
// the dialogs that write it, and the step that makes a wish something of the collection, keeping what the order said.
import { $, $$, api, ask, count, day, fail, field, get, h, inside, money, put, suggest, t, today, undoable } from './lib.js';
import { go, render } from './app.js';
import { recordSection } from './sections.js';
import { overBudget } from './budget.js';

// «Ordinato» alone is already the word of an archive put in order: the state of an order has words of its own
const STATE = () => ({ ordinato: t('Ordine fatto'), in_arrivo: t('In arrivo') });
const query = o => new URLSearchParams(Object.entries(o).filter(([, v]) => v !== '' && v != null));
/** The state of an order, quietly: what it is, and when it is expected. Late, it says so. */
export const orderChip = o => !o?.acquisto ? '' : h`<span class="stato ${o.in_ritardo ? 'scaduto' : o.acquisto === 'in_arrivo' ? 'fuori' : ''}" data-stato-ordine>${o.in_ritardo ? t('In ritardo') : STATE()[o.acquisto]}${o.atteso_il ? ` · ${t('atteso il {d}', { d: day(o.atteso_il) })}` : ''}</span>`;
const was = o => ({ acquisto: o.acquisto, ordinato_il: o.ordinato_il, atteso_il: o.atteso_il, nota_ordine: o.nota_ordine });
const shopsOf = l => async q => l.filter(x => x.toLowerCase().includes(q.toLowerCase())).map(x => ({ label: x }));

// ---- the dialogs ----------------------------------------------------------------------
/** «Ordinato…», and the same to put an order right: where, for how much, when, when it is expected. `o` is how the order stands. */
export async function orderDialog(o) {
  const { negozi } = await get('/orders'), fresh = !o.acquisto;
  const r = await ask({
    title: fresh ? t('Nuovo ordine') : t('Modifica l’ordine'), ok: fresh ? t('Segna come ordinato') : t('Salva'),
    body: h`<p><b>${o.titolo}</b></p><div class="griglia">${field('from_where', t('Negozio'), o.from_where, { sugg: 1, ph: t('Libreria, sito, mercatino') })}${field('prezzo', t('Prezzo'), o.prezzo, { attrs: 'inputmode="decimal"' })}
      ${field('ordinato_il', t('Ordinato il'), o.ordinato_il || today(), { type: 'date' })}${field('atteso_il', t('Atteso il'), o.atteso_il, { type: 'date' })}${field('nota_ordine', t('Nota'), o.nota_ordine, { cls: 'due', ph: t('Numero dell’ordine, corriere') })}</div>`,
    ready: d => { const f = $('form', d); suggest(f.from_where, shopsOf(negozi)); overBudget(f, { order: true, was: fresh ? 0 : o.prezzo ?? 0 }); },
    submit: v => api('PUT', `/books/${o.id}/order`, { acquisto: o.acquisto || 'ordinato', from_where: v.from_where, prezzo: v.prezzo, ordinato_il: v.ordinato_il, atteso_il: v.atteso_il, nota_ordine: v.nota_ordine }),
  });
  if (r) undoable(fresh ? t('Ordinato: {t}', { t: o.titolo }) : t('Ordine modificato: {t}', { t: o.titolo }), [['PUT', `/books/${o.id}/order`, { ...was(o), from_where: o.from_where, prezzo: o.prezzo }]]);
  return r;
}
/** «In arrivo», one click from «ordinato»: the day it is expected is put right from the notice, or from the order. */
export async function onItsWay(o, after) {
  try {
    const now = await api('PUT', `/books/${o.id}/order`, { acquisto: 'in_arrivo' });
    undoable(t('In arrivo: {t}', { t: o.titolo }), [['PUT', `/books/${o.id}/order`, { acquisto: o.acquisto }]], undefined, [t('Data attesa'), async () => { if (await orderDialog(now)) render(); }]);
    after();
  } catch (e) { fail(e); }
}
/** Back to a wish as any other: the shop and the price, which are of the record, stay. */
export async function cancelOrder(o, after) {
  try {
    await api('PUT', `/books/${o.id}/order`, { acquisto: '', ordinato_il: null, atteso_il: null, nota_ordine: null });
    undoable(t('Ordine annullato: {t}', { t: o.titolo }), [['PUT', `/books/${o.id}/order`, was(o)]]);
    after();
  } catch (e) { fail(e); }
}
/** Where an item that has just come in is given its place: the page of the item, on the choice of the place, which says where it fits. */
function toPlace(id) {
  go(`/libro/${id}`);
  let n = 0;
  const i = setInterval(() => {
    const sec = location.hash === `#/libro/${id}` ? $('#main #posto') : null;
    if (sec) {
      clearInterval(i);
      const bar = $(':scope > .testa button[aria-expanded]', sec);
      if (bar?.getAttribute('aria-expanded') === 'false') bar.click();
      ($('select[name=posizione_id]', sec) ?? $('#npos', sec))?.focus({ preventScroll: true }); sec.scrollIntoView({ block: 'center' });
    } else if (++n > 150) clearInterval(i);
  }, 30);
}
const landed = (id, back) => undoable(t('Ora è nella tua collezione.'), back, undefined, [t('Scegli il posto'), () => toPlace(id)]);
/** «È arrivato»: the wish becomes something of the collection, today, with the shop, the price and the day of the order it had. */
export async function arrived(id, after) {
  try {
    const [b, o] = await Promise.all([get(`/books/${id}`), get(`/books/${id}/order`)]);
    await api('PUT', `/books/${id}`, { is_desiderata: 0, data_acquisizione: today() });
    landed(id, [['PUT', `/books/${id}`, { is_desiderata: 1, data_acquisizione: b.data_acquisizione ?? null }], ['PUT', `/books/${id}/order`, was(o)]]);
    after();
  } catch (e) { fail(e); }
}
/** «L’ho comprato», of a wish that was never ordered: what it cost, where, on which day. */
export async function bought(b, after) {
  const { negozi } = await get('/orders');
  const r = await ask({
    title: t('L’ho comprato'), ok: t('Aggiungi alla collezione'),
    body: h`<p><b>${b.titolo}</b></p><div class="griglia">${field('prezzo', t('Prezzo'), b.prezzo, { attrs: 'inputmode="decimal"' })}${field('from_where', t('Negozio'), b.from_where, { sugg: 1, ph: t('Libreria, sito, mercatino') })}${field('data_acquisizione', t('Acquistato il'), today(), { type: 'date' })}</div>`,
    ready: d => { const f = $('form', d); suggest(f.from_where, shopsOf(negozi)); overBudget(f); },
    submit: v => api('PUT', `/books/${b.id}`, { is_desiderata: 0, data_acquisizione: v.data_acquisizione || today(), prezzo: v.prezzo, from_where: v.from_where }),
  });
  if (!r) return;
  landed(b.id, [['PUT', `/books/${b.id}`, { is_desiderata: 1, data_acquisizione: b.data_acquisizione ?? null, prezzo: b.prezzo ?? null, from_where: b.from_where ?? null }]]);
  after();
}

// ---- the page of an item ---------------------------------------------------------------
recordSection({
  id: 'acquisto', title: () => t('Acquisto'), when: b => !!b.is_desiderata && !inside.looks, after: 'gruppi',
  load: b => get(`/books/${b.id}/order`),
  empty: (_b, o) => !o.acquisto,
  add: (_b, o) => o.acquisto ? h`<button type="button" class="b" data-ordine="modifica">${t('Modifica l’ordine')}</button>` : h`<button type="button" class="b" data-ordine="ordina">${t('Ordinato…')}</button>`,
  draw: (_b, o) => o.acquisto ? h`<dl>${[[t('Negozio'), o.from_where], [t('Prezzo'), money(o.prezzo)], [t('Ordinato il'), day(o.ordinato_il)], [t('Atteso il'), day(o.atteso_il)], [t('Nota'), o.nota_ordine]].filter(r => r[1]).map(([k, v]) => h`<dt>${k}</dt><dd>${v}</dd>`)}</dl>
      <div class="azioni">${o.acquisto === 'ordinato' ? h`<button type="button" class="b" data-ordine="arrivo">${t('In arrivo')}</button>` : ''}<button type="button" class="b" data-ordine="arrivato">${t('È arrivato')}</button><button type="button" class="b q" data-ordine="annulla">${t('Annulla l’ordine')}</button></div>`
    : h`<p>${t('Quando viene ordinato, qui restano negozio, prezzo e data attesa.')}</p>`,
  wire: (box, b, o, redraw) => {
    const page = box.closest('.scheda') ?? box, DO = { ordina: async () => { if (await orderDialog(o)) redraw(); }, modifica: async () => { if (await orderDialog(o)) redraw(); }, arrivo: () => onItsWay(o, redraw), arrivato: () => arrived(b.id, redraw), annulla: () => cancelOrder(o, redraw) };
    $$('[data-ordine]', page).forEach(x => x.onclick = () => DO[x.dataset.ordine]().catch(fail));
    // beside the title, where the state of a loan is said too
    if (!o.acquisto) return;
    const data = $('.dati', page), at = data && ($(':scope > .segnali', data) ?? $(':scope > .firme', data)?.insertAdjacentElement('afterend', Object.assign(document.createElement('p'), { className: 'fatti segnali' })));
    if (at && !$('[data-stato-ordine]', at)) at.append(put(document.createElement('span'), orderChip(o)));
  },
});

// ---- the first page ---------------------------------------------------------------------
/** What was ordered and is not here yet, said only when there is something: each number opens the wishes it counts. */
export async function ordersLine() {
  if (inside.looks) return '';
  try {
    const r = await get('/orders', { desiderata: 1 });
    const l = [['ordinato', r.ordinati, n => t('Ordinati: {n}', { n })], ['in_arrivo', r.in_arrivo, n => t('In arrivo: {n}', { n })], ['ritardo', r.in_ritardo, n => t('In ritardo: {n}', { n })]].filter(x => x[1]);
    return l.length ? h`<p id="in-arrivo">${t('Desideri')} · ${l.map(([k, n, say], i) => h`${i ? ' · ' : ''}<a href="#/desideri?acquisto=${k}">${say(count(n))}</a>`)}</p>` : '';
  } catch { return ''; }
}

// ---- the page of the wishes ------------------------------------------------------------
/** On the list of the wishes: which are ordered, on their way or late, to choose among; under each one how its order stands and the next step. */
export async function wishOrders(el, p) {
  const found = $('[data-trovati]', el), at = location.hash;
  if (inside.looks || !found) return;
  const scope = { ...p, desiderata: p.casa ? 'casa' : 1, per: 1, page: 1 }, FILTERS = [['ordinato', t('Ordinati')], ['in_arrivo', t('In arrivo')], ['ritardo', t('In ritardo')]];
  const r = await get('/orders');
  if (!el.isConnected || location.hash !== at) return;
  const by = new Map(r.items.map(o => [o.id, o]));
  if (r.n || p.acquisto) {
    // each number is what the list shows once chosen, with the filters and the words that are already on
    const totals = await Promise.all(FILTERS.map(([k]) => get('/books', { ...scope, acquisto: k }).then(x => x.total)));
    if (!el.isConnected || location.hash !== at) return;
    const bar = put(document.createElement('div'), FILTERS.map(([k, l], i) => totals[i] || p.acquisto === k ? h`<button type="button" class="chip" data-acquisto="${k}" aria-pressed="${String(p.acquisto === k)}">${l} <small>${count(totals[i])}</small></button>` : ''));
    bar.className = 'chips'; bar.id = 'ordini'; bar.setAttribute('role', 'group'); bar.setAttribute('aria-label', t('Ordini'));
    $('#ordini', el)?.remove();
    $('form.barra', el).before(bar);
    $$('[data-acquisto]', bar).forEach(b => b.onclick = () => go('/desideri?' + query({ ...p, page: '', acquisto: p.acquisto === b.dataset.acquisto ? '' : b.dataset.acquisto })));
    // ordered by the day they are expected, which is what the list says when nothing else is asked
    const first = $('select[name=sort] option[value=""]', el);
    if (first && p.acquisto && p.acquisto !== 'nessuno') first.textContent = t('Arrivo atteso');
  }
  const step = (k, l, o) => h`<button type="button" class="link" data-passo="${k}" aria-label="${l}: ${o.titolo}">${l}</button>`;
  const line = o => h`${orderChip(o)}${!o.acquisto ? step('ordina', t('Ordinato…'), o) : h`${o.acquisto === 'ordinato' ? step('arrivo', t('In arrivo'), o) : ''}${step('arrivato', t('È arrivato'), o)}`}`;
  const again = () => render();
  const DO = { ordina: async o => { if (await orderDialog(await get(`/books/${o.id}/order`))) again(); }, arrivo: o => onItsWay(o, again), arrivato: o => arrived(o.id, again) };
  const dress = () => {
    for (const a of $$('.volume > a[href^="#/libro/"], td > a[href^="#/libro/"]', found)) {
      const id = +a.getAttribute('href').split('/')[2], home = a.closest('.volume, td');
      if ($(':scope > .ordine', home)) continue;
      const o = by.get(id) ?? { id, titolo: (a.querySelector('b') ?? a).textContent, acquisto: '' }, box = put(document.createElement('div'), line(o));
      box.className = 'ordine';
      home.append(box);
      $$('[data-passo]', box).forEach(x => x.onclick = () => DO[x.dataset.passo](o).catch(fail));
    }
  };
  dress();
  new MutationObserver(dress).observe(found, { childList: true });
}
