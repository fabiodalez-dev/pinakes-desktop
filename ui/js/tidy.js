// What is left to put in order, and many codes added one after the other.
import { $, $$, api, ask, by, count, cover, fail, field, get, h, icon, inside, put, scanButton, shelf, statesOf, t, toast } from './lib.js';
import { go, render } from './app.js';
import { fillPanel } from './fill.js';
import { complete } from './books.js';
import { replaceDialog } from './changes.js';
import { withUndo } from './story.js';
import { worldcat } from './services.js';
import { dropPhotos, inPhotos, waiting as seen } from './camera.js';
import { already, editionTasks, wireEditionTasks } from './works.js';

export async function tidy(el) {
  // the folders are of this computer: from the home network nobody sees them
  const [o, dirs, queue] = await Promise.all([get('/tidy'), inside.is ? { nuovi: 0, mancanti: [] } : get('/folders'), inside.is ? null : get('/books/missing-media')]);
  if (!el.current()) return;
  const line = (n, name, why, act) => n ? h`<article class="riquadro compito"><b>${count(n)}</b><div><h2>${name}</h2><p>${why}</p></div>${act}</article>` : '';
  const open = f => h`<a class="b" href="#/libri?${f}=1">${t('Vedi quali')}</a>`;
  const list = [
    line(o.da_ricontrollare, t('Edizioni da ricontrollare'), t('Controlla i dati di questa edizione.'), open('da_ricontrollare')),
    line(o.incompleti, t('Schede da completare'), t('Schede senza copertina, autore, editore, anno o descrizione, da completare con i cataloghi.'), h`<button class="b p" id="completa">${icon('rete')}${t('Completa i dati')}</button>`),
    line(o.recenti, t('Già cercate da poco'), t('I cataloghi non hanno altri dati. Un nuovo tentativo automatico avviene dopo un mese.'), h`<button class="b" id="ancora">${t('Riprova adesso')}</button>`),
    line(o.senza_copertina, t('Senza copertina'), t('Dalla scheda puoi usare un’immagine tua o un indirizzo.'), open('senza_copertina')),
    line(o.senza_posizione, t('Senza una posizione'), t('Selezionali e assegna la mensola a tutti insieme.'), open('senza_posizione')),
    line(dirs.nuovi, t('File nuovi nelle cartelle seguite'), t('Non sono ancora nella biblioteca.'), h`<a class="b" href="#/aggiungi/cartelle">${t('Vedi quali')}</a>`),
    line(dirs.mancanti.length, t('File collegati non trovati'), t('Sono stati spostati fuori dalle cartelle seguite o eliminati.'), h`<a class="b" href="#/aggiungi/cartelle">${t('Vedi quali')}</a>`),
  ].filter(Boolean);
  put(el, h`<div class="testa"><div><h1>${t('Da sistemare')}</h1><p>${t('Doppioni, copertine e dati mancanti nella biblioteca.')}</p></div><div class="azioni"><button class="b" id="sost">${t('Trova e sostituisci')}</button></div></div>
    ${queue ? h`<section class="riquadro" data-recupero></section>` : ''}
    ${list.length || o.doppioni || o.edizioni ? h`<div class="compiti">${list}</div>` : h`<div class="vuoto"><h2>${t('È tutto in ordine')}</h2><p>${t('Nessun doppione, nessun dato mancante.')}</p><a class="b" href="#/catalogo">${t('Catalogo')}</a></div>`}
    ${o.doppioni ? h`<section class="sez" id="doppioni"><h2>${t('Doppioni probabili: {n}', { n: count(o.doppioni) })}</h2><p>${t('Stesso titolo e stesso autore. Unendoli, la scheda che tieni prende quello che le manca, i prestiti e le letture delle altre, che finiscono nel cestino.')}</p>
      ${o.gruppi.map((g, i) => h`<article class="doppi" data-g="${i}"><ul>${g.map(b => h`<li>${cover(b)}<div><a href="#/libro/${b.id}">${b.titolo}</a><p>${by(b)}</p><p>${[b.editori[0]?.nome, b.anno_pubblicazione, b.isbn13, b.posizione, b.is_desiderata ? t('Desiderato') : ''].filter(Boolean).join(' · ')}</p></div></li>`)}</ul>
        <div class="azioni"><button class="b p" data-unisci>${t('Unisci')}</button><button class="b" data-diversi>${t('Sono diversi')}</button></div></article>`)}</section>` : ''}${editionTasks(o)}`);
  if (queue) fillPanel(el, queue, render);
  $('#sost', el).onclick = async () => { const r = await replaceDialog(); if (r) { await render(); withUndo(t('Libri modificati: {n}', { n: r.n }), r); } };
  const fill = async all => { try { await complete((await get('/books/incomplete', all ? { tutti: 1 } : {})).ids); } catch (e) { fail(e); } };
  $('#completa', el)?.addEventListener('click', () => fill());
  $('#ancora', el)?.addEventListener('click', () => fill(true));
  wireEditionTasks(el, o);
  $$('#doppioni .doppi', el).forEach(d => {
    const g = o.gruppi[d.dataset.g];
    $('[data-unisci]', d).onclick = async () => {
      // the record with more in it is proposed
      const full = b => Object.values(b).filter(v => v != null && v !== '' && v?.length !== 0).length, best = g.reduce((a, b) => full(b) > full(a) ? b : a);
      const say = b => [b.titolo, b.editori[0]?.nome, b.anno_pubblicazione, b.isbn13, b.posizione].filter(Boolean).join(' · ') + ` (n. ${b.id})`;
      const r = await ask({
        title: t('Unisci le schede'), ok: t('Unisci'),
        body: h`${field('tieni', t('Scheda da tenere'), best.id, { options: g.map(b => [b.id, say(b)]) })}${field('copie', t('Quante copie possiedi davvero'), Math.max(1, ...g.map(b => b.copie_totali)), { type: 'number', attrs: 'min="1" max="2000"' })}`,
        submit: v => api('POST', '/books/merge', { tieni: +v.tieni, altri: g.map(b => b.id).filter(i => i !== +v.tieni), copie: +v.copie || 1 }),
      });
      if (r) { toast(t('Schede unite.'), false, [t('Apri'), () => go(`/libro/${r.id}`)]); render(); }
    };
    $('[data-diversi]', d).onclick = async () => { try { await api('POST', '/tidy/apart', { ids: g.map(b => b.id) }); render(); } catch (e) { fail(e); } };
  });
}

// ---- many codes in a row -----------------------------------------------------
// the list outlives its page: one may look at an item and come back while the others arrive
const rows = [];
let kept = { posizione_id: '', stato_lettura: 'da_leggere' }, tail = Promise.resolve(), busy = 0;
const waiting = [];
/** Two questions at a time: the catalogues are public. */
const turn = async f => {
  if (busy >= 2) await new Promise(ok => waiting.push(ok)); else busy++;
  try { return await f(); } finally { const next = waiting.shift(); if (next) next(); else busy--; }
};
export const running = () => rows.some(r => r.stato === 'cerco');

/** With hundreds of rows the page is drawn twice a second, not once for each answer. */
let later = null, changes = Promise.resolve();

export async function endBatch() {
  await tail;
  await changes;
  clearTimeout(later);
  later = null;
  rows.length = 0;
  kept = { posizione_id: '', stato_lettura: 'da_leggere' };
  seen.length = 0;
}
const soon = draw => { if (rows.length < 200) draw(); else later ??= setTimeout(() => { later = null; draw(); }, 500); };

function enqueue(code, draw, done) {
  const plain = code.replace(/[\s-]/g, '').toUpperCase();
  if (rows.some(r => r.plain === plain && r.stato !== 'errore' && r.stato !== 'ignoto')) { toast(t('L’hai già letto in questo giro.')); return; }
  const r = { code, plain, done, stato: 'cerco', set: { posizione_id: kept.posizione_id ? +kept.posizione_id : null, stato_lettura: kept.stato_lettura } };
  rows.unshift(r); soon(draw);
  search(r, draw);
}
function search(r, draw) {
  r.stato = 'cerco';
  const found = turn(() => get('/lookup', { isbn: r.code }));
  found.catch(() => {});
  // saved in the order they were read, so that a shelf keeps the order of the books
  tail = tail.then(async () => {
    try {
      const x = await found;
      if (x.posseduto) Object.assign(r, { stato: 'avevi', id: x.posseduto.id, titolo: x.posseduto.titolo });
      else if (!x.libro.titolo) r.stato = 'ignoto';
      else { const b = await api('POST', '/books', { ...x.libro, ...r.set }); Object.assign(r, { stato: 'ok', id: b.id, titolo: b.titolo, autore: by(b), libro: b, altre: b.altre_edizioni }); }
    } catch (e) { Object.assign(r, { stato: e.status === 404 ? 'ignoto' : 'errore', perche: e.message }); }
    r.done?.(r.id);
    soon(draw);
  });
}

export async function batch(el) {
  await changes;
  const [{ items: shelves }, saved] = await Promise.all([get('/shelves'), inside.is ? null : get('/scan/queue')]);
  put(el, h`<div class="testa"><div><h1>${t('Aggiungi a raffica')}</h1><p>${t('Leggi i codici in sequenza con il lettore, o scrivili e premi Invio. La ricerca e l’aggiunta avvengono in secondo piano.')}</p></div><a class="b" href="#/aggiungi">${t('Uno alla volta')}</a></div>
    ${saved ? h`<p><label><input type="checkbox" id="rinvia"> ${t('Salva le scansioni per dopo')}</label></p><div id="attesa-codici" aria-live="polite" hidden></div>` : ''}
    <form class="barra" id="raffica"><label class="cerca">${icon('cerca')}<span class="sr">${t('Codice')}</span><input name="q" data-primo autocomplete="off" inputmode="numeric" placeholder="${t('ISBN o codice a barre')}"></label>${scanButton('molti')}<button class="b p">${t('Aggiungi')}</button></form>
    <p><label class="b">${icon('foto')}<span>${t('Da fotografie')}</span><input type="file" class="sr" id="foto-codici" accept="image/*" multiple></label> ${t('Puoi anche trascinarle qui: tutti i codici trovati vengono aggiunti.')}</p>
    <div class="griglia raffica">${field('posizione_id', t('Mettili in'), kept.posizione_id, { options: [['', t('Nessuna posizione')], ...shelves.map(s => [s.id, shelf(s)])] })}${field('stato_lettura', t('Lettura'), kept.stato_lettura, { options: Object.entries(statesOf('libro')).map(([k, l]) => [k, t(l)]) })}</div>
    <details class="blocco" id="elenco"><summary><h2>${t('Incolla un elenco di codici')}</h2></summary><form>${field('testo', t('Elenco'), '', { area: 1, attrs: 'rows="6" maxlength="1000000" spellcheck="false"', help: t('Uno per riga o separati da virgole, con o senza trattini. I codici sono riconosciuti anche all’interno di un testo.') })}<button class="b">${t('Controlla l’elenco')}</button></form><div aria-live="polite"></div></details>
    <p id="conto" role="status"></p><ul class="letti" id="letti"></ul>`);
  const f = $('#raffica', el), list = $('#letti', el);
  const SAY = { cerco: t('Ricerca in corso…'), ok: t('Aggiunto'), avevi: t('Ce l’hai già'), ignoto: t('Nessun catalogo lo conosce'), errore: t('Non riuscito') };
  const draw = () => {
    // a page left behind draws nothing: the one that takes its place reads the same list
    const box = $('#letti'), sum = $('#conto');
    const n = s => rows.filter(r => r.stato === s).length, lost = rows.filter(r => r.stato === 'ignoto');
    const target = box ?? list, told = sum ?? $('#conto', el);
    put(told, rows.length ? h`${t('Aggiunti: {n}', { n: n('ok') })}${n('cerco') ? h` · ${t('in arrivo: {n}', { n: n('cerco') })}` : ''}${lost.length ? h` · ${t('non trovati: {n}', { n: lost.length })} <button type="button" class="link" data-soli>${t('Aggiungili con il solo codice')}</button>` : ''}` : '');
    put(target, rows.map((r, i) => h`<li class="${r.stato}">${r.libro ? cover(r.libro) : h`<div class="cop k${i % 5}"></div>`}<div><b>${r.id ? h`<a href="#/libro/${r.id}">${r.titolo}</a>` : r.code}</b><p>${r.autore || (r.id ? r.code : '')}</p>${already(r.altre)}</div><span>${SAY[r.stato]}${r.stato === 'ignoto' ? h`<br>${worldcat(r.code)}` : ''}${r.stato === 'errore' ? h`: ${r.perche} <button type="button" class="link" data-riprova="${i}">${t('Riprova')}</button>` : ''}</span></li>`));
    $('[data-soli]', told)?.addEventListener('click', async () => {
      // taken at once out of those not found: a second press, here or on a page drawn again, finds none to add twice
      const mine = lost.filter(r => r.stato === 'ignoto');
      if (!mine.length) return;
      for (const r of mine) r.stato = 'cerco';
      draw();
      for (const r of mine) {
        const c = r.plain, isbn = /^\d{9}[\dX]$/.test(c) ? { isbn10: c } : /^97[89]\d{10}$/.test(c) ? { isbn13: c } : { ean: c };
        try { const b = await api('POST', '/books', { titolo: c, ...isbn, ...r.set }); Object.assign(r, { stato: 'ok', id: b.id, titolo: b.titolo }); r.done?.(r.id); } catch (e) { Object.assign(r, { stato: 'errore', perche: e.message }); }
      }
      draw(); $('#raffica')?.q.focus();
    });
    $$('[data-riprova]', target).forEach(b => b.onclick = () => { search(rows[b.dataset.riprova], draw); draw(); $('#raffica')?.q.focus(); });
  };
  const deferred = $('#rinvia', el);
  function pending(codes) {
    const box = $('#attesa-codici', el);
    if (!box) return;
    box.hidden = !codes.length;
    const available = codes.filter(c => !rows.some(r => r.plain === c && r.stato === 'cerco'));
    put(box, h`<details><summary>${t('Scansioni salvate: {n}', { n: count(codes.length) })}</summary><ul>${codes.map(c => h`<li>${c} <button class="link" data-code="${c}" aria-label="${t('Rimuovi')} ${c}">${t('Rimuovi')}</button></li>`)}</ul></details>
      <button class="b" type="button" data-resume>${t('Cerca e aggiungi: {n}', { n: count(available.length) })}</button>`);
    for (const b of $$('[data-code]', box)) b.onclick = () => update('remove', [b.dataset.code]);
    const resume = $('[data-resume]', box);
    resume.disabled = !available.length;
    resume.onclick = () => {
      resume.disabled = true;
      for (const c of available) {
        const remove = () => update('remove', [c]);
        if (rows.some(r => r.plain === c && r.id)) remove();
        else enqueue(c, draw, id => id ? remove() : pending(saved.items));
      }
    };
  }
  const update = (action, codes) => {
    changes = changes.then(async () => {
      const result = await api('PUT', '/scan/queue', { action, codes });
      if (action === 'add' && result.items.length === saved.items.length) toast(t('L’hai già letto in questo giro.'));
      saved.items = result.items;
      pending(result.items);
    }).catch(fail);
  };
  const capture = codes => {
    if (!codes.length) return;
    if (deferred?.checked) update('add', codes);
    else codes.forEach(c => enqueue(c, draw));
  };
  if (saved) {
    pending(saved.items);
    deferred.onchange = () => {
      put($('#elenco form + div', el), '');
      $('button:not([data-scan])', f).textContent = deferred.checked ? t('Salva') : t('Aggiungi');
      f.q.focus();
    };
  }
  f.onsubmit = e => {
    e.preventDefault();
    const s = f.q.value.trim(); f.q.focus();
    if (!s) return;
    if (!/^(isbn[\s:-]*)?[\d\s\-–]{8,}x?$/i.test(s)) { toast(t('Questo non è un codice: per cercare un titolo usa «Uno alla volta».'), true); f.q.select(); return; }
    f.q.value = ''; capture([s.replace(/^isbn[\s:-]*/i, '')]);
  };
  const from = all => { if (!all.length) return toast(t('Nessun codice nelle foto. Prova più da vicino, con le barre a fuoco.'), true); toast(t('Codici trovati: {n}', { n: all.length })); capture(all.filter(c => /^\d{8,14}$/.test(c))); };
  dropPhotos(el, from);
  $('#foto-codici', el).onchange = async e => { const l = [...e.target.files]; e.target.value = ''; toast(t('Ricerca dei codici nella foto…')); try { from(await inPhotos(l)); } catch (x) { fail(x); } };
  const paste = $('#elenco form', el), told = $('#elenco form + div', el);
  paste.onsubmit = async e => {
    e.preventDefault();
    const b = $('button', paste); b.disabled = true;
    try {
      const { items } = await api('POST', '/codes', { testo: paste.testo.value });
      // what this round has already read is not asked for again
      const had = c => rows.some(r => !['errore', 'ignoto'].includes(r.stato) && (r.plain === c || r.libro?.isbn13 === c));
      items.forEach(x => { if (x.stato === 'nuovo' && had(x.codice)) x.stato = 'ripetuto'; });
      const of = s => items.filter(x => x.stato === s), fresh = of('nuovo');
      const part = (s, name, bad, one) => { const l = of(s); return l.length ? h`<details class="avviso ${bad ? 'male' : ''}" ${bad ? h`open` : ''}><summary>${name.replace('{n}', count(l.length))}</summary><ul>${l.slice(0, 200).map(x => h`<li>${one(x)}</li>`)}</ul></details>` : ''; };
      put(told, !items.length ? h`<p class="avviso male">${t('Nessun codice trovato in questo testo.')}</p>` : h`<p>${t('Codici trovati: {n}', { n: count(items.length) })}</p>
        ${part('sbagliato', t('Non validi, non aggiunti: {n}'), true, x => x.scritto)}${part('ripetuto', t('Ripetuti: {n}'), false, x => x.scritto)}${part('posseduto', t('Già in biblioteca: {n}'), false, x => h`${x.scritto}: <a href="#/libro/${x.libro.id}">${x.libro.titolo}</a>${x.libro.is_desiderata ? ` (${t('Desiderato')})` : ''}`)}
        ${fresh.length ? h`<button type="button" class="b p">${deferred?.checked ? t('Salva') : t('Cerca e aggiungi: {n}', { n: count(fresh.length) })}</button>` : h`<p>${t('Non c’è niente di nuovo da aggiungere.')}</p>`}`);
      $('button', told)?.addEventListener('click', () => { put(told, ''); paste.reset(); $('#elenco', el).open = false; capture(fresh.map(x => x.codice)); f.q.focus(); });
      $('button', told)?.focus();
    } catch (x) { fail(x); }
    b.disabled = false;
  };
  if (seen.length) from(seen.splice(0));
  $$('.raffica select', el).forEach(x => x.onchange = () => { kept = { ...kept, [x.name]: x.value }; f.q.focus(); });
  draw();
}
