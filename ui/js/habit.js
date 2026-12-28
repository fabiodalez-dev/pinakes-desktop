// The habit of every day: today against the goal and the days in a row on the overview, the calendar of the last weeks among the figures of reading.
// Every number leads to the sittings it counts. Nothing here cheers or scolds: a run that ends is another number.
import { $, api, ask, count, day, fail, field, get, h, icon, inside, locale, plural, put, t, toast, undoable, waitFocus } from './lib.js';
import { bars, frame, spoken, wide } from './charts.js';
import { todayCard, todayChoice, wireToday, wireTodayChoice } from './today.js';

const HEARD = ['disco', 'dvd', 'audiolibro'];
/** The list of sittings a number counts: of a day, of a period, of one day of the week in it. */
export const sittingsOf = q => '#/statistiche?' + new URLSearchParams({ sedute: 1, ...q });
const units = () => [['pagine', t('Pagine')], ['minuti', t('Minuti')]];
/** «24 pagine», «20 minuti». */
const much = (n, unit) => unit === 'minuti' ? plural(n, '{n} minuto', '{n} minuti') : plural(n, '{n} pagina', '{n} pagine');
/** What today has, against its goal when there is one. */
const todayLine = hb => { const n = hb.oggi.fatto, g = hb.meta, a = count(n); return !g ? (hb.unita === 'minuti' ? plural(n, 'Oggi: {n} minuto', 'Oggi: {n} minuti') : plural(n, 'Oggi: {n} pagina', 'Oggi: {n} pagine'))
  : g.unita === 'minuti' ? plural(g.quanto, 'Oggi: {a} di {n} minuto', 'Oggi: {a} di {n} minuti', { a }) : plural(g.quanto, 'Oggi: {a} di {n} pagina', 'Oggi: {a} di {n} pagine', { a }); };
/** What is left of the goal of today, in the words of the reminder. */
const left = hb => !hb.oggi.manca ? t('Meta di oggi raggiunta') : hb.meta.unita === 'minuti' ? plural(hb.oggi.manca, 'Oggi manca {n} minuto', 'Oggi mancano {n} minuti') : plural(hb.oggi.manca, 'Oggi manca {n} pagina', 'Oggi mancano {n} pagine');
const line = hb => hb.meta ? h`<progress class="filo" max="${hb.meta.quanto}" value="${Math.min(hb.oggi.fatto, hb.meta.quanto)}" aria-label="${left(hb)}"></progress>` : '';
/** A sitting that says only the other unit is reckoned at the pace of who reads: the number says so. */
const rough = hb => hb.oggi.circa ? h`<p class="nota">${hb.unita === 'minuti' ? t('I minuti di oggi sono in parte stimati dalle pagine, al ritmo di lettura.') : t('Le pagine di oggi sono in parte stimate dai minuti, al ritmo di lettura.')}</p>` : '';
const run = hb => { const s = hb.serie, words = plural(s.giorni, '{n} giorno di fila', '{n} giorni di fila'); return s.giorni ? h`<a class="link" href="${sittingsOf({ dal: s.dal, al: s.al })}">${words}</a>` : words; };

/** The goal of every day, and the hour of the reminder for who keeps the library. */
const goalDialog = hb => ask({
  title: t('Meta di ogni giorno'),
  body: h`<div class="griglia">${field('quanto', t('Quanto al giorno'), hb.meta?.quanto ?? '', { type: 'number', attrs: 'min="0" max="2000"', help: t('Vuoto: nessuna meta.') })}${field('unita', t('Unità'), hb.meta?.unita ?? hb.unita, { options: units() })}</div>
    ${hb.ricorda ? field('promemoria', t('Promemoria alle'), hb.promemoria ?? '', { type: 'time', help: t('A quell’ora, se la meta del giorno non è ancora raggiunta, compare tra gli avvisi; arriva anche come notifica del computer, se sono accese nelle Impostazioni. Vuoto: nessun promemoria.') }) : ''}`,
  submit: v => api('PUT', '/reading/habit', v),
});

// ---- the overview ------------------------------------------------------------------
let last = null;
/** The card of who is using the program. With no goal and nothing read it is not there. */
function habitCard(hb, reading) {
  if (!hb.meta && !hb.letto) return '';
  const unit = hb.meta?.unita ?? hb.unita, first = reading[0];
  return h`<section class="riquadro" id="abitudine" aria-labelledby="abitudine-t"><div class="testa"><h2 id="abitudine-t">${t('Lettura quotidiana')}</h2><a class="link" href="#/statistiche/letture">${t('Calendario e medie')}</a></div>
    <p class="oggi"><a class="link" href="${sittingsOf({ giorno: hb.oggi.giorno })}">${todayLine(hb)}</a> · ${run(hb)}</p>${line(hb)}${rough(hb)}
    ${first ? h`<form class="svelta"><label for="svelta-n">${t('Aggiungi la lettura di oggi')}</label>
      ${reading.length > 1 ? h`<select name="libro" aria-label="${t('Titolo')}">${reading.map(b => h`<option value="${b.id}">${b.titolo}</option>`)}</select>` : h`<input type="hidden" name="libro" value="${first.id}"><span>${first.titolo}</span>`}
      <input id="svelta-n" name="n" type="number" min="1" max="${unit === 'minuti' ? 1440 : 20000}" required><select name="unita" aria-label="${t('Unità')}">${units().map(([k, l]) => h`<option value="${k}" ${k === (HEARD.includes(first.tipo_media) ? 'minuti' : unit) ? h`selected` : ''}>${l}</option>`)}</select>
      <button class="b">${icon('piu')}${t('Aggiungi')}</button></form>` : ''}
    ${hb.meta ? h`<button type="button" class="link" data-meta>${t('Cambia la meta')}</button>` : h`<p>${t('Una meta al giorno, in pagine o in minuti.')} <button type="button" class="link" data-meta>${t('Scegli una meta')}</button></p>`}</section>`;
}
/** The two cards of the day, side by side where there is room: neither is there when it has nothing to say, and a library that does not answer leaves the page as it was. */
export async function daily(reading) {
  // the phones of the house do not have these addresses
  if (inside.is) return '';
  const [hb, day_] = await Promise.all([get('/reading/habit').catch(() => null), todayCard().catch(() => '')]);
  last = hb;
  const mine = hb ? habitCard(hb, reading) : '';
  return mine || day_ ? h`<div class="giornata">${mine}${day_}</div>` : '';
}
/** `again` draws the page once more: after a sitting, its undoing, a new goal. */
export function wireDaily(el, again, reading = []) {
  wireToday(el);
  const box = $('#abitudine', el), f = box && $('form', box);
  if (!box) return;
  $('[data-meta]', box).onclick = async () => { if (await goalDialog(last)) { toast(t('Salvato.')); again(); waitFocus('#abitudine [data-meta]'); } };
  if (!f) return;
  // what is heard is counted in minutes, the rest in the unit of the goal
  if (f.libro.options) f.libro.onchange = () => { f.unita.value = HEARD.includes(reading.find(b => b.id === +f.libro.value)?.tipo_media) ? 'minuti' : last.meta?.unita ?? last.unita; };
  f.onsubmit = async e => {
    e.preventDefault();
    if (!f.reportValidity()) return;
    try {
      const { id } = await api('POST', `/books/${f.libro.value}/sessions`, { [f.unita.value]: +f.n.value });
      // the way back waits a while: by then the page may be another one, which is not drawn over
      undoable(t('Sessione aggiunta.'), [['DELETE', `/sessions/${id}`]], () => { if (el.current?.() ?? true) again(); });
      again(); waitFocus('#svelta-n');
    } catch (x) { fail(x); }
  };
}

// ---- among the figures of reading ----------------------------------------------------
const iso = d => new Date(d - d.getTimezoneOffset() * 6e4).toISOString().slice(0, 10), at = s => new Date(s + 'T12:00'), plus = (s, n) => { const d = at(s); d.setDate(d.getDate() + n); return iso(d); };
/** The days of the week, Monday first as the core counts them: the short name and the whole one. */
const weekdays = () => [...Array(7)].map((_, i) => { const d = new Date(2024, 0, 1 + i, 12); return [d.toLocaleDateString(locale, { weekday: 'short' }), d.toLocaleDateString(locale, { weekday: 'long' })]; });

/** The last weeks, a column each, Monday on top. A day that counts is a full square, one read under its goal an empty one; the more was read the larger it is. */
function calendar(hb) {
  const days = new Map(hb.giorni.map(d => [d.giorno, d])), names = weekdays(), weeks = [], unit = hb.unita, name = unit === 'minuti' ? t('Minuti letti ogni giorno, ultime 26 settimane') : t('Pagine lette ogni giorno, ultime 26 settimane');
  for (let d = hb.dal; d <= hb.al; d = plus(d, 7)) weeks.push([...Array(7)].map((_, i) => plus(d, i)).filter(x => x <= hb.al));
  const W = wide(), L = 38, T = 20, s = Math.min(24, (W - L) / weeks.length), H = T + 7 * s + 2, top = Math.max(1, ...hb.giorni.map(d => d.fatto));
  const tip = d => `${at(d).toLocaleDateString(locale, { weekday: 'short', day: 'numeric', month: 'short', year: 'numeric' })}: ${days.has(d) ? (days.get(d).circa ? '≈ ' : '') + much(days.get(d).fatto, unit) : t('niente')}`;
  // the name of a month stands over the week its first day is in, when there is room for it
  let said = -9;
  const body = h`${names.map(([short], i) => i % 2 ? '' : h`<text x="0" y="${(T + s * (i + 0.5) + 4).toFixed(1)}">${short}</text>`)}
    ${weeks.map((w, k) => { const first = w.find(d => d.endsWith('-01')) ?? (k ? null : w[0]); if (!first || k - said < 3) return ''; said = k; return h`<text x="${(L + s * k).toFixed(1)}" y="12">${at(first).toLocaleDateString(locale, { month: 'short' })}</text>`; })}
    ${weeks.map((w, k) => w.map((d, i) => { const x = days.get(d), cx = L + s * (k + 0.5), cy = T + s * (i + 0.5);
      if (!x) return h`<circle class="niente" cx="${cx.toFixed(1)}" cy="${cy.toFixed(1)}" r="1.3"><title>${tip(d)}</title></circle>`;
      const side = Math.max(5, (s - 3) * (0.45 + 0.55 * Math.sqrt(x.fatto / top)));
      return h`<rect class="${x.conta ? 's0' : 'poco'}" data-vai="${sittingsOf({ giorno: d })}" x="${(cx - side / 2).toFixed(1)}" y="${(cy - side / 2).toFixed(1)}" width="${side.toFixed(1)}" height="${side.toFixed(1)}" rx="2"><title>${tip(d)}</title></rect>`; }))}`;
  const cell = d => { const x = days.get(d); return x ? h`<a href="${sittingsOf({ giorno: d })}">${x.circa ? '≈ ' : ''}${count(x.fatto)}</a>` : ''; };
  const under = hb.giorni.some(d => !d.conta), about = hb.giorni.some(d => d.circa);
  return h`${frame(name, spoken(name, hb.giorni.map(d => [day(d.giorno), d.fatto])), W, H, body, [t('Settimana dal'), ...names.map(n => n[1])], weeks.map(w => [day(w[0]), ...[...Array(7)].map((_, i) => w[i] ? cell(w[i]) : '')]), weeks.map(w => sittingsOf({ dal: w[0], al: w.at(-1) })))}
    <p class="nota">${under ? t('Quadrato pieno: la meta del giorno è stata raggiunta. Quadrato vuoto: è stato letto meno della meta. Più è grande, più è stato letto.') : t('Un quadrato per ogni giorno di lettura: più è grande, più è stato letto.')}${about ? ' ' + t('≈: stima da sessioni scritte nell’altra unità.') : ''}</p>`;
}

/** The part of the figures of reading that is of every day: today, the runs, the calendar, the days of the week. */
export async function habitSection() {
  const hb = last = await get('/reading/habit'), g = hb.meta, names = weekdays(), unit = hb.unita, r = hb.record;
  const head = h`<div class="testa"><h2>${t('Lettura quotidiana')}</h2><button type="button" class="b" data-meta>${g ? t('Cambia la meta') : t('Scegli una meta')}</button></div>`;
  const said = h`<p>${g ? `${g.unita === 'minuti' ? plural(g.quanto, 'Meta: {n} minuto al giorno.', 'Meta: {n} minuti al giorno.') : plural(g.quanto, 'Meta: {n} pagina al giorno.', 'Meta: {n} pagine al giorno.')}${hb.promemoria ? ' ' + t('Promemoria alle {o}.', { o: hb.promemoria }) : ''}` : t('Senza una meta conta ogni giorno in cui è stato letto qualcosa. Con una meta, in pagine o in minuti, conta il giorno in cui è raggiunta.')}</p>`;
  if (!hb.letto) return h`<section class="sez parte quotidiana" id="abitudine">${head}${said}</section>`;
  const fact = (n, words, href, more) => h`<li>${href ? h`<a href="${href}"><b>${n}</b>${words}</a>` : h`<b>${n}</b>${words}`}${more ? h`<small>${more}</small>` : ''}</li>`;
  return h`<section class="sez parte quotidiana" id="abitudine">${head}
    <ul class="cifre">${fact(count(hb.oggi.fatto), unit === 'minuti' ? plural(hb.oggi.fatto, 'minuto, oggi', 'minuti, oggi') : plural(hb.oggi.fatto, 'pagina, oggi', 'pagine, oggi'), sittingsOf({ giorno: hb.oggi.giorno }))}
      ${fact(count(hb.serie.giorni), plural(hb.serie.giorni, 'giorno di fila', 'giorni di fila'), hb.serie.giorni && sittingsOf({ dal: hb.serie.dal, al: hb.serie.al }))}
      ${fact(count(r.giorni), plural(r.giorni, 'giorno, la serie più lunga', 'giorni, la serie più lunga'), r.giorni && sittingsOf({ dal: r.dal, al: r.al }), r.giorni ? `${day(r.dal)} – ${day(r.al)}` : '')}</ul>
    ${line(hb)}${said}${rough(hb)}
    ${hb.giorni.length ? h`${calendar(hb)}
    <h3>${t('In media, per giorno della settimana')}</h3>${bars(unit === 'minuti' ? t('Minuti in media per giorno della settimana') : t('Pagine in media per giorno della settimana'), t('Giorno della settimana'), names.map(n => n[0]), [[unit === 'minuti' ? t('Minuti') : t('Pagine'), hb.feriali.map(w => w.media)]], names.map(n => n[1]), hb.feriali.map(w => w.letti ? sittingsOf({ dal: hb.medie_dal, al: hb.al, feriale: w.n }) : ''))}
    <p class="nota">${t('Medie su tutti i giorni dal {d}, anche quelli senza lettura.', { d: day(hb.medie_dal) })}</p>` : ''}</section>`;
}
export const wireHabit = (el, again) => { const b = $('#abitudine [data-meta]', el); if (b) b.onclick = async () => { if (await goalDialog(last)) { toast(t('Salvato.')); again(); waitFocus('#abitudine [data-meta]'); } }; };

// ---- the settings --------------------------------------------------------------------
/** What each one chooses for their days: the goal with its reminder, and whether the overview has «In questo giorno». */
export async function overviewChoices(box, c) {
  const [hb, d] = await Promise.all([get('/reading/habit'), get('/overview/today')]);
  put(box, h`<form novalidate><div class="griglia">${field('quanto', t('Quanto al giorno'), hb.meta?.quanto ?? '', { type: 'number', attrs: 'min="0" max="2000"', help: t('Vuoto: nessuna meta.') })}${field('unita', t('Unità'), hb.meta?.unita ?? hb.unita, { options: units() })}
      ${hb.ricorda ? field('promemoria', t('Promemoria alle'), hb.promemoria ?? '', { type: 'time', help: t('A quell’ora, se la meta del giorno non è ancora raggiunta, compare tra gli avvisi; arriva anche come notifica del computer, se sono accese nelle Impostazioni. Vuoto: nessun promemoria.') }) : ''}</div>
    <div class="azioni"><button class="b p">${icon('spunta')}${t('Salva')}</button></div></form>
    <div role="group" aria-labelledby="carte-giorno"><h3 id="carte-giorno">${t('Nella panoramica')}</h3><div class="spunte">${todayChoice(d)}</div></div>`);
  const f = $('form', box);
  let kept = hb.meta?.quanto ?? '';
  c.written(f, async v => { await api('PUT', '/reading/habit', { ...v, unita: f.unita.value }); kept = v.quanto; }, { whole: true });
  // the unit is a choice, kept as it is made: of the goal there is, not of a number still being written
  c.instant(f.unita, v => api('PUT', '/reading/habit', { unita: v, quanto: kept }));
  wireTodayChoice(box, c);
}
