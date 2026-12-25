import { $, $$, api, ask, by, checkbox, chooseFolder, count, cover, day, fail, field, genreOptions, genreSearch, get, h, HOUSE, icon, locale, MAKER, MEDIA, mini, money, names, native, openLink, pager, people, place, put, rating, remoteCover, ROLES, save, scanButton, shelf, showError, shown, stars, state, STATES, statesOf, suggest, sure, t, toast, today, upload, values, waitFocus } from './lib.js';
import { go, render } from './app.js';
import { compareDialog, replaceDialog } from './changes.js';
import { lendDialog, loanTable, wireLoans } from './rest.js';
import { elsewhere, numberFields, showNumbers, takeNumbers, wireElsewhere, worldcat } from './services.js';
import { dropPhotos, waiting } from './camera.js';
import { copySection, wireCopies } from './exemplars.js';
import { groupSection, putDialog, wireGroups } from './groups.js';
import { diarySections, photoField, sendPhotos, suggestCondition, wireDiary } from './diary.js';

/** Covers and rows lead to the page to work on an item; in the area to look at things, to the one to look at it. */
export const shelfGrid = (items, pick, to = 'libro') => h`<ul class="scaffale">${items.map(b => h`<li class="volume"><a href="#/${to}/${b.id}">${cover(b)}<b>${b.titolo}</b><span class="a">${by(b)}</span>${state(b)} ${rating(b.rating)}</a>${pick ? h`<label class="sel"><input type="checkbox" value="${b.id}" ${pick.has(b.id) ? h`checked` : ''}><span class="sr">${t('Seleziona')} ${b.titolo}</span></label>` : ''}</li>`)}</ul>`;
export const table = (items, pick, to = 'libro') => h`<div class="tabw"><table class="tab"><thead><tr>${pick ? h`<th><span class="sr">${t('Seleziona')}</span></th>` : ''}<th><span class="sr">${t('Copertina')}</span></th><th>${t('Titolo')}</th><th>${t('Editore')}</th><th>${t('Anno')}</th><th>${t('Posizione')}</th><th>${t('Stato')}</th><th>${t('Voto')}</th></tr></thead><tbody>${items.map(b => h`<tr>${pick ? h`<td><input type="checkbox" value="${b.id}" ${pick.has(b.id) ? h`checked` : ''} aria-label="${t('Seleziona')} ${b.titolo}"></td>` : ''}<td>${mini(b)}</td><td><a href="#/${to}/${b.id}">${b.titolo}</a><br>${by(b)}</td><td>${b.editori[0]?.nome}</td><td>${b.anno_pubblicazione}</td><td>${place(b)}</td><td>${state(b)}</td><td>${rating(b.rating)}</td></tr>`)}</tbody></table></div>`;

const picked = new Set();
let view = null;
const FILTERS = ['stato', 'genere', 'media', 'lingua', 'posizione', 'collana', 'raccolta', 'autore', 'editore', 'voto', 'anno_da', 'anno_a', 'dewey', 'preferiti', 'prestati', 'senza_copertina', 'senza_posizione', 'da_ricontrollare'];

export async function list(el, _m, q, wish) {
  view ??= (await get('/settings')).vista || 'griglia';
  const p = Object.fromEntries([...q].filter(([, v]) => v !== ''));
  const ask_ = { per: view === 'lista' ? 60 : 48, ...p, desiderata: wish ? 1 : p.desiderata ?? 0 };
  const [r, genres, shelves, opt] = await Promise.all([get('/books', ask_), get('/genres'), get('/shelves'), get('/options')]);
  const names_ = {};
  await Promise.all([['autore', 'authors'], ['editore', 'publishers'], ['collana', 'series'], ['raccolta', 'collections']].filter(([k]) => p[k]).map(async ([k, e]) => { names_[k] = (await get(`/${e}/${p[k]}`).catch(() => ({}))).nome; }));
  const base = wish ? '/desideri' : '/libri';
  const set = (o, keep) => { const n = { ...p, ...(keep ? {} : { page: '' }), ...o }; go(base + '?' + new URLSearchParams(Object.entries(n).filter(([, v]) => v !== '' && v != null))); };
  const active = FILTERS.filter(k => p[k]);
  const label = { stato: v => t(STATES[v] || v), genere: v => genres.items.find(g => g.id == v)?.nome, media: v => t(MEDIA[v] || v), lingua: v => v, posizione: v => { const s = shelves.items.find(x => x.id == v); return s && shelf(s); }, voto: v => t('Almeno {n} stelle', { n: v }), anno_da: v => t('Dal {n}', { n: v }), anno_a: v => t('Fino al {n}', { n: v }), dewey: v => 'Dewey ' + v, preferiti: () => t('Preferiti'), da_ricontrollare: () => t('Da ricontrollare'), prestati: () => t('In prestito'), senza_copertina: () => t('Senza copertina'), senza_posizione: () => t('Senza posizione') };
  put(el, h`<div class="testa"><div><h1>${wish ? t('Desideri') : t('Collezione')}</h1><p>${wish ? t('Quello che vorresti: non conta nella collezione.') : ''} ${t('Risultati: {n}', { n: count(r.total) })}</p></div>
      <div class="azioni"><a class="b p" href="#/aggiungi${wish ? '?desiderio=1' : ''}">${icon('piu')}${wish ? t('Aggiungi un desiderio') : t('Aggiungi un libro')}</a></div></div>
    <form class="barra" role="search"><label class="cerca">${icon('cerca')}<span class="sr">${t('Cerca')}</span><input type="search" name="q" value="${p.q}" placeholder="${t('Titolo, autore, ISBN, parola chiave')}" aria-describedby="virg"></label>${scanButton('cerca')}
      <button type="button" class="b" id="filt" aria-expanded="false" aria-controls="filtri">${icon('filtro')}${t('Filtri')}${active.length ? h` (${active.length})` : ''}</button>
      <label><span class="sr">${t('Ordina per')}</span><select name="sort">${[['', t('Ultimi aggiunti')], ['titolo', t('Titolo')], ['autore', t('Autore')], ['anno', t('Anno')], ['collana', t('Collana')], ['voto', t('Voto')], ['letto', t('Data di lettura')], ['posizione', t('Posizione')], ...(p.media === 'dvd' || p.sort === 'imdb' ? [['imdb', t('Voto su IMDb')]] : [])].map(([k, l]) => h`<option value="${k}" ${k === (p.sort || '') ? h`selected` : ''}>${l}</option>`)}</select></label>
      ${p.sort ? h`<button type="button" class="b ico" id="dir" aria-label="${p.dir === 'desc' ? t('Ordine decrescente') : t('Ordine crescente')}">${p.dir === 'desc' ? '↓' : '↑'}</button>` : ''}
      <button type="button" class="b ico" id="vista" aria-label="${view === 'lista' ? t('Mostra copertine') : t('Mostra elenco')}">${icon(view === 'lista' ? 'griglia' : 'lista')}</button></form>
    <p class="nota" id="virg">${t('Tra virgolette cerchi le parole esatte, accenti compresi.')}</p>
    <form class="filtri" id="filtri" hidden><div class="griglia">
      ${field('stato', t('Lettura'), p.stato, { options: [['', t('Tutti')], ...Object.entries(STATES).map(([k, l]) => [k, t(l)])] })}
      ${field('genere', t('Genere'), p.genere, { options: genreOptions(genres.items, t('Tutti')) })}
      ${field('media', t('Tipo'), p.media, { options: [['', t('Tutti')], ...Object.entries(MEDIA).map(([k, l]) => [k, t(l)])] })}
      ${field('lingua', t('Lingua'), p.lingua, { options: [['', t('Tutte')], ...[...new Set(opt.lingue_usate.flatMap(l => l.nome.split(', ')))].map(l => [l, l])] })}
      ${field('posizione', t('Posizione'), p.posizione, { options: [['', t('Tutte')], ...shelves.items.map(s => [s.id, shelf(s)])] })}
      ${field('voto', t('Voto minimo'), p.voto, { options: [['', t('Tutti')], ...[5, 4, 3, 2, 1].map(n => [n, '★'.repeat(n)])] })}
      ${field('anno_da', t('Anno, dal'), p.anno_da, { type: 'number' })}${field('anno_a', t('Anno, al'), p.anno_a, { type: 'number' })}</div>
      <div class="azioni">${checkbox('preferiti', t('Preferiti'), p.preferiti)}${checkbox('prestati', t('In prestito'), p.prestati)}${checkbox('senza_copertina', t('Senza copertina'), p.senza_copertina)}${checkbox('senza_posizione', t('Senza posizione'), p.senza_posizione)}${checkbox('da_ricontrollare', t('Da ricontrollare'), p.da_ricontrollare)}<button class="b p">${t('Applica')}</button></div></form>
    ${active.length ? h`<div class="chips">${active.map(k => h`<button class="chip" data-off="${k}">${names_[k] ?? label[k]?.(p[k]) ?? p[k]}${icon('x')}<span class="sr">${t('Rimuovi')}</span></button>`)}<button class="link" id="azzera">${t('Rimuovi tutti i filtri')}</button></div>` : ''}
    <div id="esito">${r.items.length ? view === 'lista' ? table(r.items, picked) : shelfGrid(r.items, picked) : h`<div class="vuoto"><h2>${active.length || p.q ? t('Nessun libro corrisponde') : wish ? t('Nessun desiderio in lista') : t('Lo scaffale è ancora vuoto')}</h2><p>${active.length || p.q ? t('Prova con meno parole o togli qualche filtro.') : t('Bastano un ISBN o un titolo.')}</p><div class="azioni">${active.length || p.q ? h`<a class="b" href="#${base}">${t('Mostra tutto')}</a>` : h`<a class="b p" href="#/aggiungi${wish ? '?desiderio=1' : ''}">${wish ? t('Aggiungi un desiderio') : t('Aggiungi un libro')}</a>`}</div></div>`}</div>
    ${pager(r)}
    <button class="b ico cima" hidden aria-label="${t('Torna in cima')}">${icon('sopra')}</button>
    <div class="scelti" hidden></div>`);
  const bar = $('.barra', el), top = $('.cima', el), main = $('#main');
  top.onclick = () => { main.scrollTo({ top: 0, behavior: matchMedia('(prefers-reduced-motion: reduce)').matches ? 'auto' : 'smooth' }); bar.q.focus({ preventScroll: true }); };
  main.onscroll = () => { top.hidden = main.scrollTop < 500; };
  bar.onsubmit = e => { e.preventDefault(); set({ q: bar.q.value.trim() }); };
  let timer;
  bar.q.oninput = () => { clearTimeout(timer); timer = setTimeout(async () => { if (!bar.isConnected) return; set({ q: bar.q.value.trim() }); waitFocus('.cerca input'); }, 350); };
  bar.sort.onchange = () => set({ sort: bar.sort.value, dir: ['voto', 'letto', 'anno', 'imdb'].includes(bar.sort.value) ? 'desc' : '' });
  $('#dir', el)?.addEventListener('click', () => set({ dir: p.dir === 'desc' ? '' : 'desc' }));
  $('#vista', el).onclick = async () => { view = view === 'lista' ? 'griglia' : 'lista'; await api('PUT', '/settings', { vista: view }); render(); };
  $('#filt', el).onclick = e => { const f = $('#filtri', el); f.hidden = !f.hidden; e.currentTarget.setAttribute('aria-expanded', String(!f.hidden)); };
  $('#filtri', el).onsubmit = e => { e.preventDefault(); const v = values(e.target); for (const k in v) if (v[k] === 0) v[k] = ''; set(v); };
  $$('[data-off]', el).forEach(b => b.onclick = () => set({ [b.dataset.off]: '' }));
  $('#azzera', el)?.addEventListener('click', () => go(base + (p.q ? '?q=' + encodeURIComponent(p.q) : '')));
  $$('[data-p]', el).forEach(b => b.onclick = () => { set({ page: b.dataset.p }, true); $('#main').scrollTop = 0; });
  const box = $('.scelti', el);
  const draw = () => {
    box.hidden = !picked.size;
    $('#esito', el).classList.toggle('scegli', !!picked.size);
    put(box, h`<span role="status">${t('Selezionati: {n}', { n: picked.size })}</span><button class="b" data-a="tutti">${t('Tutta la pagina')}</button>${r.total > r.items.length ? h`<button class="b" data-a="ogni">${t('Tutti i {n} risultati', { n: count(r.total) })}</button>` : ''}<button class="b" data-a="modifica">${t('Modifica')}</button><button class="b" data-a="raccolta">${t('Metti in una raccolta')}</button><button class="b" data-a="completa">${t('Completa i dati')}</button><button class="b" data-a="sostituisci">${t('Sostituisci')}</button><button class="b" data-a="etichette">${t('Etichette')}</button><button class="b" data-a="esporta">${t('Esporta')}</button><button class="b d" data-a="elimina">${t('Elimina')}</button><button class="b" data-a="niente">${t('Annulla')}</button>`);
    $$('[data-a]', box).forEach(b => b.onclick = () => ACT[b.dataset.a]());
  };
  const ACT = {
    tutti: () => { $$('#esito input[type=checkbox]', el).forEach(c => { c.checked = true; picked.add(+c.value); }); draw(); },
    ogni: async () => { const f = Object.fromEntries(Object.entries(ask_).filter(([k]) => !['page', 'per', 'sort', 'dir'].includes(k))); try { (await get('/books/ids', f)).ids.forEach(i => picked.add(i)); $$('#esito input[type=checkbox]', el).forEach(c => { c.checked = picked.has(+c.value); }); draw(); } catch (e) { fail(e); } },
    niente: () => { picked.clear(); $$('#esito input[type=checkbox]', el).forEach(c => { c.checked = false; }); draw(); },
    esporta: () => exportDialog([...picked]), etichette: () => labelDialog({ ids: [...picked] }), completa: () => complete([...picked]),
    raccolta: async () => { if (await putDialog([...picked])) { picked.clear(); render(); } },
    sostituisci: async () => { const n = await replaceDialog([...picked]); if (n !== null) { picked.clear(); await render(); toast(t('Libri modificati: {n}', { n })); } },
    modifica: () => bulkEdit(genres.items, shelves.items),
    elimina: async () => {
      if (!await sure(t('Eliminare i libri selezionati?'), t('Finiscono nel cestino: da lì puoi recuperarli.'), t('Elimina'))) return;
      await bulkDone(await api('POST', '/books/bulk', { ids: [...picked], elimina: true }));
    },
  };
  $('#esito', el).addEventListener('change', e => { if (e.target.type !== 'checkbox') return; e.target.checked ? picked.add(+e.target.value) : picked.delete(+e.target.value); draw(); });
  draw();
}
// the message comes with the new list, so that nobody ticks books on the old one
async function bulkDone(r) {
  picked.clear(); await render();
  if (r.errori.length) toast(`${t('Libri modificati: {n}', { n: r.fatti })} ${t('Non riusciti: {n}', { n: r.errori.length })}. ${t(r.errori[0].errore)}`, true); else toast(t('Libri modificati: {n}', { n: r.fatti }));
}
async function bulkEdit(genres, shelves) {
  await ask({
    title: t('Modifica i libri selezionati'), ok: t('Applica'),
    body: h`<p>${t('Cambia solo i campi che compili.')}</p>${field('genere_id', t('Genere'), '', { options: genreOptions(genres, t('Non cambiare')) })}${field('posizione_id', t('Posizione'), '', { options: [['', t('Non cambiare')], ...shelves.map(s => [s.id, shelf(s)])] })}${field('stato_lettura', t('Lettura'), '', { options: [['', t('Non cambiare')], ...Object.entries(STATES).map(([k, l]) => [k, t(l)])] })}${field('collana', t('Collana'), '', { sugg: 1 })}${field('autore', t('Aggiungi un autore'), '', { sugg: 1 })}${field('parole', t('Aggiungi parole chiave'), '', { help: t('Separate da virgole') })}`,
    ready: d => { suggest(d.querySelector('[name=collana]'), names('series')); suggest(d.querySelector('[name=autore]'), names('authors')); },
    submit: async v => {
      const set = Object.fromEntries(['genere_id', 'posizione_id', 'stato_lettura', 'collana'].filter(k => v[k]).map(k => [k, k.endsWith('_id') ? +v[k] : v[k]]));
      await bulkDone(await api('POST', '/books/bulk', { ids: [...picked], set, ...(v.autore ? { aggiungi_autori: [{ nome: v.autore, ruolo: 'principale' }] } : {}), ...(v.parole ? { aggiungi_parole: v.parole } : {}) }));
    },
  });
}
/** What each kind of export asks beside the format. */
const ASKS = { csv: ['desideri', 'web'], web: ['desideri', 'web'], completo: ['desideri'], librarything: ['desideri'], pdf: ['ordine', 'copertine', 'desideri'], inventario: ['ordine', 'inventario'], pagina: ['ordine', 'copertine', 'desideri'], markdown: ['markdown', 'desideri'], json: ['json'] };
export async function exportDialog(ids, first = 'csv') {
  const { cartella_note } = await get('/settings');
  await ask({
    title: ids ? t('Esporta i libri selezionati') : t('Esporta la biblioteca'), ok: t('Esporta'),
    body: h`${field('formato', t('Formato'), first, { options: [['csv', t('CSV per Pinakes web')], ['web', t('CSV e dati personali per Pinakes web')], ['completo', t('Foglio completo, con scaffali e note')], ['librarything', 'LibraryThing (TSV)'],
      ['pdf', t('Catalogo da stampare (PDF)')], ['inventario', t('Inventario con i valori (PDF)')], ['pagina', t('Pagina da leggere o stampare (HTML)')], ['markdown', t('Note per Obsidian e simili (Markdown)')], ...(ids ? [] : [['json', t('Tutta la biblioteca (JSON)')]])] })}
      <div data-per="ordine">${field('ordine', t('In ordine di'), 'autore', { options: [['autore', t('Autore')], ['posizione', t('Posizione')], ['genere', t('Genere')]] })}</div>
      <div data-per="copertine">${checkbox('copertine', t('Con le copertine'), false)}</div>
      <div data-per="inventario"><p>${t('Una riga per ogni copia, con stato, prezzo e valore, e i totali in fondo. Serve per un’assicurazione.')}</p></div>
      <div data-per="markdown">${field('cartella', t('Cartella'), cartella_note)}${native ? h`<button type="button" class="b" id="scegli">${t('Scegli la cartella')}</button>` : ''}<p>${t('Un file per ogni libro, con la copertina accanto. Se la cartella è già stata scritta aggiorno i file: quello che hai aggiunto tu fuori dai due segni resta.')}</p></div>
      <div data-per="json">${checkbox('immagini', t('Metti nel file anche copertine e foto'), true)}<p>${t('Un file aperto, che anche altri programmi possono leggere: libri, copie, prestiti, letture, note, raccolte e archivio. Le chiavi dei servizi restano fuori.')}</p></div>
      <div data-per="desideri">${checkbox('con_desiderata', t('Includi i desideri'), false)}</div><p data-per="web">${t('Pinakes web riconosce i desideri solo con il suo plugin attivo: senza, li importerebbe come libri posseduti.')}</p>`,
    ready: d => {
      const kind = $('[name=formato]', d), show = () => $$('[data-per]', d).forEach(x => { x.hidden = !ASKS[kind.value].includes(x.dataset.per); });
      kind.onchange = show; show();
      $('#scegli', d)?.addEventListener('click', async () => { try { const f = await chooseFolder(); if (f) $('[name=cartella]', d).value = f; } catch (x) { fail(x); } });
    },
    submit: async v => {
      const f = v.formato, q = { ...(v.con_desiderata && ASKS[f].includes('desideri') ? { con_desiderata: 1 } : {}), ...(ids ? { ids: ids.join(',') } : {}) };
      if (f === 'markdown') {
        const r = await api('POST', '/export/markdown', { cartella: v.cartella, con_desiderata: !!v.con_desiderata, ...(ids ? { ids } : {}) });
        return toast(`${t('File nuovi: {n}, aggiornati: {m}, già a posto: {k}.', { n: count(r.nuovi), m: count(r.aggiornati), k: count(r.uguali) })}${r.senza_segni ? ' ' + t('Senza i due segni, quindi con il testo lasciato com’è: {n}.', { n: count(r.senza_segni) }) : ''}`);
      }
      const path = f === 'json' ? '/export/json?' + new URLSearchParams(v.immagini ? { immagini: 1 } : {})
        : ['pdf', 'inventario', 'pagina'].includes(f) ? `/export/${f === 'pagina' ? 'page' : 'pdf'}?` + new URLSearchParams({ ...q, ordine: v.ordine, ...(f === 'inventario' ? { cosa: f } : v.copertine ? { copertine: 1 } : {}) })
          : '/export?' + new URLSearchParams({ formato: f, ...q });
      if (await save(path)) toast(t('File esportato.'));
    },
  });
}
/** Asks the catalogues for what is missing, two items at a time; it can be stopped. */
export async function complete(ids, stay) {
  let stop = false, ok = 0, none = 0, bad = 0, at = 0;
  const check = [], said = new Set();
  const d = put(document.createElement('dialog'), h`<h2>${t('Completo i dati mancanti')}</h2><p role="status"></p><br><progress max="${ids.length}" value="0" aria-label="${t('Avanzamento')}"></progress><br><div class="azioni"><button class="b">${t('Ferma')}</button></div>`);
  document.body.append(d); d.showModal();
  $('button', d).onclick = () => { stop = true; d.close(); };
  d.oncancel = () => { stop = true; };
  // too many questions, or nobody answers: everybody waits, then the same item is asked again
  let rest = null, silent = 0;
  const pause = secs => rest ??= (async () => {
    for (let s = secs; s > 0 && !stop; s--) { $('p', d).textContent = t('I cataloghi chiedono una pausa: riprendo tra {n} secondi.', { n: s }); await new Promise(ok => setTimeout(ok, 1000)); }
    rest = null;
  })();
  const work = async () => {
    let again = null, tried = 0;
    while (!stop && (again || at < ids.length)) {
      if (rest) { await rest; continue; }
      const id = again ?? ids[at++];
      again = null;
      $('p', d).textContent = t('{n} di {m}', { n: Math.min(at, ids.length), m: ids.length });
      try {
        const r = await api('POST', `/books/${id}/enrich?titolo=1`);
        r.completati.length ? ok++ : none++;
        if (r.avviso) said.add(t(r.avviso));
        silent = tried = 0;
        if (!r.sicuro && r.completati.length) check.push(r.libro);
      } catch (e) {
        if (e.status === 429 && tried++ < 3) { again = id; await pause(e.data?.attesa ?? 60); continue; }
        tried = 0;
        if (![429, 502].includes(e.status)) { none++; silent = 0; } else { bad++; if (++silent >= 6) stop = true; }
      }
      $('progress', d).value = ok + none + bad;
    }
  };
  await Promise.all([work(), work()]);
  d.close(); d.remove();
  const text = `${t('Completati: {n}', { n: ok })}. ${t('Senza novità: {n}', { n: none })}.${bad ? ' ' + t('Cataloghi non raggiungibili: {n}', { n: bad }) + '.' : ''}${[...said].map(x => ' ' + x).join('')}${at < ids.length ? ' ' + t('Restano: {n}. Puoi riprendere quando vuoi.', { n: ids.length - at }) : ''}`;
  // after an import the page keeps saying what came in
  if (!stay) { picked.clear(); render(); }
  if (!check.length) return toast(text, bad > 0);
  const w = put(document.createElement('dialog'), h`<h2>${t('Da ricontrollare')}</h2><p>${text}</p><br><p>${t('Senza un codice ho scelto tra più edizioni con lo stesso titolo: controlla che sia la tua.')} ${t('Le ritrovi in «Da sistemare».')}</p><ul>${check.slice(0, 200).map(b => h`<li><a href="#/libro/${b.id}">${b.titolo}</a>${b.editori[0] ? ` · ${b.editori[0].nome}` : ''}${b.anno_pubblicazione ? ` · ${b.anno_pubblicazione}` : ''}</li>`)}</ul><div class="azioni"><button class="b p">${t('Ho capito')}</button></div>`);
  document.body.append(w); w.showModal(); w.addEventListener('close', () => w.remove());
  $$('a,button', w).forEach(x => x.addEventListener('click', () => w.close()));
}
/** Labels to print: `ids` of books, or `scaffali` true with the ids of the shelves (none: all). */
export async function labelDialog({ ids = [], scaffali = false, posizione, copia }) {
  const [shapes, s] = await Promise.all([get('/labels/shapes'), get('/settings')]);
  const mm = n => new Intl.NumberFormat(locale).format(n);
  const KEEP = 'pinakes-etichette', old = JSON.parse(localStorage.getItem(KEEP) || '{}'), on = k => !old.mostra || old.mostra.includes(k);
  const SHOW = [['nome', t('Nome della biblioteca')], ['titolo', t('Titolo')], ['sottotitolo', t('Sottotitolo')], ['autore', t('Autore ed editore')], ['codice', t('Codice a barre')], ['dewey', 'Dewey'], ['posizione', t('Posizione')]];
  const sheets = new Set(shapes.items.filter(x => x.foglio).map(x => x.misura));
  await ask({
    title: scaffali ? t('Etichette per gli scaffali') : t('Stampa etichette'), ok: t('Crea il PDF'),
    body: h`${field('misura', t('Misura'), old.misura || (scaffali ? '70x36' : '25x38'), { options: [...shapes.items.map(x => [x.misura, x.foglio ? t('Foglio A4 da {n}: {l} × {a} mm', { n: x.foglio, l: mm(x.larghezza), a: mm(x.altezza) }) : `${mm(x.larghezza)} × ${mm(x.altezza)} mm`]), ['altra', t('Altra misura')]] })}
      <div class="griglia" data-altra>${field('larghezza', t('Larghezza (mm)'), old.larghezza || 40, { attrs: 'inputmode="decimal"' })}${field('altezza', t('Altezza (mm)'), old.altezza || 30, { attrs: 'inputmode="decimal"' })}</div>
      <div data-foglio>${field('salta', t('Etichette già usate sul foglio'), 0, { type: 'number', attrs: 'min="0" max="64"' })}</div>
      ${scaffali ? '' : h`<div class="spunte">${SHOW.map(([k, l]) => checkbox('m_' + k, l, on(k) && (k !== 'nome' || s.nome)))}</div>${copia ? '' : checkbox('copie', t('Una per ogni copia'), old.copie)}`}<p>${t('Stampa al 100%, senza adattare alla pagina.')}</p>`,
    ready: d => { const f = $('form', d), see = () => { $('[data-altra]', d).hidden = f.misura.value !== 'altra'; $('[data-foglio]', d).hidden = !sheets.has(f.misura.value); }; f.misura.onchange = see; see(); },
    submit: async v => {
      const mostra = SHOW.map(x => x[0]).filter(k => v['m_' + k]);
      const q = { misura: v.misura, ...(v.misura === 'altra' ? { larghezza: v.larghezza, altezza: v.altezza } : {}), ...(sheets.has(v.misura) ? { salta: v.salta || 0 } : {}), ...(ids.length ? { ids: ids.join(',') } : {}), ...(posizione ? { posizione, sort: 'posizione' } : {}), ...(scaffali ? { cosa: 'scaffali' } : { mostra: mostra.join(','), ...(copia ? { copia } : { copie: v.copie }) }) };
      if (await save('/labels?' + new URLSearchParams(q))) { localStorage.setItem(KEEP, JSON.stringify({ misura: v.misura, larghezza: v.larghezza, altezza: v.altezza, ...(scaffali || copia ? { mostra: old.mostra, copie: old.copie } : { mostra, copie: v.copie }) })); toast(t('Etichette pronte.')); }
    },
  });
}

// ---- one book --------------------------------------------------------------
export const length = m => m < 60 ? t('{n} min', { n: m }) : t('{o} h {n} min', { o: Math.floor(m / 60), n: m % 60 });
/** "A1. So What (9:25)": number, title and time in three columns; a line without a number is a heading. */
export const track = l => { const m = /^(?:([\w-]{1,8})\. )?(.*?)(?: \((\d+(?::\d\d)+)\))?$/.exec(l); return m[1] || m[3] ? h`<li><span>${m[1]}</span><span>${m[2]}</span><span>${m[3]}</span></li>` : h`<li class="lato">${l}</li>`; };
export async function show(el, m) {
  const id = +m[1], [b, { items: loans }, { items: shelves }, diary, set] = await Promise.all([get(`/books/${id}`), get('/loans', { libro: id }), get('/shelves'), get(`/books/${id}/diary`), get('/settings')]);
  const link = (k, x) => h`<a class="link" href="#/libri?${k}=${x.id}">${k === 'autore' ? shown(x) : x.nome}</a>`;
  const join = a => a.map((x, i) => h`${i ? ', ' : ''}${x}`);
  const kind = b.tipo_media, tracks = (b.tracce || '').split('\n').filter(Boolean);
  const rows = [
    ...Object.keys(ROLES).filter(r => r !== 'principale').map(r => [t(ROLES[r]), people(b, r).length ? join(people(b, r).map(a => link('autore', a))) : null]),
    [t(HOUSE[kind] || 'Editore'), b.editori.length ? join(b.editori.map(e => link('editore', e))) : null], [t('Numero di catalogo'), b.numero_catalogo], [t('Paese'), b.paese], [t('Anno'), b.anno_pubblicazione], [t('Luogo di pubblicazione'), b.luogo_pubblicazione], [t('Edizione'), b.edizione],
    [t('Collana'), b.collana ? h`<a class="link" href="#/libri?collana=${b.collana_id}&sort=collana">${b.collana}</a>${b.numero_serie ? ` · ${b.numero_serie}` : ''}` : null],
    [t('Genere'), b.genere_percorso.length ? b.genere_percorso.map((g, i) => h`${i ? ' › ' : ''}<a class="link" href="#/libri?genere=${g.id}">${g.nome}</a>`) : null, b.genere_percorso.length ? h`<button class="b ico" id="gen" aria-label="${t('Cambia genere')}" title="${t('Cambia genere')}">${icon('matita')}</button>` : h`<button class="link" id="gen">${t('Scegli un genere')}</button>`], [t('Lingua'), b.lingua], [t('Lingua originale'), b.original_languages], [t('Pagine'), b.numero_pagine], [t('Formato'), b.formato], [t('Tipo'), b.tipo_media === 'libro' ? null : t(MEDIA[b.tipo_media])],
    ['ISBN-13', b.isbn13], ['ISBN-10', b.isbn10], ['EAN', b.ean === b.isbn13 ? null : b.ean], ['ISSN', b.issn], ['Dewey', b.classificazione_dewey], [t('Durata'), b.durata_minuti ? length(b.durata_minuti) : null], [kind === 'disco' ? t('Musicisti e crediti') : t('Interpreti'), b.interpreti], [t('Età consigliata'), b.classificazione_eta], [t('Codice regione'), b.codice_regione], [t('Sottotitoli'), b.sottotitoli], [t('Dimensioni'), b.dimensioni],
  ].filter(r => r[1] || r[2]);
  const mine = [[t('Copie'), b.is_desiderata ? null : b.copie_totali], [t('Prezzo'), money(b.prezzo)], [t('Valore'), money(b.value)], [t('Acquistato il'), day(b.data_acquisizione)], [t('Provenienza'), b.from_where], [t('Condizioni'), b.condition_lt], [t('Di chi è'), b.proprietario], [t('Copia firmata'), b.firmata ? t('Sì') : null], [t('Dedica'), b.dedica], [t('Prestito'), b.non_prestare ? t('Da non prestare') : null]].filter(r => r[1]);
  put(el, h`<div class="scheda"><div>${cover(b, true)}<div class="azioni" style="margin-top:18px"><button class="b" id="cop">${icon('foto')}${b.copertina ? t('Cambia copertina') : t('Aggiungi copertina')}</button></div></div>
    <div><h1>${b.titolo}</h1>${b.sottotitolo ? h`<p class="sotto">${b.sottotitolo}</p>` : ''}
      <p class="firme">${kind === 'dvd' && people(b, 'principale').length ? t('Regia') + ': ' : ''}${join(people(b, 'principale').map(a => link('autore', a)))}</p>
      ${b.da_ricontrollare ? h`<p class="avviso" id="dubbio">${t('Senza un codice ho scelto tra più edizioni con lo stesso titolo: controlla che sia la tua.')} <button type="button" class="link">${t('È la mia edizione')}</button></p>` : ''}
      <div class="azioni" style="margin-top:22px">${b.is_desiderata ? h`<button class="b p" id="preso">${t('L’ho comprato')}</button>` : h`<button class="b p" id="presta" ${b.prestate >= b.copie_presenti || b.non_prestare ? h`disabled` : ''} ${b.non_prestare ? h`title="${t('Da non prestare')}"` : ''}>${icon('mano')}${t('Presta')}</button>`}<a class="b" href="#/libro/${id}/modifica">${icon('matita')}${t('Modifica')}</a><button class="b" id="pref" aria-pressed="${String(!!b.preferito)}">${icon('cuore')}${b.preferito ? t('Nei preferiti') : t('Preferito')}</button><button class="b" id="compl">${icon('rete')}${t('Completa i dati')}</button><button class="b" id="confr">${icon('spunta')}${t('Confronta')}</button>${b.is_desiderata ? '' : h`<button class="b" id="etic">${icon('tag')}${t('Etichetta')}</button>`}<button class="b d" id="canc">${icon('cestino')}${t('Elimina')}</button></div>
      ${b.is_desiderata ? '' : h`<section class="blocco"><h2>${kind === 'disco' ? t('Il mio ascolto') : kind === 'dvd' ? t('La mia visione') : t('La mia lettura')}</h2><div class="griglia">${field('stato_lettura', kind === 'libro' ? t('Lettura') : t('Stato'), b.stato_lettura, { options: Object.entries(statesOf(kind)).map(([k, l]) => [k, t(l)]) })}${field('date_started', t('Iniziato il'), b.date_started, { type: 'date' })}${field('date_read', t('Finito il'), b.date_read, { type: 'date' })}${b.stato_lettura === 'in_lettura' && kind !== 'disco' && kind !== 'dvd' ? field('pagina_corrente', t('Pagina'), b.pagina_corrente, { type: 'number', attrs: 'min="0"' }) : ''}<div class="f">${t('Voto')}<br>${stars(b.rating)}</div></div>
        ${b.review ? h`<br><h3>${t('Recensione')}</h3><p class="testo">${b.review}</p>` : ''}${b.private_comment ? h`<br><h3>${t('Note')}</h3><p class="testo">${b.private_comment}</p>` : ''}</section>`}
      ${b.is_desiderata ? '' : h`<section class="blocco" id="posto"><h2>${t('Dove si trova')}</h2>${b.posizione ? h`<p><a class="link" href="#/scaffali/${b.posizione_id}">${place(b)}</a></p>` : h`<p>${shelves.length ? t('Scegli la mensola dove lo tieni.') : t('Crea il primo posto: stanza, scaffale e mensola.')}</p>`}
        <div class="barra">${shelves.length ? h`<label><span class="sr">${t('Posizione')}</span><select name="posizione_id"><option value="">${t('Nessuna')}</option>${shelves.map(s => h`<option value="${s.id}" ${s.id === b.posizione_id ? h`selected` : ''}>${shelf(s)}</option>`)}</select></label>` : ''}<button class="b" id="npos">${icon('piu')}${t('Nuova posizione')}</button>${b.posizione ? h`<button class="b" id="mpos">${icon('matita')}${t('Modifica posizione')}</button>` : ''}</div></section>`}
      ${copySection(b)}${groupSection(b)}
      ${diarySections(b, diary)}
      ${tracks.length ? h`<section class="blocco"><h2>${t('Tracce')}</h2><ol class="tracce">${tracks.map(track)}</ol></section>` : ''}
      ${b.descrizione ? h`<section class="blocco"><h2>${t('Descrizione')}</h2><p class="testo">${b.descrizione}</p></section>` : ''}
      <section class="blocco"><h2>${t('Edizione')}</h2>${rows.length ? h`<dl>${rows.map(([k, v, more]) => h`<dt>${k}</dt><dd>${v}${more || ''}</dd>`)}</dl>${rows.length === 1 && !rows[0][1] ? h`<p>${t('Nessun dato: aprilo in modifica o completalo dai cataloghi.')}</p>` : ''}` : ''}
        ${b.parole_chiave ? h`<br><div class="chips">${b.parole_chiave.split(',').map(k => k.trim()).filter(Boolean).map(k => h`<a class="chip" href="#/libri?q=${encodeURIComponent(`"${k}"`)}">${k}</a>`)}</div>` : ''}</section>
      ${elsewhere(b, set)}
      ${mine.length ? h`<section class="blocco"><h2>${t('La mia copia')}</h2><dl>${mine.map(([k, v]) => h`<dt>${k}</dt><dd>${v}</dd>`)}</dl></section>` : ''}
      ${loans.length ? h`<section class="blocco"><h2>${t('Prestiti')}</h2>${loanTable(loans)}</section>` : ''}</div></div>`);
  const patch = async (x, msg) => { try { await api('PUT', `/books/${id}`, x); if (msg) toast(msg); render(); } catch (e) { fail(e); render(); } };
  $$('[name=stato_lettura],[name=date_started],[name=date_read],[name=pagina_corrente]', el).forEach(i => i.onchange = () => { if (i.type === 'date' && !i.validity.valid) return; patch({ [i.name]: i.value }, t('Salvato.')); });
  $$('[data-voto]', el).forEach(s => s.onclick = () => patch({ rating: +s.dataset.voto === b.rating ? null : +s.dataset.voto }));
  $('#posto select', el)?.addEventListener('change', e => { patch({ posizione_id: e.target.value ? +e.target.value : null }, t('Salvato.')); waitFocus('#posto select'); });
  $('#npos', el)?.addEventListener('click', async () => { const s = await shelfDialog(); if (s) patch({ posizione_id: s.id }, t('Salvato.')); });
  $('#mpos', el)?.addEventListener('click', async () => { if (await shelfDialog(shelves.find(s => s.id === b.posizione_id))) { toast(t('Salvato.')); render(); } });
  $('#gen', el).onclick = async () => {
    const genre = genreSearch((await get('/genres')).items);
    if (await ask({
      title: t('Cambia genere'), body: field('genere', t('Genere'), genre.label(b.genere_id), { sugg: 1, cls: 'alto', ph: t('Scrivi per cercare'), help: t('Lascia vuoto per toglierlo.') }),
      ready: d => genre.wire(d.querySelector('[name=genere]')), submit: v => api('PUT', `/books/${id}`, { genere_id: genre.id(v.genere) }),
    })) { toast(t('Salvato.')); render(); }
  };
  $('#dubbio button', el)?.addEventListener('click', () => patch({ da_ricontrollare: 0 }, t('Salvato.')));
  $('#pref', el).onclick = () => patch({ preferito: b.preferito ? 0 : 1 });
  $('#preso', el)?.addEventListener('click', () => patch({ is_desiderata: 0, data_acquisizione: today() }, t('Ora è nella tua collezione.')));
  $('#presta', el)?.addEventListener('click', async () => { if (await lendDialog(b)) render(); });
  $('#etic', el)?.addEventListener('click', () => labelDialog({ ids: [id] }));
  $('#compl', el)?.addEventListener('click', async e => {
    const btn = e.currentTarget; btn.disabled = true;
    try { const r = await api('POST', `/books/${id}/enrich?titolo=1`); toast(r.completati.length ? t('Campi completati: {n}', { n: r.completati.length }) + (r.sicuro ? '' : '. ' + t('Controlla che sia la tua edizione.')) : t('I cataloghi non aggiungono nulla di nuovo.')); if (r.avviso) toast(t(r.avviso), true); render(); } catch (x) { fail(x); btn.disabled = false; }
  });
  $('#confr', el).onclick = async e => {
    const btn = e.currentTarget; btn.disabled = true;
    try {
      const r = await compareDialog(b);
      if (r === false) toast(t('I cataloghi non dicono niente di diverso.'));
      if (r) { toast(r.avviso ? t(r.avviso) : t('Campi presi: {n}', { n: r.presi }), !!r.avviso); render(); }
    } catch (x) { fail(x); }
    btn.disabled = false;
  };
  $('#canc', el).onclick = async () => {
    if (!await sure(t('Eliminare questo libro?'), t('Finisce nel cestino: da lì puoi recuperarlo.'), t('Elimina'))) return;
    try { await api('DELETE', `/books/${id}`); go('/libri'); toast(t('Libro nel cestino.'), false, [t('Annulla'), async () => { try { await api('POST', `/books/${id}/restore`); go(`/libro/${id}`); } catch (e) { fail(e); } }]); } catch (e) { fail(e); }
  };
  $('#cop', el).onclick = () => coverDialog(b);
  wireCopies(el, b); wireGroups(el, b); wireLoans(el); wireDiary(el, b, diary); wireElsewhere(el, b, render);
}
function coverDialog(b) {
  return ask({
    title: t('Copertina'), ok: t('Usa questa'),
    body: h`${field('file', t('Immagine dal computer'), '', { type: 'file', attrs: 'accept="image/jpeg,image/png,image/webp,image/gif"' })}<img class="prova" hidden alt="${t('Anteprima')}">${field('url', t('Oppure indirizzo di un’immagine'), '', { ph: 'https://' })}${b.copertina ? h`<button type="button" class="link" id="via">${t('Togli la copertina')}</button>` : ''}`,
    ready: d => {
      const img = $('.prova', d);
      $('[name=file]', d).addEventListener('change', e => { URL.revokeObjectURL(img.src); const f = e.target.files[0]; img.hidden = !f; if (f) img.src = URL.createObjectURL(f); });
      $('#via', d)?.addEventListener('click', async () => { try { await api('DELETE', `/books/${b.id}/cover`); d.close(); render(); } catch (e) { fail(e); } });
    },
    submit: async (v, f) => {
      if (f.elements.file.files[0]) await upload(`/books/${b.id}/cover`, f.elements.file.files[0]);
      else if (v.url.trim()) await api('POST', `/books/${b.id}/cover-url`, { url: v.url.trim() });
      else throw new Error(t('Scegli un file o scrivi un indirizzo.'));
      render();
    },
  });
}

// ---- adding ----------------------------------------------------------------
let draft = null;
// the shelf chosen for one item is proposed for the next
const last = { posizione_id: '' };
export async function add(el, _m, q) {
  const wish = q.get('desiderio') === '1', kind = ['disco', 'dvd'].includes(q.get('tipo')) ? q.get('tipo') : 'libro';
  const to = k => '#/aggiungi?' + new URLSearchParams({ ...(k === 'libro' ? {} : { tipo: k }), ...(wish ? { desiderio: 1 } : {}) });
  const s = await get('/settings'), hint = kind === 'disco' && !s.discogs_token, film = kind === 'dvd' && !s.tmdb_key;
  const X = {
    libro: [t('Aggiungi un libro'), t('Scrivi o leggi con un lettore di codici a barre l’ISBN sul retro del libro, oppure cerca il titolo.'), t('ISBN, titolo o autore')],
    disco: [t('Aggiungi un disco'), t('CD, vinili e cassette: il codice a barre, il numero di catalogo sul dorso, oppure artista e titolo.'), t('Codice a barre, catalogo, artista o titolo')],
    dvd: [t('Aggiungi un film'), t('DVD, Blu-ray e VHS: cerca il titolo e trovo regia, interpreti e durata.'), t('Titolo del film')],
  }[kind];
  put(el, h`<div class="testa"><div><h1>${wish ? t('Aggiungi un desiderio') : X[0]}</h1><p>${X[1]}</p></div><a class="b" href="#/nuovo?${new URLSearchParams({ ...(kind === 'libro' ? {} : { tipo: kind }), ...(wish ? { desiderio: 1 } : {}) })}">${t('Inserisci a mano')}</a></div>
    ${kind === 'libro' && !wish ? h`<p><a class="link" href="#/aggiungi/raffica">${t('Ne hai molti? Aggiungili a raffica')}</a></p>` : ''}<div class="chips">${[['libro', 'libri', t('Libro')], ['disco', 'disco', t('Disco')], ['dvd', 'film', t('Film')]].map(([k, i, l]) => h`<a class="b ${k === kind ? 'p' : ''}" href="${to(k)}" ${k === kind ? h`aria-current="true"` : ''}>${icon(i)}${l}</a>`)}</div>
    <form class="barra"><label class="cerca">${icon('cerca')}<span class="sr">${X[2]}</span><input name="q" data-primo autocomplete="off" placeholder="${X[2]}"></label>${kind === 'dvd' ? '' : scanButton('cerca')}<button class="b p">${t('Cerca')}</button></form>${hint ? h`<p>${t('Con un token gratuito cerco i dischi prima su Discogs.')} <a href="#/impostazioni">${t('Aggiungi il token')}</a></p>` : film ? h`<p>${t('Con una chiave gratuita di TMDB trovo più film e serie, con trama e locandina.')} <a href="#/impostazioni">${t('Aggiungi la chiave')}</a></p>` : ''}<div id="ris" aria-live="polite"></div>`);
  const f = $('form', el), box = $('#ris', el);
  let run = 0, asking = null;
  // one code in the pictures is looked for here; several go to the page that adds many
  if (kind !== 'dvd') dropPhotos(el, all => { if (!all.length) toast(t('Non trovo un codice in questa foto. Prova più da vicino, con le barre a fuoco.'), true); else if (all.length === 1 || wish) { f.q.value = all[0]; lookup(all[0]); } else { waiting.push(...all); go('/aggiungi/raffica'); } });
  const lookup = async (code, rif) => {
    // a barcode reader, or an impatient finger, presses Enter twice
    const what = rif || code;
    if (asking === what) return;
    asking = what;
    try { await ask_(code, rif); } finally { if (asking === what) asking = null; }
  };
  const ask_ = async (code, rif) => {
    const me = ++run;
    put(box, h`<p class="attesa">${t('Chiedo ai cataloghi…')}</p>`);
    try {
      const [r, shelves] = await Promise.all([get('/lookup', rif ? { rif } : { isbn: code, tipo: kind }), get('/shelves')]);
      if (me !== run) return;
      const b = r.libro, seen = { ...b, autori: b.autori || [] };
      put(box, h`<div class="trovato">${cover(seen)}<div><h2>${b.titolo || t('Titolo da scrivere')}</h2>${b.titolo ? '' : h`<p>${t('Ho trovato altri dati, ma non il titolo.')}</p>`}${b.sottotitolo ? h`<p>${b.sottotitolo}</p>` : ''}<p>${by(seen)}</p><p>${[b.editori?.[0], b.anno_pubblicazione, b.formato, b.numero_pagine ? t('{n} pagine', { n: b.numero_pagine }) : '', b.durata_minuti ? length(b.durata_minuti) : ''].filter(Boolean).join(' · ')}</p>${b.interpreti && kind === 'dvd' ? h`<p>${b.interpreti}</p>` : ''}${b.tracce ? h`<p>${t('Tracce: {n}', { n: b.tracce.split('\n').length })}</p>` : ''}<p>${t('Fonti')}: ${r.fonti.map(f => f === 'Fonte personale' ? t('Fonte personale') : f).join(', ')}</p>
        ${r.posseduto ? h`<p class="avviso">${r.posseduto.is_desiderata ? t('È già nei tuoi desideri.') : t('Ce l’hai già.')} <a href="#/libro/${r.posseduto.id}">${r.posseduto.titolo}</a></p>` : ''}
        ${r.posseduto || !b.titolo || wish ? '' : h`<details id="subito"><summary>${t('Aggiungi subito qualche dettaglio')}</summary><div class="griglia">${field('posizione_id', t('Posizione'), last.posizione_id, { options: [['', t('Nessuna')], ...shelves.items.map(s => [s.id, shelf(s)])] })}${field('stato_lettura', t('Stato'), 'da_leggere', { options: Object.entries(statesOf(kind)).map(([k, l]) => [k, t(l)]) })}${field('from_where', t('Provenienza'), '', { ph: t('Libreria, regalo, mercatino') })}${field('data_acquisizione', t('Acquistato il'), '', { type: 'date' })}${field('private_comment', t('Note'), '', { cls: 'due', area: 1 })}</div>${photoField(t('Foto di questa copia'))}</details>`}
        <br><div class="azioni">${r.posseduto ? '' : !b.titolo ? h`<button class="b p" id="rivedi">${t('Scrivi il titolo')}</button>` : h`<button class="b p" id="ok">${wish ? t('Aggiungi ai desideri') : t('Aggiungi alla biblioteca')}</button><button class="b" id="rivedi">${t('Controlla prima')}</button>`}</div></div></div>`);
      const book = { ...b, is_desiderata: wish ? 1 : 0 };
      // a second Enter meant for the search lands here: what has just appeared nobody has read yet
      const drawn = performance.now(), early = e => !e.detail && performance.now() - drawn < 500;
      $('#ok', box)?.addEventListener('click', async e => {
        if (early(e)) return;
        e.currentTarget.disabled = true;
        const box_ = $('#subito', box), more = box_ ? Object.fromEntries($$('[name]:not([type=file])', box_).filter(i => i.value).map(i => [i.name, i.value])) : {}, pics = box_ ? [...$('[name=foto]', box_).files] : [];
        last.posizione_id = more.posizione_id || '';
        try { const s = await api('POST', '/books', { ...book, ...more }); await sendPhotos(s.id, pics); toast(t('Aggiunto: {t}', { t: s.titolo }) + (s.avviso ? '. ' + t(s.avviso) : ''), false, [t('Apri'), () => go(`/libro/${s.id}`)]); put(box, ''); f.q.value = ''; f.q.focus(); } catch (x) { fail(x); }
      });
      $('#rivedi', box)?.addEventListener('click', e => { if (early(e)) return; draft = book; go('/nuovo'); });
      ($('#ok', box) || $('#rivedi', box))?.focus();
    } catch (e) {
      if (me !== run) return;
      const d = e.data || {};
      put(box, h`<div class="avviso"><p>${e.message}</p><br><button class="b" id="mano">${t('Inserisci a mano')}</button> ${code && e.status === 404 ? worldcat(code) : ''}</div>`);
      $('#mano', box).onclick = () => { const n = String(code || '').replace(/[\s-]/g, ''); draft = { isbn10: d.isbn10, isbn13: d.isbn13, ...(kind === 'libro' ? {} : { tipo_media: kind }), ...(!d.isbn10 && !d.isbn13 && /^\d{12,13}$/.test(n) ? { ean: n } : {}), is_desiderata: wish ? 1 : 0 }; go('/nuovo'); };
    }
  };
  f.onsubmit = async e => {
    e.preventDefault();
    const s = f.q.value.trim();
    if (!s) { put(box, h`<p class="avviso male">${t('Scrivi un codice o qualche parola da cercare.')}</p>`); f.q.focus(); return; }
    if (/^(isbn[\s:-]*)?[\d\s.\-–]{8,}x?$/i.test(s)) return lookup(s);
    // "SHVL 804": letters and digits, one number, no more than a spine holds
    if (kind === 'disco' && s.length < 20 && /^[a-z]{1,6}[\s-]?\d[\d\s-]*$/i.test(s)) return lookup(s);
    const me = ++run;
    put(box, h`<p class="attesa">${t('Chiedo ai cataloghi…')}</p>`);
    try {
      const r = await get('/lookup/search', { q: s, tipo: kind });
      if (me !== run) return;
      const last = kind === 'libro' ? ['ISBN', x => x.isbn] : kind === 'disco' ? [t('Formato'), x => [x.formato, x.paese, x.numero_catalogo].filter(Boolean).join(' · ')] : null;
      put(box, h`${r.avviso ? h`<p class="avviso male">${t(r.avviso)}</p>` : ''}${r.items.length ? h`<div class="tabw"><table class="tab"><thead><tr><th>${t('Titolo')}</th><th>${t(MAKER[kind])}</th>${kind === 'dvd' ? '' : h`<th>${t(HOUSE[kind] || 'Editore')}</th>`}<th>${t('Anno')}</th>${last ? h`<th>${last[0]}</th>` : ''}</tr></thead><tbody>${r.items.map((x, i) => h`<tr><td><button class="link" data-i="${i}">${x.titolo}</button>${x.posseduto ? h` <span class="chip">${t('Ce l’hai già')}</span>` : ''}</td><td>${x.autore}</td>${kind === 'dvd' ? '' : h`<td>${x.editore}</td>`}<td>${x.anno}</td>${last ? h`<td>${last[1](x)}</td>` : ''}</tr>`)}</tbody></table></div>` : h`<div class="vuoto"><h2>${t('Nessun risultato')}</h2><p>${t('Prova con altre parole, oppure inserisci i dati a mano.')}</p><p>${worldcat(s)}</p></div>`}`);
      $$('[data-i]', box).forEach(b => b.onclick = () => { const x = r.items[b.dataset.i]; if (x.rif) return lookup('', x.rif); f.q.value = x.isbn; lookup(x.isbn); });
    } catch (x) { if (me === run) put(box, h`<p class="avviso male">${x.message}</p>`); }
  };
}

// ---- form ------------------------------------------------------------------
let form = null, changed = false;
export const dirty = () => changed && !!form?.isConnected;
export const leave = async () => { const ok = await sure(t('Uscire senza salvare?'), t('Le modifiche a questo libro andranno perse.'), t('Esci')); if (ok) changed = false; return ok; };
export const create = (el, _m, q) => { const d = draft; draft = null; return editor(el, { titolo: '', autori: [], editori: [], tipo_media: MEDIA[q.get('tipo')] ? q.get('tipo') : 'libro', copie_totali: 1, is_desiderata: q.get('desiderio') === '1' ? 1 : 0, ...d }); };
export const edit = async (el, m) => editor(el, await get(`/books/${m[1]}`));

async function editor(el, b) {
  const isNew = !b.id;
  const [genres, shelves, opt] = await Promise.all([get('/genres'), get('/shelves'), get('/options')]), genre = genreSearch(genres.items);
  const pers = a => h`<div class="persona"><span class="sugg"><input data-nome value="${a.nome}" data-id="${a.id}" data-old="${a.nome}" aria-label="${t('Nome')}" placeholder="${t('Nome e cognome')}"></span><select data-ruolo aria-label="${t('Ruolo')}">${Object.entries(ROLES).map(([k, l]) => h`<option value="${k}" ${k === a.ruolo ? h`selected` : ''}>${t(l)}</option>`)}</select><button type="button" class="b ico" data-via aria-label="${t('Rimuovi')}">${icon('x')}</button></div>`;
  put(el, h`<div class="testa"><h1>${isNew ? { disco: t('Nuovo disco'), dvd: t('Nuovo film') }[b.tipo_media] || t('Nuovo libro') : t('Modifica')}</h1></div><form novalidate>
    ${b.copertina_url ? h`<fieldset><legend>${t('Copertina')}</legend><div style="width:130px">${cover(b)}</div>${checkbox('usa_cop', t('Salva questa copertina'), true)}</fieldset>` : ''}
    <fieldset><legend>${t('Titolo e autori')}</legend><div class="griglia">${field('titolo', t('Titolo'), b.titolo, { cls: 'due', attrs: 'required' + (isNew ? ' data-primo' : '') })}${field('sottotitolo', t('Sottotitolo'), b.sottotitolo, { cls: 'due' })}
      <div class="f due" id="persone"><span>${t('Autori e collaboratori')}</span>${(b.autori?.length ? b.autori : [{ nome: '', ruolo: 'principale' }]).map(pers)}<button type="button" class="b q" id="altra">${icon('piu')}${t('Aggiungi una persona')}</button></div>
      ${field('tipo_media', t('Tipo'), b.tipo_media, { options: opt.media.map(m => [m, t(MEDIA[m])]) })}${field('ean', t('Codice a barre (EAN)'), b.ean, { scan: 1 })}${field('isbn13', 'ISBN-13', b.isbn13, { cls: 'carta' })}${field('isbn10', 'ISBN-10', b.isbn10, { cls: 'carta' })}</div></fieldset>
    <fieldset><legend>${t('Edizione')}</legend><div class="griglia">${field('editore', t('Editore'), (b.editori || []).map(e => e.nome ?? e).join('; '), { sugg: 1, help: t('Più editori: separali con un punto e virgola') })}${field('anno_pubblicazione', t('Anno'), b.anno_pubblicazione, { type: 'number' })}${field('luogo_pubblicazione', t('Luogo di pubblicazione'), b.luogo_pubblicazione, { attrs: 'maxlength="255"' })}${field('edizione', t('Edizione'), b.edizione)}${field('collana', t('Collana'), b.collana, { sugg: 1 })}${field('numero_serie', t('Numero nella collana'), b.numero_serie)}${field('lingua', t('Lingua'), b.lingua, { sugg: 1 })}${field('original_languages', t('Lingua originale'), b.original_languages, { sugg: 1 })}${field('numero_pagine', t('Pagine'), b.numero_pagine, { type: 'number', attrs: 'min="0"', cls: 'carta' })}${field('formato', t('Formato'), b.formato, { sugg: 1 })}${field('issn', 'ISSN', b.issn, { cls: 'carta' })}${field('dimensioni', t('Dimensioni'), b.dimensioni)}</div></fieldset>
    <fieldset id="film"><legend>${t('Film e audio')}</legend><div class="griglia">${field('numero_catalogo', t('Numero di catalogo'), b.numero_catalogo, { ph: 'SHVL 804' })}${field('paese', t('Paese'), b.paese)}${field('durata_minuti', t('Durata (minuti)'), b.durata_minuti, { type: 'number', attrs: 'min="0"' })}${field('interpreti', t('Interpreti'), b.interpreti)}${field('sottotitoli', t('Sottotitoli'), b.sottotitoli)}${field('classificazione_eta', t('Età consigliata'), b.classificazione_eta)}${field('codice_regione', t('Codice regione'), b.codice_regione)}${field('tracce', t('Tracce'), b.tracce, { cls: 'due', area: 1, help: t('Una per riga, per esempio: A1. So What (9:25)') })}</div></fieldset>
    ${numberFields(b)}
    <fieldset><legend>${t('Contenuto')}</legend><div class="griglia">${field('genere', t('Genere'), genre.label(b.genere_id), { sugg: 1, cls: 'due', ph: t('Scrivi per cercare') })}${field('classificazione_dewey', 'Dewey', b.classificazione_dewey, { sugg: 1, help: h`<span id="dw"></span>` })}${field('parole_chiave', t('Parole chiave'), b.parole_chiave, { cls: 'due', help: t('Separate da virgole') })}${field('descrizione', t('Descrizione'), b.descrizione, { cls: 'due', area: 1 })}</div></fieldset>
    <fieldset><legend>${t('La mia copia')}</legend>${checkbox('is_desiderata', t('Non ce l’ho ancora: è un desiderio'), b.is_desiderata)}<div class="griglia"><div>${field('posizione_id', t('Posizione'), b.posizione_id, { options: [['', t('Nessuna')], ...shelves.items.map(s => [s.id, shelf(s)])] })}<button type="button" class="b q" id="npos">${icon('piu')}${t('Nuova posizione')}</button><button type="button" class="b q" id="cons" hidden></button></div>${field('copie_totali', t('Copie'), b.is_desiderata ? 1 : b.copie_totali, { type: 'number', attrs: 'min="1" max="2000"' })}${field('prezzo', t('Prezzo'), b.prezzo, { attrs: 'inputmode="decimal"' })}${field('value', t('Valore'), b.value, { attrs: 'inputmode="decimal"' })}${field('data_acquisizione', t('Acquistato il'), b.data_acquisizione, { type: 'date' })}${field('from_where', t('Provenienza'), b.from_where, { ph: t('Libreria, regalo, mercatino') })}${field('condition_lt', t('Condizioni'), b.condition_lt, { sugg: 1 })}${field('proprietario', t('Di chi è'), b.proprietario, { ph: t('Se in casa siete in più') })}${field('dedica', t('Dedica'), b.dedica, { ph: t('Che cosa c’è scritto, e di chi') })}</div>${checkbox('firmata', t('Copia firmata'), b.firmata)}${checkbox('non_prestare', t('Da non prestare'), b.non_prestare)}${photoField(t('Foto di questa copia'))}</fieldset>
    <fieldset><legend>${t('Per me')}</legend><div class="griglia">${field('stato_lettura', t('Stato'), b.stato_lettura || 'da_leggere', { options: Object.entries(statesOf(b.tipo_media)).map(([k, l]) => [k, t(l)]) })}${field('date_started', t('Iniziato il'), b.date_started, { type: 'date' })}${field('date_read', t('Finito il'), b.date_read, { type: 'date' })}${field('pagina_corrente', t('Pagina a cui sono'), b.pagina_corrente, { type: 'number', attrs: 'min="0"' })}${field('rating', t('Voto'), b.rating, { options: [['', t('Nessuno')], ...[1, 2, 3, 4, 5].map(n => [n, '★'.repeat(n)])] })}${field('review', t('Recensione'), b.review, { cls: 'due', area: 1 })}${field('private_comment', t('Note'), b.private_comment, { cls: 'due', area: 1 })}${isNew ? h`${field('appunto', t('Prima nota o citazione'), '', { cls: 'due', area: 1, help: t('Con la data di oggi. Le altre le aggiungi dalla scheda.') })}` : ''}</div></fieldset>
    <div class="azioni"><button class="b p">${isNew ? t('Aggiungi alla biblioteca') : t('Salva')}</button><a class="b" href="${isNew ? '#/aggiungi' : `#/libro/${b.id}`}">${t('Annulla')}</a></div></form>`);
  form = $('form', el); changed = false;
  const F = form.elements;
  form.addEventListener('input', () => { changed = true; });
  form.addEventListener('change', () => { changed = true; });
  const wire = r => { const i = $('[data-nome]', r); suggest(i, names('authors'), x => { i.dataset.id = x.id; i.dataset.old = i.value; }); $('[data-via]', r).onclick = () => { r.remove(); changed = true; }; };
  $$('.persona', form).forEach(wire);
  $('#altra', form).onclick = e => { const r = put(document.createElement('div'), pers({ nome: '', ruolo: 'principale' })).firstElementChild; e.currentTarget.before(r); wire(r); film(); $('input', r).focus(); };
  const last = async q => { const p = q.split(';'); const x = p.pop().trim(); return (await names('publishers')(x)).map(i => ({ ...i, value: [...p.map(s => s.trim()), i.value].join('; ') })); };
  suggest(F.editore, last); suggest(F.collana, names('series'));
  const fixed = l => async q => l.filter(x => x.toLowerCase().includes(q.toLowerCase())).map(x => ({ label: x }));
  suggest(F.lingua, fixed(opt.lingue)); suggest(F.original_languages, fixed(opt.lingue));
  suggest(F.formato, fixed(['Brossura', 'Rilegato', 'Tascabile', 'eBook', 'Audiolibro', 'CD', 'LP', '45 giri', 'Musicassetta', 'DVD', 'Blu-ray', 'VHS'].map(x => t(x))));
  const dw = async () => { const c = F.classificazione_dewey.value.trim(); try { $('#dw', form).textContent = c ? (await get('/dewey/' + encodeURIComponent(c))).items.map(x => x.nome).filter(Boolean).join(' › ') : t('Codice o argomento'); } catch { $('#dw', form).textContent = t('Codice o argomento'); } };
  suggest(F.classificazione_dewey, async q => (await get('/dewey', { q })).items.map(x => ({ label: `${x.codice} ${x.nome}`, value: x.codice })));
  F.classificazione_dewey.addEventListener('change', dw); dw();
  const film = () => {
    const k = F.tipo_media.value, name = (n, l) => { $('label', F[n].closest('.f')).textContent = l; };
    $('#film', form).hidden = !['dvd', 'disco', 'audiolibro'].includes(k);
    // a field that has something in it is never hidden
    $$('.carta', form).forEach(x => { x.hidden = ['dvd', 'disco'].includes(k) && !$('input', x).value; });
    ['sottotitoli', 'classificazione_eta', 'codice_regione'].forEach(n => { F[n].closest('.f').hidden = k !== 'dvd' && !F[n].value; });
    Object.entries(statesOf(k)).forEach(([v, l]) => { $(`option[value=${v}]`, F.stato_lettura).textContent = t(l); });
    showNumbers(form, k);
    name('editore', t(HOUSE[k] || 'Editore')); name('interpreti', k === 'disco' ? t('Musicisti e crediti') : t('Interpreti'));
    $$('[data-ruolo] option[value=principale]', form).forEach(o => { o.textContent = t(MAKER[k]); });
  };
  // the shelf set aside for this genre, or where the others like it are
  const advise = async () => {
    const b = $('#cons', form); b.hidden = true;
    let g = null; try { g = genre.id(F.genere.value); } catch { /* not a genre yet: saving says so */ }
    if (!g || F.posizione_id.value) return;
    const s = (await get('/shelves/suggest', { genere: g }).catch(() => ({}))).posizione;
    if (!s || F.posizione_id.value) return;
    b.hidden = false; b.textContent = t('Metti in {t}', { t: shelf(s) });
    b.onclick = () => { F.posizione_id.value = s.id; b.hidden = true; changed = true; };
  };
  genre.wire(F.genere); F.genere.addEventListener('change', advise); F.posizione_id.addEventListener('change', advise); advise();
  F.tipo_media.addEventListener('change', film); film(); suggestCondition(F.condition_lt);
  const wish = () => { F.copie_totali.disabled = F.is_desiderata.checked; };
  F.is_desiderata.addEventListener('change', wish); wish();
  $('#npos', form).onclick = async () => { const s = await shelfDialog(); if (s) { F.posizione_id.append(new Option(shelf(s), s.id, true, true)); changed = true; } };
  // Enter after a name or a publisher ends the name, not the book
  form.addEventListener('keydown', e => { if (e.key === 'Enter' && e.target.matches('.sugg input')) e.preventDefault(); });
  form.onsubmit = async e => {
    e.preventDefault();
    const v = values(form), btn = $('button.p', form);
    const pics = [...F.foto.files], first = (v.appunto || '').trim();
    v.identificatori = takeNumbers(v, b);
    delete v.editore; delete v.usa_cop; delete v.foto; delete v.appunto;
    v.autori = $$('.persona', form).map(r => { const i = $('[data-nome]', r), ruolo = $('[data-ruolo]', r).value; return i.dataset.id && i.value === i.dataset.old ? { id: +i.dataset.id, ruolo } : { nome: i.value, ruolo }; }).filter(a => a.id || a.nome.trim());
    v.editori = F.editore.value.split(';').map(s => s.trim()).filter(Boolean);
    if (b.copertina_url && F.usa_cop.checked) v.copertina_url = b.copertina_url;
    btn.disabled = true;
    try {
      v.genere_id = genre.id(v.genere); delete v.genere;
      const s = await api(isNew ? 'POST' : 'PUT', isNew ? '/books' : `/books/${b.id}`, v);
      changed = false; toast(s.avviso ? t(s.avviso) : t('Salvato.'));
      // the item is safe: what comes after is said, never asked for again
      if (first) await api('POST', `/books/${s.id}/notes`, { testo: first }).catch(fail);
      await sendPhotos(s.id, pics);
      go(`/libro/${s.id}`);
    } catch (x) {
      btn.disabled = false; showError(form, x);
      if (x.data?.id) toast(x.data.titolo, true, [t('Apri'), () => go(`/libro/${x.data.id}`)]);
    }
  };
}
export async function shelfDialog(s) {
  const [{ items: all }, genres] = await Promise.all([get('/shelves'), get('/genres')]), uniq = k => async q => [...new Set(all.map(x => x[k]).filter(Boolean))].filter(x => x.toLowerCase().includes(q.toLowerCase())).map(x => ({ label: x }));
  const genre = genreSearch(genres.items);
  return ask({
    title: s ? t('Modifica posizione') : t('Nuova posizione'),
    body: h`${field('stanza', t('Stanza'), s?.stanza, { sugg: 1, ph: t('Soggiorno') })}${field('scaffale', t('Scaffale'), s?.scaffale, { sugg: 1, attrs: 'required', ph: t('Libreria grande') })}${field('mensola', t('Mensola'), s?.mensola, { ph: t('Terza dall’alto') })}${field('genere', t('Riservato al genere'), genre.label(s?.genere_id), { sugg: 1, cls: 'su', ph: t('Scrivi per cercare'), help: t('Lo propongo quando aggiungi un libro di quel genere.') })}`,
    ready: d => { suggest(d.querySelector('[name=stanza]'), uniq('stanza')); suggest(d.querySelector('[name=scaffale]'), uniq('scaffale')); genre.wire(d.querySelector('[name=genere]')); },
    submit: async ({ genere, ...v }) => api(s ? 'PUT' : 'POST', s ? `/shelves/${s.id}` : '/shelves', { ...v, genere_id: genre.id(genere) }),
  });
}
export { openLink, locale, remoteCover };
