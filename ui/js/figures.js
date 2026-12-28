// The figures: what the collection is made of, what came in and what it cost, the loans, the series, what is missing. Every number leads to the things it counts.
import { $, count, day, fail, get, h, icon, inside, kindName, kindOptions, locale, money, plural, put, save, STATES, t, toast, today, waitFocus } from './lib.js';
import { go } from './app.js';
import { bars, wireCharts } from './charts.js';
import { finger } from './books.js';

/** What a record can lack: each is a filter of the collection. */
export const GAPS = { senza_isbn: 'Senza ISBN', senza_autore: 'Senza autore', senza_editore: 'Senza editore', senza_anno: 'Senza anno', senza_genere: 'Senza genere', senza_lingua: 'Senza lingua', senza_dewey: 'Senza classe Dewey', senza_descrizione: 'Senza descrizione' };
export const tabs = k => h`<nav class="chips" id="capitoli" aria-label="${t('Statistiche')}">${[['', t('Collezione')], ['letture', t('Letture')], ['resoconto', t('Resoconto')], ['arrivi', t('Arrivi e spese')], ['spesa', t('Spesa e budget')], ['prestiti', t('Prestiti')], ['collane', t('Collane')], ['schede', t('Schede da completare')]].map(([x, l]) => h`<a class="b ${x === k ? 'p' : ''}" href="#/statistiche${x && '/' + x}" ${x === k ? h`aria-current="page"` : ''}>${l}</a>`)}</nav>`;
const query = o => new URLSearchParams(Object.entries(o).filter(([, v]) => v !== '' && v != null));
const share = (n, all) => all ? new Intl.NumberFormat(locale, { style: 'percent', maximumFractionDigits: n / all < 0.01 ? 1 : 0 }).format(n / all) : '';

export async function figures(el, m, q) {
  const k = m[1] || '';
  if (k === 'resoconto') return (await import('./review.js')).review(el, q, tabs(k));
  if (!k && q.has('sedute')) return (await import('./sessions.js')).sittingList(el, q, tabs('letture'));
  if (k === 'spesa') return (await import('./budget.js')).budget(el, q, tabs(k));
  // the reading of a year had this address before it had a page of its own
  if (!k && q.get('anno')) return (await import('./rest.js')).stats(el, m, q);
  const y = +today().slice(0, 4), p = { dal: q.get('dal') || '', al: q.get('al') || '', media: q.get('media') || '' }, loans = k === 'prestiti', still = k === 'collane';
  const span = loans ? { dal: p.dal, al: p.al } : { entrati_da: p.dal, entrati_a: p.al }, base = { ...span, media: p.media };
  const s = await get(loans ? '/stats/loans' : '/stats/collection', query(still ? {} : base)), T = s.totali;
  // what left in the same period stands beside what came in
  const out = k === 'arrivi' && !inside.looks ? await (await import('./left.js')).leftFigures({ dal: p.dal, al: p.al, media: p.media }, bars) : '';
  // the days of a row stand in the place of the ones of the page
  const to = q_ => loans ? '#/prestiti?' + query({ stato: 'tutti', ...base, ...q_ }) : '#/libri?' + query({ ...base, ...q_ });
  const list = (x, name = r => r.nome, all) => { const top = Math.max(1, ...x.righe.map(r => r.n)), more = x.in_tutto - x.righe.length;
    return h`<ul class="barre">${x.righe.map(r => h`<li><span><a class="link" href="${to(r.q)}">${name(r)}</a></span><i style="width:${r.n / top * 100}%"></i><span ${all ? h`title="${share(r.n, all)}"` : ''}>${count(r.n)}</span></li>`)}${x.senza ? h`<li class="senza-dato"><span><a class="link" href="${to(x.senza.q)}">${t('Non indicato')}</a></span><i style="width:${Math.min(1, x.senza.n / top) * 100}%"></i><span>${count(x.senza.n)}</span></li>` : ''}</ul>${more > 0 ? h`<p class="nota">${t('E altri {n}.', { n: count(more) })}</p>` : ''}`; };
  const box = (title, x, name) => x.righe.length ? h`<section><h3>${title}</h3>${list(x, name, T?.titoli ?? T?.n)}</section>` : '';
  const part = (title, ...l) => l.some(Boolean) ? h`<section class="sez parte"><h2>${title}</h2><div class="duecol">${l}</div></section>` : '';
  const fact = (n, words, href) => h`<li>${href ? h`<a href="${href}"><b>${n}</b>${words}</a>` : h`<b>${n}</b>${words}`}</li>`;
  const year = n => ({ dal: `${n}-01-01`, al: `${n}-12-31` }), back = n => { const d = new Date(); d.setFullYear(d.getFullYear() - n); d.setDate(d.getDate() + 1); return new Date(d - d.getTimezoneOffset() * 6e4).toISOString().slice(0, 10); };
  const spans = [['', t('Da sempre'), {}], ['anno', t('Quest’anno'), year(y)], ['prima', t('L’anno scorso'), year(y - 1)], ['mesi', t('Ultimi 12 mesi'), { dal: back(1), al: today() }]], chosen = spans.find(x => (x[2].dal ?? '') === p.dal && (x[2].al ?? '') === p.al)?.[0] ?? 'mie';
  const PAGES = {
    '': () => T.titoli ? h`<ul class="cifre">${fact(count(T.titoli), plural(T.titoli, 'titolo', 'titoli'), to({}))}${fact(count(T.copie), plural(T.copie, 'copia', 'copie'))}${T.pagine ? fact(count(T.pagine), t('pagine')) : ''}${T.votati ? fact(money(T.voto), t('voto medio, su {n}', { n: count(T.votati) }), to({ voto: 0.5 })) : ''}${T.valore ? fact(money(T.valore), t('valore stimato')) : ''}</ul>
      ${part(t('Composizione'), box(t('Tipo'), s.tipi, r => kindName(r.nome)), box(t('Stato di lettura'), s.stati, r => t(STATES[r.nome] || r.nome)), box(t('Generi'), s.generi), box(t('Classi Dewey'), s.dewey))}
      ${s.decenni.righe.length ? h`<section class="sez parte"><h2>${t('Anni di pubblicazione')}</h2>${decades(s.decenni, to)}</section>` : ''}
      ${part(t('Autori, editori e lingue'), box(t('Autori più presenti'), s.autori), box(t('Editori'), s.editori), box(t('Lingue'), s.lingue))}
      ${part(t('Posizione'), box(t('Scaffali'), s.scaffali))}` : '',
    arrivi: () => T.titoli || out ? h`${T.titoli ? arrivals(s, to, fact) : ''}${out}` : '',
    prestiti: () => T.n ? h`<ul class="cifre">${fact(count(T.n), t('prestiti'), to({}))}${fact(count(T.aperti), t('attualmente fuori'), to({ stato: 'aperti' }))}${fact(count(T.scaduti), t('scaduti'), to({ stato: 'scaduti' }))}${fact(count(T.tardi), t('tornati tardi'), to({ stato: 'tardi' }))}${T.durata != null ? fact(new Intl.NumberFormat(locale, { maximumFractionDigits: 1 }).format(T.durata), t('giorni fuori, in media')) : ''}${T.rinnovi ? fact(count(T.rinnovi), t('proroghe')) : ''}</ul>
      <section class="sez parte"><h2>${t('Mese per mese')}</h2>${byMonth(s.mesi, t('Prestiti, mese per mese'), t('Prestiti'), to)}</section>
      ${part(t('Titoli, persone e tipi'), box(t('Titoli più prestati'), s.titoli), box(t('Persone con più prestiti'), s.persone), box(t('Prestiti per tipo'), s.tipi, r => kindName(r.nome)))}` : '',
    collane: () => s.collane.some(x => x.in_casa || x.numeri) ? seriesTable(s.collane) : '',
    schede: () => T.titoli ? h`<p>${t('Schede con dati mancanti. Ogni riquadro apre l’elenco corrispondente.')} <a class="link" href="#/sistemare">${t('Da sistemare')}</a></p><br><ul class="mancanze">${s.schede.map(x => h`<li><a href="${to(x.q)}" class="${x.n ? '' : 'zero'}"><b>${count(x.n)}</b><span>${({ senza_copertina: () => t('Senza copertina'), senza_posizione: () => t('Senza posizione'), da_ricontrollare: () => t('Da ricontrollare') }[x.id] ?? (() => t(GAPS[x.id])))()}</span><progress max="${T.titoli}" value="${T.titoli - x.n}" aria-hidden="true"></progress><small>${t('{n} complete', { n: share(T.titoli - x.n, T.titoli) })}</small></a></li>`)}</ul>` : '',
  };
  const body = PAGES[k]();
  put(el, h`<div class="testa"><div><h1>${t('Statistiche')}</h1><p>${loans ? t('Prestiti usciti nel periodo scelto.') : still ? t('Completezza e lettura di ogni collana.') : t('Elementi entrati nel periodo scelto. Ogni numero apre l’elenco corrispondente.')}</p></div><div class="azioni">${inside.is ? '' : h`<button type="button" class="b" id="numeri-file">${icon('file')}${t('Esporta i numeri')}</button>`}<button type="button" class="b" id="stampa">${icon('foglio')}${t('Stampa')}</button></div></div>${tabs(k)}
    ${still ? '' : h`<form class="barra" id="periodo"><label><span class="sr">${t('Periodo')}</span><select name="periodo">${spans.map(([v, l]) => h`<option value="${v}" ${v === chosen ? h`selected` : ''}>${l}</option>`)}<option value="mie" ${chosen === 'mie' ? h`selected` : ''}>${t('Date a scelta')}</option></select></label><span class="barra" id="date" ${chosen === 'mie' ? '' : h`hidden`}><label>${t('Dal')} <input type="date" name="dal" value="${p.dal}"></label><label>${t('Al')} <input type="date" name="al" value="${p.al}"></label></span><label><span class="sr">${t('Tipo')}</span><select name="media"><option value="">${t('Tutto')}</option>${kindOptions().map(([v, l]) => h`<option value="${v}" ${v === p.media ? h`selected` : ''}>${l}</option>`)}</select></label></form><p class="solo-stampa">${[p.dal && t('Dal {n}', { n: day(p.dal) }), p.al && t('Fino al {n}', { n: day(p.al) }), p.media && kindName(p.media)].filter(Boolean).join(' · ')}</p>`}
    ${body || h`<div class="vuoto"><h2>${t('Nessun dato')}</h2><p>${still ? t('Compaiono qui le collane con almeno un volume.') : t('Prova con un altro periodo.')}</p></div>`}`);
  wireCharts(el);
  $('#stampa', el).onclick = () => window.print();
  $('#numeri-file', el)?.addEventListener('click', () => save('/export/stats?' + query({ formato: 'csv', entrati_da: p.dal, entrati_a: p.al, media: p.media })).then(ok => { if (ok) toast(t('File esportato.')); }, fail));
  const f = $('#periodo', el);
  if (!f) return;
  // The two dates are a period together, and each is written a digit at a time: Chromium tells of a change at every one, the year 0002 at the first digit of 2024.
  // They count whole and with a year of four digits, at Enter or when the keyboard leaves them (chosen from the calendar, at once), and never under a click that has begun.
  const at = location.hash, lift = finger(el), pair = $('#date', f), whole = i => i.validity.valid && !(i.value && parseInt(i.value, 10) < 1000);
  let typed = false;
  const dates = async to => {
    await lift();
    if (location.hash !== at || !whole(f.dal) || !whole(f.al) || f.dal.value === p.dal && f.al.value === p.al) return;
    go(`/statistiche${k && '/' + k}?` + query({ dal: f.dal.value, al: f.al.value, media: f.media.value })); if (to) waitFocus(`#periodo [name=${to}]`);
  };
  pair.onkeydown = e => { if (e.key === 'Enter') { e.preventDefault(); dates(e.target.name); } else typed = true; };
  f.addEventListener('focusout', e => {
    const into = f.contains(e.relatedTarget) ? e.relatedTarget : null;
    if (pair.contains(into)) return;
    typed = false;
    // a list of the bar opened with a click: the dates go with what is chosen in it, or when the bar is left
    if (into && lift()) return;
    dates(into?.name ?? (document.activeElement === e.target ? e.target.name : ''));
  });
  f.onchange = e => {
    const n = e.target.name, span_ = spans.find(x => x[0] === f.periodo.value)?.[2];
    if (n === 'periodo' && !span_) { pair.hidden = false; f.dal.focus(); return; }
    if (e.target.type === 'date') { if (!typed && document.activeElement === e.target) dates(n); return; }
    go(`/statistiche${k && '/' + k}?` + query({ ...(n === 'periodo' ? span_ : whole(f.dal) && whole(f.al) ? { dal: f.dal.value, al: f.al.value } : { dal: p.dal, al: p.al }), media: f.media.value })); waitFocus(`#periodo [name=${n}]`);
  };
}
/** The decades with nothing between two others stay, or the drawing would lie; before the last hundred and fifty years they are too many. */
function decades(x, to) {
  const all = x.righe.map(r => ({ from: r.q.anno_da, ...r })), end = all.at(-1).from, near = all.filter(r => r.from > end - 150), old = all.filter(r => r.from <= end - 150), l = [];
  for (let d = near[0].from; d <= end; d += 10) l.push(all.find(r => r.from === d) ?? { from: d, n: 0, nome: `${d}–${d + 9}` });
  if (old.length) l.unshift({ from: 0, n: old.reduce((a, r) => a + r.n, 0), nome: t('Prima del {n}', { n: near[0].from }), q: { anno_a: near[0].from - 1 }, breve: '<' + near[0].from });
  return h`${bars(t('Titoli per decennio'), t('Decennio'), l.map(r => r.breve ?? r.from), [[t('Titoli'), l.map(r => r.n)]], l.map(r => r.nome), l.map(r => r.q && to(r.q)))}${x.senza ? h`<p class="nota"><a class="link" href="${to(x.senza.q)}">${t('Senza un anno: {n}', { n: count(x.senza.n) })}</a></p>` : ''}`;
}
/** The last two years at most, a month after the other, also the ones with nothing. */
function byMonth(rows, name, unit, to) {
  const at = new Map(rows.map(r => [r.nome, r])), end = rows.at(-1).nome, months = [];
  for (let [y, m] = end.split('-').map(Number), i = 0; i < (innerWidth < 600 ? 12 : 24); i++) { months.unshift(`${y}-${String(m).padStart(2, '0')}`); if (months[0] <= rows[0].nome) break; if (!--m) { m = 12; y--; } }
  const word = (x, month, year) => new Date(x + '-15T12:00').toLocaleDateString(locale, { month, ...(year ? { year } : {}) });
  return bars(name, t('Mese'), months.map((x, i) => word(x, 'short', x.endsWith('-01') || !i ? '2-digit' : '')), [[unit, months.map(x => at.get(x)?.n ?? 0)]], months.map(x => word(x, 'long', 'numeric')), months.map(x => at.has(x) && to(at.get(x).q)));
}
function arrivals(s, to, fact) {
  const T = s.totali, every = s.arrivi_anno.filter(r => /^\d{4}$/.test(r.nome)), at = new Map(every.map(r => [+r.nome, r])), end = +every.at(-1)?.nome, l = Array.from({ length: end - +every[0]?.nome + 1 || 0 }, (_, i) => at.get(end - i) ?? { nome: String(end - i), n: 0, speso: 0 }).slice(0, innerWidth < 600 ? 8 : 15).reverse(), paid = l.some(r => r.speso);
  return h`<ul class="cifre">${fact(count(T.titoli), t('titoli entrati'), to({}))}${T.con_prezzo ? h`${fact(money(T.speso), t('spesi, per i titoli con un prezzo'), to({ con_prezzo: 1 }))}${fact(money(T.speso / T.con_prezzo), t('in media per titolo'))}` : ''}</ul>
    <section class="sez parte"><h2>${t('Entrati, anno per anno')}</h2>${bars(t('Titoli entrati per anno'), t('Anno'), l.map(r => r.nome), [[t('Titoli'), l.map(r => r.n)]], l.map(r => r.nome), l.map(r => r.q && to(r.q)))}</section>
    <section class="sez parte"><h2>${t('Gli ultimi mesi')}</h2>${byMonth(s.arrivi_mese, t('Titoli entrati per mese'), t('Titoli'), to)}</section>
    <section class="sez parte"><h2>${t('Spesa')}</h2>${paid ? bars(t('Spesa per anno'), t('Anno'), l.map(r => r.nome), [[t('Spesa'), l.map(r => Math.round(r.speso))]], l.map(r => r.nome), l.map(r => r.con_prezzo ? to({ ...r.q, con_prezzo: 1 }) : '')) : h`<p>${t('La spesa si calcola dal prezzo indicato nelle schede.')}</p>`}${paid ? h`<div class="tabw"><table class="tab" id="spese"><thead><tr><th>${t('Anno')}</th><th class="num">${t('Titoli')}</th><th class="num">${t('Con un prezzo')}</th><th class="num">${t('Spesa')}</th></tr></thead><tbody>${[...every].reverse().map(r => h`<tr><td><a href="${to(r.q)}">${r.nome}</a></td><td class="num">${count(r.n)}</td><td class="num">${r.con_prezzo ? h`<a href="${to({ ...r.q, con_prezzo: 1 })}">${count(r.con_prezzo)}</a>` : 0}</td><td class="num">${money(r.speso)}</td></tr>`)}</tbody></table></div>` : ''}</section>
    <p class="nota">${t('Vale la data di acquisto; se manca, quella di inserimento della scheda.')}</p>`;
}
function seriesTable(l) {
  // one that only holds others has no volumes to count
  l = l.filter(x => x.in_casa || x.numeri).sort((a, b) => b.mancano - a.mancano || b.in_casa - a.in_casa);
  const owned = x => {
    if (x.stima_fino_a) return h`<small>${t('{n} su {m}', { n: count(x.numeri_stimati - x.mancano), m: count(x.numeri_stimati) })} · ${t('Stima')}</small>`;
    if (!x.numeri) return h`<small>${count(x.in_casa)}</small>`;
    return h`<progress max="${x.numeri}" value="${x.presenti}" aria-hidden="true"></progress><small>${t('{n} su {m}', { n: count(x.presenti), m: count(x.numeri) })}${x.parziale ? ' · ' + t('Stima') : ''}</small>`;
  };
  const whole = l.filter(x => x.numeri && !x.parziale && !x.mancano).length, gaps = l.filter(x => x.mancano).length;
  return h`<ul class="cifre"><li><a href="#/collane?stato=complete"><b>${count(whole)}</b>${t('senza mancanze')}</a></li><li><a href="#/collane?stato=incomplete"><b>${count(gaps)}</b>${t('con numeri mancanti')}</a></li><li><a href="#/collane?stato=finite"><b>${count(l.filter(x => x.in_casa && x.finiti === x.in_casa).length)}</b>${t('finite')}</a></li></ul>
    <div class="tabw"><table class="tab"><thead><tr><th>${t('Collana')}</th><th>${t('In casa')}</th><th>${t('Finiti')}</th><th class="num">${t('Mancano')}</th></tr></thead><tbody>${l.map(x => h`<tr><td><a href="#/serie/${x.id}">${x.nome}</a>${x.conclusa ? h`<br><small>${t('conclusa')}</small>` : ''}</td><td><span class="misura">${owned(x)}</span></td><td><span class="misura">${x.in_casa ? h`<progress max="${x.in_casa}" value="${x.finiti}" aria-hidden="true"></progress>` : ''}<small>${t('{n} su {m}', { n: count(x.finiti), m: count(x.in_casa) })}</small></span></td><td class="num">${x.mancano ? h`<a href="#/serie/${x.id}">${count(x.mancano)}</a>` : '0'}</td></tr>`)}</tbody></table></div>`;
}
