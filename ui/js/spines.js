// A photograph of a shelf: the words on the spines, the books they may be, and each one added only when it is confirmed.
import { $, api, count, fail, field, get, h, icon, inside, put, shelf, t, toast, today, upload } from './lib.js';
import { picture } from './camera.js';
import { shelfDialog } from './books.js';

const SURE = { sicuro: 'Corrispondenza sicura', probabile: 'Corrispondenza probabile', dubbio: 'Da controllare' }, DOT = { sicuro: 'letto', probabile: 'fuori', dubbio: 'scaduto' };
const mark = x => h`<span class="stato ${DOT[x.certezza]}">${t(SURE[x.certezza])}</span>`;
const line = x => [x.autore, x.editore, x.anno].filter(Boolean).join(', ');
// what was being looked at stays while one goes to see a book and comes back
let rows = [], where = '', typed = '';

export async function spines(el) {
  const [{ legge }, { items: shelves }] = await Promise.all([get('/spines'), get('/shelves')]);
  if (!shelves.some(s => String(s.id) === where)) where = '';
  put(el, h`<div class="testa"><div><h1>${t('Da una foto dello scaffale')}</h1><p>${t('I titoli letti sui dorsi vengono cercati nei cataloghi. Nessun libro viene aggiunto senza conferma.')}</p></div></div>
    ${legge ? h`<label class="carica" id="foto"><input type="file" class="sr" accept="image/*" multiple><b>${t('Scegli la foto dello scaffale')}</b>${t('oppure trascinala qui')}</label><p class="sez">${inside.is ? t('La foto viene letta sul computer di casa: non viene conservata né inviata altrove. Ai cataloghi arrivano solo le parole lette. Funziona meglio con la foto dritta e nitida, uno o due ripiani per volta.') : t('La foto viene letta su questo computer: non viene conservata né inviata. Ai cataloghi arrivano solo le parole lette. Funziona meglio con la foto dritta e nitida, uno o due ripiani per volta.')}</p><p class="sez" id="letta" role="status"></p>`
    : h`<p class="avviso">${t('La lettura delle foto è disponibile solo su macOS, dove la fa il sistema. Su questo computer i titoli si scrivono qui sotto, o si incollano: molti telefoni copiano il testo direttamente da una foto.')}</p>`}
    <form novalidate id="scritte">${field('testo', t('Titoli e autori, un libro per riga'), typed, { area: 1, attrs: 'rows="8" maxlength="20000" spellcheck="false"', help: t('Le righe lette male si possono correggere prima della ricerca.') })}<br>
      <div class="griglia">${field('posizione_id', t('Scaffale della foto'), where, { options: [['', t('Nessuna posizione')], ...shelves.map(s => [s.id, shelf(s)])], help: t('Diventa la posizione dei libri confermati.') })}</div>
      <br><div class="azioni"><button class="b p">${icon('cerca')}${t('Cerca i libri')}</button><button type="button" class="b" id="nuovo-posto">${icon('piu')}${t('Nuova posizione')}</button></div></form>
    <p class="sez" id="conto" role="status"></p><ul class="letti" id="dorsi"></ul>`);
  const form = $('#scritte', el), list = $('#dorsi', el), told = $('#conto', el), area = $('textarea', form), drop = $('#foto', el), heard = $('#letta', el);
  const shown = () => list.isConnected;
  // the one already here speaks for the line, unless it is only like it and the catalogues have others
  const here = r => r.mio && (r.mio.certezza === 'sicuro' || !r.items?.length) ? r.mio : null;
  const say = () => { const n = s => rows.filter(r => r.stato === s).length; told.textContent = rows.length ? [t('Righe: {n}', { n: count(rows.length) }), n('cerco') && t('in arrivo: {n}', { n: count(n('cerco')) }), t('confermati: {n}', { n: count(n('fatto')) })].filter(Boolean).join(' · ') : ''; };
  const draw = r => {
    const li = $(`#r${r.n}`, list); if (!li) return;
    const x = r.items?.[r.scelto || 0], m = here(r), wish = m?.is_desiderata;
    put(li, h`<div class="dorso"><p>${r.testo}</p>${r.stato === 'cerco' ? h`<p>${t('Ricerca in corso…')}</p>` : r.stato === 'fatto' ? h`<p><b><a href="#/libro/${r.id}">${r.titolo}</a></b><br>${r.detto}</p>`
      : r.stato === 'errore' ? h`<p class="stato scaduto">${r.perche}</p>`
      : m ? h`<p><b><a href="#/libro/${m.id}">${m.titolo}</a></b><br>${wish ? t('È già nei tuoi desideri.') : t('Ce l’hai già.')}</p>${mark(m)}`
      : x ? h`${r.items.length > 1 ? h`<label class="f">${t('Edizione')}<select>${r.items.map((i, k) => h`<option value="${k}" ${k === (r.scelto || 0) ? h`selected` : ''}>${[i.titolo, line(i)].filter(Boolean).join(' · ')}</option>`)}</select></label>` : h`<p><b>${x.titolo}</b><br>${line(x)}</p>`}${mark(x)}${x.posseduto ? h`<p>${t('Ce l’hai già.')} <a href="#/libro/${x.posseduto.id}">${x.posseduto.titolo}</a></p>` : r.mio ? h`<p>${t('Nella collezione c’è un titolo simile:')} <a href="#/libro/${r.mio.id}">${r.mio.titolo}</a></p>` : ''}`
      : h`<p>${t('Nessun libro trovato con queste parole.')}</p>`}</div>
      <div class="azioni">${r.stato !== 'pronto' ? '' : m ? (wish || (where && String(m.posizione_id) !== where) ? h`<button type="button" class="b p" data-si>${wish ? t('L’ho comprato') : t('Sposta su questo scaffale')}</button>` : '')
      : x && !x.posseduto ? h`<button type="button" class="b p" data-si aria-label="${t('Aggiungi: {t}', { t: x.titolo })}">${t('Aggiungi')}</button>` : ''}${['pronto', 'errore'].includes(r.stato) ? h`<button type="button" class="b" data-altro aria-label="${t('Correggi la riga: {t}', { t: r.testo })}">${t('Correggi')}</button><button type="button" class="b" data-no aria-label="${t('Togli dall’elenco: {t}', { t: r.testo })}">${t('Salta')}</button>` : ''}</div>`);
    $('select', li)?.addEventListener('change', e => { r.scelto = +e.target.value; draw(r); $('select', li).focus(); });
    $('[data-si]', li)?.addEventListener('click', async e => { e.currentTarget.disabled = true; try { await confirm(r); next(r); } catch (y) { fail(y); draw(r); } });
    $('[data-no]', li)?.addEventListener('click', () => { const at = rows.indexOf(r); rows.splice(at, 1); li.remove(); say(); next(rows[at - 1]); });
    $('[data-altro]', li)?.addEventListener('click', () => {
      put(li, h`<form class="dorso" novalidate>${field('riga', t('Titolo e autore'), r.testo, { attrs: 'maxlength="200" spellcheck="false"' })}</form><div class="azioni"><button type="button" class="b p">${t('Cerca')}</button></div>`);
      const f = $('form', li), again = e => { e.preventDefault(); if (!f.riga.value.trim()) return; Object.assign(r, { testo: f.riga.value.trim(), stato: 'cerco', scelto: 0 }); draw(r); say(); look(r).then(() => { if (shown()) { say(); (($('[data-si]', li) || $('button', li)))?.focus(); } }); };
      f.onsubmit = again; $('button', li).onclick = again; f.riga.focus();
    });
  };
  /** The keyboard goes on to the next book to be confirmed. */
  const next = r => { const from = rows.indexOf(r) + 1; const li = rows.slice(from).map(x => $(`#r${x.n} [data-si]`, list)).find(Boolean); (li || $('button', form)).focus(); };
  async function confirm(r) {
    const m = here(r), x = r.items?.[r.scelto || 0], posizione_id = where ? +where : null, place = where ? { posizione_id } : {};
    if (m) {
      await api('PUT', `/books/${m.id}`, { ...place, ...(m.is_desiderata ? { is_desiderata: 0, data_acquisizione: today() } : {}) });
      Object.assign(r, { stato: 'fatto', id: m.id, titolo: m.titolo, detto: m.is_desiderata ? t('Ora è nella tua collezione.') : t('Spostato.') });
    } else {
      // the whole record of that edition; when no catalogue gives it now, what the list says is enough to begin
      const found = x.isbn ? (await get('/lookup', { isbn: x.isbn }).catch(() => ({}))).libro : null;
      const b = found?.titolo ? found : { titolo: x.titolo, ...(x.autore ? { autori: [{ nome: x.autore }] } : {}), ...(x.editore ? { editori: [x.editore] } : {}), ...(x.anno ? { anno_pubblicazione: x.anno } : {}), ...(x.isbn ? { [x.isbn.length === 10 ? 'isbn10' : 'isbn13']: x.isbn } : {}) };
      const s = await api('POST', '/books', { ...b, ...place });
      Object.assign(r, { stato: 'fatto', id: s.id, titolo: s.titolo, detto: t('Aggiunto') });
    }
    draw(r); say();
  }
  async function look(r) {
    try { Object.assign(r, { mio: null, items: [] }, await get('/spines/match', { q: r.testo }), { stato: 'pronto' }); } catch (e) { Object.assign(r, { stato: 'errore', perche: e.message }); }
    if (shown()) { draw(r); say(); }
  }
  const all = () => { put(list, rows.map(r => h`<li id="r${r.n}"></li>`)); rows.forEach(draw); say(); };
  form.onsubmit = async e => {
    e.preventDefault();
    const l = area.value.split('\n').map(s => s.trim()).filter(Boolean).slice(0, 120);
    if (!l.length) { toast(t('Scrivi almeno un titolo.'), true); return area.focus(); }
    const b = $('button', form), mine = rows = l.map((testo, n) => ({ testo, n, stato: 'cerco' }));
    b.disabled = true; all(); list.scrollIntoView({ block: 'nearest' });
    // one after the other: the catalogues are public, and a shelf is many questions; over a copy, as «Salta» takes lines out of the list meanwhile
    for (const r of [...mine]) { if (!shown() || rows !== mine) break; if (mine.includes(r)) await look(r); }
    b.disabled = false;
  };
  area.oninput = () => { typed = area.value; };
  form.posizione_id.onchange = e => { where = e.target.value; rows.forEach(draw); };
  $('#nuovo-posto', el).onclick = async () => { const s = await shelfDialog(); if (s) { where = String(s.id); await spines(el); } };
  const read = async files => {
    const pics = [...files]; if (!pics.length) return;
    drop.classList.add('leggo'); heard.textContent = t('Lettura della foto…');
    try {
      const l = []; for (const f of pics) l.push(...(await upload('/spines', await picture(f, 4000))).righe);
      heard.textContent = l.length ? t('Righe lette: {n}. Controllale, poi avvia la ricerca.', { n: count(l.length) }) : t('Nessuna scritta leggibile in questa foto. Prova più da vicino, con i dorsi a fuoco.');
      if (l.length) { typed = area.value = [area.value.trim(), ...l].filter(Boolean).join('\n'); area.focus(); area.setSelectionRange(0, 0); area.scrollTop = 0; }
    } catch (x) { heard.textContent = ''; fail(x); } finally { drop.classList.remove('leggo'); }
  };
  if (drop) {
    $('input', drop).onchange = e => { const l = [...e.target.files]; e.target.value = ''; read(l); };
    drop.ondragover = e => { e.preventDefault(); drop.classList.add('sopra'); };
    drop.ondragleave = () => drop.classList.remove('sopra');
    drop.ondrop = e => { e.preventDefault(); drop.classList.remove('sopra'); read(e.dataTransfer.files); };
  }
  rows = rows.filter(r => r.stato !== 'cerco'); all();
}
