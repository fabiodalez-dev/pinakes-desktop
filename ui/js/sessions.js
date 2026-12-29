// Reading by sittings: how many pages and minutes a day, written by hand or counted by the timer, and how long is left.
import { $, $$, api, ask, count, day, fail, field, get, h, icon, inside, locale, pager, plural, put, sure, t, toast, today, waitFocus } from './lib.js';
import { render } from './app.js';
import { length } from './books.js';
import { bars, wireCharts } from './charts.js';

const HEARD = ['disco', 'dvd', 'audiolibro'];
/** Where one is in an item: what the number counts, and the last one there can be. */
export const point = b => ({ percento: [t('Percentuale'), 100], minuti: [t('Minuto'), b.durata_minuti] }[b.avanzamento_in] ?? [t('Pagina'), b.numero_pagine]);
export const unitField = b => field('avanzamento_in', t('Unità di avanzamento'), b.avanzamento_in ?? 'pagine', { options: [['pagine', t('Pagine')], ['percento', t('Percentuale')], ['minuti', t('Minuti')]] });

/** How long it takes, how long is left, and at whose pace. */
export function howLong(b, d) {
  const T = d.tempo, going = b.stato_lettura === 'in_lettura';
  if (!T?.totale || b.stato_lettura === 'letto' || b.stato_lettura === 'abbandonato') return '';
  const time = length(going ? T.resta : T.totale), n = count(T.pagine_ora);
  if (T.durata) return h`<p id="tempo">${going ? t('Restano {t}.', { t: time }) : t('Dura {t}.', { t: time })}</p>`;
  return h`<p id="tempo">${going ? t('Restano circa {t}.', { t: time }) : t('Si legge in circa {t}.', { t: time })} ${T.stimato ? t('Stima basata su {n} pagine l’ora. Dopo mezz’ora di lettura registrata viene calcolata sul tuo ritmo.', { n }) : T.qui ? plural(T.pagine_ora, 'A {n} pagina l’ora, il tuo passo con questo titolo.', 'A {n} pagine l’ora, il tuo passo con questo titolo.') : plural(T.pagine_ora, 'A {n} pagina l’ora, il tuo passo.', 'A {n} pagine l’ora, il tuo passo.')}</p>`;
}
const much = s => [s.pagine && plural(s.pagine, '{n} pagina', '{n} pagine'), s.minuti && length(s.minuti)].filter(Boolean).join(' · ');

/** The sittings with an item: only once it has been begun, or when there are some. */
export function sittings(b, d) {
  const row = s => h`<li><div><b>${day(s.giorno)}</b> ${much(s)}${s.nota ? h`<p class="testo">${s.nota}</p>` : ''}</div><div class="azioni"><button type="button" class="b ico" data-mod-seduta="${s.id}" aria-label="${t('Modifica')}: ${day(s.giorno)}, ${much(s)}">${icon('matita')}</button><button type="button" class="b ico" data-del-seduta="${s.id}" aria-label="${t('Elimina')}: ${day(s.giorno)}, ${much(s)}">${icon('cestino')}</button></div></li>`;
  const l = d.sedute, on = b.stato_lettura === 'in_lettura';
  if (b.is_desiderata || !on && !l.length) return '';
  const sum = k => l.reduce((a, s) => a + (s[k] || 0), 0), days = [...new Set(l.map(s => s.giorno))].sort(), unit = sum('pagine') ? 'pagine' : 'minuti', last = days.slice(-30);
  return h`<section class="blocco" id="sedute"><div class="testa"><h2>${t('Sessioni')}</h2><div class="azioni">${on ? h`<button type="button" class="b" data-crono>${icon('orologio')}${t('Avvia il cronometro')}</button>` : ''}<button type="button" class="b" data-seduta>${icon('piu')}${t('Aggiungi una sessione')}</button></div></div>
    ${l.length ? h`<p>${t('In tutto: {n}. Giorni: {g}.', { n: much({ pagine: sum('pagine'), minuti: sum('minuti') }), g: count(days.length) })}</p>
      ${days.length > 1 ? bars(unit === 'pagine' ? t('Pagine al giorno') : t('Minuti al giorno'), t('Data'), last.map(x => `${+x.slice(8)}/${+x.slice(5, 7)}`), [[unit === 'pagine' ? t('Pagine') : t('Minuti'), last.map(x => l.filter(s => s.giorno === x).reduce((a, s) => a + (s[unit] || 0), 0))]], last.map(day)) : ''}
      <ul class="righe">${l.slice(0, 6).map(row)}</ul>${l.length > 6 ? h`<details><summary>${t('Le altre sessioni: {n}', { n: count(l.length - 6) })}</summary><ul class="righe">${l.slice(6).map(row)}</ul></details>` : ''}`
    : h`<p>${t('Registra le sessioni di lettura per calcolare il tuo ritmo e il tempo che manca alla fine.')}</p>`}</section>`;
}

/** A sitting written by hand, or the one the timer has just counted. */
function sittingDialog(b, s, seconds) {
  const [name, most] = point(b), pages = !HEARD.includes(b.tipo_media) || s?.pagine;
  return ask({
    title: s ? t('Modifica la sessione') : t('Nuova sessione'),
    body: h`${seconds == null ? '' : h`<p>${b.titolo}</p>`}<div class="griglia">${field('giorno', t('Data'), s?.giorno ?? today(), { type: 'date' })}
      ${s || b.tipo_media === 'disco' ? '' : field('arrivo', t('Sono arrivato a: {u}', { u: name.toLowerCase() }), '', { type: 'number', ph: b.pagina_corrente ?? '', attrs: `min="0" ${most ? `max="${+most}"` : ''}`, help: b.avanzamento_in === 'minuti' ? t('Sposta il segno, e conta i minuti da sé.') : t('Sposta il segno, e conta le pagine da sé.') })}
      ${pages ? field('pagine', t('Pagine lette'), s?.pagine, { type: 'number', attrs: 'min="0"' }) : ''}${field('minuti', t('Minuti'), s?.minuti ?? (seconds == null ? '' : Math.min(1440, Math.max(1, Math.round(seconds / 60)))), { type: 'number', attrs: 'min="0" max="1440"' })}</div>${field('nota', t('Com’è andata'), s?.nota, { area: 1 })}`,
    submit: v => api(s ? 'PUT' : 'POST', s ? `/sessions/${s.id}` : `/books/${b.id}/sessions`, seconds == null ? v : { ...v, cronometro: 1 }),
  });
}
export function wireSittings(el, b, d) {
  wireCharts(el);
  const done = async x => { if (await x) { toast(t('Salvato.')); render(); } };
  $$('[data-crono]', el).forEach(x => x.onclick = () => clock('avvia', b.id));
  $('[data-seduta]', el)?.addEventListener('click', () => done(sittingDialog(b)));
  $$('[data-mod-seduta]', el).forEach(x => x.onclick = () => done(sittingDialog(b, d.sedute.find(s => s.id === +x.dataset.modSeduta))));
  $$('[data-del-seduta]', el).forEach(x => x.onclick = async () => {
    if (!await sure(t('Eliminare questa sessione?'), t('L’operazione non si può annullare.'), t('Elimina'))) return;
    try { await api('DELETE', `/sessions/${x.dataset.delSeduta}`); render(); } catch (e) { fail(e); }
  });
}

/** The sittings behind a number of the habit: of a day, of a period, of one day of the week in it, the newest first, with their sums. */
export async function sittingList(el, q, tabs) {
  const p = Object.fromEntries([['dal', q.get('dal') || q.get('giorno')], ['al', q.get('al') || q.get('giorno')], ['feriale', q.get('feriale')], ['libro', q.get('libro')], ['page', q.get('page')]].filter(x => x[1]));
  const s = await get('/sessions', p), names = [...Array(7)].map((_, i) => new Date(2024, 0, 1 + i, 12).toLocaleDateString(locale, { weekday: 'long' }));
  const to = n => '/statistiche?' + new URLSearchParams(Object.entries({ sedute: 1, ...p, page: '', ...n }).filter(x => x[1]));
  put(el, h`<div class="testa"><div><h1>${t('Sessioni di lettura')}</h1><p>${t('Quelle scritte a mano, quelle del cronometro e quelle segnate leggendo o ascoltando un file.')}</p></div></div>${tabs}
    <form class="barra" id="periodo"><span class="barra" id="date"><label>${t('Dal')} <input type="date" name="dal" value="${p.dal}"></label><label>${t('Al')} <input type="date" name="al" value="${p.al}"></label></span><label><span class="sr">${t('Giorno della settimana')}</span><select name="feriale"><option value="">${t('Ogni giorno della settimana')}</option>${names.map((n, i) => h`<option value="${i + 1}" ${String(i + 1) === p.feriale ? h`selected` : ''}>${n}</option>`)}</select></label>${p.dal || p.al || p.feriale || p.libro ? h`<a class="link" href="#/statistiche?sedute=1">${t('Tutte le sessioni')}</a>` : ''}</form>
    <ul class="cifre"><li><b>${count(s.total)}</b>${plural(s.total, 'sessione', 'sessioni')}</li><li><b>${count(s.giorni)}</b>${plural(s.giorni, 'giorno', 'giorni')}</li>${s.pagine ? h`<li><b>${count(s.pagine)}</b>${plural(s.pagine, 'pagina', 'pagine')}</li>` : ''}${s.minuti ? h`<li><b>${length(s.minuti)}</b>${t('di lettura')}</li>` : ''}</ul>
    ${s.items.length ? h`<div class="tabw"><table class="tab schede"><thead><tr><th>${t('Data')}</th><th>${t('Titolo')}</th><th class="num">${t('Pagine')}</th><th class="num">${t('Tempo')}</th><th>${t('Nota')}</th></tr></thead><tbody>${s.items.map(x => h`<tr><td data-nome="${t('Data')}">${day(x.giorno)}</td><td data-nome="${t('Titolo')}"><a href="#/libro/${x.libro_id}">${x.titolo}</a></td><td class="num" data-nome="${t('Pagine')}">${x.pagine ? count(x.pagine) : ''}</td><td class="num" data-nome="${t('Tempo')}">${x.minuti ? length(x.minuti) : ''}</td><td data-nome="${t('Nota')}">${x.nota}</td></tr>`)}</tbody></table></div>${pager(s)}`
    : h`<div class="vuoto"><h2>${t('Nessuna sessione')}</h2><p>${t('Prova con un altro periodo.')}</p></div>`}`);
  const f = $('#periodo', el);
  // a choice draws the list again, and the keyboard stays on what was chosen
  $$('input, select', f).forEach(x => x.onchange = () => { location.hash = to({ dal: f.dal.value, al: f.al.value, feriale: f.feriale.value }); waitFocus(`#periodo [name=${x.name}]`); });
  $$('.pagine [data-p]', el).forEach(b => b.onclick = () => { location.hash = to({ page: b.dataset.p }); });
}

// ---- the timer: the library counts, this bar shows it on every page ----
let tick;
const face = s => `${Math.floor(s / 3600) ? Math.floor(s / 3600) + ':' : ''}${String(Math.floor(s / 60) % 60).padStart(2, '0')}:${String(s % 60).padStart(2, '0')}`;
async function clock(azione, libro_id) { try { show((await api('POST', '/timer', { azione, libro_id })).cronometro); } catch (e) { fail(e); timer(); } }
function show(c) {
  clearInterval(tick);
  const bar = $('#crono') ?? document.body.appendChild(Object.assign(document.createElement('section'), { id: 'crono' }));
  bar.hidden = !c; document.body.classList.toggle('conta', !!c);
  bar.setAttribute('aria-label', t('Cronometro'));
  if (!c) return put(bar, '');
  const from = Date.now() - c.secondi * 1000, now = () => c.corre ? Math.floor((Date.now() - from) / 1000) : c.secondi;
  const kept = bar.contains(document.activeElement);
  put(bar, h`<a href="#/libro/${c.libro.id}">${c.libro.titolo}</a><b role="timer">${face(now())}</b><button type="button" class="b" data-c="${c.corre ? 'pausa' : 'riprendi'}">${c.corre ? t('Pausa') : t('Riprendi')}</button><button type="button" class="b" data-c="ferma">${t('Ferma e segna')}</button><button type="button" class="b ico" data-c="butta" aria-label="${t('Butta via il conteggio')}" title="${t('Butta via il conteggio')}">${icon('x')}</button>`);
  if (kept) $('[data-c]', bar).focus();
  if (c.corre) tick = setInterval(() => { $('b', bar).textContent = face(now()); }, 1000);
  $$('[data-c]', bar).forEach(x => x.onclick = async () => {
    const what = x.dataset.c;
    if (what === 'butta') { if (await sure(t('Buttare via il conteggio?'), t('La sessione in corso non verrà segnata.'), t('Butta via'))) clock('butta'); return; }
    if (what !== 'ferma') return clock(what);
    // the clock stands still while one writes; giving up the dialog leaves it so
    const s = now();
    if (c.corre) await clock('pausa');
    if (await sittingDialog(c.libro, null, s)) { toast(t('Salvato.')); await timer(); render(); }
  });
}
/** Asks the library whether the timer is going: when the program opens, and after something else may have stopped it. */
export const timer = async () => { if (!inside.looks || inside.name) show((await get('/timer').catch(() => ({}))).cronometro); };
