// What left the library for good: sold, given away, donated, lost. The dialog that sends something out, the page that lists what went
// and brings it back, the record of one of them to read, the line said to who adds again something that once left, and its figures.
import { $, $$, api, ask, by, count, cover, day, fail, field, get, h, icon, inside, kindName, kindOptions, money, pager, place, plural, put, suggest, sure, t, toast, today, undoable } from './lib.js';
import { go, render } from './app.js';

/** Why something leaves, as the pages say it; and the sentence that says when. */
const WHY = () => ({ venduto: t('Venduto'), regalato: t('Regalato'), donato: t('Donato'), perso: t('Perso'), altro: t('Altro') });
const WHEN = (m, d) => ({ venduto: t('Venduto il {d}.', { d }), regalato: t('Regalato il {d}.', { d }), donato: t('Donato il {d}.', { d }), perso: t('Perso il {d}.', { d }) })[m] ?? t('Uscito dalla biblioteca il {d}.', { d });
const HAD = (m, d) => ({ venduto: t('Avevi questo titolo: venduto il {d}.', { d }), regalato: t('Avevi questo titolo: regalato il {d}.', { d }), donato: t('Avevi questo titolo: donato il {d}.', { d }), perso: t('Avevi questo titolo: perso il {d}.', { d }) })[m] ?? t('Avevi questo titolo: uscito dalla biblioteca il {d}.', { d });
const query = o => new URLSearchParams(Object.entries(o).filter(([, v]) => v !== '' && v != null));
const someone = async q => (await get('/people', { q })).items.map(x => ({ label: x.nome, id: x.id }));

// ---- something leaves ---------------------------------------------------------------
/** «Esce dalla biblioteca…»: why, when, to whom, for how much. Of an item with several copies, one of them or all. Gives back the row that says so. */
export function leaveDialog(b) {
  const copies = b.esemplari ?? [], many = copies.length > 1;
  const name = k => [t('Copia {n}', { n: k.numero }), k.etichetta, k.prestito_id || k.prestito ? t('in prestito') : ''].filter(Boolean).join(' · ');
  return ask({
    title: t('Esce dalla biblioteca'), ok: t('Esce dalla biblioteca'),
    body: h`<p><b>${b.titolo}</b></p><p>${many ? t('Esce una copia, e la scheda resta; oppure escono tutte.') : t('Viene tolto dalla collezione e resta tra gli usciti, da dove può tornare.')}</p><div class="griglia">
      ${field('motivo', t('Perché esce'), '', { options: [['', t('Scegli il motivo')], ...Object.entries(WHY())], attrs: 'required' })}${field('giorno', t('Quando'), today(), { type: 'date' })}
      ${many ? field('copia', t('Quale copia'), '', { cls: 'due', options: [['', t('Una copia')], ...copies.map(k => [k.id, name(k)]), ['tutte', t('Tutte le copie: {n}', { n: count(copies.length) })]] }) : ''}
      ${field('a_chi', t('A chi è andato'), '', { sugg: 1, ph: t('Persona o negozio') })}${field('prezzo', t('Prezzo ottenuto'), '', { attrs: 'inputmode="decimal"' })}
      ${field('nota', t('Nota'), '', { cls: 'due', area: 1 })}</div>`,
    ready: d => { const f = $('form', d); suggest(f.a_chi, someone, x => { f.a_chi.dataset.id = x.id; f.a_chi.dataset.v = f.a_chi.value; }); },
    submit: (v, f) => api('POST', `/books/${b.id}/leave`, { motivo: v.motivo, giorno: v.giorno, a_chi: v.a_chi, prezzo: v.prezzo, nota: v.nota,
      ...(f.a_chi.dataset.id && f.a_chi.dataset.v === f.a_chi.value ? { persona_id: +f.a_chi.dataset.id } : {}), ...(v.copia === 'tutte' ? { tutte: 1 } : v.copia ? { copia_id: +v.copia } : {}) }),
  });
}
/** What follows a leaving: it is said, and can be taken back; the whole item is no longer on its page. */
export function afterLeaving(b, u) {
  const back = [['DELETE', `/books/${b.id}/leave?uscita=${u.id}`]], more = [t('Apri gli usciti'), () => go('/usciti')];
  if (u.intero) { go('/libri'); undoable(t('Uscito dalla biblioteca: {t}', { t: b.titolo }), back, () => go(`/libro/${b.id}`), more); }
  else { undoable(t('Una copia è uscita dalla biblioteca: {t}', { t: b.titolo }), back, undefined, more); render(); }
}

// ---- the page of what left ----------------------------------------------------------
const bring = async (u, after) => {
  try {
    await api('DELETE', `/books/${u.libro_id}/leave?uscita=${u.id}`);
    // the whole item can leave again as it had; a copy would not be the same one
    const again = u.intero ? [['POST', `/books/${u.libro_id}/leave`, { motivo: u.motivo, giorno: u.giorno, a_chi: u.a_chi, persona_id: u.persona_id, prezzo: u.prezzo, nota: u.nota, tutte: 1 }]] : null, open = [t('Apri'), () => go(`/libro/${u.libro_id}`)];
    if (again) undoable(t('È tornato in biblioteca: {t}', { t: u.titolo }), again, undefined, open); else toast(t('La copia è tornata: {t}', { t: u.titolo }), false, open);
    after();
  } catch (e) {
    // its code is now of another record: that one is named
    if (e.status === 409 && e.data?.id) toast(`${e.message} ${e.data.titolo ?? ''}`.trim(), true, [t('Apri'), () => go(`/libro/${e.data.id}`)]); else fail(e);
  }
};
const forever = async (u, after) => {
  if (!await sure(t('Eliminare per sempre?'), u.intero ? t('La scheda viene eliminata con tutto ciò che contiene. Le copie automatiche la conservano ancora per qualche tempo.') : t('Viene eliminata solo questa riga: la scheda resta nella collezione.'), t('Elimina per sempre'))) return;
  try { await api('DELETE', `/left/${u.id}`); toast(t('Eliminato per sempre.')); after(); } catch (e) { fail(e); }
};

export async function left(el, _m, q) {
  const p = Object.fromEntries([...q].filter(([, v]) => v !== '')), r = await get('/left', { ...p, page: p.page || 1 });
  if (!r.items.length && r.page > 1) return go('/usciti?' + query({ ...p, page: r.page - 1 }));
  const why = WHY(), T = r.totali, any = r.anni.length > 0, filtered = ['motivo', 'anno', 'persona', 'media', 'q', 'dal', 'al'].some(k => p[k]);
  const set = o => go('/usciti?' + query({ ...p, page: '', ...o }));
  // a year or a person that the address names and nothing has: still in the list, or the choice would show another
  const years = [...new Set([...r.anni, ...(p.anno ? [+p.anno] : [])])].sort((a, b) => b - a), people = r.persone.some(x => String(x.id) === p.persona) || !p.persona ? r.persone : [...r.persone, { id: p.persona, nome: p.persona }];
  put(el, h`<div class="testa"><div><h1>${t('Usciti')}</h1><p>${t('Venduti, regalati, donati o persi: non sono più nella collezione.')} <span role="status">${t('Risultati: {n}', { n: count(r.total) })}</span></p></div>
      <div class="azioni"><a class="b" href="#/statistiche/arrivi">${icon('grafico')}${t('Statistiche')}</a><a class="b" href="#/cestino">${icon('cestino')}${t('Cestino')}</a></div></div>
    ${any ? h`<ul class="cifre"><li><b>${count(T.n)}</b>${plural(T.n, 'uscito', 'usciti')}</li>${T.con_prezzo ? h`<li><b>${money(T.ricavato)}</b>${t('ricavati')}</li>` : ''}</ul>
    <form class="barra" role="search"><label class="cerca">${icon('cerca')}<span class="sr">${t('Cerca')}</span><input type="search" name="q" value="${p.q}" placeholder="${t('Titolo, persona, nota')}"></label>
      <label><span class="sr">${t('Motivo')}</span><select name="motivo"><option value="">${t('Ogni motivo')}</option>${Object.entries(why).map(([k, l]) => h`<option value="${k}" ${k === p.motivo ? h`selected` : ''}>${l}</option>`)}</select></label>
      <label><span class="sr">${t('Anno')}</span><select name="anno"><option value="">${t('Ogni anno')}</option>${years.map(y => h`<option value="${y}" ${String(y) === p.anno ? h`selected` : ''}>${y}</option>`)}</select></label>
      ${people.length ? h`<label><span class="sr">${t('A chi è andato')}</span><select name="persona"><option value="">${t('Chiunque')}</option>${people.map(x => h`<option value="${x.id}" ${String(x.id) === p.persona ? h`selected` : ''}>${x.nome}</option>`)}</select></label>` : ''}
      <label><span class="sr">${t('Tipo')}</span><select name="media"><option value="">${t('Tutto')}</option>${kindOptions().map(([v, l]) => h`<option value="${v}" ${v === p.media ? h`selected` : ''}>${l}</option>`)}</select></label>
      ${filtered ? h`<a class="link" href="#/usciti">${t('Rimuovi tutti i filtri')}</a>` : ''}</form>
    ${p.dal || p.al ? h`<p class="nota">${[p.dal && t('Dal {n}', { n: day(p.dal) }), p.al && t('Fino al {n}', { n: day(p.al) })].filter(Boolean).join(' · ')}</p>` : ''}` : ''}
    ${r.items.length ? h`<div class="tabw"><table class="tab" id="usciti"><thead><tr><th>${t('Titolo')}</th><th>${t('Motivo')}</th><th>${t('Quando')}</th><th>${t('A chi è andato')}</th><th class="num">${t('Prezzo ottenuto')}</th><th><span class="sr">${t('Azioni')}</span></th></tr></thead><tbody>
      ${r.items.map(u => h`<tr><td><a href="#/usciti/${u.id}">${u.titolo}</a>${u.intero ? '' : h` <small>${t('una copia')}</small>`}<br>${by(u)}</td><td>${why[u.motivo]}</td><td class="quando">${day(u.giorno)}</td>
        <td>${u.persona_id && !inside.lends ? h`<a class="link" href="#/persone/${u.persona_id}">${u.a_chi || u.persona}</a>` : u.a_chi}</td><td class="num">${money(u.prezzo)}</td>
        <td><div class="azioni una"><button type="button" class="b" data-torna="${u.id}" aria-label="${t('È tornato')}: ${u.titolo}">${t('È tornato')}</button>${inside.is ? '' : h`<button type="button" class="b d" data-via="${u.id}" aria-label="${t('Elimina per sempre')}: ${u.titolo}">${t('Elimina per sempre')}</button>`}</div></td></tr>`)}</tbody></table></div>`
      : h`<div class="vuoto"><h2>${any ? t('Niente corrisponde') : t('Niente è uscito dalla biblioteca')}</h2><p>${any ? t('Prova con meno parole o togli qualche filtro.') : t('Ciò che viene venduto, regalato, donato o perso si segna dalla sua scheda, sotto «Altro».')}</p>${any ? h`<div class="azioni"><a class="b" href="#/usciti">${t('Mostra tutto')}</a></div>` : ''}</div>`}${pager(r)}`);
  const one = b => r.items.find(u => u.id === +b), f = $('form', el);
  if (f) { f.onsubmit = e => { e.preventDefault(); set({ q: f.q.value.trim() }); }; f.onchange = e => { if (e.target.name !== 'q') set({ [e.target.name]: e.target.value, q: f.q.value.trim() }); }; }
  $$('[data-p]', el).forEach(b => b.onclick = () => go('/usciti?' + query({ ...p, page: b.dataset.p })));
  $$('[data-torna]', el).forEach(b => b.onclick = () => bring(one(b.dataset.torna), render));
  $$('[data-via]', el).forEach(b => b.onclick = () => forever(one(b.dataset.via), render));
}

/** One of them, to read: the record as it was, and how it went. Nothing here changes it but coming back. */
export async function leftOne(el, m) {
  const b = await get(`/left/${m[1]}`), u = b.uscita, kind = b.tipo_media;
  const rows = l => l.filter(r => r[1] || r[1] === 0).map(([k, v]) => h`<dt>${k}</dt><dd>${v}</dd>`);
  const facts = [b.anno_pubblicazione, (b.editori ?? []).map(e => e.nome).join(', '), b.numero_pagine && plural(b.numero_pagine, '{n} pagina', '{n} pagine')].filter(Boolean);
  put(el, h`<div class="scheda"><div class="figura">${cover(b, true)}</div>
    <div class="dati"><h1>${b.titolo}</h1>${b.sottotitolo ? h`<p class="sotto">${b.sottotitolo}</p>` : ''}<p class="firme">${by(b)}</p>${facts.length ? h`<p class="fatti">${facts.join(', ')}</p>` : ''}
      <p class="avviso" id="uscita">${u.intero ? t('Non è più in biblioteca.') : t('Una copia non è più in biblioteca: la scheda è nella collezione.')} ${WHEN(u.motivo, day(u.giorno))}${u.intero ? '' : h` <a href="#/libro/${b.id}">${t('Apri la scheda')}</a>`}</p>
      <div class="azioni"><button type="button" class="b p" id="torna">${t('È tornato')}</button><a class="b" href="#/usciti">${t('Tutti gli usciti')}</a>${inside.is ? '' : h`<button type="button" class="b d" id="via">${icon('cestino')}${t('Elimina per sempre')}</button>`}</div>
      <section class="blocco"><h2>${t('Uscita')}</h2><dl>${rows([[t('Motivo'), WHY()[u.motivo]], [t('Quando'), day(u.giorno)], [t('A chi è andato'), u.persona_id ? h`<a class="link" href="#/persone/${u.persona_id}">${u.a_chi || u.persona}</a>` : u.a_chi], [t('Prezzo ottenuto'), money(u.prezzo)], [t('Nota'), u.nota]])}</dl></section>
      ${b.descrizione ? h`<section class="blocco"><h2>${t('Descrizione')}</h2><p class="testo">${b.descrizione}</p></section>` : ''}
      <section class="blocco"><h2>${t('Edizione')}</h2><dl>${rows([[t('Tipo'), kind === 'libro' ? null : kindName(kind)], [t('Editore'), (b.editori ?? []).map(e => e.nome).join(', ')], [t('Anno'), b.anno_pubblicazione], [t('Collana'), b.collana && [b.collana, b.numero_serie].filter(Boolean).join(' · ')], [t('Lingua'), b.lingua], [t('Pagine'), b.numero_pagine], [t('Formato'), b.formato], ['ISBN-13', b.isbn13], ['ISBN-10', b.isbn10], ['EAN', b.ean === b.isbn13 ? null : b.ean]])}</dl></section>
      ${u.intero ? h`<section class="blocco"><h2>${t('Quando era in biblioteca')}</h2><dl>${rows([[t('Acquistato il'), day(b.data_acquisizione)], [t('Provenienza'), b.from_where], [t('Prezzo'), money(b.prezzo)], [t('Posizione'), b.posizione ? place(b) : null], [t('Copie'), b.copie_totali > 1 ? b.copie_totali : null], [t('Note'), b.private_comment]])}</dl></section>` : ''}</div></div>`);
  const row = { ...u, titolo: b.titolo };
  $('#torna', el).onclick = () => bring(row, () => go(`/libro/${b.id}`));
  $('#via', el)?.addEventListener('click', () => forever(row, () => go('/usciti')));
}

// ---- adding again what once left -----------------------------------------------------
const hadLine = async (ask_, small) => {
  const r = await get('/left/had', ask_).catch(() => null), u = r?.items[0], say = u && h`${HAD(u.motivo, day(u.giorno))} <a class="link" href="#/usciti/${u.id}">${u.titolo}</a>`;
  // under a field it is written as the hints of the fields are
  return !u ? '' : small ? h`<small data-avuto>${say}</small>` : h`<p class="nota" data-avuto>${say}</p>`;
};
/** Under what a search by code found: one quiet line when the library once had it. */
export async function hadFound(box, b) {
  if (inside.looks || !box) return;
  const line = await hadLine({ isbn: b.isbn13 || b.isbn10 || b.ean || '', titolo: b.titolo || '' });
  if (!line || !box.isConnected || $('[data-avuto]', box)) return;
  // where «Ce l’hai già» would be said: after the sources, before what can be added at once
  const end = $(':scope > .azioni', box), at = $(':scope > #subito', box) ?? (end?.previousElementSibling?.tagName === 'BR' ? end.previousElementSibling : end);
  if (at) at.before(put(document.createElement('div'), line).firstElementChild);
}
/** In the form of something new written by hand: the same line under the title, when the title or a code is one that left. */
export function hadWritten(form) {
  if (inside.looks) return;
  const F = form.elements, at = F.titolo.closest('.f');
  let run = 0;
  const look = async () => {
    const me = ++run, line = await hadLine({ isbn: F.isbn13?.value || F.isbn10?.value || F.ean?.value || '', titolo: F.titolo.value }, true);
    if (me !== run || !form.isConnected) return;
    $('[data-avuto]', at)?.remove();
    if (line) at.append(put(document.createElement('div'), line).firstElementChild);
  };
  for (const k of ['titolo', 'isbn13', 'isbn10', 'ean']) F[k]?.addEventListener('change', look);
  if (F.titolo.value || F.isbn13?.value || F.isbn10?.value || F.ean?.value) look();
}

// ---- the figures --------------------------------------------------------------------
/** What left in the period of the page, year by year and by reason, and what it brought: each number opens the rows it counts. */
export async function leftFigures(span, bars) {
  const s = await get('/stats/left', query(span)), T = s.totali;
  if (!T.n) return '';
  const to = q => '#/usciti?' + query({ ...span, ...q }), why = WHY(), top = Math.max(1, ...s.motivi.righe.map(r => r.n)), paid = s.anni.some(r => r.ricavato);
  return h`<section class="sez parte" id="usciti-cifre"><h2>${t('Usciti dalla biblioteca')}</h2>
    <ul class="cifre"><li><a href="${to({})}"><b>${count(T.n)}</b>${plural(T.n, 'uscito', 'usciti')}</a></li>${T.ricavato ? h`<li><b>${money(T.ricavato)}</b>${t('ricavati')}</li>` : ''}</ul>
    <h3>${t('Anno per anno')}</h3>${bars(t('Usciti per anno'), t('Anno'), s.anni.map(r => r.nome), [[t('Usciti'), s.anni.map(r => r.n)]], s.anni.map(r => r.nome), s.anni.map(r => to(r.q)))}
    <div class="duecol"><section><h3>${t('Motivo')}</h3><ul class="barre">${s.motivi.righe.map(r => h`<li><span><a class="link" href="${to(r.q)}">${why[r.nome] ?? r.nome}</a></span><i style="width:${r.n / top * 100}%"></i><span>${count(r.n)}</span></li>`)}</ul></section>
      ${paid ? h`<section><h3>${t('Ricavato')}</h3><div class="tabw"><table class="tab" id="ricavi"><thead><tr><th>${t('Anno')}</th><th class="num">${t('Usciti')}</th><th class="num">${t('Ricavato')}</th></tr></thead><tbody>${[...s.anni].reverse().map(r => h`<tr><td><a href="${to(r.q)}">${r.nome}</a></td><td class="num">${count(r.n)}</td><td class="num">${money(r.ricavato)}</td></tr>`)}</tbody></table></div></section>` : ''}</div></section>`;
}
