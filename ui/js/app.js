import { $, $$, afterUndo, api, by, count, cover, day, direction, fail, forget, frameTheme, get, h, icon, inside, LANGS, loadTypes, plural, put, scanButton, setLocale, shelf, statesOf, sweep, t, toast, TYPES, waitFocus } from './lib.js';
import { forgetRecent, key, lastOperations, MOD, palette, setup } from './palette.js';
import * as books from './books.js';
import { desktop, personalPage } from './shelf.js';
import * as rest from './rest.js';
import { autoMetadata } from './metadata.js';
import { autoUpdate } from './updates.js';
import { autoFill, fillStatus } from './fill.js';
import { settings } from './settings.js';
import { catalogue, catalogueKeys, resetCatalogue } from './catalogue.js';
import { archives, around, editUnit, unit } from './archives.js';
import * as papers from './emeroteca.js';
import { group, groups, serie, seriesList } from './groups.js';
import { namesList, oneName } from './names.js';
import { genreList, oneGenre } from './genres.js';
import { fromCalibre } from './calibre.js';
import { fromReaders } from './clippings.js';
import { textSearch } from './fulltext.js';
import { fromFiles } from './digital.js';
import { editBook } from './edit.js';
import { filePage } from './file.js';
import { devices } from './ereaders.js';
import { news } from './news.js';
import { followed } from './followed.js';
import { reader } from './reader.js';
import { view } from './view.js';
import { covers, paint, turn } from './motion.js';
import { desk, people, person } from './people.js';
import { check, move, shelves, oneShelf } from './places.js';
import { arrival, box, moved, moving } from './moving.js';
import { batch, tidy } from './tidy.js';
import { loan, loans, month, taken, waits } from './loans.js';
import { figures } from './figures.js';
import { entrance } from './home.js';
import { kinds as kindsPage } from './kinds.js';
import { point, timer } from './sessions.js';
import { daily, wireDaily } from './habit.js';
import { chooser, wishes } from './readers.js';
import { pocket } from './pocket.js';
import { site } from './site.js';
import { friends } from './friends.js';
import { extensions } from './extensions.js';
import { spines } from './spines.js';
import { jellyfin, linked, propose } from './linked.js';
import { bell, notices } from './notices.js';
import { line as copiesLine } from './copies.js';
import { door, locked } from './lock.js';
import { quickPage } from './quick.js';
import { releases, releasesLine } from './releases.js';
import { left, leftOne } from './left.js';
import { ordersLine } from './orders.js';
import { spendingLine } from './budget.js';

const MENU = () => inside.lends ? [['/prestiti', 'mano', t('Prestiti'), t('Chi ha i tuoi libri')], ['/persone', 'gente', t('Persone'), t('A chi presti')], ['/banco', 'camera', t('Presta e riprendi'), t('Leggi i codici')]] : [
  ['/', 'casa', t('Panoramica'), t('Letture e novità')], ['/libri', 'libri', t('Collezione'), t('Libri, dischi e film')], ['/aggiungi', 'piu', t('Aggiungi'), t('Codice, titolo o a mano')],
  ['/desideri', 'cuore', t('Desideri'), t('Da comprare')], ['/raccolte', 'pila', t('Raccolte'), t('I tuoi elenchi')], ['/collane', 'collane', t('Collane'), t('Serie, cicli e universi')], ['/prestiti', 'mano', t('Prestiti'), t('Chi ha i tuoi libri')], null,
  ['/archivi', 'carte', t('Archivi'), t('Carte, fotografie, documenti')], ['/emeroteca', 'giornale', t('Emeroteca'), t('Riviste, giornali, articoli')], ['/archivio/autori', 'gente', t('Autori'), t('Chi ha scritto i tuoi libri')], ['/archivio/editori', 'casa_editrice', t('Editori'), t('Case editrici ed etichette')], ['/archivio/generi', 'albero', t('Generi'), t('Come si divide la collezione')], ['/scaffali', 'luogo', t('Scaffali'), t('Dove sta ogni libro')], ['/sistemare', 'spunta', t('Da sistemare'), t('Doppioni e dati mancanti')], ['/statistiche', 'grafico', t('Statistiche'), t('Letture e collezione')], null,
  // files, keys and copies stay with the computer of the library
  ...(inside.is ? [] : [['/scambio', 'file', t('Importa ed esporta'), t('File, copie, Pinakes web')], ['/impostazioni', 'ruota', t('Impostazioni'), t('Lingua, servizi, cestino')]]),
];

function side() {
  // the last group, files and settings, never leaves: what is above it scrolls when the window is low
  const groups = MENU().reduce((l, m) => { if (m) l.at(-1).push(m); else l.push([]); return l; }, [[]]).filter(g => g.length), last = groups.length > 2 ? groups.pop() : null;
  const voce = m => h`<a class="voce" href="#${m[0]}">${icon(m[1])}<span>${m[2]}<small>${m[3]}</small></span>${m[0] === '/prestiti' ? h`<span class="n" id="late"></span>` : ''}</a>`;
  put($('#side'), h`<div class="brand"><a href="#/" aria-label="Pinakes"><img class="logo" src="logo.png" alt=""><img class="segno" src="icon.png" alt=""></a>${inside.is ? '' : h`<a id="campana" class="b q ico" href="#/avvisi" aria-label="${t('Avvisi')}">${icon('campana')}<span class="n"></span></a>`}<button type="button" class="b q ico" id="ultime" aria-haspopup="dialog" aria-label="${t('Ultime operazioni')}" title="${t('Ultime operazioni')}">${icon('annulla')}</button><button id="stringi" class="b q ico" type="button">${icon('barra')}</button>
      <button type="button" class="b" id="vai" aria-haspopup="dialog" aria-keyshortcuts="${MOD === '⌘' ? 'Meta' : 'Control'}+K">${icon('cerca')}<span>${t('Cerca o vai a…')}</span><kbd aria-hidden="true">${MOD}K</kbd></button>
      <button id="menu" class="b ico" aria-label="${t('Menu')}" aria-expanded="false">${icon('menu')}</button></div>
    <div class="voci">${groups.map((g, i) => h`${i ? h`<hr>` : ''}${g.map(voce)}`)}</div>${last ? h`<div class="fisse"><hr>${last.map(voce)}</div>` : ''}`);
  fillStatus();
  $('#side').setAttribute('aria-label', t('Menu'));
  $('#menu').onclick = () => $('#menu').setAttribute('aria-expanded', String($('#side').classList.toggle('aperto')));
  $('#vai').onclick = e => palette(e.currentTarget); $('#ultime').onclick = e => lastOperations(e.currentTarget);
}
/** The menu with its words, or with the icons alone: remembered, the same on every page. */
function narrow(on) {
  document.body.classList.toggle('stretta', on);
  const b = $('#stringi'), words = on ? t('Mostra i nomi nel menu') : t('Lascia solo le icone nel menu');
  b.setAttribute('aria-label', words); b.title = `${words} (m)`;
  $$('#side a.voce').forEach(a => { a.title = on ? $('span', a).firstChild.textContent : ''; });
  $('#vai').title = `${t('Cerca o vai a…')} (${MOD}K)`;
}
const fold = () => { const on = !document.body.classList.contains('stretta'); narrow(on); api('PUT', '/settings', { barra: on ? 'icone' : '' }).catch(fail); };
export async function late() {
  const n = (await get('/loans', { stato: 'scaduti' })).items.length;
  if ($('#late')) { $('#late').textContent = n || ''; $('#late').title = n ? t('Prestiti scaduti: {n}', { n }) : ''; }
  await bell();
}

const read = n => plural(n, 'letto', 'letti'), heard = n => plural(n, 'ascoltato', 'ascoltati'), seen = n => plural(n, 'visto', 'visti'), played = n => plural(n, 'giocato', 'giocati');
/** The kinds of item: name, icon, where to add one, and the words for "done", which follow how many they are, and for "to do". */
export const KINDS = () => ({
  '': [t('Tutto'), 'griglia', t('Aggiungi un libro'), read, t('da leggere')], libro: [t('Libri'), 'libri', t('Aggiungi un libro'), read, t('da leggere')],
  disco: [t('Dischi'), 'disco', t('Aggiungi un disco'), heard, t('da ascoltare')], dvd: [t('Film'), 'film', t('Aggiungi un film'), seen, t('da vedere')],
  audiolibro: [t('Audiolibri'), 'cuffie', t('Aggiungi un audiolibro'), heard, t('da ascoltare')], fumetto: [t('Fumetti'), 'fumetto', t('Aggiungi un fumetto'), read, t('da leggere')],
  videogioco: [t('Videogiochi'), 'pad', t('Aggiungi un videogioco'), played, t('da giocare')], gioco: [t('Giochi da tavolo'), 'dado', t('Aggiungi un gioco da tavolo'), played, t('da giocare')],
  altro: [t('Altro'), 'scatola', t('Aggiungi'), read, t('da leggere')], ...Object.fromEntries(Object.values(TYPES).filter(x => !x.di_serie).map(x => [x.codice, [x.nome, x.icona, t('Aggiungi'), read, t('da leggere')]])),
});
const CHOICES = ['q', 'stato', 'genere', 'posizione', 'lingua', 'anno_da', 'anno_a', 'preferiti', 'prestati'];

/** What to do first, for who has just arrived: each step is ticked by itself, and the box goes away when told. */
function firstSteps(s, set, shelves) {
  if (set.primi_passi || s.totali.libri >= 25) return '';
  const steps = [
    [s.totali.libri > 0, t('Aggiungi qualcosa'), t('Un codice a barre, un titolo, o un elenco che hai già.'), '#/aggiungi', t('Aggiungi'), '#/scambio', t('Importa un file')],
    [shelves > 0, t('Disegna i tuoi scaffali'), t('Stanza, scaffale e mensola indicano dove si trova ogni titolo.'), '#/scaffali', t('Apri gli scaffali')],
    [!!(set.librarything_key || set.discogs_token || set.google_key || set.custom_url), t('Collega i servizi, se vuoi'), t('I cataloghi pubblici sono già attivi. Discogs e Google vogliono una chiave tua, gratuita.'), '#/impostazioni', t('Apri le impostazioni')],
    [!!(set.ultimo_backup || set.cartella_copie), t('Metti al sicuro la biblioteca'), t('Scegli una cartella: una copia completa viene salvata ogni settimana.'), '#/scambio', t('Scegli la cartella')],
  ];
  if (steps.every(x => x[0])) return '';
  return h`<section id="passi"><div class="testa"><h2>${t('Primi passi')}</h2><button type="button" class="link">${t('Nascondi')}</button></div><ol>${steps.map(([ok, title, words, to, label, to2, label2]) => h`<li class="${ok ? 'fatto' : ''}"><b>${title}${ok ? h`<span class="sr"> (${t('fatto')})</span>` : ''}</b><p>${words}</p><a class="link" href="${to}">${label}</a>${to2 ? h` · <a class="link" href="${to2}">${label2}</a>` : ''}</li>`)}</ol></section>`;
}
async function home(el, _m, q) {
  const p = Object.fromEntries([...q].filter(([k, v]) => v !== '' && (['media', 'sort', 'dir'].includes(k) || CHOICES.includes(k))));
  const media = p.media ?? '', chosen = CHOICES.some(k => p[k]), one = media ? { media } : {};
  const [o, s, set_, places] = await Promise.all([get('/overview', p), get('/stats'), get('/settings'), get('/shelves')]);
  const steps = firstSteps(s, set_, places.items.length), hide = () => $('#passi button', el)?.addEventListener('click', async () => { try { await api('PUT', '/settings', { primi_passi: 'visti' }); $('#passi', el).remove(); $('h1', el).setAttribute('tabindex', -1); $('h1', el).focus(); } catch (e) { fail(e); } });
  // copies next to the library do not survive the disk they are on
  const old = s.totali.libri >= 20 && !(Date.now() - new Date(set_.ultimo_backup || 0) < 30 * 864e5);
  const ends = await papers.warning();
  const kept = await copiesLine(), fresh = await releasesLine();
  // what is on its way, and what the month has cost of what was meant: said only when there is something to say
  const lines = [await ordersLine(), await spendingLine(set_)].filter(Boolean), buying = lines.length ? h`<div class="avviso" id="acquisti">${lines}</div>` : '';
  const kinds = KINDS(), [, , addOne, done, todo] = kinds[media] ?? kinds[''];
  const addTo = '#/aggiungi' + (media && media !== 'libro' ? '?tipo=' + media : '');
  const T = o.totali, add = h`<a class="b p" href="${addTo}">${icon('piu')}${addOne}</a>`;
  if (!s.totali.libri && !s.desiderata) {
    put(el, h`<div class="testa"><div><h1>${t('La tua biblioteca')}</h1></div></div>${ends}
      <div class="vuoto"><h2>${t('Lo scaffale è ancora vuoto')}</h2><p>${t('Aggiungi il primo libro con il codice ISBN che trovi sul retro, oppure importa un elenco che hai già.')}</p>
      <div class="azioni"><a class="b p" href="#/aggiungi">${icon('piu')}${t('Aggiungi un libro')}</a><a class="b" href="#/scambio">${t('Importa un file')}</a></div></div>${steps ? h`<br>${steps}` : ''}`);
    return hide();
  }
  const to = (n, path = '/') => { const u = new URLSearchParams(Object.entries({ ...p, ...n }).filter(([, v]) => v !== '' && v != null)).toString(); return path + (u ? '?' + u : ''); };
  const shows = chosen || p.sort;
  const [reading, last, first, out] = shows ? [null, await get('/books', { ...p, desiderata: 0, per: 24 })] : await Promise.all([
    get('/books', { ...one, stato: 'in_lettura', desiderata: 0, per: 12 }), get('/books', { ...one, desiderata: 0, per: 12 }),
    T.libri > 12 ? get('/books', { ...one, stato: 'da_leggere', desiderata: 0, per: 6, sort: 'primi' }) : { items: [] }, media ? { items: [] } : get('/loans', { stato: 'aperti' })]);
  const owned = Object.fromEntries(s.tipi.map(x => [x.nome, x.n])), here = Object.fromEntries(o.tipi.map(x => [x.id, x.n]));
  const tabs = Object.entries(kinds).filter(([k]) => ['', 'libro', 'disco', 'dvd', media].includes(k) || owned[k]);
  const words = statesOf(media);
  const lists = [
    ['stato', t('Lettura'), ['da_leggere', 'in_lettura', 'letto', 'abbandonato'].map(k => o.stati.find(x => x.id === k)).filter(Boolean).map(x => [x.id, t(words[x.id]), x.n])],
    ['genere', t('Genere'), o.generi.map(x => [x.id, x.nome, x.n])], ['posizione', t('Posizione'), o.posizioni.map(x => [x.id, shelf(x), x.n])],
    ['lingua', t('Lingua'), o.lingue.map(x => [x.id, x.nome, x.n])], ['anno_da', t('Epoca'), o.epoche.map(x => [x.id, `${x.id}–${x.id + 9}`, x.n])],
  ].filter(([k, , l]) => l.length || p[k]);
  const flag = (k, l, n) => n || p[k] ? h`<button type="button" class="chip" data-flag="${k}" aria-pressed="${String(!!p[k])}">${l} <small>${count(n)}</small></button>` : '';
  const bars = (l, k, name) => { const max = Math.max(1, ...l.map(x => x.n)); return h`<ul class="barre">${l.slice(0, 8).map(x => h`<li><span><a class="link" href="#${to({ [k]: x.id })}">${name(x)}</a></span><i style="width:${x.n / max * 100}%"></i><span>${count(x.n)}</span></li>`)}</ul>`; };
  // a room whose things all stand in one place inside it would only say the same twice
  const rooms = o.posizioni.filter(x => !o.posizioni.some(y => y.parent_id === x.id && y.n === x.n));
  // the reading of today and this day in other years: of who is here, on the page of the whole library
  const cards = shows || media || !T.libri ? '' : await daily(reading.items);
  put(el, h`<div class="testa"><div><h1>${t('La tua biblioteca')}</h1></div>${add}</div>
    ${steps}${old && !steps ? h`<p class="avviso" id="vecchia">${set_.ultimo_backup ? t('L’ultima copia completa è del {d}.', { d: day(set_.ultimo_backup) }) : t('Non hai ancora una copia completa della biblioteca.')} <a href="#/scambio">${t('Salvane una')}</a></p>` : ''}${ends}${kept}${buying}${fresh}
    <nav class="tipi" aria-label="${t('Tipo')}">${tabs.map(([k, [name, i]]) => h`<a href="#${to({ media: k })}" ${k === media ? h`aria-current="true"` : ''}>${icon(i)}<span>${name}</span><b>${count(k ? here[k] ?? 0 : o.tipi.reduce((a, x) => a + x.n, 0))}</b></a>`)}</nav>
    <ul class="cifre"><li><a href="#${to({}, '/libri')}"><b>${count(T.libri)}</b>${plural(T.libri, 'titolo', 'titoli')}</a></li><li><a href="#${to({ stato: 'letto' }, '/libri')}"><b>${count(T.letti)}</b>${done(T.letti)}</a></li><li><a href="#${to({ stato: 'da_leggere' }, '/libri')}"><b>${count(T.da_leggere)}</b>${todo}</a></li><li><a href="#${media || chosen ? to({ prestati: 1 }, '/libri') : '/prestiti'}"><b>${count(media || chosen ? T.prestati : s.prestati)}</b>${t('in prestito')}</a></li><li><a href="#/desideri${media ? '?media=' + media : ''}"><b>${count(T.desiderata)}</b>${plural(T.desiderata, 'desiderio', 'desideri')}</a></li></ul>
    ${T.libri || chosen ? h`<form class="barra scegli-casa" role="search"><label class="cerca">${icon('cerca')}<span class="sr">${t('Cerca')}</span><input type="search" name="q" value="${p.q}" placeholder="${t('Titolo, autore, ISBN, parola chiave')}"></label>${scanButton('cerca')}
      ${lists.map(([k, l, v]) => h`<label><span class="sr">${l}</span><select name="${k}" class="${p[k] ? 'on' : ''}"><option value="">${l}</option>${v.map(([id, name, n]) => h`<option value="${id}" ${String(id) === p[k] ? h`selected` : ''}>${name} (${count(n)})</option>`)}</select></label>`)}
      ${flag('preferiti', t('Preferiti'), T.preferiti)}${flag('prestati', t('In prestito'), T.prestati)}
      ${shows ? h`<label><span class="sr">${t('Ordina per')}</span><select name="sort">${[['', t('Ultimi aggiunti')], ['titolo', t('Titolo')], ['autore', t('Autore')], ['anno', t('Anno')], ['voto', t('Voto')]].map(([k, l]) => h`<option value="${k}" ${k === (p.sort || '') ? h`selected` : ''}>${l}</option>`)}</select></label><a class="link" href="#/${media ? '?media=' + media : ''}">${t('Rimuovi tutti i filtri')}</a>` : ''}</form>` : ''}
    ${shows ? h`<section id="trovati"><div class="testa"><h2 role="status">${t('Risultati: {n}', { n: count(last.total) })}</h2>${last.total ? h`<a class="link" href="#${to({}, '/libri')}">${last.total > 24 ? t('Vedi tutti') : t('Apri nella collezione')}</a>` : ''}</div>
      ${last.items.length ? h`${books.shelfGrid(last.items)}<div class="quasi"></div>` : h`<div class="quasi"></div><div class="vuoto"><h2>${t('Nessun libro corrisponde')}</h2><p>${t('Prova con meno parole o togli qualche filtro.')}</p></div>`}</section>`
    : !T.libri ? h`<div class="vuoto"><h2>${t('Qui non c’è ancora niente')}</h2><p>${t('Bastano un codice o un titolo.')}</p><div class="azioni">${add}</div></div>` : h`${cards}
    ${reading.items.length ? h`<section><h2>${t(words.in_lettura)}</h2><br><div class="lettura">${reading.items.map(b => h`<article data-id="${b.id}"><a href="#/libro/${b.id}">${cover(b, true)}</a><div><a href="#/scheda/${b.id}">${b.titolo}</a><p>${by(b)}</p>
      ${point(b)[1] ? h`<progress max="${point(b)[1]}" value="${b.pagina_corrente ?? 0}" aria-label="${t('Avanzamento')}"></progress>` : ''}
      <form><label for="punto-${b.id}">${point(b)[0]}</label><input id="punto-${b.id}" name="p" type="number" min="0" ${point(b)[1] ? h`max="${point(b)[1]}"` : ''} value="${b.pagina_corrente ?? ''}">${point(b)[1] ? h`<span>/ ${count(point(b)[1])}</span>` : ''}<button class="b">${t('Segna')}</button></form></div></article>`)}</div></section>` : ''}
    <section class="sez"><div class="testa"><h2>${t('Ultimi arrivi')}</h2><a class="link" href="#${to({}, '/libri')}">${t('Vedi tutti')}</a></div>${books.shelfGrid(last.items)}</section>
    ${first.items.length ? h`<section class="sez" id="attesa"><div class="testa"><h2>${t('Ti aspettano da più tempo')}</h2><a class="link" href="#${to({ stato: 'da_leggere' })}">${t('Vedi tutti')}</a></div>${books.shelfGrid(first.items)}</section>` : ''}
    ${o.generi.length || o.posizioni.length ? h`<div class="duecol sez">${o.generi.length ? h`<section><h2>${t('Generi')}</h2><br>${bars(o.generi, 'genere', x => x.nome)}</section>` : ''}${o.posizioni.length ? h`<section><h2>${t('Scaffali')}</h2><br>${bars(rooms, 'posizione', shelf)}</section>` : ''}</div>` : ''}
    ${out.items.length ? h`<section class="sez"><div class="testa"><h2>${t('Fuori casa')}</h2><a class="link" href="#/prestiti">${t('Vedi tutti')}</a></div>${rest.loanTable(out.items.slice(0, 6), true)}</section>` : ''}`}`);
  hide(); rest.wireLoans(el); wireDaily(el, () => home(el, _m, q), reading?.items);
  if (p.q) books.nearly($('.quasi', el), { ...p, desiderata: 0 }, to, books.shelfGrid);
  const bar = $('.scegli-casa', el);
  if (bar) {
    // the page is drawn again after a choice: whoever uses the keyboard stays where they were
    const set = (n, focus) => { go(to(n)); waitFocus(focus); };
    let timer;
    // only the address is trimmed: who is writing keeps the field as it is, and `render` hands it to the page that comes
    bar.onsubmit = e => { e.preventDefault(); clearTimeout(timer); set({ q: bar.q.value.trim() }, '.cerca input'); };
    bar.q.oninput = () => { clearTimeout(timer); timer = setTimeout(() => { if (bar.isConnected) set({ q: bar.q.value.trim() }, '.cerca input'); }, 350); };
    $$('select', bar).forEach(x => x.onchange = () => set({ [x.name]: x.value, ...(x.name === 'anno_da' ? { anno_a: x.value && +x.value + 9 } : {}), ...(x.name === 'sort' ? { dir: ['voto', 'anno'].includes(x.value) ? 'desc' : '' } : {}) }, `.scegli-casa [name=${x.name}]`));
    $$('[data-flag]', bar).forEach(x => x.onclick = () => set({ [x.dataset.flag]: p[x.dataset.flag] ? '' : 1 }, `[data-flag=${x.dataset.flag}]`));
  }
  $$('.lettura form', el).forEach(f => f.onsubmit = async e => {
    e.preventDefault();
    const id = f.closest('article').dataset.id, b = reading.items.find(x => x.id == id), p = +f.p.value;
    try {
      const end = point(b)[1] && p >= point(b)[1];
      await api('PUT', `/books/${id}`, { pagina_corrente: f.p.value, ...(end ? { stato_lettura: 'letto' } : {}) });
      toast(end ? t('Libro finito.') : t('Segnalibro salvato.')); home(el, _m, q); if (end) propose(id, b.stato_lettura);
    } catch (x) { fail(x); }
  });
}

// Two areas: one to look at things, one to manage them. The switch is always in the same corner.
const looks = p => p === '/catalogo' || p.startsWith('/catalogo/') || p.startsWith('/scheda/') || p.startsWith('/c/'), last = { consulta: '/catalogo', gestione: '/' };
/** Where somebody who only looks may go, and somebody who lends. */
const allowed = p => !inside.looks || looks(p) || inside.lends && /^\/(prestiti|persone|banco)(\/|$)/.test(p);
function area() {
  put($('#area'), h`<button type="button" class="b" id="indietro" hidden aria-label="${t('Indietro')}" title="${t('Indietro')} (${/Mac/.test(navigator.platform) ? '⌘[' : 'Alt+←'})">${icon('su')}<span>${t('Indietro')}</span></button><a class="marchio" href="#/catalogo" aria-label="Pinakes"><img src="logo.png" alt=""></a><div id="sezioni"><nav id="parti" aria-label="${t('Sezioni')}"></nav>
      <button type="button" id="apri-biblioteca" aria-expanded="false" aria-controls="biblioteca"></button>
      <nav id="biblioteca" aria-label="${t('Lettura')}" hidden></nav></div>
    <form id="trova" role="search"><label>${icon('cerca')}<span class="sr">${t('Cerca nella collezione')}</span><input type="search" name="q" autocomplete="off" spellcheck="false" placeholder="${t('Titolo, autore, ISBN, parola chiave')}"></label>${scanButton('cerca')}</form><div id="lettore"></div>
    <nav id="aree" aria-label="${t('Area')}"><a data-area="consulta" href="#/catalogo">${t('Consulta')}</a><a data-area="gestione" href="#/">${t('Gestisci')}</a></nav>${inside.is ? h`<button type="button" class="b ico" id="esci" aria-label="${t('Esci dalla biblioteca')}" title="${t('Esci dalla biblioteca')}">${icon('esci')}</button>` : ''}`);
  $('#indietro').onclick = back;
  $('#aree').hidden = inside.looks && !inside.lends;
  chooser($('#lettore')).catch(fail);
  $('#esci')?.addEventListener('click', () => api('POST', '/net/leave').then(() => location.reload(), fail));
  $$('#aree a').forEach(a => a.addEventListener('click', () => api('PUT', '/settings', { area: a.dataset.area }).catch(fail)));
  const form = $('#trova');
  // the dashes and spaces printed in an ISBN are not in the library
  // what is printed on a shelf or on a card, and the address a square code holds
  const ours = s => s.match(/(?:#\/c\/|^)((?:POS|TES)-\d+)$/i)?.[1] ?? s.match(/#\/c\/(.+)$/)?.[1];
  const code = s => /^[\dXx][\dXx\s-]{6,16}$/.test(s) ? s.replace(/[\s-]/g, '') : '', said = () => form.q.value.trim();
  let timer;
  const look = () => {
    const [path, qs] = location.hash.slice(1).split('?'), p = new URLSearchParams(path === '/catalogo' ? qs : ''), q = code(said()) || said();
    if ((p.get('q') ?? '') === q && path === '/catalogo') return;
    q ? p.set('q', q) : p.delete('q');
    go('/catalogo' + (p.size ? '?' + p : ''));
  };
  form.q.oninput = () => { clearTimeout(timer); timer = setTimeout(look, 300); };
  form.onsubmit = async e => {
    e.preventDefault(); clearTimeout(timer);
    if (ours(said())) { const c = ours(said()); form.q.value = ''; form.q.blur(); return go('/c/' + c); }
    const c = code(said()) || (/^LIB-\d+(-\d+)?$/i.test(said()) ? said() : '');
    if (c.length >= 5) {
      const r = await get('/books', { q: c, desiderata: 0, per: 2 }).catch(() => ({ items: [] }));
      if (r.items.length === 1) { form.q.blur(); go('/scheda/' + r.items[0].id); return; }
    }
    look();
  };
}
let parts = {};
/** The other things there are to look at besides the catalogue: only the ones that have something in them. */
function sections(path) {
  const list = [['/catalogo', t('Catalogo'), true], ['/catalogo/autori', t('Autori'), parts.autori], ['/catalogo/editori', t('Editori'), parts.editori], ['/catalogo/generi', t('Generi'), parts.generi], ['/catalogo/raccolte', t('Raccolte'), parts.raccolte], ['/catalogo/collane', t('Collane'), parts.collane], ['/catalogo/archivi', t('Archivi'), parts.archivi], ['/catalogo/emeroteca', t('Emeroteca'), parts.emeroteca], ['/catalogo/desideri', t('Desideri'), inside.looks && inside.name], ['/catalogo/tasca', t('In tasca'), inside.is]];
  const at = path.startsWith('/catalogo/raccolt') ? '/catalogo/raccolte' : /^\/catalogo\/(collane|serie)/.test(path) ? '/catalogo/collane' : ['/catalogo/desideri', '/catalogo/tasca'].includes(path) ? path : path.startsWith('/catalogo/archivi') ? '/catalogo/archivi' : path.startsWith('/catalogo/emeroteca') ? '/catalogo/emeroteca' : path.startsWith('/catalogo/autor') ? '/catalogo/autori' : path.startsWith('/catalogo/editor') ? '/catalogo/editori' : path.startsWith('/catalogo/gener') ? '/catalogo/generi' : /^\/catalogo\/(prossimi|pausa|citazioni|scopri)$/.test(path) ? '' : '/catalogo', on = list.filter(x => x[2] || x[0] === at);
  put($('#parti'), on.map(([p, l]) => h`<a href="#${p === '/catalogo' ? last.consulta : p}" ${p === at ? h`aria-current="true"` : ''}>${l}</a>`));
  $('#parti [aria-current]')?.scrollIntoView({ inline: 'nearest', block: 'nearest' });
}
/** The header follows the page: which area one is in, where the other one takes up again, what was searched. */
function follow(path, target, qs) {
  const front = looks(path), item = path.match(/^\/(?:scheda|libro)\/(\d+)/)?.[1];
  document.body.classList.toggle('pieno', front);
  desktop(front, path === '/catalogo' && books.view === 'scaffale');
  document.body.classList.toggle('leggi', path.startsWith('/leggi/'));
  // the page of the small window stands alone, without the menu
  document.body.classList.toggle('rapida', path === '/rapida');
  if (path.startsWith('/leggi/')) return;
  if (front) { if (path === '/catalogo') last.consulta = target; } else last.gestione = target;
  const twin = path.match(/^(?:\/catalogo)?(\/(?:raccolte|collane|raccolta\/\d+|serie\/\d+|genere\/\d+|archivi(?:\/(?:soggetti|attivita|luoghi))?(?:\/\d+)?|emeroteca(?:\/(?:articoli|(?:(?:fascicolo|articolo)\/)?\d+))?))$/)?.[1];
  // Carry shared filters in both directions. Never turn a wish into an owned item.
  const allowedKeys = path === '/desideri' ? ['autore', 'editore', 'genere'] : catalogueKeys;
  const shared = new URLSearchParams([...new URLSearchParams(qs)].filter(([k, v]) => v && allowedKeys.includes(k)));
  const whose = ['/catalogo', '/libri', '/desideri'].includes(path) && shared.toString();
  const names = path.match(/^\/(catalogo|archivio)\/(autori|editori|generi)$/);
  sections(path);
  $$('#aree a').forEach(a => {
    const on = (a.dataset.area === 'consulta') === front;
    on ? a.setAttribute('aria-current', 'true') : a.removeAttribute('aria-current');
    a.href = '#' + (on ? target : inside.lends ? last[a.dataset.area] : item ? (front ? '/libro/' : '/scheda/') + item : whose ? (front ? '/libri?' : '/catalogo?') + whose : names ? (front ? '/archivio/' : '/catalogo/') + names[2] : twin ? (front ? '' : '/catalogo') + twin : last[a.dataset.area]);
  });
  const box = $('#trova [name=q]');
  if (box && document.activeElement !== box) box.value = path === '/catalogo' ? new URLSearchParams(qs).get('q') ?? '' : '';
  if (!front || (!path.startsWith('/scheda/') && !$('.palco'))) paint(null);
}

/** Where a scanned code leads: the page of the item, the shelf, or a new loan for the person. */
async function lead(_el, m) {
  const x = await get('/codes', { c: decodeURIComponent(m[1]) });
  location.replace('#' + (x.tipo === 'libro' ? '/scheda/' + x.id : x.tipo === 'persona' ? '/banco?persona=' + x.id : inside.looks ? '/catalogo?posizione=' + x.id : '/scaffali/' + x.id));
}
const ROUTES = [
  [/^\/catalogo\/(prossimi|citazioni|pausa|scopri)$/, personalPage],
  [/^\/c\/([^/]+)$/, lead], [/^\/aggiungi\/file$/, fromFiles], [/^\/aggiungi\/calibre$/, fromCalibre], [/^\/aggiungi\/evidenziazioni$/, fromReaders], [/^(?:\/catalogo)?\/testo$/, textSearch], [/^\/aggiungi\/cartelle$/, followed], [/^\/leggi\/(-?\d+)$/, reader], [/^\/notizie$/, news], [/^\/dispositivi$/, devices], [/^\/libro\/(\d+)\/file\/(\d+)$/, filePage], [/^\/libro\/(\d+)\/file\/(\d+)\/modifica$/, editBook], [/^\/persone$/, people], [/^\/persone\/(\d+)$/, person], [/^\/banco$/, desk], [/^\/scaffali\/sposta$/, move],
  [/^\/rapida$/, quickPage],
  [/^\/$/, home], [/^\/scheda\/(\d+)$/, view], [/^\/catalogo$/, catalogue], [/^\/catalogo\/desideri$/, wishes], [/^\/catalogo\/tasca$/, pocket], [/^(?:\/catalogo)?\/raccolte$/, groups], [/^(?:\/catalogo)?\/collane$/, seriesList], [/^(?:\/catalogo)?\/raccolta\/(\d+)$/, group], [/^(?:\/catalogo)?\/serie\/(\d+)$/, serie], [/^(?:\/catalogo|\/archivio)\/(autori|editori)$/, namesList], [/^(?:\/catalogo)?\/(autore|editore)\/(\d+)$/, oneName], [/^(?:\/catalogo|\/archivio)\/generi$/, genreList], [/^(?:\/catalogo)?\/genere\/(\d+)$/, oneGenre], [/^\/archivio$/, el => namesList(el, [0, 'autori'], new URLSearchParams())], [/^\/libri$/, books.list], [/^\/desideri$/, (el, m, q) => books.list(el, m, q, true)], [/^\/aggiungi$/, books.add], [/^\/aggiungi\/raffica$/, batch], [/^\/sistemare$/, tidy], [/^\/libro\/(\d+)$/, books.show], [/^\/libro\/(\d+)\/modifica$/, books.edit], [/^\/nuovo$/, books.create],
  [/^(?:\/catalogo)?\/archivi(?:\/(soggetti|attivita|luoghi))?$/, archives], [/^(?:\/catalogo)?\/archivi\/(\d+)$/, unit], [/^(?:\/catalogo)?\/archivi\/(soggetti|attivita|luoghi)\/(\d+)$/, around], [/^\/archivi\/nuova$/, editUnit], [/^\/archivi\/(\d+)\/modifica$/, editUnit],
  [/^(?:\/catalogo)?\/emeroteca$/, papers.mastheads], [/^(?:\/catalogo)?\/emeroteca\/(\d+)$/, papers.masthead], [/^(?:\/catalogo)?\/emeroteca\/fascicolo\/(\d+)$/, papers.issue], [/^(?:\/catalogo)?\/emeroteca\/articoli$/, papers.articles], [/^(?:\/catalogo)?\/emeroteca\/articolo\/(\d+)$/, papers.article],
  [/^\/emeroteca\/mancano$/, papers.gaps], [/^\/emeroteca\/abbonamenti$/, papers.subscriptions], [/^\/emeroteca\/(?:nuova|(\d+)\/modifica)$/, papers.editMasthead], [/^\/emeroteca\/fascicolo\/(?:nuovo|(\d+)\/modifica)$/, papers.editIssue], [/^\/emeroteca\/articolo\/(?:nuovo|(\d+)\/modifica)$/, papers.editArticle],
  [/^\/avvisi$/, notices], [/^\/novita$/, releases], [/^\/prestiti$/, loans], [/^\/prestiti\/(\d+)$/, loan], [/^\/prestiti\/attese$/, waits], [/^\/prestiti\/calendario$/, month], [/^\/prestiti\/presi$/, taken], [/^\/archivio\/(collane|tag)$/, rest.archive], [/^\/scaffali$/, shelves], [/^\/scaffali\/(\d+)$/, oneShelf], [/^\/trasloco$/, moving], [/^\/trasloco\/arrivo$/, arrival], [/^\/trasloco\/scatola\/(\d+)$/, box], [/^\/trasloco\/(\d+)$/, moved], [/^\/scaffali\/(\d+)\/riscontro$/, check], [/^\/statistiche\/letture$/, rest.stats], [/^\/statistiche(?:\/(arrivi|spesa|prestiti|schede|collane|resoconto))?$/, figures], [/^\/scambio$/, rest.files], [/^\/pagina$/, site], [/^\/amici$/, friends], [/^\/estensioni$/, extensions], [/^\/aggiungi\/scaffale$/, spines], [/^\/collegati$/, linked], [/^\/collegati\/jellyfin$/, jellyfin], [/^\/impostazioni$/, settings], [/^\/cestino$/, rest.trash], [/^\/usciti$/, left], [/^\/usciti\/(\d+)$/, leftOne], [/^\/tipi$/, kindsPage],
];
let here = null, shown = 0;
/** Whether the page at `path` stands under the entry `p` of the menu: the entry lit while one is there, and what the palette says beside the page. */
const under = (p, path) => p === '/' ? path === '/' : path === p || path.startsWith(p + '/') || (p === '/libri' && path.startsWith('/libro/')) || (p === '/aggiungi' && path === '/nuovo') || (p === '/impostazioni' && ['/cestino', '/tipi'].includes(path)) || (p === '/libri' && path.startsWith('/usciti')) || (p === '/prestiti' && /^\/(persone|banco)/.test(path)) || (p === '/scaffali' && path.startsWith('/trasloco')) || (p === '/raccolte' && path.startsWith('/raccolta/')) || (p === '/collane' && (path === '/archivio/collane' || path.startsWith('/serie/'))) || (p === '/archivio/autori' && (path === '/archivio')) || (p === '/archivio/generi' && path.startsWith('/genere/'));

// The way back. The window of the computer has no arrows of its own: the pages gone through are kept here, each at its place in the history.
const trail = [];
let place = 0;
/** What makes a page another page: searching and sorting inside one is not going elsewhere. */
const page = target => { const [path, qs] = target.split('?'), q = new URLSearchParams(qs); return [path, ...['autore', 'editore', 'genere', 'collana', 'raccolta'].map(k => q.get(k) || '')].join('|'); };
const form = target => /\/(modifica|nuova|nuovo)(\?|$)/.test(target);
function step(target) {
  const n = history.state?.n;
  if (n == null) { place = here == null ? 0 : place + 1; trail.length = place; history.replaceState({ n: place }, ''); } else place = n;
  trail[place] = target;
}
/** Takes the place of the page one is on, which one does not come back to. */
export const instead = target => { history.replaceState(history.state, '', '#' + target); return render(); };
/** The pages of the menu are where one starts from. */
const atTop = target => page(target).endsWith('|||||') && (MENU().some(m => m?.[0] === target.split('?')[0]) || /^\/catalogo(\/(autori|editori|generi|raccolte|collane|archivi|emeroteca|desideri))?$/.test(target.split('?')[0]));
/** Where a page belongs, for who has opened it directly. */
function above(target) {
  const own = $('#main [data-sopra]')?.dataset.sopra;
  if (own && target === here) return own;
  const [path, qs] = target.split('?'), look = path.startsWith('/catalogo') || path.startsWith('/scheda'), whose = ['autore', 'editore', 'genere'].find(k => new URLSearchParams(qs).get(k));
  if (whose && ['/catalogo', '/libri'].includes(path)) return (look ? '/catalogo/' : '/archivio/') + { autore: 'autori', editore: 'editori', genere: 'generi' }[whose];
  const p = path.replace(/^\/catalogo(?=\/)/, ''), up = p.match(/^(\/libro\/\d+)\/./)?.[1] ?? p.match(/^(\/archivi(?:\/(?:soggetti|attivita|luoghi))?)\/./)?.[1] ?? p.match(/^(\/emeroteca)\/./)?.[1] ?? { scheda: '/catalogo', libro: '/libri', serie: '/collane', raccolta: '/raccolte', genere: look ? '/generi' : '/archivio/generi', scaffali: '/scaffali', trasloco: '/scaffali', nuovo: '/aggiungi', aggiungi: '/aggiungi', cestino: '/impostazioni', estensioni: '/impostazioni', prestiti: '/prestiti', statistiche: '/statistiche', pagina: '/scambio', amici: '/prestiti', collegati: path === '/collegati' ? '/impostazioni' : '/collegati' }[p.split('/')[1]];
  return up ? (look && up !== '/catalogo' ? '/catalogo' : '') + up : look ? '/catalogo' : '/';
}
export function back() {
  if ($('#indietro').hidden) return;
  let n = place;
  const now = page(trail[n]);
  while (n > 0 && trail[n] !== undefined && (page(trail[n]) === now || form(trail[n]))) n--;
  if (n < place && trail[n] !== undefined && page(trail[n]) !== now && !form(trail[n])) history.go(n - place); else go(above(here));
}
/** The library did not answer: what has happened, and a button to ask again. */
const away = () => h`<div class="vuoto"><h2>${t('La biblioteca non è raggiungibile')}</h2><p>${t('Il computer che la ospita è spento, oppure questo dispositivo non è collegato alla stessa rete.')}</p><button type="button" class="b p">${t('Riprova')}</button></div>`;
/** The address of the page that is in the window now: not the one asked for last, which may still be on its way. */
let inWindow = null;
/**
 * Draws the page of the address. A page that asks to be drawn again after a save may give `unless`: it is asked when the new page is ready,
 * and if somebody has gone back to writing in the old one meanwhile the new one is thrown away, the old one stays, and the answer is false.
 */
export async function render(unless) {
  // behind the screen of the lock nothing is drawn: the page asks again once it is opened
  if (locked()) return;
  const target = location.hash.slice(1) || '/';
  if (books.dirty() && target !== here && !await books.leave()) { history.replaceState({ n: place }, '', '#' + here); return; }
  // who may only look finds nothing else, also by writing the address
  if (!allowed(target.split('?')[0]) && !target.startsWith('/leggi/')) return void instead(inside.lends && target.startsWith('/libro/') ? target.replace(/^\/libro\/(\d+).*/, '/scheda/$1') : '/catalogo');
  step(target);
  const same = here?.split('?')[0] === target.split('?')[0], before = here;
  if (before != null && page(target) !== page(before)) sweep();
  here = target;
  const [path, qs] = target.split('?');
  const el = document.createElement('div'), me = ++shown;
  el.current = () => me === shown;
  $$('#side a.voce').forEach(a => { if (under(a.getAttribute('href').slice(1), path)) a.setAttribute('aria-current', 'page'); else a.removeAttribute('aria-current'); });
  path === '/avvisi' ? $('#campana')?.setAttribute('aria-current', 'page') : $('#campana')?.removeAttribute('aria-current');
  $('#side').classList.remove('aperto');
  const hit = ROUTES.find(([r]) => r.test(path));
  try {
    if (hit) await hit[1](el, path.match(hit[0]), new URLSearchParams(qs));
    else put(el, h`<div class="vuoto"><h2>${t('Pagina non trovata')}</h2><p></p><a class="b" href="#/">${t('Panoramica')}</a></div>`);
  } catch (e) {
    // shut while the page was on its way: the screen of the lock is being drawn (lib.js), and the page is asked again once it is opened
    if (e.status === 423) return el.dispose?.();
    if (me === shown) put(el, e.away ? away() : h`<div class="vuoto"><h2>${e.message}</h2><p></p><a class="b" href="#/">${t('Panoramica')}</a></div>`);
    // the keyboard stays on the button, for who tries again and again
    if (e.away) $('button', el)?.addEventListener('click', () => render().then(() => $('#main > div > .vuoto > button')?.focus())); else console.error(e);
  }
  if (me !== shown) return el.dispose?.();
  const front = looks(path), move = same && front ? covers($('#main')) : null;
  const item = [target, before].map(x => x?.match(/^\/scheda\/(\d+)/)?.[1]).find(Boolean);
  let kept = false;
  const swap = () => {
    if (me !== shown) return el.dispose?.();
    if (same && typeof unless === 'function' && unless()) {
      // the page in the window goes on being the one shown, until another is asked
      const old = $('#main').firstElementChild;
      if (old) old.current = () => me === shown && old.isConnected;
      kept = true; el.current = () => false;
      return el.dispose?.();
    }
    // where the page stands now, read when it is replaced: the new one may have taken seconds to be ready, and somebody may have scrolled meanwhile.
    // The page of this very address may still be the one in the window, when one came back before the page one had gone to was drawn: it stays where it is
    const top = $('#main').scrollTop, never = !same && inWindow === target;
    $('#main').firstElementChild?.dispose?.();
    // who is writing in a search field of the page goes on writing: the same field of the new page takes its text and its caret, as they are now
    const typed = same && document.activeElement?.matches?.('#main input[type=search]') ? document.activeElement : null, twin = typed && $$('input[type=search]', el)[$$('#main input[type=search]').indexOf(typed)];
    $('#main').replaceChildren(el); inWindow = target;
    if (twin && twin.name === typed.name) {
      const asked = twin.value;
      twin.value = typed.value; twin.focus({ preventScroll: true }); twin.setSelectionRange(typed.selectionStart, typed.selectionEnd);
      // more was written while the page was on its way: the field asks again
      if (typed.value.trim() !== asked.trim()) twin.dispatchEvent(new Event('input', { bubbles: true }));
    }
    follow(path, target, qs);
    $('#indietro').hidden = atTop(target);
    const newSearch = path === '/catalogo' && target !== before;
    $('#main').scrollTop = never || same && !newSearch ? top : +(el.dataset.top || 0);
    // the page is told where it stands: the scroll that brought it here was seen, if at all, by the one it takes the place of
    if (never) $('#main').dispatchEvent(new Event('scroll'));
  };
  if (before && target !== before && (front || looks(before.split('?')[0])) && !(same && path === '/catalogo')) await turn(item, swap); else swap();
  if (me !== shown) return;
  if (kept) return false;
  move?.(el);
  document.title = ($('h1', el)?.textContent ? $('h1', el).textContent + ' · ' : '') + 'Pinakes Desktop';
  // not `autofocus`, which a browser may follow late; and never away from who is already writing
  if (!same && !$('#trova')?.contains(document.activeElement) && !el.contains(document.activeElement)) { ($('[data-primo]', el) ?? $('#main')).focus({ preventScroll: true }); }
  if (!inside.looks || inside.lends) late().catch(() => {});
  if (front) get('/parts').then(r => { parts = r; if (me === shown) sections(path); }).catch(() => {});
}
export const go = p => { if (location.hash === '#' + p) render(); else location.hash = p; };

/** On a phone at home the first thing is the door: the code in the address opens it, or the password does. */
async function letIn() {
  const code = location.hash.match(/^#\/entra\/(\w+)$/)?.[1];
  try {
    const s = await get('/settings');
    if (!code || !s.rete) return s;
    // already in, and invited again: maybe to do more than before
    history.replaceState(null, '', '#/catalogo');
    await api('POST', '/net/enter', { codice: code }).catch(fail);
    return await get('/settings');
  } catch (e) {
    if (e.status !== 401) throw e;
    await setLocale(LANGS.some(l => l[0] === e.data.lingua) ? e.data.lingua : 'en');
    let wrong = '';
    // the code is good once: it does not stay in the address, nor in the history
    if (code) { history.replaceState(null, '', '#/catalogo'); try { await api('POST', '/net/enter', { codice: code }); return get('/settings'); } catch (x) { wrong = x.message; } }
    document.body.className = 'solo';
    document.title = 'Pinakes';
    await entrance($('#main'), e.data, wrong);
    document.body.className = '';
    return get('/settings');
  }
}
async function start() {
  // a library behind its lock is opened first: until then nothing else is asked of it, and nothing of it is drawn
  await door();
  document.body.classList.toggle('rapida', location.hash.split('?')[0] === '#/rapida');
  const s = await letIn();
  inside.is = !!s.rete; inside.lends = s.rete === 'presta'; inside.looks = inside.lends || s.rete === 'guarda'; inside.name = s.persona ?? '';
  if (inside.lends) last.gestione = '/prestiti';
  document.documentElement.classList.toggle('presta', inside.lends);
  document.documentElement.classList.toggle('fuori', inside.is);
  resetCatalogue();
  books.setView(s.vista);
  window.aspetto(s); frameTheme(s.tema || '');
  if (!s.lingua) {
    const guess = [...navigator.languages, navigator.language].map(l => l.split('-')[0].toLowerCase()).find(l => LANGS.some(([k]) => k === l)) || 'en';
    await setLocale(guess);
    document.body.className = 'solo avvio';
    put($('#main'), h`<section class="scelta-lingua" aria-labelledby="titolo-lingua">
      <img src="logo.png" alt="Pinakes">
      <h1 id="titolo-lingua">${t('La tua biblioteca, sul tuo computer')}</h1>
      <p>${t('Scegli la lingua. I dati restano in questo computer.')}</p>
      <div class="lingue">${LANGS.map(([k, name]) => h`<button type="button" class="b" lang="${k}" data-l="${k}"><bdi dir="${direction(k)}">${name}</bdi>${icon('giu')}</button>`)}</div>
    </section>`);
    const choices = $$('.lingue [data-l]');
    choices.forEach(button => button.onclick = async () => {
      if (button.disabled) return;
      choices.forEach(b => { b.disabled = true; });
      try {
        await api('PUT', '/settings', { lingua: button.dataset.l });
        document.body.className = '';
        await start();
      } catch (e) {
        choices.forEach(b => { b.disabled = false; });
        button.focus();
        fail(e);
      }
    });
    return;
  }
  inside.openLibrary = !(s.servizi_spenti || '').split(',').includes('openlibrary');
  inside.libraryThing = !inside.is && !!s.librarything_key && !(s.servizi_spenti || '').split(',').includes('librarything');
  await setLocale(s.lingua);
  await loadTypes();
  $('#side').hidden = $('#area').hidden = false;
  area();
  side();
  narrow(s.barra === 'icone');
  $('#stringi').onclick = fold;
  // the first thing seen is the library, unless one was working on it; an empty one starts from its first steps
  if (!location.hash && s.area !== 'gestione' && (await get('/books', { desiderata: 0, per: 1 })).total) history.replaceState(null, '', '#/catalogo');
  window.onhashchange = render;
  timer();
  await render();
  autoUpdate(go).catch(fail);
  autoFill(s).catch(fail);
  autoMetadata(s).catch(fail);
}
/** The library, the person in front of it or the language is another: what was done and looked for before goes. */
export const restart = () => { forget(); forgetRecent(); return start(); };
// the keys of the whole program are in the table of the palette, with the help that lists them: the two cannot part
const redraw = () => { if (!books.dirty()) render(); };
setup({ routes: ROUTES, menu: MENU, kinds: KINDS, parts: () => parts, go, back, fold, under, looks, allowed, redraw });
afterUndo(redraw);
// the lock was opened again: what was asked meanwhile was refused, and a notice of the system may have asked for another page
window.addEventListener('pinakes-aperto', () => { if (window.onhashchange !== render) return; timer().catch(() => {}); if ((location.hash.slice(1) || '/') !== here || !books.dirty()) render(); });
// from the menu of the icon beside the clock: the timer was started there, or it was stopped and here one says where one got to
window.addEventListener('pinakes-cronometro', () => { timer().catch(() => {}); });
window.addEventListener('pinakes-ferma', async () => { await timer().catch(() => {}); $('#crono [data-c=ferma]')?.click(); });
document.addEventListener('keydown', key);
window.addEventListener('beforeunload', e => { if (books.dirty()) e.preventDefault(); });
start().catch(e => { put($('#main'), e.away ? away() : h`<div class="vuoto"><h2>${e.message}</h2></div>`); $('#main .vuoto button')?.addEventListener('click', () => location.reload()); });
export { day };
