// The loans: all of them with what one can do to several at once, the page of each, who waits, the days of a month, and what is here and belongs to others.
import { $, $$, api, ask, by, count, cover, day, fail, field, get, h, icon, inside, kindOptions, locale, native, openLink, photoUrl, put, save, suggest, sure, t, toast, today, undoable, values, waitFocus } from './lib.js';
import { go, render } from './app.js';
import { requestsBox } from './requests.js';
import { arrows, historyDialog, lendDialog, loanDays, loanTable, status, wireLoans } from './rest.js';

/** The pages of the loans, one beside the other. */
/** Who only lends has the loans of now: the rest is at the computer. */
const pages = k => inside.lends ? '' : h`<nav class="chips" aria-label="${t('Prestiti')}">${[['', t('Prestiti')], ['attese', t('Prenotazioni')], ['calendario', t('Calendario')], ['presi', t('Ricevuti in prestito')]].map(([x, l]) => h`<a class="b ${x === k ? 'p' : ''}" href="#/prestiti${x && '/' + x}" ${x === k ? h`aria-current="page"` : ''}>${l}</a>`)}<a class="b" href="#/statistiche/prestiti">${t('Statistiche')}</a></nav>`;
const days = n => n === 1 ? t('1 giorno') : t('{n} giorni', { n: count(n) });
const FIELDS = ['stato', 'q', 'persona', 'gruppo', 'media', 'libro', 'dal', 'al', 'rientro_dal', 'rientro_al', 'sort'];

export async function loans(el, _m, q) {
  const p = Object.fromEntries(FIELDS.map(k => [k, q.get(k) || ''])), s = p.stato || 'aperti';
  const [r, { items: who, gruppi: groups = [] }, { items: wait }, book] = await Promise.all([get('/loans', { ...p, stato: s === 'tutti' ? '' : s }), get('/people'), inside.lends ? { items: [] } : get('/bookings'), p.libro ? get(`/books/${p.libro}`).catch(() => null) : null]);
  const to = n => '/prestiti?' + new URLSearchParams(Object.entries({ ...p, stato: s, ...n }).filter(([, v]) => v !== '')), ready = wait.filter(x => x.pronto);
  const dates = ['dal', 'al', 'rientro_dal', 'rientro_al'].some(k => p[k]), only = FIELDS.some(k => p[k] && !['stato', 'sort'].includes(k));
  const pick = (name, label, all, l) => h`<label><span class="sr">${label}</span><select name="${name}">${all ? h`<option value="">${all}</option>` : ''}${l.map(([k, n]) => h`<option value="${k}" ${String(k) === p[name] ? h`selected` : ''}>${n}</option>`)}</select></label>`;
  put(el, h`<div class="testa"><div><h1>${t('Prestiti')}</h1><p>${t('Titoli prestati, scadenze e restituzioni.')}</p></div><div class="azioni"><a class="b" href="#/banco">${icon('camera')}${t('Leggi i codici')}</a><a class="b" href="#/persone">${icon('gente')}${t('Persone')}</a>${inside.is ? '' : h`<a class="b" href="#/amici">${icon('casa')}${t('Biblioteche di amici')}</a><button class="b" id="storico">${icon('file')}${t('Esporta')}</button>`}<button class="b p" id="n">${icon('piu')}${t('Nuovo prestito')}</button></div></div>
    ${pages('')}
    ${ready.length ? h`<p class="avviso" id="pronti">${ready.length === 1 ? t('«{t}» è disponibile per {p}.', { p: ready[0].persona, t: ready[0].titolo }) : t('Prenotazioni pronte: {n}.', { n: count(ready.length) })} <a href="#/prestiti/attese">${t('Vedi le prenotazioni')}</a></p>` : ''}
    <div class="chips" id="stati">${[['aperti', t('Fuori')], ['scaduti', t('Scaduti')], ['chiusi', t('Restituiti')], ['tardi', t('Tornati tardi')], ['tutti', t('Tutti')]].map(([k, l]) => h`<a class="b ${k === s ? 'p' : ''}" href="#${to({ stato: k })}" ${k === s ? h`aria-current="true"` : ''}>${l}</a>`)}</div>
    <form class="barra" role="search"><label class="cerca">${icon('cerca')}<span class="sr">${t('Cerca tra i prestiti')}</span><input type="search" name="q" value="${p.q}" placeholder="${t('Persona, titolo o nota')}"></label>
      ${who.length ? pick('persona', t('Persona'), t('Tutte le persone'), who.map(x => [x.id, x.nome])) : ''}${groups.length ? pick('gruppo', t('Gruppo'), t('Tutti i gruppi'), groups.map(x => [x.id, x.nome])) : ''}${pick('media', t('Tipo'), t('Tutto'), kindOptions())}${pick('sort', t('Ordina per'), '', [['', t('Rientro previsto')], ['uscita', t('Usciti da poco')], ['persona', t('Persona')], ['titolo', t('Titolo')], ['ritardo', t('Ritardo')], ['durata', t('Giorni fuori')]])}
      <details class="date" ${dates ? h`open` : ''}><summary>${t('Date')}</summary><div class="griglia">${field('dal', t('Usciti dal'), p.dal, { type: 'date' })}${field('al', t('Usciti fino al'), p.al, { type: 'date' })}${field('rientro_dal', t('Attesi dal'), p.rientro_dal, { type: 'date' })}${field('rientro_al', t('Attesi fino al'), p.rientro_al, { type: 'date' })}</div></details></form>
    <div id="chieste"></div><p role="status">${t('Risultati: {n}', { n: count(r.items.length) })}${book ? h` · <a class="link" href="#/libro/${book.id}">${book.titolo}</a>` : ''}${only ? h` · <a class="link" href="#/prestiti?stato=${s}">${t('Rimuovi tutti i filtri')}</a>` : ''}</p>
    ${r.items.length ? loanTable(r.items, true, !inside.lends) : h`<div class="vuoto"><h2>${only ? t('Nessun prestito corrisponde') : s === 'aperti' ? t('Tutti i libri sono a casa') : t('Nessun prestito')}</h2><p></p></div>`}<div class="scelti" hidden></div>`);
  await requestsBox($('#chieste', el));
  $('#n', el).onclick = async () => { if (await lendDialog()) render(); };
  $('#storico', el)?.addEventListener('click', () => historyDialog());
  const f = $('form', el), set = () => go(to(Object.fromEntries(Object.entries(values(f)).map(([k, v]) => [k, v.trim()]))));
  f.onsubmit = e => { e.preventDefault(); set(); waitFocus('#main [type=search]'); };
  f.onchange = e => { if (e.target.name === 'q' || (e.target.type === 'date' && !e.target.validity.valid)) return; set(); waitFocus(`#main [name=${e.target.name}]`); };
  wireLoans(el);
  choose(el, r.items);
}
/** The ticks of the table and what can be done to the ones ticked. */
function choose(el, items) {
  const box = $('.scelti', el), on = new Set(), ticks = $$('[data-scegli]', el), mine = () => items.filter(l => on.has(l.id)), open = () => mine().filter(l => !l.data_restituzione);
  const draw = () => {
    box.hidden = !on.size;
    put(box, h`<span role="status">${t('Selezionati: {n}', { n: count(on.size) })}</span><button class="b" data-a="tutti">${t('Tutti')}</button>${open().length ? h`<button class="b" data-a="proroga">${t('Proroga')}</button><button class="b" data-a="promemoria">${t('Promemoria')}</button><button class="b" data-a="rientro">${t('Restituiti')}</button>` : ''}<button class="b" data-a="ricevuta">${t('Ricevuta')}</button><button class="b" data-a="niente">${t('Deseleziona')}</button>`);
    $$('[data-a]', box).forEach(b => b.onclick = () => Promise.resolve(ACT[b.dataset.a]()).catch(fail));
  };
  const ACT = {
    tutti: () => { ticks.forEach(c => { c.checked = true; on.add(+c.dataset.scegli); }); draw(); }, niente: () => { ticks.forEach(c => { c.checked = false; }); on.clear(); draw(); },
    proroga: () => renewDialog(open()).then(r => r && render()), promemoria: () => remindDialog(open()).then(r => r && render()), ricevuta: () => receipt([...on]),
    rientro: async () => {
      const l = open(), back = new Set(); let n = 0;
      // one request each: after one that fails, the ones already back leave the list and are not sent again (the core would refuse them)
      const one = async (x, v, f) => { try { await api('POST', `/loans/${x.id}/return`, v); n++; } catch (e) { if (e.status !== 409) throw e; } back.add(x.id); $(`[data-l="${x.id}"]`, f)?.remove(); };
      await ask({ title: t('Segnare come restituiti?'), body: h`<ul>${l.map(x => h`<li data-l="${x.id}">${x.titolo}, ${x.persona}</li>`)}</ul>${field('data', t('Restituiti il'), today(), { type: 'date' })}`, ok: t('Restituiti'), submit: async (v, f) => { for (const x of l) if (!back.has(x.id)) await one(x, v, f); } });
      // whichever way the window was closed, the table says what came back
      if (!back.size) return;
      if (n) toast(t('Restituzioni registrate: {n}', { n: count(n) }));
      render();
    },
  };
  ticks.forEach(c => c.onchange = () => { c.checked ? on.add(+c.dataset.scegli) : on.delete(+c.dataset.scegli); draw(); });
}
const receipt = async ids => { if (await save('/loans/receipt?ids=' + ids.join(','))) toast(t('Ricevuta salvata.')); };
/** A later day for one or more loans. */
export async function renewDialog(l) {
  return ask({
    title: l.length === 1 ? t('Proroga «{t}»', { t: l[0].titolo }) : t('Proroga {n} prestiti', { n: count(l.length) }), ok: t('Proroga'),
    body: h`${l.some(x => x.attesa) ? h`<p class="avviso">${t('Già prenotato: {t}.', { t: l.filter(x => x.attesa).map(x => x.titolo).join(', ') })}</p>` : ''}${field('giorni', t('Di quanti giorni'), await loanDays(), { type: 'number', attrs: 'min="1" max="3650"', help: t('Dalla scadenza attuale, o da oggi se è già passata.') })}${field('scadenza', t('Oppure fino al'), '', { type: 'date', attrs: `min="${today()}"` })}`,
    submit: async v => {
      const r = await api('POST', '/loans/renew', { ids: l.map(x => x.id), giorni: +v.giorni, scadenza: v.scadenza });
      toast(r.saltati.length ? `${t('Prorogati: {n}', { n: count(r.rinnovati.length) })}. ${r.saltati[0].titolo}: ${t(r.saltati[0].errore)}` : r.rinnovati.length === 1 ? t('Prorogato fino al {d}.', { d: day(r.rinnovati[0].scadenza) }) : t('Prorogati: {n}', { n: count(r.rinnovati.length) }), r.saltati.length > 0);
      return r;
    },
  });
}
const mailOf = l => [l.contatto, l.contatti].join('\n').match(/[^\s<>,;:]+@[^\s<>,;:]+\.[^\s<>,;:]+/)?.[0];
const LINE = x => x.data_scadenza ? t('«{t}», prestato il {d}, atteso per il {s}', { t: x.titolo, d: day(x.data_prestito), s: day(x.data_scadenza) }) : t('«{t}», prestato il {d}', { t: x.titolo, d: day(x.data_prestito) });
const text = l => l.length === 1 ? l[0].data_scadenza ? t('Ciao {p}, ti ricordi di «{t}»? Te l’ho prestato il {d} e lo aspettavo per il {s}. Grazie!', { p: l[0].persona, t: l[0].titolo, d: day(l[0].data_prestito), s: day(l[0].data_scadenza) }) : t('Ciao {p}, ti ricordi di «{t}»? Te l’ho prestato il {d}. Grazie!', { p: l[0].persona, t: l[0].titolo, d: day(l[0].data_prestito) })
  : `${t('Ciao {p}, ti ricordi di queste cose che ti ho prestato?', { p: l[0].persona })}\n\n${l.map(x => '- ' + LINE(x)).join('\n')}\n\n${t('Grazie!')}`;
/** Messages ready to be copied or opened in the mail program, one for each person. Nothing is sent from here. */
export async function remindDialog(l) {
  const by_ = [...l.reduce((m, x) => { const k = x.persona_id ?? x.persona; return m.set(k, [...m.get(k) ?? [], x]); }, new Map()).values()], one = by_.length === 1;
  const did = new Set(), done = i => { by_[i].forEach(x => did.add(x.id)); };
  const post = (i, body) => `mailto:${encodeURIComponent(mailOf(by_[i].find(mailOf)))}?subject=${encodeURIComponent(t('Un promemoria per i miei libri'))}&body=${encodeURIComponent(body.replace(/\n/g, '\r\n'))}`;
  const copy = async i => { const box = $(`dialog [name=testo${i}]`); try { await navigator.clipboard.writeText(box.value); } catch { box.select(); document.execCommand('copy'); } done(i); toast(t('Messaggio copiato.')); };
  const r = await ask({
    title: one ? t('Promemoria per {p}', { p: by_[0][0].persona }) : t('Promemoria per {n} persone', { n: count(by_.length) }), ok: one ? t('Copia') : t('Fatto'),
    body: by_.map((x, i) => { const mail = x.find(mailOf), last = x.map(y => y.sollecitato).filter(Boolean).sort().at(-1), c = x[0].contatto || x[0].contatti; return h`<section class="messaggio">${field(`testo${i}`, one ? t('Messaggio') : x[0].persona, text(x), { area: 1, help: h`${c ? t('Contatto: {c}', { c: c.split('\n').join(', ') }) : t('Copialo e invialo come preferisci.')}${last ? ` ${t('Ultimo promemoria: {d}.', { d: day(last) })}` : ''}` })}<div class="azioni">${one ? '' : h`<button type="button" class="b" data-copia="${i}" aria-label="${t('Copia')}: ${x[0].persona}">${t('Copia')}</button>`}${mail ? h`<a class="b" data-posta="${i}" href="${post(i, text(x))}" aria-label="${t('Apri nella posta')}: ${x[0].persona}">${t('Apri nella posta')}</a>` : ''}</div></section>`; }),
    ready: d => {
      $$('[data-copia]', d).forEach(b => b.onclick = () => copy(+b.dataset.copia));
      $$('[data-posta]', d).forEach(a => a.onclick = e => { const i = +a.dataset.posta; a.href = post(i, $(`[name=testo${i}]`, d).value); done(i); if (native) { e.preventDefault(); openLink(a.href).catch(fail); } });
    },
    submit: async () => { if (one) await copy(0); },
  });
  // closed after copying or writing one is still a reminder given
  if (did.size) await api('POST', '/loans/reminded', { ids: [...did] }).catch(fail);
  return r || did.size > 0;
}
/** Once something is back: whoever waits for it is said at once. */
export const comeBack = (r, l, after) => {
  // one click gave it back and one takes that back, beside what the notice already offered
  undoable(r.attesa ? t('Restituzione registrata. Prenotato da {p}.', { p: r.attesa.persona }) : t('Restituzione registrata.'), [['POST', `/loans/${l.id}/reopen`]], undefined, r.attesa ? [t('Presta a {p}', { p: r.attesa.persona }), async () => { try { if (await lendDialog(await get(`/books/${r.attesa.libro_id}`), undefined, r.attesa)) render(); } catch (e) { fail(e); } }] : [t('Com’è tornato?'), () => after(l)]);
};

// ---- one loan ----------------------------------------------------------------
export async function loan(el, m) {
  const id = +m[1], l = await get(`/loans/${id}`), b = await get(`/books/${l.libro_id}`), open = !l.data_restituzione, left = open && l.data_scadenza ? Math.round((new Date(l.data_scadenza) - new Date(today())) / 864e5) : null;
  const rows = [
    [t('A chi'), l.persona_id ? h`<a class="link" href="#/persone/${l.persona_id}">${l.persona}</a>` : l.persona], [t('Contatto'), [l.contatto, l.contatti].filter(Boolean).join('\n').split('\n').filter((x, i, a) => a.indexOf(x) === i).join(', ')],
    [t('Prestato il'), day(l.data_prestito)], [t('Rientro previsto'), l.data_scadenza ? h`${day(l.data_scadenza)}${l.ritardo ? h` · <b class="male">${t('{n} di ritardo', { n: days(l.ritardo) })}</b>` : left > 0 ? ` · ${t('fra {n}', { n: days(left) })}` : left === 0 ? ` · ${t('oggi')}` : ''}` : t('Senza una data')],
    [t('Restituito il'), day(l.data_restituzione)], [open ? t('Fuori da') : t('È stato fuori'), days(l.giorni)], [t('Copia'), l.copie_totali > 1 ? l.copia : null], [t('Codice'), l.codice],
    [t('Condizioni all’uscita'), l.stato_uscita], [t('Condizioni al rientro'), l.stato_rientro], [t('Nota al rientro'), l.nota_rientro], [t('Note'), l.note], [t('Ultimo promemoria'), day(l.sollecitato)],
  ].filter(x => x[1]);
  put(el, h`<nav class="dove"><a href="#/prestiti">${icon('su')}${t('Prestiti')}</a></nav><div class="scheda" id="prestito"><div><a href="#/libro/${b.id}">${cover(b, true)}${b.copertina ? h`<span class="sr">${b.titolo}</span>` : ''}</a></div><div><h1>${l.titolo}</h1><p class="firme">${by(b)}</p><p>${status(l)}</p>
      <div class="azioni" style="margin-top:22px">${open ? h`<button class="b p" data-rit="${id}">${t('Restituito')}</button><button class="b" id="proroga">${icon('orologio')}${t('Proroga')}</button><button class="b" data-ric="${id}">${icon('foglio')}${t('Promemoria')}</button>` : h`<button class="b" id="riapri">${t('Annulla la restituzione')}</button>`}<button class="b" id="ricevuta">${icon('file')}${t('Ricevuta')}</button><button class="b" data-mod="${id}">${icon('matita')}${t('Modifica')}</button><button class="b d" id="via">${icon('cestino')}${t('Elimina')}</button></div>
      <section class="blocco"><h2>${t('Il prestito')}</h2><dl>${rows.map(([k, v]) => h`<dt>${k}</dt><dd>${v}</dd>`)}</dl></section>
      <section class="blocco" id="rinnovi"><h2>${l.storia.length ? t('Proroghe: {n}', { n: count(l.storia.length) }) : t('Proroghe')}</h2>${l.storia.length ? h`<ul class="righe">${l.storia.map((x, i) => h`<li><div>${x.da ? t('Dal {a} al {b}', { a: day(x.da), b: day(x.a) }) : t('Fino al {b}', { b: day(x.a) })}<br><small>${t('Registrata il {d}', { d: day(x.giorno) })}</small></div>${open && i === l.storia.length - 1 ? h`<button type="button" class="b" id="annulla">${t('Annulla')}</button>` : ''}</li>`)}</ul>` : h`<p>${t('Nessuna proroga.')}</p>`}</section>
      ${l.immagini.length ? h`<section class="blocco"><h2>${t('Foto')}</h2><div class="album">${l.immagini.map(f => h`<figure><button type="button" data-foto="${id}" aria-label="${t('Apri la foto')}: ${f.didascalia || f.momento}"><img src="${photoUrl(f, true)}" alt="" loading="lazy"></button></figure>`)}</div></section>` : ''}
      <section class="blocco" id="attese">${await queue(b, l.aspettano)}</section>
      <section class="blocco"><h2>${t('Altri prestiti')}</h2><p><a class="link" href="#/prestiti?stato=tutti&libro=${l.libro_id}">${l.volte === 1 ? t('Primo prestito') : t('Prestato {n} volte', { n: count(l.volte) })}</a>${l.persona_id ? h` · <a class="link" href="#/prestiti?stato=tutti&persona=${l.persona_id}">${t('Prestiti a {p}: {n}', { p: l.persona, n: count(l.volte_persona) })}</a>` : ''}</p></section></div></div>`);
  wireLoans(el); wireQueue(el, b);
  $('#proroga', el)?.addEventListener('click', () => renewDialog([l]).then(r => r && render(), fail));
  $('#annulla', el)?.addEventListener('click', () => api('DELETE', `/loans/${id}/renewals`).then(render, fail));
  $('#riapri', el)?.addEventListener('click', () => api('POST', `/loans/${id}/reopen`).then(render, fail));
  $('#ricevuta', el).onclick = () => receipt([id]).catch(fail);
  $('#via', el).onclick = async () => { if (await sure(t('Eliminare questo prestito?'), t('Sparisce anche dallo storico.'), t('Elimina'))) try { await api('DELETE', `/loans/${id}`); toast(t('Eliminato.')); go('/prestiti'); } catch (e) { fail(e); } };
}

// ---- who waits ---------------------------------------------------------------
/** The people who wait for an item, in order: on its page and on the one of its loan. */
export async function queue(b, items) {
  if (inside.lends) return '';
  items ??= (await get('/bookings', { libro: b.id })).items;
  return h`<div class="testa"><h2>${t('Prenotazioni')}</h2>${b.is_desiderata || b.non_prestare ? '' : h`<button type="button" class="b" data-aspetta>${icon('piu')}${t('Nuova prenotazione')}</button>`}</div>${items.length ? lineTable(items) : h`<p>${t('Nessuna prenotazione. Alla restituzione viene indicata la prima persona in attesa.')}</p>`}`;
}
const lineTable = (l, title) => h`<div class="tabw"><table class="tab attese"><thead><tr><th class="num">${t('Posto')}</th>${title ? h`<th>${t('Titolo')}</th>` : ''}<th>${t('Persona')}</th><th>${t('Quando')}</th><th><span class="sr">${t('Azioni')}</span></th></tr></thead><tbody>${l.map(x => h`<tr data-id="${x.id}" data-libro="${x.libro_id}"><td class="num">${x.posto}</td>${title ? h`<td><a href="#/libro/${x.libro_id}">${x.titolo}</a></td>` : ''}<td><a href="#/persone/${x.persona_id}">${x.persona}</a>${x.nota ? h`<br><small>${x.nota}</small>` : ''}</td><td>${x.pronto ? h`<span class="stato letto">${t('Disponibile per {p}', { p: x.persona })}</span>` : h`<span class="stato">${x.dal && x.dal > today() ? t('Richiesto dal {d}', { d: day(x.dal) }) : x.rientro ? t('Atteso per il {d}', { d: day(x.rientro) }) : t('In attesa')}</span>`}<br><small>${t('Prenotato il {d}', { d: day(x.giorno) })}</small></td><td><div class="azioni">${x.pronto ? h`<button type="button" class="b p" data-dai="${x.id}" aria-label="${t('Presta')}: ${x.titolo}, ${x.persona}">${t('Presta')}</button>` : ''}${arrows(x.persona)}<button type="button" class="b ico" data-cambia="${x.id}" aria-label="${t('Modifica')}: ${x.persona}">${icon('matita')}</button><button type="button" class="b ico" data-lascia="${x.id}" aria-label="${t('Elimina la prenotazione')}: ${x.persona}">${icon('x')}</button></div></td></tr>`)}</tbody></table></div>`;
export function wireQueue(el, b, items) {
  const all = async () => items ?? (await get('/bookings', { libro: b.id })).items, one = async i => (await all()).find(x => x.id == i);
  $('[data-aspetta]', el)?.addEventListener('click', async () => { if (await waitDialog(b)) render(); });
  $$('[data-dai]', el).forEach(k => k.onclick = async () => { try { const x = await one(k.dataset.dai); if (await lendDialog(await get(`/books/${x.libro_id}`), undefined, x)) render(); } catch (e) { fail(e); } });
  // the day of the booking does not come back with a new one: asked first, saying what is lost
  $$('[data-lascia]', el).forEach(k => k.onclick = async () => { try { const x = await one(k.dataset.lascia); if (!await sure(t('Eliminare la prenotazione di {p}?', { p: x.persona }), t('{p} perde il posto in coda per «{t}».', { p: x.persona, t: x.titolo }), t('Elimina'))) return; await api('DELETE', `/bookings/${x.id}`); toast(t('Prenotazione eliminata.')); render(); } catch (e) { fail(e); } });
  $$('[data-cambia]', el).forEach(k => k.onclick = async () => { const x = await one(k.dataset.cambia); if (await ask({ title: x.persona, body: h`${field('dal', t('A partire dal'), x.dal, { type: 'date' })}${field('nota', t('Nota'), x.nota, { area: 1 })}`, submit: v => api('PUT', `/bookings/${x.id}`, v) })) render(); });
  // an arrow changes places inside the queue of the same item
  $$('.attese [data-su],.attese [data-giu]', el).forEach(k => { k.type = 'button'; const r = k.closest('tr'), up = 'su' in k.dataset, same = $$(`tr[data-libro="${r.dataset.libro}"]`, r.parentNode), i = same.indexOf(r), j = up ? i - 1 : i + 1; k.disabled = !same[j]; k.onclick = () => { const l = same.map(x => +x.dataset.id); [l[i], l[j]] = [l[j], l[i]]; api('PUT', '/bookings/order', { ids: l }).then(render, fail); }; });
}
const someone = f => suggest(f.persona, async q => (await get('/loans/people')).items.filter(x => x.persona.toLowerCase().includes(q.toLowerCase())).map(x => ({ label: x.persona, note: x.contatto })));
/** A field for an item of the collection; the one written is `f.libro.dataset.id` while its name stays the same. */
const findItem = f => suggest(f.libro, async q => (await get('/books', { q, desiderata: 0, per: 12 })).items.map(x => ({ label: x.titolo, note: by(x), id: x.id })), x => { f.libro.dataset.id = x.id; f.libro.dataset.v = f.libro.value; });
const waitDialog = b => ask({
  title: b ? t('Prenota «{t}»', { t: b.titolo }) : t('Nuova prenotazione'), ok: t('Aggiungi'),
  body: h`${b ? '' : field('libro', t('Libro'), '', { sugg: 1 })}${field('persona', t('Persona'), '', { sugg: 1, attrs: 'required' })}${field('dal', t('A partire dal'), '', { type: 'date', help: t('Vuoto: appena disponibile.') })}${field('nota', t('Nota'), '', { area: 1 })}`,
  ready: d => { const f = $('form', d); someone(f); if (!b) findItem(f); },
  submit: async (v, f) => {
    const id = b?.id ?? (f.libro.value === f.libro.dataset.v ? +f.libro.dataset.id : 0);
    if (!id) throw new Error(t('Scegli un libro.'));
    const r = await api('POST', '/bookings', { ...v, libro_id: id }); toast(t('Prenotazione aggiunta.')); return r;
  },
});
export async function waits(el) {
  const { items } = await get('/bookings');
  put(el, h`<div class="testa"><div><h1>${t('Prenotazioni')}</h1><p>${t('Persone in attesa di un elemento, in ordine di precedenza.')}</p></div><div class="azioni"><button class="b p" id="n">${icon('piu')}${t('Nuova prenotazione')}</button></div></div>${pages('attese')}
    ${items.length ? lineTable(items, true) : h`<div class="vuoto"><h2>${t('Nessuna prenotazione')}</h2><p>${t('Una prenotazione registra chi richiede un elemento già in prestito.')}</p></div>`}`);
  $('#n', el).onclick = async () => { if (await waitDialog()) render(); };
  wireQueue(el, null, items);
}

// ---- the month ---------------------------------------------------------------
const EVENT = { scadenza: 'Scadenza', preso: 'Da restituire', prenotazione: 'Prenotato', uscita: 'Uscito', rientro: 'Tornato' };
export async function month(el, _m, q) {
  const r = await get('/loans/calendar', { mese: q.get('mese') || '' }), [y, n] = r.mese.split('-').map(Number), name = new Date(y, n - 1, 15).toLocaleDateString(locale, { month: 'long', year: 'numeric' });
  const near = d => { const x = new Date(Date.UTC(y, n - 1 + d, 1)); return x.toISOString().slice(0, 7); }, last = new Date(y, n, 0).getDate(), lead = (new Date(y, n - 1, 1).getDay() + 6) % 7, cells = [...Array(lead).fill(0), ...Array.from({ length: last }, (_, i) => i + 1)];
  while (cells.length % 7) cells.push(0);
  const week = Array.from({ length: 7 }, (_, i) => new Date(2024, 0, 1 + i)), at = d => r.eventi.filter(e => +e.giorno.slice(8) === d), now = today();
  const where = e => e.tipo === 'preso' ? '#/prestiti/presi' : e.tipo === 'prenotazione' ? `#/libro/${e.libro_id}` : `#/prestiti/${e.prestito}`;
  const step = (d, i, label) => h`<a class="b ico" href="#/prestiti/calendario?mese=${near(d)}" aria-label="${label}" title="${label}">${icon(i)}</a>`;
  put(el, h`<div class="testa"><div><h1>${t('Calendario dei prestiti')}</h1><p>${t('Uscite, scadenze, rientri e prenotazioni.')}</p></div>${inside.is ? '' : h`<div class="azioni"><button class="b" id="ics">${icon('file')}${t('Esporta per un altro calendario')}</button></div>`}</div>${pages('calendario')}
    <div class="testa"><h2 class="mese-nome">${name}</h2><div class="azioni">${step(-1, 'su', t('Mese precedente'))}<a class="b" href="#/prestiti/calendario">${t('Oggi')}</a>${step(1, 'giu', t('Mese successivo'))}</div></div>
    <table class="mese"><caption class="sr">${name}</caption><thead><tr>${week.map(d => h`<th scope="col"><span class="sr">${d.toLocaleDateString(locale, { weekday: 'long' })}</span><span aria-hidden="true">${d.toLocaleDateString(locale, { weekday: 'short' })}</span></th>`)}</tr></thead><tbody>${Array.from({ length: cells.length / 7 }, (_, w) => h`<tr>${cells.slice(w * 7, w * 7 + 7).map(d => { const l = d ? at(d) : [], iso = `${r.mese}-${String(d).padStart(2, '0')}`; return h`<td class="${d ? l.length ? 'pieno' : '' : 'fuori'} ${iso === now ? 'oggi' : ''}">${d ? h`<b ${iso === now ? h`aria-label="${t('Oggi')}, ${day(iso)}"` : ''}><span>${d}</span></b>${l.map(e => h`<a class="ev ${e.tipo} ${e.tipo === 'scadenza' && e.giorno < now ? 'tardi' : ''}" href="${where(e)}"><small>${t(EVENT[e.tipo])}</small> ${e.titolo}<span>${e.persona}</span></a>`)}` : ''}</td>`; })}</tr>`)}</tbody></table>
    ${r.eventi.length ? '' : h`<p class="nota">${t('Nessun evento in questo mese.')}</p>`}`);
  $('#ics', el)?.addEventListener('click', () => save('/export/loans?formato=ics').then(ok => { if (ok) toast(t('File esportato.')); }, fail));
}

// ---- what is of others -------------------------------------------------------
const takenDialog = x => ask({
  title: x ? t('Modifica') : t('Aggiungi un prestito ricevuto'),
  body: h`${field('titolo', t('Titolo'), x?.titolo, { attrs: 'required' })}${field('autore', t('Autore'), x?.autore)}${field('persona', t('Di chi è'), x?.persona, { sugg: 1, attrs: 'required', ph: t('Una persona o una biblioteca') })}<div class="griglia">${field('dal', t('Preso il'), x?.dal ?? today(), { type: 'date' })}${field('entro', t('Da restituire entro il'), x?.entro, { type: 'date' })}${x?.reso ? field('reso', t('Restituito il'), x.reso, { type: 'date' }) : ''}</div>${field('nota', t('Nota'), x?.nota, { area: 1 })}`,
  ready: d => someone($('form', d)),
  submit: async v => { const r = await api(x ? 'PUT' : 'POST', '/borrowed' + (x ? '/' + x.id : ''), v); toast(t('Salvato.')); return r; },
});
const takenTable = l => h`<div class="tabw"><table class="tab"><thead><tr><th>${t('Titolo')}</th><th>${t('Di chi è')}</th><th>${t('Dal')}</th><th>${t('Da restituire')}</th><th><span class="sr">${t('Azioni')}</span></th></tr></thead><tbody>${l.map(x => h`<tr><td><b>${x.titolo}</b>${x.autore ? h`<br>${x.autore}` : ''}${x.nota ? h`<br><small>${x.nota}</small>` : ''}</td><td>${x.persona_id ? h`<a href="#/persone/${x.persona_id}">${x.persona}</a>` : x.persona}</td><td>${day(x.dal)}</td><td>${x.reso ? h`<span class="stato letto">${t('Restituito il {d}', { d: day(x.reso) })}</span>` : x.entro ? h`<span class="stato ${x.scaduto ? 'scaduto' : 'fuori'}">${day(x.entro)}</span>` : h`<span class="stato fuori">${t('Senza una data')}</span>`}</td><td><div class="azioni">${x.reso ? '' : h`<button type="button" class="b" data-reso="${x.id}" aria-label="${t('Segna come restituito')}: ${x.titolo}">${t('Segna come restituito')}</button>`}<button type="button" class="b ico" data-suo="${x.id}" aria-label="${t('Modifica')}: ${x.titolo}">${icon('matita')}</button><button type="button" class="b ico" data-nosuo="${x.id}" aria-label="${t('Elimina')}: ${x.titolo}">${icon('cestino')}</button></div></td></tr>`)}</tbody></table></div>`;
function wireTaken(el, items) {
  $$('[data-reso]', el).forEach(b => b.onclick = () => api('PUT', `/borrowed/${b.dataset.reso}`, { reso: today() }).then(() => { toast(t('Restituito.')); render(); }, fail));
  $$('[data-suo]', el).forEach(b => b.onclick = async () => { if (await takenDialog(items.find(x => x.id == b.dataset.suo))) render(); });
  $$('[data-nosuo]', el).forEach(b => b.onclick = async () => { if (await sure(t('Eliminare «{t}»?', { t: items.find(x => x.id == b.dataset.nosuo).titolo }), t('Viene tolto da questo elenco.'), t('Elimina'))) api('DELETE', `/borrowed/${b.dataset.nosuo}`).then(render, fail); });
}
export async function taken(el) {
  const { items } = await get('/borrowed'), now = items.filter(x => !x.reso), past = items.filter(x => x.reso);
  put(el, h`<div class="testa"><div><h1>${t('Ricevuti in prestito')}</h1><p>${t('Elementi di altre persone o di una biblioteca. Non fanno parte della collezione.')}</p></div><div class="azioni"><button class="b p" id="n">${icon('piu')}${t('Aggiungi un prestito ricevuto')}</button></div></div>${pages('presi')}
    ${now.length ? takenTable(now) : h`<div class="vuoto"><h2>${t('Nessun prestito ricevuto')}</h2><p>${t('Per ogni elemento si indicano il proprietario e la data di restituzione.')}</p></div>`}${past.length ? h`<section class="sez"><h2>${t('Già restituiti')}</h2><br>${takenTable(past)}</section>` : ''}`);
  $('#n', el).onclick = async () => { if (await takenDialog()) render(); };
  wireTaken(el, items);
}
/** On the page of a person: what they wait for, and what of theirs is here. */
export async function between(el, id) {
  const [{ items: wait }, { items: theirs }] = await Promise.all([get('/bookings', { persona: id }), get('/borrowed', { persona: id })]);
  put(el, h`${wait.length ? h`<section class="blocco"><h2>${t('Prenotazioni')}</h2>${lineTable(wait, true)}</section>` : ''}${theirs.length ? h`<section class="blocco"><h2>${t('Ricevuti in prestito')}</h2>${takenTable(theirs)}</section>` : ''}`);
  wireQueue(el, null, wait); wireTaken(el, theirs);
}
