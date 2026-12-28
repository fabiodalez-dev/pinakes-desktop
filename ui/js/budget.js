// What is spent on the library against what was meant to be spent: the chapter «Spesa» of the statistics, with the two budgets set
// right there; the lines of the first page; and the quiet word of a dialog when a price would go over the month.
import { $, api, count, fail, field, get, h, icon, inside, kindName, locale, money, plural, put, t, toast } from './lib.js';
import { go, render } from './app.js';
import { bars, wireCharts } from './charts.js';

const query = o => new URLSearchParams(Object.entries(o).filter(([, v]) => v !== '' && v != null));
const month = (ym, how = 'long') => new Date(ym + '-15T12:00').toLocaleDateString(locale, { month: how });
/** An amount as somebody writes it, with a comma or a point: nothing when it is not one. */
export const amount = s => {
  const v = String(s ?? '').replace(/[^\d,.-]/g, ''), n = parseFloat(v.lastIndexOf(',') > v.lastIndexOf('.') ? v.replace(/\./g, '').replace(',', '.') : v.replace(/,/g, ''));
  return Number.isFinite(n) && n >= 0 ? n : null;
};

// ---- the chapter of the statistics ----------------------------------------------------
export async function budget(el, q, tabs) {
  const s = await get('/stats/budget', query({ anno: q.get('anno') || '' })), T = s.totali, y = s.anno, O = s.ordini, R = s.ricavato, L = s.letti;
  const to = q_ => '#/libri?' + query(q_), wishes = '#/desideri?acquisto=tutti&casa=1', gone = '#/usciti?' + query(R.q);
  const names = s.mesi.map(m => month(m.nome)), any = T.speso > 0;
  const beside = (spent, max) => max == null ? '' : spent > max ? t('oltre di {n}', { n: money(spent - max) }) : t('restano {n}', { n: money(max - spent) });
  const table = (id, first, rows, none) => h`<div class="tabw"><table class="tab spesa" id="${id}"><thead><tr><th>${first}</th><th class="num">${t('Titoli')}</th><th class="num">${t('Spesa')}</th></tr></thead><tbody>
    ${rows.map(r => h`<tr><td><a href="${to(r.q)}">${r.nome}</a></td><td class="num">${r.n ? h`<a href="${to(r.q)}">${count(r.n)}</a>` : 0}</td><td class="num">${money(r.speso)}</td></tr>`)}
    ${none ? h`<tr><td><a href="${to(none.q)}">${t('Non indicato')}</a></td><td class="num">${none.n ? h`<a href="${to(none.q)}">${count(none.n)}</a>` : 0}</td><td class="num">${money(none.speso)}</td></tr>` : ''}</tbody></table></div>`;
  put(el, h`<div class="testa"><div><h1>${t('Statistiche')}</h1><p>${t('Quanto è stato speso nell’anno, per ciò che è entrato in biblioteca con un prezzo. Ogni numero apre l’elenco corrispondente.')}</p></div><div class="azioni"><button type="button" class="b" id="stampa">${icon('foglio')}${t('Stampa')}</button></div></div>${tabs}
    <form class="barra" id="periodo"><label><span class="sr">${t('Anno')}</span><select name="anno">${s.anni.map(a => h`<option value="${a}" ${a === y ? h`selected` : ''}>${a}</option>`)}${s.anni.includes(y) ? '' : h`<option value="${y}" selected>${y}</option>`}</select></label></form>
    <ul class="cifre"><li><b>${money(T.speso)}</b>${t('spesi nel {y}', { y })}</li>${T.n ? h`<li><a href="${to(T.q)}"><b>${count(T.n)}</b>${plural(T.n, 'titolo con un prezzo', 'titoli con un prezzo')}</a></li>` : ''}
      ${O.n ? h`<li><a href="${wishes}"><b>${count(O.n)}</b>${plural(O.n, 'ordine da ricevere', 'ordini da ricevere')}</a></li>${O.impegnato ? h`<li><b>${money(O.impegnato)}</b>${t('impegnati negli ordini')}</li>` : ''}` : ''}
      ${R.n ? h`<li><a href="${gone}"><b>${count(R.n)}</b>${plural(R.n, 'uscito nell’anno', 'usciti nell’anno')}</a></li>${R.ricavato ? h`<li><b>${money(R.ricavato)}</b>${t('ricavati')}</li>` : ''}` : ''}</ul>
    <section class="sez parte" id="mesi"><h2>${t('Mese per mese')}</h2>
      ${any || s.budget_mese ? bars(t('Spesa per mese, {y}', { y }), t('Mese'), s.mesi.map(m => month(m.nome, 'short')), [[t('Spesa'), s.mesi.map(m => Math.round(m.speso))], ...(s.budget_mese ? [[t('Budget del mese'), s.mesi.map(() => Math.round(s.budget_mese))]] : [])], names, s.mesi.map(m => m.n ? to(m.q) : '')) : h`<p>${t('La spesa si calcola dal prezzo indicato nelle schede.')}</p>`}
      ${any ? h`<div class="tabw"><table class="tab spesa ${s.budget_mese ? 'col4' : ''}" id="spesa-mesi"><thead><tr><th>${t('Mese')}</th><th class="num">${t('Titoli')}</th><th class="num">${t('Spesa')}</th>${s.budget_mese ? h`<th class="num">${t('Rispetto al budget')}</th>` : ''}</tr></thead><tbody>
        ${s.mesi.map((m, i) => h`<tr><td>${m.n ? h`<a href="${to(m.q)}">${names[i]}</a>` : names[i]}</td><td class="num">${m.n ? h`<a href="${to(m.q)}">${count(m.n)}</a>` : 0}</td><td class="num">${money(m.speso)}</td>${s.budget_mese ? h`<td class="num ${m.speso > s.budget_mese ? 'oltre' : ''}">${m.speso || m.nome <= s.mese.nome ? beside(m.speso, s.budget_mese) : ''}</td>` : ''}</tr>`)}</tbody></table></div>` : ''}
      ${T.usciti ? h`<p class="nota">${t('Nella spesa conta anche ciò che nel frattempo è uscito dalla biblioteca: {n}. Gli elenchi mostrano quello che c’è ancora.', { n: money(T.usciti) })}</p>` : ''}</section>
    <section class="sez parte" id="budget"><h2>${t('Budget')}</h2>
      ${s.budget_anno ? h`<p class="misura" id="anno-budget"><progress max="${s.budget_anno}" value="${Math.min(T.speso, s.budget_anno)}" aria-hidden="true"></progress><small>${t('{y}: {s} di {b}', { y, s: money(T.speso), b: money(s.budget_anno) })} · ${beside(T.speso, s.budget_anno)}</small></p>` : ''}
      ${inside.is ? '' : h`<form class="griglia" id="budget-form">${field('budget_mese', t('Budget del mese'), s.budget_mese, { attrs: 'inputmode="decimal"' })}${field('budget_anno', t('Budget dell’anno'), s.budget_anno, { attrs: 'inputmode="decimal"' })}<div class="azioni"><button class="b">${t('Salva')}</button></div></form>
      <p class="nota">${t('Vuoto: nessun budget. Vale per tutta la biblioteca, e solo per chi la gestisce.')}</p>`}</section>
    ${s.negozi.righe.length || s.negozi.senza ? h`<section class="sez parte"><h2>${t('Negozi')}</h2>${table('negozi', t('Negozio'), s.negozi.righe, s.negozi.senza)}</section>` : ''}
    ${s.tipi.righe.length ? h`<section class="sez parte"><h2>${t('Tipo')}</h2>${table('tipi-spesa', t('Tipo'), s.tipi.righe.map(r => ({ ...r, nome: kindName(r.nome) })))}</section>` : ''}
    <section class="sez parte" id="letti"><h2>${t('Costo di ciò che è stato letto')}</h2>${L.n ? h`<ul class="cifre"><li><b>${money(L.per_letto)}</b>${t('per elemento finito nel {y}', { y })}</li></ul>
      <p>${plural(L.n, 'È il prezzo dell’unico elemento finito nel {y}: {s}. Conta la spesa di quando è stato comprato, in qualunque anno; se non ha un prezzo vale zero.', 'È la spesa per i {n} elementi finiti nel {y}, {s}, divisa per il loro numero. Conta la spesa di quando sono stati comprati, in qualunque anno; quelli senza un prezzo valgono zero.', { y, s: money(L.speso) })}</p>` : h`<p>${t('Nessun elemento finito nel {y}.', { y })}</p>`}</section>
    <p class="nota">${t('Vale la data di acquisto; se manca, quella di inserimento della scheda.')} ${t('Un desiderio conta da quando arriva; ciò che è nel cestino non conta.')}</p>`);
  wireCharts(el);
  $('#stampa', el).onclick = () => window.print();
  $('#periodo', el).onchange = e => go('/statistiche/spesa?' + query({ anno: e.target.value }));
  const f = $('#budget-form', el);
  if (f) f.onsubmit = async e => {
    e.preventDefault();
    try { await api('PUT', '/settings', { budget_mese: f.budget_mese.value.trim(), budget_anno: f.budget_anno.value.trim() }); toast(t('Budget salvato.')); render(); } catch (x) { fail(x); }
  };
}

// ---- the first page ---------------------------------------------------------------------
/** One line when a budget is set: what the month, or the year, has cost so far of what was meant. Nothing otherwise. */
export async function spendingLine(set) {
  if (inside.looks || !(set.budget_mese || set.budget_anno)) return '';
  try {
    const s = await get('/stats/budget'), part = (name, spent, max) => h`<a href="#/statistiche/spesa">${t('{m}: {s} di {b}', { m: name, s: money(spent), b: money(max) })}</a>`, m = month(s.mese.nome);
    const l = [s.budget_mese ? part(m[0].toLocaleUpperCase(locale) + m.slice(1), s.mese.speso, s.budget_mese) : '', s.budget_anno ? part(s.anno, s.totali.speso, s.budget_anno) : ''].filter(Boolean);
    return l.length ? h`<p id="spesa-mese">${t('Spesa')} · ${l.map((x, i) => h`${i ? ' · ' : ''}${x}`)}</p>` : '';
  } catch { return ''; }
}

// ---- in a dialog ------------------------------------------------------------------------
/**
 * Under the price of a dialog: said, quietly, when with this price the month goes over its budget. `order`: something ordered is not spent
 * yet, and counts with the other orders still to come; `was` is what this one already counts for among them.
 */
export async function overBudget(form, { order = false, was = 0 } = {}) {
  const price = form.elements.prezzo, line = document.createElement('p');
  if (!price || inside.looks) return;
  const s = await get('/stats/budget').catch(() => null);
  if (!s?.budget_mese || !form.isConnected) return;
  line.className = 'nota'; line.dataset.oltre = ''; line.setAttribute('role', 'status'); line.hidden = true;
  // under the fields, so that none of them moves when it is said
  (price.closest('.griglia') ?? price.closest('.f')).after(line);
  const say = () => {
    const n = amount(price.value), day = form.elements.data_acquisizione?.value, others = order ? Math.max(0, s.ordini.impegnato - was) : 0, sum = s.mese.speso + others + (n ?? 0);
    // bought on a day of another month, it is not of this one
    const over = n != null && n > 0 && sum > s.budget_mese && (!day || day.slice(0, 7) === s.mese.nome);
    line.hidden = !over;
    if (over) line.textContent = order ? t('Con questo ordine, la spesa di {m} e gli ordini da ricevere arrivano a {s}: il budget del mese è {b}.', { m: month(s.mese.nome), s: money(sum), b: money(s.budget_mese) })
      : t('Con questo acquisto la spesa di {m} arriva a {s}: il budget del mese è {b}.', { m: month(s.mese.nome), s: money(sum), b: money(s.budget_mese) });
  };
  price.addEventListener('input', say); form.elements.data_acquisizione?.addEventListener('change', say);
  say();
}
