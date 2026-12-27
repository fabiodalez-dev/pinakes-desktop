// The other sites: their votes and pages on an item, and the account on Discogs.
import { $, $$, api, checkbox, count, day, fail, field, get, h, icon, inside, locale, money, openLink, put, remoteCover, t, toast, values } from './lib.js';

/** The numbers an item has elsewhere, and for which kind of item each one is asked. */
const SITES = { imdb: ['IMDb', 'dvd', 'tt0053779'], tmdb: ['TMDB', 'dvd', 'movie/439'], rotten: ['Rotten Tomatoes', 'dvd', 'm/la_dolce_vita'], metacritic: ['Metacritic', 'dvd', 'movie/la-dolce-vita'], letterboxd: ['Letterboxd', 'dvd', 'la-dolce-vita'], discogs_release: ['Discogs', 'disco', '249504'], discogs_master: ['Discogs, tutte le edizioni', 'disco', '12345'], mb_release: ['MusicBrainz', 'disco', ''], mb_gruppo: ['MusicBrainz, tutte le edizioni', 'disco', ''], ol_opera: ['Open Library', 'libro', 'OL27448W'], comicvine: ['Comic Vine', 'fumetto', '4000-6'], bgg: ['BoardGameGeek', 'gioco', '13'], goodreads: ['Goodreads', 'libro', '18133'], worldcat: ['WorldCat (OCLC)', 'libro', '8954772'], librarything: ['LibraryThing', 'libro', '1386'], google_books: ['Google Books', 'libro', 'zyTCAlFPjgYC'], wikidata: ['Wikidata', 'dvd videogioco gioco altro audiolibro fumetto libro', 'Q18407'] };
SITES.jellyfin = ['Jellyfin', 'dvd disco audiolibro', 'https://…/web/#/details?id=…'];
const KIND = { discogs_master: 'Discogs, tutte le edizioni', mb_gruppo: 'MusicBrainz, tutte le edizioni' };
const FROM = { imdb: 'IMDb', rotten: 'Rotten Tomatoes', metacritic: 'Metacritic' };

/** An address outside: it opens in the browser of the computer, never in this window. */
export const outside = (url, what) => h`<a href="${url}" data-fuori rel="noopener noreferrer">${what}</a>`;
document.addEventListener('click', e => { const a = e.target.closest?.('a[data-fuori]'); if (a) { e.preventDefault(); openLink(a.href); } });
document.addEventListener('auxclick', e => { if (e.target.closest?.('a[data-fuori]')) e.preventDefault(); });

const said = v => v.fonte === 'imdb' ? new Intl.NumberFormat(locale, { minimumFractionDigits: 1, maximumFractionDigits: 1 }).format(v.valore) : v.fonte === 'rotten' ? `${count(v.valore)}%` : count(v.valore);
/** What the critics and the public say of a film. */
export const votes = b => b.valutazioni.length ? h`<ul class="critica" aria-label="${t('Voti degli altri')}">${b.valutazioni.map(v => {
  const page = b.collegamenti.find(l => l.schema === v.fonte), body = h`<b>${said(v)}</b><span>${FROM[v.fonte]}</span>`;
  return h`<li ${v.voti ? h`title="${t('Voti: {n}', { n: count(v.voti) })}"` : ''}>${page ? outside(page.url, body) : body}</li>`;
})}</ul><p class="letti">${t('Letti da OMDb il {d}', { d: day(b.valutazioni[0].letto_il) })}</p>` : '';
/** The catalogue of the libraries of the whole world: where to look for what nobody here knows. */
export const worldcat = q => outside('https://search.worldcat.org/search?q=' + encodeURIComponent(/^[\d\s-]{8,}x?$/i.test(q) ? 'bn:' + q.replace(/[\s-]/g, '') : q), t('Cerca su WorldCat'));
export const siteName = s => KIND[s] ? t(KIND[s]) : SITES[s]?.[0] ?? s;
export const links = b => h`<div class="chips">${b.collegamenti.map(l => outside(l.url, KIND[l.schema] ? t(KIND[l.schema]) : l.nome))}</div>`;

/** On the page that manages an item: votes to read again, pages elsewhere, what a record is worth. */
export function elsewhere(b, s) {
  const film = b.tipo_media === 'dvd', disc = b.tipo_media === 'disco', off = (s.servizi_spenti || '').split(',');
  const set = (text, link) => h`<p>${text} <a href="#/impostazioni">${link}</a></p>`;
  return h`${film ? h`<section class="blocco" id="critica"><h2>${t('Voti degli altri')}</h2>${votes(b)}${!s.omdb_key || off.includes('omdb') ? (b.valutazioni.length ? '' : set(t('Con una chiave gratuita di OMDb la scheda mostra i voti di IMDb, Rotten Tomatoes e Metacritic.'), t('Aggiungi la chiave'))) : h`<div class="azioni"><button class="b" id="voti">${icon('rete')}${b.valutazioni.length ? t('Aggiorna i voti') : t('Leggi i voti')}</button></div>`}</section>` : ''}
    ${disc ? h`<section class="blocco" id="mercato"><h2>${t('Su Discogs')}</h2>${!s.discogs_token || off.includes('discogs') ? set(t('Con il token di Discogs vedi quanto vale e quanti lo cercano.'), t('Aggiungi il token')) : h`<div aria-live="polite"><p>${t('Voto di chi lo possiede, copie in vendita e prezzi suggeriti.')}</p></div><div class="azioni"><button class="b" id="quanto">${icon('rete')}${t('Guarda quanto vale')}</button></div>`}</section>` : ''}
    ${libraryThing(b)}
    ${b.collegamenti.length ? h`<section class="blocco" id="altrove"><h2>${t('Su altri siti')}</h2>${links(b)}</section>` : ''}`;
}
export function wireElsewhere(el, b, redraw) {
  wireLibraryThing(el, b, redraw);
  $('#voti', el)?.addEventListener('click', async e => {
    const btn = e.currentTarget; btn.disabled = true;
    try { await api('POST', `/books/${b.id}/ratings`); toast(t('Voti aggiornati.')); redraw(); } catch (x) { fail(x); btn.disabled = false; }
  });
  $('#quanto', el)?.addEventListener('click', async e => {
    const btn = e.currentTarget, box = $('#mercato div', el); btn.disabled = true;
    try {
      const m = await get(`/books/${b.id}/market`), cost = (n, c) => new Intl.NumberFormat(locale, { style: 'currency', currency: c || m.valuta }).format(n);
      const rows = [[t('Voto'), m.voto && t('{n} su 5, da {m} persone', { n: money(m.voto), m: count(m.voti) })], [t('Lo possiedono'), m.possessori != null && count(m.possessori)], [t('Lo cercano'), m.desiderata != null && count(m.desiderata)], [t('In vendita'), m.in_vendita != null && (m.minimo != null ? t('{n}, da {p}', { n: count(m.in_vendita), p: cost(m.minimo, m.valuta) }) : count(m.in_vendita))]].filter(r => r[1]);
      put(box, h`<dl>${rows.map(([k, v]) => h`<dt>${k}</dt><dd>${v}</dd>`)}</dl>
        ${m.prezzi.length ? h`<table class="tab"><caption>${t('Prezzi suggeriti, secondo lo stato del disco')}</caption><tbody>${m.prezzi.map(p => h`<tr><td>${p.stato}</td><td class="num">${cost(p.prezzo, p.valuta)}</td><td><button type="button" class="link" data-valore="${p.prezzo}" aria-label="${t('Segna {p} come valore', { p: cost(p.prezzo, p.valuta) })}">${t('Segna come valore')}</button></td></tr>`)}</tbody></table>` : ''}
        <p class="letti">${t('Dati forniti da Discogs')}. ${outside(m.url, t('Apri la pagina'))}</p>`);
      $$('[data-valore]', box).forEach(x => x.onclick = async () => { try { await api('PUT', `/books/${b.id}`, { value: +x.dataset.valore }); toast(t('Salvato.')); redraw(); } catch (y) { fail(y); } });
    } catch (x) { fail(x); }
    btn.disabled = false;
  });
}

/** The fields of the form for the numbers elsewhere. One with something in it is never hidden. */
export const numberFields = b => h`<fieldset id="numeri"><legend>${t('Su altri siti')}</legend><p>${t('Incolla l’indirizzo della pagina: viene salvato solo il numero.')}<span data-isbn hidden> ${t('I collegamenti a Goodreads, WorldCat, LibraryThing e Google Books si creano dall’ISBN: compila questi campi solo per usare un altro indirizzo.')}</span></p><div class="griglia">${Object.entries(SITES).map(([k, [, , ph]]) => field('id_' + k, siteName(k), b.identificatori?.[k], { ph, attrs: 'autocomplete="off" spellcheck="false"' }))}</div></fieldset>`;
export function showNumbers(form, kind, all = false) {
  let any = false;
  for (const [k, [, of]] of Object.entries(SITES)) { const i = form.elements['id_' + k], on = all || of.split(' ').includes(kind) || !!i.value; i.closest('.f').hidden = !on; any ||= on; }
  $('#numeri', form).hidden = !any; $('#numeri [data-isbn]', form).hidden = !['libro', 'fumetto'].includes(kind);
}
/** Takes the numbers out of the values of the form; those it does not show stay as they were. */
export function takeNumbers(v, b) {
  const n = { ...b.identificatori };
  for (const k of Object.keys(SITES)) {
    const value = v['id_' + k]?.trim();
    if (value || n[k]) n[k] = value || '';
    delete v['id_' + k];
  }
  return n;
}

// ---- settings --------------------------------------------------------------
/** What leaves the computer. */
const WHY = { tavolo: 'Riceve il codice BoardGameGeek del gioco.', enciclopedie: 'Wikidata e Wikipedia', opere: 'Ricevono titoli, nomi di persone o di collane e identificativi delle opere.', schermo: 'Film e giochi', libri: 'Ricevono ISBN, titolo, autore, editore o lingua del libro.', dischi: 'Ricevono codice a barre o numero di catalogo, oppure artista e titolo.', film: 'Ricevono il titolo, oppure il numero del film.', fumetti: 'Riceve il titolo che cerchi, oppure il numero dell’albo.' };
const GROUPS = () => [
  ['Libri', WHY.libri, [['librarything', 'LibraryThing, Talpa'], ['sbn', 'Servizio Bibliotecario Nazionale (SBN)'], ['openlibrary', 'Open Library'], ['google', 'Google Books'], ['bnf', 'BnF'], ['dnb', 'DNB'], ['libris', 'Libris'], ['loc', 'Library of Congress'], ['bibsys', 'BIBSYS'], ['k10plus', 'K10plus'], ['goodreads', 'Goodreads'], ['amazon', 'Amazon'], ['europeana', 'Europeana'], ['custom', t('Server API personale')]]],
  [WHY.enciclopedie, WHY.opere, [['wikidata', 'Wikidata, Wikipedia']]],
  ['Dischi', WHY.dischi, [['discogs', 'Discogs'], ['musicbrainz', 'MusicBrainz, Cover Art Archive'], ['deezer', 'Deezer']]],
  ['Giochi da tavolo', WHY.tavolo, [['bgg', 'BoardGameGeek']]],
  ['Fumetti', WHY.fumetti, [['comicvine', 'Comic Vine']]],
  [WHY.schermo, WHY.film, [['tmdb', 'TMDB'], ['omdb', 'OMDb']]],
];
export const switches = off => h`<h2>${t('Servizi interrogati')}</h2><p>${t('Quelli che togli non vengono mai interrogati. Discogs, Google Books, TMDB, OMDb, Comic Vine ed Europeana rispondono solo con la tua chiave.')}</p><div class="fonti">${GROUPS().map(([k, what, all]) => h`<div role="group" aria-label="${t(k)}"><h3>${t(k)}</h3><p>${t(what)}</p>${all.map(([id, name]) => h`<label class="check"><input type="checkbox" data-servizio="${id}" ${off.includes(id) ? '' : h`checked`}> ${name}</label>`)}</div>`)}</div>`;
export const turnedOff = form => $$('[data-servizio]', form).filter(i => !i.checked).map(i => i.dataset.servizio).join(',');
export const credits = () => h`<section class="blocco" id="crediti"><h2>${t('Fonti e crediti')}</h2><p><img src="tmdb.svg" alt="TMDB" width="150" height="20"></p><p>${t('Questo prodotto usa l’API di TMDB ma non è approvato né certificato da TMDB.')}</p><p>${t('I voti dei film sono letti tramite OMDb (licenza CC BY-NC 4.0). IMDb, Rotten Tomatoes e Metacritic sono marchi dei rispettivi proprietari: questo programma non è affiliato a nessuno di loro.')}</p><p>${t('Questo programma usa l’API di Discogs ma non è affiliato, sponsorizzato né approvato da Discogs.')}</p><p>${t('I dati dei fumetti vengono da Comic Vine, che non ha nulla a che fare con questo programma.')}</p><p>${outside('https://www.librarything.com/developer', 'LibraryThing · Talpa')} · ${outside('https://www.librarything.com/developer/terms', t('Condizioni d’uso'))}</p></section>`;

// ---- the account on Discogs ------------------------------------------------
export const discogsBox = s => h`<section class="sez" id="discogs"><div class="riquadro"><h2>${t('Porta qui la tua collezione di Discogs')}</h2>${s.discogs_token && !(s.servizi_spenti || '').split(',').includes('discogs') ? h`<p>${t('Importa i dischi e la lista dei desideri del tuo account. I dati già inseriti qui non vengono modificati.')}</p><div aria-live="polite"><button class="b p" id="conto">${t('Leggi il mio account')}</button></div>` : h`<p>${t('Serve il token di Discogs.')} <a href="#/impostazioni">${t('Aggiungi il token')}</a></p>`}</div></section>`;
export function wireDiscogs(el, complete) {
  const box = $('#discogs div div', el);
  if (!box) return;
  $('#conto', box).onclick = async e => {
    e.currentTarget.disabled = true;
    try {
      const a = await get('/import/discogs');
      put(box, h`<form><p>${t('Account: {n}', { n: a.utente })}</p>${checkbox('collezione', t('La collezione: {n}', { n: count(a.collezione) }), a.collezione > 0)}${checkbox('desideri', t('I desideri: {n}', { n: count(a.desideri) }), a.desideri > 0)}${checkbox('completa', t('Poi cerca copertine e tracce'), true)}<br><button class="b p">${t('Importa')}</button></form>`);
      $('form', box).onsubmit = x => {
        x.preventDefault();
        const v = values(x.target), what = ['collezione', 'desideri'].filter(k => v[k]);
        if (what.length) bring({ user: a.utente, what, page: 1, seen: {}, sum: { nuovi: 0, completati: 0, uguali: 0 }, ids: [], wrong: [], fill: v.completa });
      };
    } catch (x) { fail(x); $('#conto', box).disabled = false; }
  };
  /** Page after page; stopped or interrupted, it goes on from where it was. */
  async function bring(j) {
    let stop = false;
    put(box, h`<p role="status">${t('Importazione dei dischi…')}</p><progress aria-label="${t('Importazione dei dischi…')}"></progress><br><button class="b">${t('Ferma')}</button>`);
    $('button', box).onclick = e => { stop = true; e.currentTarget.disabled = true; };
    let broken = null;
    while (j.what.length && !stop && box.isConnected) {
      try {
        const r = await api('POST', '/import/discogs?' + new URLSearchParams({ cosa: j.what[0], pagina: j.page, utente: j.user }), { visti: j.seen });
        for (const k in j.sum) j.sum[k] += r[k];
        j.ids.push(...r.ids); j.wrong.push(...r.errori); j.seen = r.visti;
        $('p', box).textContent = t('Pagina {n} di {m}', { n: j.page, m: r.pagine });
        const bar = $('progress', box); bar.max = r.pagine; bar.value = j.page;
        if (j.page >= r.pagine) { j.what.shift(); j.page = 1; j.seen = {}; } else j.page++;
      } catch (x) { broken = x; break; }
    }
    const left = j.what.length > 0;
    put(box, h`<p class="avviso ${broken ? 'male' : ''}">${broken ? broken.message : left ? t('Importazione ferma.') : t('Importazione finita.')} ${t('Nuovi: {n}', { n: count(j.sum.nuovi) })}, ${t('completati: {n}', { n: count(j.sum.completati) })}, ${t('già a posto: {n}', { n: count(j.sum.uguali) })}. <a href="#/libri?media=disco">${t('Vedi i dischi')}</a></p>
      ${j.wrong.length ? h`<details class="avviso male"><summary>${t('Dischi non importati: {n}', { n: count(j.wrong.length) })}</summary><ul>${j.wrong.slice(0, 100).map(x => h`<li>${x.titolo}: ${t(x.errore)}</li>`)}</ul></details>` : ''}${left ? h`<button class="b p">${t('Riprendi')}</button>` : ''}`);
    if (left) $('button', box).onclick = () => bring(j);
    else if (j.fill && j.ids.length && box.isConnected) await complete(j.ids, true).catch(fail);
  }
}

// The token stays in the core. Opening a page or a book never contacts LibraryThing.
const workUrl = id => 'https://www.librarything.com/work/' + id;
const workLinks = id => h`<div class="chips">${outside(workUrl(id), t('Apri la pagina'))}${outside(workUrl(id) + '#reviews', t('Recensioni'))}${outside(workUrl(id) + '/covers', t('Copertine'))}</div>`;
export function libraryThing(b) {
  if (inside.is) return '';
  const work = b?.identificatori?.librarything;
  const isbn = b?.isbn13 || b?.isbn10;
  const upc = /^0?\d{12}$/.test(b?.ean) ? b.ean : '';
  const book = ['libro', 'audiolibro', 'fumetto'].includes(b?.tipo_media);
  if (!inside.libraryThing) return work ? h`<section class="blocco"><h2>LibraryThing</h2>${workLinks(work)}</section>` : '';
  if (b && !book && !isbn && !upc && !work) return '';
  const button = (action, q, label) => h`<button type="button" class="b" data-lt="${action}" data-q="${q}">${label}</button>`;
  return h`<section class="blocco libreria-lt">
    <h2>${b ? 'LibraryThing' : 'Talpa · LibraryThing'}</h2>
    ${work ? workLinks(work) : ''}
    ${b ? h`<div class="lt-comandi">
      ${book || isbn ? button('editions', isbn || b.titolo, t('Altre edizioni')) : ''}
      ${isbn || upc ? button('recommend', isbn || upc, t('Titoli simili')) : ''}</div>`
    : h`<form class="lt-comandi"><label>${t('Descrivi il libro, il film o il disco che cerchi.')}<input type="search" name="q" dir="auto" required maxlength="200"></label><button class="b p" data-lt="talpa">${icon('cerca')}${t('Cerca')}</button></form>
      <details class="lt-multi"><summary>${t('Titoli simili')} · ISBN / UPC</summary>
        <form class="lt-comandi"><label>${t('Inserisci fino a 25 ISBN o UPC separati da virgole.')}<input type="text" name="q" dir="ltr" required maxlength="600" placeholder="0300178727, 024543391937"></label><button class="b" data-lt="recommend">${t('Cerca')}</button></form>
      </details>`}
    ${inside.openLibrary && (!b || isbn || upc) ? h`<label class="lt-nomi"><input type="checkbox" checked> ${t('Cerca i titoli degli ISBN su Open Library')}</label>` : ''}
    <div class="lt-risultati" aria-live="polite"></div></section>`;
}

function result(row, editions) {
  const { opera, codice, locale: local } = row;
  const name = local?.titolo || [row.titolo, row.autore].filter(Boolean).join(' · ') || codice || 'LibraryThing ' + opera;
  const media = codice?.startsWith('0') && codice.length === 13 ? '&tipo=disco' : '';
  return h`<div class="lt-riga"><bdi>${local ? h`<a href="#/scheda/${local.id}">${name}</a>` : outside(opera ? workUrl(opera) : 'https://www.librarything.com/isbn/' + codice, name)}</bdi>
    ${row.titolo ? h`<small dir="ltr">${codice}</small>` : ''}
    ${local ? h`<small>${local.is_desiderata ? t('Desideri') : t('Ce l’hai già')}</small>` : codice ? h`<a href="#/aggiungi?codice=${codice}${media}">${t('Cerca')}</a>` : ''}
    ${editions && inside.openLibrary ? h`<button class="link" type="button" data-lt-cover="${codice}">${t('Copertina')} · Open Library</button>` : ''}
    ${opera ? h`<details><summary>LibraryThing</summary>${workLinks(opera)}</details>` : ''}</div>`;
}

export function wireLibraryThing(el, book, redraw) {
  const section = $('.libreria-lt', el);
  if (!section) return;
  const box = $('.lt-risultati', section), buttons = $$('[data-lt]', section);
  const search = async (action, q) => {
    if (!q || box.hasAttribute('aria-busy')) return;
    box.setAttribute('aria-busy', 'true');
    put(box, t('Ricerca in corso…'));
    buttons.forEach(b => { b.disabled = true; });
    try {
      const r = await api('POST', '/librarything/' + action, { q, titoli: !!$('.lt-nomi input', section)?.checked });
      if (r.stato !== 'ok') {
        const errors = { codici: t('Controlla i codici ISBN o UPC.'), assente: t('La chiave manca o non è valida.'), token: t('Chiave non valida o limite raggiunto.'), spento: t('Disattivato'), rifiutato: t('Chiave rifiutata'), finito: t('Finito per oggi'), attendi: t('Troppe richieste: riprova più tardi.'), muto: t('Non risponde') };
        put(box, errors[r.stato] || t('Risposta non valida'));
        return;
      }
      put(box, h`${r.opera ? workLinks(r.opera) : ''}${r.items.length ? r.items.map(row => result(row, action === 'editions')) : t('Nessun risultato')}`);
      for (const button of $$('[data-lt-cover]', box)) button.onclick = () => {
        button.disabled = true;
        const url = `https://covers.openlibrary.org/b/isbn/${button.dataset.ltCover}-L.jpg?default=false`;
        const area = button.closest('.lt-riga');
        const preview = put(document.createElement('div'), t('Ricerca in corso…'));
        preview.className = 'lt-anteprima';
        area.append(preview);
        const image = new Image();
        image.alt = 'Open Library · ' + button.dataset.ltCover;
        image.onerror = () => put(preview, t('Nessuna copertina'));
        image.onload = () => {
          preview.replaceChildren(image);
          if (book.copertina) return;
          const save = put(document.createElement('button'), t('Salva questa copertina'));
          save.type = 'button'; save.className = 'b';
          save.onclick = async () => {
            save.disabled = true;
            try {
              await api('POST', `/books/${book.id}/cover-url`, { url, mancante: true });
              if (area.isConnected) redraw();
            } catch (e) { save.disabled = false; fail(e); }
          };
          preview.append(save);
        };
        image.src = remoteCover(url);
      }
    } catch (e) { put(box, e.message); }
    finally { box.removeAttribute('aria-busy'); buttons.forEach(b => { b.disabled = false; }); }
  };
  for (const b of buttons) {
    if (b.form) b.form.onsubmit = e => { e.preventDefault(); search(b.dataset.lt, b.form.elements.q.value.trim()); };
    else b.onclick = () => search(b.dataset.lt, b.dataset.q);
  }
}
