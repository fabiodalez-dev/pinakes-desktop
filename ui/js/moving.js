// Moving house: boxes filled by reading codes, their paper, the day they arrive, and everything back on a shelf.
import { $, $$, api, ask, count, day, fail, field, get, h, icon, mini, plural, put, save, shelf, t, toast, undoable } from './lib.js';
import { go, instead, render } from './app.js';
import { reader, readButton, whichCopy } from './places.js';
import { copyName } from './exemplars.js';

const titles = n => plural(n, '{n} titolo', '{n} titoli'), cartons = n => plural(n, '{n} scatola', '{n} scatole');
const named = s => t('Scatola {n}', { n: s.numero });
/** What a box is doing now: the dot beside it has the colour the states of a reading have. */
const state = s => h`<span class="stato ${s.svuotata ? 'letto' : s.arrivata ? 'in_lettura' : s.chiusa ? 'fuori' : ''}">${s.svuotata ? t('Svuotata') : s.arrivata ? t('Arrivata') : s.chiusa ? t('Chiusa') : t('Aperta')}</span>`;
const row = v => ({ id: v.libro_id, copertina: v.copertina, titolo: v.titolo });
/** Where a thing stood: a place, no place, or nobody knows. */
const from = v => v.da_percorso ? v.da_progressiva ? `${v.da_percorso} · ${v.da_progressiva}` : v.da_percorso : v.da_percorso === '' ? t('senza posto') : '';
const table = (boxes, n) => h`<div class="tabw"><table class="tab" id="scatole"><thead><tr><th>${t('Scatola')}</th><th>${t('Destinazione')}</th><th class="num">${t('Titoli')}</th><th>${t('Stato')}</th></tr></thead><tbody>${boxes.map(s => h`<tr data-id="${s.id}"><td><a href="#/trasloco/scatola/${s.id}">${named(s)}</a></td><td>${s.dove}</td><td class="num">${count(n(s))}</td><td>${state(s)}</td></tr>`)}</tbody></table></div>`;

/** The paper of a move, or of one of its boxes: the labels to stick on, what is inside, and for the whole move the boxes with where they go and what it all is worth. */
function paper(m, one) {
  const SIZES = [[148, 105], [100, 70], [200, 140]], q = one ? `&scatola=${one.id}` : '';
  return ask({
    title: one ? t('Stampa per la scatola {n}', { n: one.numero }) : t('Stampa per il trasloco'), ok: t('Crea il PDF'),
    body: h`${field('cosa', t('Che cosa'), 'etichette', { options: [['etichette', one ? t('Etichetta della scatola') : t('Etichette delle scatole')], ['contenuto', one ? t('Elenco del contenuto') : t('Elenco del contenuto di ogni scatola')], ...(one ? [] : [['riepilogo', t('Riepilogo delle scatole')], ['valori', t('Valori per l’assicurazione')]])] })}
      <div data-misura>${field('misura', t('Misura'), '148x105', { options: SIZES.map(([w, a]) => [`${w}x${a}`, `${w} × ${a} mm`]), help: t('Sull’etichetta: il numero in grande, il trasloco, la destinazione, quanti titoli contiene e il codice della scatola.') })}</div>`,
    ready: d => { const f = $('form', d), see = () => { $('[data-misura]', d).hidden = f.cosa.value !== 'etichette'; }; f.cosa.onchange = see; see(); },
    submit: async v => {
      const [w, a] = v.misura.split('x');
      const ok = v.cosa === 'etichette' ? await save('/labels?' + new URLSearchParams({ cosa: 'scatole', trasloco: m.id, misura: 'altra', larghezza: w, altezza: a, ...(one ? { ids: one.id } : {}) })) : await save(`/moving/${m.id}/paper?cosa=${v.cosa}${q}`);
      if (ok) toast(v.cosa === 'etichette' ? t('Etichette pronte.') : t('File esportato.'));
    },
  });
}
const details = m => h`${field('nome', t('Nome'), m?.nome, { ph: t('Casa nuova') })}${field('larghezza_scatola', t('Larghezza di una scatola (cm)'), m?.larghezza_scatola ?? '', { type: 'number', attrs: 'min="5" max="300" inputmode="numeric"', help: t('Quanti centimetri di dorsi entrano in una scatola: serve a dire quante scatole occorrono per uno scaffale.') })}${field('nota', t('Note'), m?.nota, { area: true })}`;
const past = list => list.length ? h`<section class="sez" id="passati"><div class="testa"><h2>${t('Traslochi passati')}</h2></div><ul class="righe">${list.map(x => h`<li><div><a href="#/trasloco/${x.id}"><b>${x.nome}</b></a><br><small>${[x.finito ? t('Dal {a} al {b}', { a: day(x.iniziato), b: day(x.finito) }) : t('Cominciato il {d}', { d: day(x.iniziato) }), cartons(x.scatole), titles(x.messi)].join(' · ')}</small></div></li>`)}</ul></section>` : '';

/** The move that is going on, with its boxes; or the way to begin one, and the ones that are over. */
export async function moving(el) {
  const r = await get('/moving'), m = r.aperto;
  if (!m) {
    put(el, h`<div class="testa" data-sopra="/scaffali"><div><h1>${t('Trasloco')}</h1><p>${t('Scatole numerate, riempite leggendo i codici: ogni titolo ricorda da dove viene e in quale scatola viaggia.')}</p></div></div>
      <div class="vuoto"><h2>${t('Nessun trasloco in corso')}</h2><p>${t('Dai un nome al trasloco, poi crea le scatole e riempile. Dalla biblioteca non viene tolto niente.')}</p><div class="azioni"><button class="b p" id="comincia" data-primo>${icon('scatola')}${t('Comincia un trasloco')}</button></div></div>${past(r.passati)}`);
    $('#comincia', el).onclick = async () => { if (await ask({ title: t('Comincia un trasloco'), ok: t('Comincia'), body: details(), submit: v => api('POST', '/moving', v) })) render(); };
    return;
  }
  const n = m.scatole.length;
  put(el, h`<div class="testa" data-sopra="/scaffali"><div><h1>${m.nome}</h1><p>${t('Trasloco cominciato il {d}.', { d: day(m.iniziato) })}${m.nota ? h`<br><span dir="auto">${m.nota}</span>` : ''}</p></div>
    <div class="azioni"><a class="b" href="#/trasloco/arrivo">${icon('spunta')}${t('Giorno dell’arrivo')}</a><button class="b" id="carta">${icon('file')}${t('Stampa')}</button><button class="b" id="mod">${icon('matita')}${t('Modifica')}</button><button class="b" id="fine">${t('Chiudi il trasloco')}</button><button class="b p" id="nuova" data-primo>${icon('piu')}${t('Nuova scatola')}</button></div></div>
    ${n ? h`<ul class="cifre"><li><b>${count(n)}</b>${plural(n, 'scatola', 'scatole')}</li><li><b>${count(m.dentro)}</b>${t('titoli in scatola')}</li><li><b>${t('{n} di {m}', { n: count(m.arrivata), m: count(n) })}</b>${t('arrivate')}</li><li><b>${count(m.svuotata)}</b>${t('svuotate')}</li></ul>${table(m.scatole, s => s.dentro)}`
      : h`<div class="vuoto"><h2>${t('Nessuna scatola')}</h2><p>${t('Crea la prima e leggi i codici di quello che ci metti. Dalla pagina di uno scaffale, «Metti in scatole» lo fa per tutto lo scaffale.')}</p><div class="azioni"><a class="b" href="#/scaffali">${t('Tutti gli scaffali')}</a></div></div>`}
    ${r.in_prestito.length ? h`<section class="sez" id="fuori"><div class="testa"><h2>${t('In prestito: {n}', { n: count(r.in_prestito.length) })}</h2></div><p>${t('Quello che è in prestito resta fuori dalle scatole finché non rientra.')}</p><ul class="righe">${r.in_prestito.map(x => h`<li><div><a href="#/libro/${x.libro_id}"><b>${x.titolo}</b></a><br><small>${x.persona}</small></div></li>`)}</ul></section>` : ''}${past(r.passati)}`);
  $('#nuova', el).onclick = () => api('POST', `/moving/${m.id}/boxes`).then(s => go(`/trasloco/scatola/${s.id}`), fail);
  $('#carta', el).onclick = () => n ? paper(m) : toast(t('Non c’è ancora nessuna scatola.'), true);
  $('#mod', el).onclick = async () => { if (await ask({ title: t('Modifica il trasloco'), body: details(m), submit: v => api('PUT', `/moving/${m.id}`, v) })) render(); };
  $('#fine', el).onclick = async () => {
    // one with nothing in its boxes was begun by mistake: it leaves no trace
    if (!m.messi) { if (await ask({ title: t('Chiudi il trasloco'), ok: t('Elimina il trasloco'), danger: true, body: h`<p>${t('In questo trasloco non è stato messo niente in scatola: viene eliminato, con le sue scatole vuote.')}</p>`, submit: () => api('DELETE', `/moving/${m.id}`) })) render(); return; }
    const left = m.dentro ? h`<p>${t('Titoli ancora in scatola: {n}. Restano dove sono: ogni scatola rimane tra i posti finché non viene svuotata.', { n: count(m.dentro) })}</p>` : '';
    if (await ask({ title: t('Chiudi il trasloco'), ok: t('Chiudi il trasloco'), body: h`<p>${t('Le scatole vuote vengono tolte dai posti e il trasloco resta nello storico. Dalla biblioteca non viene tolto niente.')}</p>${left}`, submit: () => api('POST', `/moving/${m.id}/close`) })) go(`/trasloco/${m.id}`);
  };
}

/** A move that is over: how many boxes, how much went into them, and what nobody has taken out yet. */
export async function moved(el, p) {
  const m = await get(`/moving/${p[1]}`);
  if (!m.finito) return void instead('/trasloco');
  put(el, h`<div class="testa" data-sopra="/trasloco"><div><h1>${m.nome}</h1><p>${t('Dal {a} al {b}', { a: day(m.iniziato), b: day(m.finito) })}${m.nota ? h`<br><span dir="auto">${m.nota}</span>` : ''}</p></div><div class="azioni"><a class="b" href="#/trasloco">${t('Trasloco')}</a>${m.scatole.length ? h`<button class="b" id="carta">${icon('file')}${t('Riepilogo delle scatole')}</button>` : ''}</div></div>
    <ul class="cifre"><li><b>${count(m.scatole.length)}</b>${plural(m.scatole.length, 'scatola', 'scatole')}</li><li><b>${count(m.messi)}</b>${t('titoli messi in scatola')}</li><li><b>${count(m.rimasti.length)}</b>${t('rimasti in scatola')}</li></ul>${m.scatole.length ? table(m.scatole, s => s.messi) : ''}
    ${m.rimasti.length ? h`<section class="sez" id="rimasti"><div class="testa"><h2>${t('Rimasti in scatola: {n}', { n: count(m.rimasti.length) })}</h2></div><p>${t('Non sono stati tolti dalle scatole. Ogni scatola resta tra i posti finché non viene svuotata.')}</p><ul class="righe">${m.rimasti.map(v => h`<li><div><a href="#/libro/${v.libro_id}"><b>${v.titolo}</b></a>${v.copie_totali > 1 ? h` <small>${copyName(v)}</small>` : ''}<br><small>${[v.autore, t('Scatola {n}', { n: v.scatola })].filter(Boolean).join(' · ')}</small></div></li>`)}</ul></section>` : ''}`);
  $('#carta', el)?.addEventListener('click', () => save(`/moving/${m.id}/paper?cosa=riepilogo`).then(ok => ok && toast(t('File esportato.')), fail));
}

/** One box: filled by reading codes while it is open, as it was closed while it travels, emptied once it has arrived. */
export async function box(el, p) {
  let s = await get(`/moving/boxes/${p[1]}`), said = '';
  const places = s.trasloco.finito ? [] : (await get('/shelves')).items.filter(x => !s.trasloco.posizioni.includes(x.id));
  put(el, h`<div id="capo" data-sopra="${s.trasloco.finito ? `/trasloco/${s.trasloco.id}` : '/trasloco'}"></div>
    <form id="lettura" class="barra"><label class="cerca">${icon('cerca')}<span class="sr">${t('Codice del titolo o di un’altra scatola')}</span><input name="codice" autocomplete="off" spellcheck="false" data-primo placeholder="${t('Codice del titolo o di un’altra scatola')}"></label>${readButton()}<button class="b">${t('Registra')}</button></form>
    <p class="avviso" role="status"></p><form id="dove" class="griglia">${field('destinazione', t('Destinazione'), s.destinazione, { ph: t('Studio, primo piano') })}${field('destinazione_id', t('Posto della casa nuova'), s.destinazione_id, { options: [['', t('Non ancora tra i posti')], ...places.map(x => [x.id, shelf(x)])] })}</form><section id="voci" class="sez"></section>`);
  const form = $('#lettura', el), where = $('#dove', el), note = $('[role=status]', el);
  const undo = async (voci, boxes) => { try { const r = await api('POST', '/moving/back', { voci, scatole: boxes }); await draw(t('Rimessi dov’erano: {n}.', { n: count(r.rimessi) }) + (r.lasciati.length ? ' ' + t('Rimasti nella scatola, perché il loro posto non c’è più: {t}.', { t: r.lasciati.join(', ') }) : '')); } catch (e) { fail(e); } };
  const set = b => api('PUT', `/moving/boxes/${s.id}`, b).then(() => draw(''), fail);
  /** The page follows the box: its name and buttons, the field for the codes while it is open, what is inside. */
  async function draw(text) {
    if (text !== undefined) { s = await get(`/moving/boxes/${s.id}`); said = text; }
    const over = !!s.trasloco.finito, open = !over && !s.chiusa, here = !!s.arrivata, inside_ = s.voci.filter(v => !v.tolta), out = s.voci.filter(v => v.tolta);
    put($('#capo', el), h`<div class="testa"><div><h1>${named(s)}</h1><p>${t('Trasloco «{t}»', { t: s.trasloco.nome })} · ${titles(s.dentro)} · ${state(s)}${s.dove ? h`<br>${t('Destinazione: {d}', { d: s.dove })}` : ''}</p></div>
      <div class="azioni"><a class="b" href="#${over ? `/trasloco/${s.trasloco.id}` : '/trasloco'}">${t('Tutte le scatole')}</a>${over ? '' : h`<button class="b" id="carta">${icon('tag')}${t('Etichetta ed elenco')}</button>`}
      ${over ? '' : here ? h`${inside_.length ? h`<a class="b p" href="#/scaffali/sposta${s.destinazione_id ? `?posto=${s.destinazione_id}` : ''}">${icon('camera')}${t('Sistema leggendo i codici')}</a>` : ''}` : s.chiusa ? h`<button class="b" id="riapri">${t('Riapri la scatola')}</button><button class="b p" id="arrivata">${icon('spunta')}${t('È arrivata')}</button>` : h`${s.voci.length ? '' : h`<button class="b" id="via">${icon('cestino')}${t('Elimina la scatola')}</button>`}<button class="b" id="chiudi">${t('Chiudi la scatola')}</button><button class="b p" id="altra">${icon('piu')}${t('Nuova scatola')}</button>`}</div></div>`);
    form.hidden = !open || here; where.hidden = over || here;
    note.hidden = over;
    note.textContent = said || (here ? inside_.length ? t('La scatola è arrivata: rimetti ogni titolo dov’era, o sistemalo su un altro scaffale leggendo i codici.') : t('La scatola è vuota.') : s.chiusa ? t('La scatola è chiusa: il suo elenco resta com’è finché non arriva o non viene riaperta.') : t('Leggi il codice di ogni titolo che metti in questa scatola.'));
    const back = !over && (open || here), all = inside_.filter(v => v.torna);
    put($('#voci', el), h`${inside_.length ? h`<div class="testa"><h2>${t('Nella scatola: {n}', { n: count(inside_.length) })}</h2>${back && all.length > 1 ? h`<div class="azioni"><button type="button" class="b" data-tutti>${t('Rimetti tutto dov’era')}</button></div>` : ''}</div>
      <div class="tabw"><table class="tab"><thead><tr><th><span class="sr">${t('Copertina')}</span></th><th>${t('Titolo')}</th><th>${t('Era in')}</th><th><span class="sr">${t('Azioni')}</span></th></tr></thead><tbody>${inside_.map(v => h`<tr><td>${mini(row(v))}</td><td><a href="#/libro/${v.libro_id}">${v.titolo}</a>${v.copie_totali > 1 ? h` <small>${copyName(v)}</small>` : ''}<br>${v.autore}</td><td>${from(v)}</td><td><div class="azioni una">${back && v.torna ? h`<button type="button" class="b" data-torna="${v.id}" aria-label="${t('Rimetti dov’era')}: ${v.titolo}">${t('Rimetti dov’era')}</button>` : ''}</div></td></tr>`)}</tbody></table></div>` : ''}
      ${out.length ? h`<section class="sez" id="tolti"><div class="testa"><h2>${t('Già tolti: {n}', { n: count(out.length) })}</h2></div><ul class="righe">${out.map(v => h`<li><div><a href="#/libro/${v.libro_id}"><b>${v.titolo}</b></a>${v.copie_totali > 1 ? h` <small>${copyName(v)}</small>` : ''}<br><small>${v.autore}</small></div></li>`)}</ul></section>` : ''}`);
    $('#carta', el)?.addEventListener('click', () => paper(s.trasloco, s));
    $('#chiudi', el)?.addEventListener('click', () => set({ chiusa: true }));
    $('#riapri', el)?.addEventListener('click', () => set({ chiusa: false }));
    $('#arrivata', el)?.addEventListener('click', () => set({ arrivata: true }));
    $('#altra', el)?.addEventListener('click', () => api('POST', `/moving/${s.trasloco.id}/boxes`).then(x => go(`/trasloco/scatola/${x.id}`), fail));
    $('#via', el)?.addEventListener('click', () => api('DELETE', `/moving/boxes/${s.id}`).then(() => go('/trasloco'), fail));
    $('[data-tutti]', el)?.addEventListener('click', () => undo(all.map(v => v.id)));
    $$('[data-torna]', el).forEach(b => b.onclick = () => undo([+b.dataset.torna]));
    return note.textContent;
  }
  where.onsubmit = e => e.preventDefault();
  $$('input,select', where).forEach(i => i.onchange = () => api('PUT', `/moving/boxes/${s.id}`, { [i.name]: i.name === 'destinazione_id' ? +i.value || null : i.value }).then(() => draw(t('Destinazione salvata.')), fail));
  const take = async (codice, copia_id) => {
    const r = await api('POST', `/moving/boxes/${s.id}/pack`, { codice, copia_id });
    // the label of another box of the move: the codes read from now on go in that one
    if (r.tipo === 'scatola') { history.replaceState(history.state, '', `#/trasloco/scatola/${r.scatola.id}`); s = { ...s, id: r.scatola.id }; const text = await draw(''); where.destinazione.value = s.destinazione ?? ''; where.destinazione_id.value = s.destinazione_id ?? ''; return text; }
    if (r.tipo === 'ignoto') return draw(t('Nessuna scheda ha il codice {c}.', { c: r.codice }));
    if (r.tipo === 'scegli') { const k = await whichCopy(r.copie); return k ? take('', k) : ''; }
    if (r.tipo === 'prestito') return draw(t('«{t}» è in prestito a {p}: resta fuori dalle scatole.', { t: r.titolo, p: r.persona }));
    if (r.tipo === 'gia') return draw(t('«{t}» è già in questa scatola.', { t: r.voce.titolo }));
    const text = await draw(t('«{t}» è nella scatola {n}.', { t: r.voce.titolo, n: r.scatola.numero }));
    // taken back from the notice, from the last operations and with the keys: the page then says what the box says
    const here = location.hash, v = r.voce;
    undoable(text, [['POST', '/moving/back', { voci: [v.id] }]], async () => {
      if (location.hash !== here) return render();
      await draw('');
      said = s.voci.some(x => x.id === v.id && !x.tolta) ? t('Rimasti nella scatola, perché il loro posto non c’è più: {t}.', { t: v.titolo }) : t('Rimessi dov’erano: {n}.', { n: count(1) });
      draw();
    });
    return text;
  };
  reader(form, c => take(c));
  await draw();
}

/** The day the boxes arrive: each one ticked as it comes through the door, or by reading its label. */
export async function arrival(el) {
  const m = (await get('/moving')).aperto;
  if (!m) return void instead('/trasloco');
  const boxes = m.scatole;
  put(el, h`<div class="testa" data-sopra="/trasloco"><div><h1>${t('Giorno dell’arrivo')}</h1><p>${t('Trasloco «{t}»', { t: m.nome })}</p></div><div class="azioni"><a class="b" href="#/trasloco">${t('Tutte le scatole')}</a></div></div>
    ${boxes.length ? h`<form id="lettura" class="barra"><label class="cerca">${icon('cerca')}<span class="sr">${t('Codice o numero della scatola')}</span><input name="codice" autocomplete="off" spellcheck="false" data-primo placeholder="${t('Codice o numero della scatola')}"></label>${readButton()}<button class="b">${t('Registra')}</button></form>
    <p class="avviso" role="status"></p><div id="mancano"></div>
    <ul class="arrivo" id="scatole">${boxes.map(s => h`<li data-id="${s.id}"><span class="n">${s.numero}</span><div><b>${s.dove || t('Senza destinazione')}</b><br><small>${titles(s.dentro)}</small> <button type="button" class="link" data-dentro aria-expanded="false">${t('Che cosa contiene')}</button></div><label class="check"><input type="checkbox" data-arrivata ${s.arrivata ? h`checked` : ''}> ${t('Arrivata')}<span class="sr">: ${named(s)}</span></label><div class="dentro" hidden></div></li>`)}</ul>`
      : h`<div class="vuoto"><h2>${t('Nessuna scatola')}</h2><p>${t('Non c’è ancora nessuna scatola.')}</p><div class="azioni"><a class="b" href="#/trasloco">${t('Trasloco')}</a></div></div>`}`);
  if (!boxes.length) return;
  const note = $('[role=status]', el), of = id => $(`#scatole [data-id="${id}"]`, el);
  let said = '';
  const see = text => {
    said = text ?? said;
    const here = boxes.filter(s => s.arrivata).length, missing = boxes.filter(s => !s.arrivata);
    note.textContent = said || (missing.length ? t('Leggi l’etichetta di ogni scatola che arriva, o spuntala nell’elenco.') : t('Sono arrivate tutte.'));
    // what has not come through the door yet, by its number: a touch leads to its row, where what it holds is said
    put($('#mancano', el), h`<ul class="cifre"><li><b>${t('{n} di {m}', { n: count(here), m: count(boxes.length) })}</b>${t('arrivate')}</li></ul>${missing.length ? h`<div class="chips" role="group" aria-label="${t('Mancano')}" style="align-items:center"><span>${t('Mancano')}</span>${missing.map(s => h`<button type="button" class="chip" data-va="${s.id}" aria-label="${named(s)}">${s.numero}</button>`)}</div>` : ''}`);
    $$('[data-va]', el).forEach(b => b.onclick = () => { const r = of(b.dataset.va); r.scrollIntoView({ block: 'center' }); $('[data-arrivata]', r).focus(); });
    return note.textContent;
  };
  const mark = (s, on) => { s.arrivata = on; const r = of(s.id); $('[data-arrivata]', r).checked = !!on; };
  $$('#scatole li', el).forEach(r => {
    const s = boxes.find(x => x.id == r.dataset.id), tick = $('[data-arrivata]', r), more = $('[data-dentro]', r), list = $('.dentro', r);
    tick.onchange = async () => { const on = tick.checked; try { const x = await api('PUT', `/moving/boxes/${s.id}`, { arrivata: on }); mark(s, x.arrivata); see(on ? t('Scatola {n}: arrivata.', { n: s.numero }) : ''); } catch (e) { tick.checked = !on; fail(e); } };
    more.onclick = async () => {
      const open = more.getAttribute('aria-expanded') !== 'true';
      if (open && !list.childElementCount) { try { const x = await get(`/moving/boxes/${s.id}`), inside_ = x.voci.filter(v => !v.tolta); put(list, inside_.length ? h`<ul class="righe">${inside_.map(v => h`<li><div><a href="#/libro/${v.libro_id}"><b>${v.titolo}</b></a><br><small>${[v.autore, from(v)].filter(Boolean).join(' · ')}</small></div></li>`)}</ul>` : h`<p>${t('La scatola è vuota.')}</p>`); } catch (e) { return fail(e); } }
      more.setAttribute('aria-expanded', String(open)); list.hidden = !open;
    };
  });
  reader($('#lettura', el), async c => {
    const r = await api('POST', `/moving/${m.id}/arrive`, { codice: c });
    if (r.tipo === 'ignoto') return see(t('Nessuna scatola di questo trasloco ha il codice {c}.', { c: r.codice }));
    const s = boxes.find(x => x.id === r.scatola.id);
    mark(s, r.scatola.arrivata);
    return see(r.tipo === 'gia' ? t('La scatola {n} era già arrivata.', { n: s.numero }) : t('Scatola {n}: arrivata.', { n: s.numero }));
  });
  see();
}

/** On the page of a shelf, while a move is going on: everything that stands on it, into as many boxes as it takes. */
export async function boxing(el, id) {
  const m = (await get('/moving').catch(() => null))?.aperto, bar = $('.testa .azioni', el);
  if (!m || !bar || id === m.posizione_id || m.scatole.some(s => s.posizione_id === id)) return;
  const b = put(document.createElement('button'), h`${icon('scatola')}${t('Metti in scatole')}`);
  b.type = 'button'; b.className = 'b'; b.id = 'inscatola';
  bar.append(b);
  b.onclick = async () => {
    try {
      const p = await get('/moving/plan', { posto: id }), out = p.in_prestito.length ? h`<p>${t('In prestito, restano fuori: {t}.', { t: p.in_prestito.map(x => x.titolo).join(', ') })}</p>` : '';
      if (!p.titoli) return void toast(p.in_prestito.length ? t('Qui c’è solo quello che è in prestito: resta fuori dalle scatole.') : t('Qui non c’è niente da mettere in scatola.'), true);
      const r = await ask({
        title: t('Metti in scatole questo scaffale'), ok: t('Metti in scatole'),
        body: h`<ul class="cifre"><li><b>${count(p.titoli)}</b>${plural(p.titoli, 'titolo', 'titoli')}</li><li><b>${count(p.centimetri)} cm</b>${t('spessore stimato')}</li><li><b>${count(p.scatole)}</b>${t('scatole da {n} cm', { n: count(p.larghezza_scatola) })}</li></ul>
          <p>${t('Le scatole vengono create e riempite nell’ordine dello scaffale. Lo spessore è stimato dalle pagine: una scatola può risultare un po’ più o meno piena.')}</p>${out}${field('destinazione', t('Destinazione'), m.scatole.at(-1)?.destinazione, { ph: t('Studio, primo piano') })}`,
        submit: v => api('POST', `/moving/${m.id}/shelf`, { posto: id, destinazione: v.destinazione }),
      });
      if (!r) return;
      undoable(t('Messi in scatola: {n}. Scatole nuove: {s}.', { n: count(r.voci.length), s: count(r.scatole.length) }), [['POST', '/moving/back', { voci: r.voci, scatole: r.scatole }]]);
      render();
    } catch (e) { fail(e); }
  };
}
