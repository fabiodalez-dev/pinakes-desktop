import { $, $$, api, ApiError, checkbox, fail, field, frameTheme, get, h, icon, inside, LANGS, native, openFolder, openLink, put, t } from './lib.js';
import { wireUpdates } from './updates.js';
import { restart } from './app.js';
import { homeBox } from './home.js';
import { programsBox } from './programs.js';
import { readersBox } from './readers.js';
import { credits, switches } from './services.js';
import { dirty, saved, unsaved, UNDER } from './books.js';
import { autoFill } from './fill.js';
import { autoMetadata } from './metadata.js';
import { follow } from './sections.js';
import { indexBox } from './fulltext.js';
import { noticesBox } from './notices.js';
import { overviewChoices } from './habit.js';
import { lockBox } from './lock.js';
import { trayBox, trayName } from './quick.js';

// ---- one way of saving ---------------------------------------------------------
// A choice is kept as it is made, and says so beside itself. What is written waits for the button of its form, marked until then.
const notes = new WeakMap();
let seq = 0, line = Promise.resolve();
// `labels` knows nothing of a page that is not in the window yet
const label = at => at.closest('label') ?? (at.id ? $(`label[for="${at.id}"]`, at.getRootNode()) : null);
const named = at => at.getAttribute('aria-label') || [...(label(at) ?? at).childNodes].filter(n => !n.classList?.contains('accanto')).map(n => n.textContent).join(' ').replace(/\s+/g, ' ').trim();
/** The word beside a control: in its label, or after its button. `kind`: fatto, sospeso, err. */
function note(at, text, kind = '') {
  let n = notes.get(at);
  clearTimeout(n?.timer);
  if (!text) { if (n) { n.remove(); notes.delete(at); at.removeAttribute('aria-describedby'); } return; }
  if (!n) {
    n = document.createElement('small'); n.id = 'accanto' + ++seq;
    // out of the name of the control, and in its description
    n.setAttribute('aria-hidden', 'true'); at.setAttribute('aria-describedby', n.id);
    notes.set(at, n);
  }
  // a short word stands beside the name; why a field was refused takes a line of its own under it, where the row has room to grow
  const l = label(at);
  if (!l || kind === 'err' && at.closest('.f')) at.after(n); else l.append(n);
  n.className = 'accanto ' + kind; n.textContent = text;
  // "saved" is news for a moment; the rest stays until it is put right
  if (kind === 'fatto') n.timer = setTimeout(() => note(at, ''), 5000);
}
/** The same, said once to who does not see the page. */
function say(at, text, kind) {
  note(at, text, kind);
  const p = $(`.preferenze > [role=${kind === 'err' ? 'alert' : 'status'}]`);
  if (p) { p.textContent = ''; setTimeout(() => { p.textContent = named(at) + ': ' + text; }, 60); }
}
/** A choice kept as it is made. Saves leave one at a time, in the order of the choices; a refused one puts the control back and says why. */
function instant(at, send, { read = () => at.type === 'checkbox' ? at.checked : at.value, write = v => { if (at.type === 'checkbox') at.checked = v; else at.value = v; } } = {}) {
  let kept = read(), turn = 0;
  at.addEventListener('change', () => {
    const v = read(), me = ++turn;
    note(at, '');
    line = line.then(async () => {
      try {
        await send(v); kept = v;
        if (me === turn && at.isConnected) say(at, t('Salvato'), 'fatto');
      } catch (e) {
        if (!(e instanceof ApiError)) console.error(e);
        // a newer choice of the same control is on its way: that one decides
        if (me === turn) { write(kept); if (at.isConnected) say(at, t('Non salvato: {m}', { m: e.message }), 'err'); }
      }
    });
  });
}

// ---- the sections ----------------------------------------------------------------
function general(box, c) {
  const s = c.s;
  put(box, h`<form novalidate><div class="griglia">${field('lingua', t('Lingua dell’interfaccia'), s.lingua, { options: [...LANGS, ...s.lingue] })}${field('nome', t('Nome della biblioteca'), s.nome, { help: t('Compare sulle etichette.') })}${field('giorni_prestito', t('Durata abituale di un prestito, in giorni'), s.giorni_prestito || 30, { type: 'number', attrs: 'min="1" max="999"' })}</div>
    <div class="azioni"><button class="b p">${icon('spunta')}${t('Salva')}</button></div></form>`);
  // the whole window speaks another language: it is drawn again, and the keyboard goes back to the choice
  c.instant($('[name=lingua]', box), async v => {
    await api('PUT', '/settings', { lingua: v });
    await restart().catch(fail);
    const now = $('#main [name=lingua]');
    if (now) { now.focus(); c.say(now, t('Salvato'), 'fatto'); }
  });
  c.written($('form', box), v => api('PUT', '/settings', v));
}

const LOOK = () => ({
  tema: [t('Tema'), [['', t('Come il sistema')], ['chiaro', t('Chiaro')], ['scuro', t('Scuro')]]], testo: [t('Grandezza del testo'), [['piccolo', t('Piccolo')], ['', t('Normale')], ['grande', t('Grande')], ['enorme', t('Molto grande')]]],
  copertine: [t('Grandezza delle copertine'), [['piccole', t('Piccole')], ['', t('Normali')], ['grandi', t('Grandi')]]], densita: [t('Spazio negli elenchi'), [['fitta', t('Fitto')], ['', t('Normale')], ['larga', t('Largo')]]],
});
const ACCENTS = () => [['', t('Magenta di Pinakes')], ['#c62828', t('Rosso')], ['#b8560a', t('Arancio')], ['#8a6d00', t('Oro')], ['#1f7a3d', t('Verde')], ['#00747f', t('Petrolio')], ['#1f5fc4', t('Blu')], ['#7a3fc0', t('Viola')], ['#5f6368', t('Grigio')]];
/** How the pages look: each choice goes to the library alone, and is seen once it is kept. */
function look(box, c) {
  const s = c.s, known = ACCENTS(), own = s.accento && !known.some(a => a[0] === s.accento);
  // the box of the looks does not know of the colours of the extensions: what it does not say stays
  const now = Object.fromEntries(['tema', 'testo', 'copertine', 'densita', 'accento', 'sotto_copertina'].map(k => [k, s[k] || '']));
  put(box, h`<div class="griglia">${Object.entries(LOOK()).map(([k, [name, options]]) => field(k, name, s[k], { options }))}
    ${field('accento', t('Colore di accento'), own ? 'mio' : s.accento, { options: [...known, ['mio', t('Un colore mio')]], help: t('Viene schiarito o scurito in automatico per restare leggibile.') })}<div id="mio" ${own ? '' : h`hidden`}>${field('mio', t('Il tuo colore'), own ? s.accento : '#d70161', { type: 'color' })}</div></div>
    <div role="group" aria-labelledby="sotto-cop"><h3 id="sotto-cop">${t('Sotto le copertine, oltre al titolo')}</h3><div class="spunte">${UNDER().map(([k, name]) => checkbox('sotto_' + k, name, window.aspetto.sotto(k)))}</div></div>`);
  const at = n => $(`[name=${n}]`, box), mine = $('#mio', box), accent = at('accento');
  const keep = async (k, v) => {
    await api('PUT', '/settings', { [k]: v });
    now[k] = s[k] = v; window.aspetto(now);
    // the frame of the window is not the library: if it does not follow, the choice is kept all the same
    if (k === 'tema') await Promise.resolve(frameTheme(v)).catch(e => console.error(e));
  };
  for (const k of Object.keys(LOOK())) c.instant(at(k), v => keep(k, v));
  accent.addEventListener('change', () => { mine.hidden = accent.value !== 'mio'; });
  c.instant(accent, v => keep('accento', v === 'mio' ? at('mio').value : v), { write: v => { accent.value = v; mine.hidden = v !== 'mio'; } });
  c.instant(at('mio'), v => keep('accento', v));
  const under = new Set(UNDER().map(u => u[0]).filter(k => window.aspetto.sotto(k)));
  for (const [k] of UNDER()) c.instant(at('sotto_' + k), async on => {
    const set = new Set(under); if (on) set.add(k); else set.delete(k);
    // "nessuno" is a choice too: an empty one means that nobody has chosen yet
    await keep('sotto_copertina', UNDER().map(u => u[0]).filter(x => set.has(x)).join(',') || 'nessuno');
    if (on) under.add(k); else under.delete(k);
  });
}

/** One service of import: what it gives, whether it is set, its fields. */
const service = (id, name, what, fields, make) => h`<article class="servizio" data-fonte="${id}"><div><div class="capo"><h3>${name}</h3><span class="stato" role="status"></span></div><p>${what}</p></div><form class="credenziali" novalidate>${fields}
  <p class="esito" hidden></p><div class="azioni"><button class="b" data-prova="${id}">${t('Salva e prova')}</button><button type="button" class="link" data-crea="${id}">${make}</button></div></form></article>`;
// what one's own server answered for the book it was tried with
const SAID = { ok: 'Il server risponde, ma per {c} non restituisce titolo, descrizione né copertina.', sconosciuto: 'Il server risponde, ma non trova {c}, il libro usato per la prova.', strano: 'A quell’indirizzo c’è qualcosa, ma non risponde in JSON.' };
const SITE = { librarything: 'https://www.librarything.com/developer/tokens', bgg: 'https://boardgamegeek.com/applications', discogs: 'https://www.discogs.com/settings/developers', tmdb: 'https://www.themoviedb.org/settings/api', omdb: 'https://www.omdbapi.com/apikey.aspx', comicvine: 'https://comicvine.gamespot.com/api/', europeana: 'https://www.europeana.eu/account/api-keys', google: 'https://console.cloud.google.com/apis/library/books.googleapis.com', custom: 'https://github.com/fabiodalez-dev/Pinakes/tree/main/storage/plugins/api-book-scraper' };
const MASK = '••••••••';
/** The keys: each service keeps and tries its own with one button. A key that is kept is not shown again. */
function keys(box, c) {
  const s = c.s, secret = 'autocomplete="off" spellcheck="false"';
  put(box, h`<p>${t('Da qui arrivano i dati e le copertine quando aggiungi un libro, un disco o un film.')}</p><div class="servizi">
    ${service('librarything', 'LibraryThing', t('Edizioni, consigli e ricerca Talpa. Solo su richiesta, per uso non commerciale.'), h`${field('librarything_key', t('Chiave di {s}', { s: 'LibraryThing' }), s.librarything_key, { type: 'password', attrs: 'dir="ltr" ' + secret, help: t('Cancella il campo e salva per rimuovere la chiave.') })}`, t('Crea una chiave'))}
    ${service('bgg', 'BoardGameGeek', t('Meccaniche, espansioni e gioco base dal codice BoardGameGeek.'), h`${field('bgg_token', t('Token di BoardGameGeek'), s.bgg_token, { type: 'password', attrs: secret })}`, t('Apri BoardGameGeek'))}
    ${service('discogs', 'Discogs', t('Dischi: edizioni, tracce, etichetta, codice a barre. Con il token è il primo servizio interrogato.'), h`${field('discogs_token', t('Token di Discogs'), s.discogs_token, { help: t('È gratuito: si crea nelle impostazioni sviluppatore del tuo account.'), type: 'password', attrs: secret })}`, t('Crea il token sul sito di Discogs'))}
    ${service('tmdb', 'TMDB', t('Film e serie: trama, interpreti, locandina ed età consigliata nella tua lingua. Con la chiave è il primo servizio interrogato.'), h`${field('tmdb_key', t('Chiave di TMDB'), s.tmdb_key, { help: t('È gratuita per uso personale: vanno bene sia la chiave API sia il token di lettura.'), type: 'password', attrs: secret })}`, t('Crea la chiave sul sito di TMDB'))}
    ${service('omdb', 'OMDb', t('I voti di IMDb, Rotten Tomatoes e Metacritic nella scheda di ogni film.'), h`${field('omdb_key', t('Chiave di OMDb'), s.omdb_key, { help: t('È gratuita, fino a mille richieste al giorno: arriva per email.'), type: 'password', attrs: secret })}`, t('Chiedi la chiave sul sito di OMDb'))}
    ${service('comicvine', 'Comic Vine', t('Fumetti: serie, numero, autori, personaggi e copertina. Il catalogo è in inglese.'), h`${field('comicvine_key', t('Chiave di Comic Vine'), s.comicvine_key, { help: t('È gratuita per uso personale: la trovi nella pagina API del tuo account.'), type: 'password', attrs: secret })}`, t('Crea la chiave sul sito di Comic Vine'))}
    ${service('google', 'Google Books', t('Libri: dati, descrizioni e copertine, anche di edizioni recenti.'), h`${field('google_key', t('Chiave Google Books'), s.google_key, { help: t('È gratuita: si crea nella console di Google Cloud, attivando Books API.'), type: 'password', attrs: secret })}`, t('Crea la chiave sul sito di Google'))}
    ${service('europeana', 'Europeana', t('Libri antichi e rari, anche senza ISBN, dalle biblioteche d’Europa. Viene interrogata per ultima, se gli altri servizi non danno risultati.'), h`${field('europeana_key', t('Chiave di Europeana'), s.europeana_key, { help: t('È gratuita: si chiede dal proprio account.'), type: 'password', attrs: secret })}`, t('Chiedi la chiave sul sito di Europeana'))}
    ${service('custom', t('Server API personale'), t('Titoli, descrizioni e copertine da un server personale, come il plugin API Book Scraper di Pinakes web. È interrogato prima degli altri servizi.'), h`${field('custom_url', t('Indirizzo del server'), s.custom_url, { ph: 'https://…/{isbn}', help: t('{isbn} viene sostituito dal codice. Se manca, il codice è aggiunto alla fine come ?isbn=.') })}${field('custom_key', t('Chiave del server'), s.custom_key, { help: t('Viene inviata nell’intestazione X-API-Key. Lascia vuoto il campo se il server non la richiede.'), type: 'password', attrs: secret })}${field('custom_timeout', t('Attesa massima, in secondi'), s.custom_timeout || 10, { type: 'number', attrs: 'min="5" max="60"' })}`, t('Come deve rispondere il server'))}</div>`);
  $$('[data-crea]', box).forEach(b => b.onclick = () => openLink(SITE[b.dataset.crea]));
  for (const card of $$('.servizio', box)) {
    const id = card.dataset.fonte, mark = $('.stato', card), told = $('.esito', card), inputs = $$('input', card), key = $('input[type=password]', card);
    const show = (cls, w) => { mark.className = 'stato ' + cls; mark.textContent = w; };
    const status = () => {
      told.hidden = true;
      const wait = c.pending();
      if (inputs.some(i => wait.includes(i))) show('fuori', t('Da salvare'));
      else if (c.off.has(id)) show('', t('Disattivato'));
      else if (inputs[0].value.trim()) show('in_lettura', t('Configurato'));
      else show('', t('Da collegare'));
    };
    const reveal = put(document.createElement('button'), t('Mostra'));
    reveal.type = 'button'; reveal.className = 'link rivela'; reveal.setAttribute('aria-controls', key.id);
    key.before(reveal);
    reveal.onclick = () => {
      key.type = key.type === 'password' ? 'text' : 'password';
      reveal.textContent = key.type === 'password' ? t('Mostra') : t('Nascondi');
    };
    const masked = () => { reveal.hidden = id === 'librarything' && key.value === MASK; };
    if (id === 'librarything') key.onfocus = () => { if (key.value === MASK) key.select(); };
    c.written($('form', card), async v => {
      await api('PUT', '/settings', v);
      Object.assign(s, v);
      if (id !== 'librarything') return;
      inside.libraryThing = !!v.librarything_key && !c.off.has(id) && !inside.is;
      if (v.librarything_key) { s.librarything_key = key.value = MASK; key.type = 'password'; reveal.textContent = t('Mostra'); }
    }, {
      whole: true,
      // kept; then tried, and what the service answers is its state
      async then() {
        status(); masked();
        try {
          const r = await get('/settings/' + id), k = r.stato, got = [r.titolo && t('titolo'), r.descrizione && t('descrizione'), r.copertina && t('copertina')].filter(Boolean);
          if (r.codice && k in SAID) { told.hidden = false; told.textContent = k === 'ok' && got.length ? t('Per {c} ha dato: {n}.', { c: r.codice, n: got.join(', ') }) : t(SAID[k], { c: r.codice }); }
          show(...({ token: ['scaduto', t('Chiave non valida o limite raggiunto.')], spento: ['', t('Disattivato')], sconosciuto: ['letto', t('Collegato')], strano: ['scaduto', t('Risposta non valida')], ok: ['letto', t('Collegato')], rifiutato: ['scaduto', t('Chiave rifiutata')], finito: ['fuori', t('Finito per oggi')], muto: ['fuori', t('Non risponde')], assente: ['', t('Da collegare')] }[k] ?? ['scaduto', t('Risposta non valida')]));
        } catch { show('fuori', t('Non risponde')); }
      },
    });
    card.addEventListener('input', () => { status(); masked(); });
    c.root.addEventListener('spenti', status);
    status(); masked();
  }
}

/** What is asked, and what is done without being asked: every switch is kept as it is moved. */
function asked(box, c) {
  const s = c.s, alone = (k, name, label, on, why) => h`<div class="riquadro indici-preferenze"><h3>${name}</h3>${checkbox(k, label, on)}<p>${why}</p></div>`;
  put(box, h`${switches([...c.off])}<div class="automatici">
    ${alone('completa_automatico', t('Descrizioni e copertine'), t('Cerca i dati mancanti dei libri all’avvio'), s.completa_automatico === '1', t('Una volta al giorno, i cataloghi attivi ricevono ISBN oppure titolo, autore, editore e lingua dei libri in casa. Puoi seguire o fermare la ricerca in «Da sistemare».'))}
    ${alone('metadati_automatici', t('Dati specifici'), t('Completa i dati specifici all’avvio e dopo il salvataggio'), s.metadati_automatici === '1', t('I cataloghi attivi ricevono i codici o il titolo e l’autore. Si aggiungono solo dati mancanti con una corrispondenza sicura.'))}
    ${alone('indici_automatici', t('Indici delle collane'), t('Cerca l’indice quando apro una collana'), s.indici_automatici !== '0', t('Wikidata e Open Library ricevono il nome della collana. Il confronto con i libri avviene sul computer. Le correzioni manuali restano prioritarie.'))}</div>`);
  const all = $$('[data-servizio]', box).map(i => i.dataset.servizio);
  for (const i of $$('[data-servizio]', box)) c.instant(i, async on => {
    const id = i.dataset.servizio, off = new Set(c.off); if (on) off.delete(id); else off.add(id);
    // in the order of the page; one that the page does not show stays as it was
    const servizi_spenti = [...all.filter(x => off.has(x)), ...[...off].filter(x => !all.includes(x))].join(',');
    await api('PUT', '/settings', { servizi_spenti });
    if (on) c.off.delete(id); else c.off.add(id);
    s.servizi_spenti = servizi_spenti;
    inside.openLibrary = !c.off.has('openlibrary'); inside.libraryThing = !inside.is && !!s.librarything_key && !c.off.has('librarything');
    c.root.dispatchEvent(new Event('spenti'));
  });
  // what runs by itself starts, or stops, with its switch
  const auto = (k, run) => c.instant($(`[name=${k}]`, box), async on => { await api('PUT', '/settings', { [k]: on ? '1' : '0' }); s[k] = on ? '1' : '0'; run?.(s).catch(fail); });
  auto('completa_automatico', autoFill); auto('metadati_automatici', autoMetadata); auto('indici_automatici');
}

const TOOLS = () => [
  ['dispositivi', 'libri', t('Lettori e dispositivi'), t('I libri digitali su Kindle, Kobo e altri lettori, con il cavo o per posta.'), t('Apri lettori e dispositivi')],
  ['notizie', 'giornale', t('Notizie'), t('Articoli delle fonti RSS e Atom raccolti in un EPUB, a richiesta o nei giorni scelti.'), t('Apri le notizie')],
  ['cestino', 'cestino', t('Cestino'), t('I libri eliminati restano qui finché non lo svuoti.'), t('Apri il cestino')],
  ['tipi', 'matita', t('Tipi e campi'), t('Francobolli, riviste, attrezzi: aggiungi i tipi che ti servono, e i campi che mancano.'), t('Apri tipi e campi')],
  ['estensioni', 'piu', t('Estensioni'), t('Altri cataloghi, formati di importazione e di esportazione, temi e lingue, da un file.'), t('Apri le estensioni')],
  ['collegati', 'rete', t('Servizi collegati'), t('Un server Jellyfin per aprire i film e la musica da qui, un account Mastodon per pubblicare le proprie letture.'), t('Apri i servizi collegati')],
];
const tools = box => put(box, h`<div class="strumenti">${TOOLS().map(([to, i, name, what, open]) => h`<div><h3>${name}</h3><p>${what}</p></div><a class="b" href="#/${to}">${icon(i)}${open}</a>`)}</div>`);

function updates(box, c) {
  put(box, h`<p>Pinakes Desktop · ${c.s.versione}</p>
    <label class="check"><input id="auto-update" type="checkbox"> ${t('Cerca aggiornamenti su GitHub all’avvio, al massimo una volta al giorno')}</label>
    <div class="azioni"><button class="b" type="button" id="agg">${icon('rete')}${t('Controlla aggiornamenti')}</button></div>
    <p id="nuove" role="status"></p>`);
  wireUpdates(box, c);
}

function about(box, c) {
  const s = c.s;
  put(box, h`<div class="identita"><img src="icon.png" alt=""><div><strong>Pinakes Desktop</strong><p>${t('Versione')} ${s.versione} · ${t('Autore')} <button type="button" class="link" id="autore-app">fabiodalez-dev</button></p></div></div>
    <p>${t('Pinakes Desktop è l’edizione di Pinakes per la biblioteca di casa. Puoi ritrovare un libro sullo scaffale, seguire le tue letture e ricordare a chi hai prestato un disco.')}</p>
    <dl><dt>${t('Licenza')}</dt><dd><button type="button" class="link" id="licenza">GPL-3.0-or-later</button></dd>
      <dt>${t('Cartella dei dati')}</dt><dd>${s.cartella}${native ? h` <button type="button" class="link" id="apri">${t('Apri la cartella')}</button>` : ''}</dd></dl>
    <div class="azioni">${native ? '' : h`<button type="button" class="b" id="agg">${icon('rete')}${t('Controlla aggiornamenti')}</button>`}
    <button type="button" class="link" id="progetto">${t('Codice sorgente')}</button><button type="button" class="link" id="segnala">${t('Segnala un problema')}</button></div>
    ${native ? '' : h`<p id="nuove" role="status"></p>`}<button type="button" class="link" id="web">${t('Pinakes web, il gestionale per biblioteche')}</button>`);
  $('#apri', box)?.addEventListener('click', () => openFolder().catch(fail));
  // The browser has no local installer.
  if (!native) $('#agg', box).onclick = async e => {
    const b = e.currentTarget, told = $('#nuove', box); b.disabled = true;
    try {
      const u = await get('/update');
      put(told, u.nuova ? t('È uscita la {v}. Scarica l’installatore e aprilo: la biblioteca resta dov’è.', { v: u.ultima }) : u.ultima ? t('Hai già l’ultima versione.') : t('Le versioni non sono pubbliche: le trovi nella pagina del progetto, se vi hai accesso.'));
      if (u.nuova || !u.ultima) { const l = put(document.createElement('span'), h` <button type="button" class="link">${t('Apri la pagina')}</button>`); $('button', l).onclick = () => openLink(u.pagina); told.append(l); }
    } catch (x) { fail(x); }
    b.disabled = false;
  };
  const author = 'https://github.com/fabiodalez-dev', repo = author + '/pinakes-desktop';
  const links = { web: author + '/Pinakes', progetto: repo, 'autore-app': author, licenza: repo + '/blob/main/LICENSE', segnala: repo + '/issues/new' };
  for (const [id, url] of Object.entries(links)) $('#' + id, box).onclick = async () => { try { await openLink(url); } catch (x) { fail(x); } };
}

/** The sections, in the order of the page. A new one is one entry here: its id (also in the address, `?s=id`), an icon, a title, and the
 *  function that draws it in `box`; `open` shows it open at first on a wide window. What that function is given is told above `settings`. */
const SECTIONS = () => [
  { id: 'generali', icon: 'casa', title: t('Generali'), open: true, draw: general },
  { id: 'aspetto', icon: 'barra', title: t('Aspetto'), open: true, draw: look },
  { id: 'servizi', icon: 'rete', title: t('Servizi di importazione'), draw: keys },
  { id: 'fonti', icon: 'lista', title: t('Servizi interrogati'), draw: asked },
  { id: 'giornata', icon: 'segnalibro', title: t('Lettura quotidiana'), draw: overviewChoices },
  { id: 'casa', icon: 'gente', title: t('Persone di casa'), draw: box => readersBox(box) },
  { id: 'rete', icon: 'telefono', title: t('Sui telefoni di casa'), draw: homeBox },
  { id: 'avvisi', icon: 'campana', title: t('Avvisi'), draw: noticesBox },
  { id: 'icona', icon: 'vassoio', title: trayName(), draw: trayBox },
  { id: 'blocco', icon: 'lucchetto', title: t('Blocco'), draw: lockBox },
  { id: 'programmi', icon: 'ruota', title: t('Per i tuoi programmi'), draw: box => programsBox(box) },
  { id: 'testi', icon: 'cerca', title: t('Nel testo dei libri'), draw: indexBox },
  { id: 'strumenti', icon: 'scatola', title: t('Strumenti'), draw: tools },
  ...(native ? [{ id: 'aggiornamenti', icon: 'rete', title: t('Aggiornamento del programma'), draw: updates }] : []),
  { id: 'info', icon: 'bollo', title: t('Chi siamo'), draw: about },
  { id: 'crediti', icon: 'foglio', title: t('Fonti e crediti'), draw: box => put(box, credits()) },
];

// The page that is on screen: drawn again in place (another language, another person) it keeps what was open and what was being written.
let live = null;
/** Each section draws itself with `draw(box, c)`. In `c`: `s`, the settings, kept up to date as they are saved; `instant(control, send)`
 *  for a choice, saved as it changes; `written(form, send)` for typed fields, saved by the button of their form and asked about before
 *  leaving; `chip(text, cls)` for a state that the bar shows also while the section is closed; `note` and `say` for a word beside a control. */
export async function settings(el, _m, q) {
  const drawn = location.hash.slice(1) || '/', s = await get('/settings');
  if (!el.current()) return;
  const list = SECTIONS(), phone = matchMedia('(max-width:680px)'), again = live?.root.isConnected ? live : null;
  // an address that names a section opens it and goes there; the same page drawn again stays as it was
  const wanted = list.find(x => x.id === q.get('s'))?.id, arrive = wanted && (!again || (drawn !== again.drawn && wanted !== again.at));
  const open = new Set(again ? again.open : phone.matches ? [] : list.filter(x => x.open).map(x => x.id));
  // what was written goes on to the new drawing, unless leaving it was the answer
  const carry = again && dirty() ? again.drafts() : {};
  let at = again?.at ?? null, armed = false;
  if (arrive) { if (phone.matches) open.clear(); open.add(wanted); }
  el.className = 'preferenze';
  put(el, h`<div class="testa"><div><h1>${t('Impostazioni')}</h1><p>${t('Le scelte sono salvate subito. I campi di testo si salvano con il proprio pulsante: fino ad allora sono segnati «Da salvare».')}</p></div></div>
    <div class="preferenze-layout">
    <nav class="indice" aria-label="${t('Impostazioni')}">
      <label class="cerca">${icon('cerca')}<input type="search" aria-label="${t('Cerca nelle impostazioni')}" placeholder="${t('Cerca')}"></label>
      <div>${list.map(x => h`<button type="button" data-sezione="${x.id}">${icon(x.icon)}<span>${x.title}</span></button>`)}</div>
      <select aria-label="${t('Sezioni')}">${list.map(x => h`<option value="${x.id}">${x.title}</option>`)}</select>
      <p role="status" hidden>${t('Nessuna voce.')}</p>
    </nav>
    <div class="preferenze-contenuto">${list.map(x => h`<section class="sezione" id="${x.id}"><h2><button type="button" aria-expanded="${String(open.has(x.id))}" aria-controls="${x.id}-corpo"><span>${x.title}</span><span class="stato" hidden></span>${icon('sotto')}</button></h2><div id="${x.id}-corpo" ${open.has(x.id) ? '' : h`hidden`}></div></section>`)}</div></div>
    <p class="sr" role="status"></p><p class="sr" role="alert"></p>`);
  const index = $('.indice', el), content = $('.preferenze-contenuto', el), search = $('input', index), links = $$('[data-sezione]', index), select = $('select', index);
  const sec = id => $('#' + id, content), bar = id => $(':scope > h2 > button', sec(id));

  // ---- what is written and not saved yet
  const fields = new Map(), chips = new Map();
  const pending = () => [...fields.keys()].filter(i => i.value.trim() !== fields.get(i));
  /** The address follows the section one is in; with something to save it stays still, so that drawing the page again is not leaving it. */
  const place = () => {
    if (live?.root !== el || pending().length) return;
    const now = '/impostazioni' + (at && open.has(at) ? '?s=' + at : '');
    if (location.hash !== '#' + now) history.replaceState(history.state, '', '#' + now);
  };
  const mark = () => {
    const wait = pending();
    for (const i of fields.keys()) note(i, wait.includes(i) ? t('Da salvare') : '', 'sospeso');
    // the bar of the section says it, and so do the index and the chooser, also to who does not see them
    list.forEach((x, n) => {
      const mine = wait.some(i => sec(x.id).contains(i)), [text, cls] = mine ? [t('Da salvare'), 'fuori'] : chips.get(x.id) ?? [], chip = $('.stato', bar(x.id));
      chip.hidden = !text; chip.className = 'stato ' + (cls || ''); chip.textContent = text || '';
      $('.stato', links[n])?.remove();
      if (mine) { const dot = put(document.createElement('span'), h`<span class="sr">${t('Da salvare')}</span>`); dot.className = 'stato fuori'; links[n].append(dot); }
      select.options[n].textContent = x.title + (mine ? ' · ' + t('Da salvare') : '');
    });
    // only the page on screen asks before it is left
    if (live?.root !== el) return;
    if (wait.length) { armed = true; unsaved(el); if (location.hash !== '#' + drawn) history.replaceState(history.state, '', '#' + drawn); }
    else if (armed) { armed = false; saved(); place(); }
  };
  /** Typed fields wait for the button of their form. `send` gets the ones that changed (all of them with `whole`); what it throws stays
   *  beside the field it names, or beside the button. `then` runs once they are kept. */
  const written = (form, send, { whole, then } = {}) => {
    const inputs = $$('input:not([type=checkbox],[type=color],[type=search]),textarea', form), button = $('button:not([type=button])', form);
    for (const i of inputs) { fields.set(i, i.value.trim()); if (i.name in carry) { i.value = carry[i.name]; delete carry[i.name]; } }
    form.addEventListener('input', mark);
    form.onsubmit = async e => {
      e.preventDefault();
      if (button.getAttribute('aria-busy')) return;
      const v = Object.fromEntries(inputs.filter(i => whole || i.value.trim() !== fields.get(i)).map(i => [i.name, i.value.trim()]));
      button.setAttribute('aria-busy', 'true'); note(button, '');
      for (const i of inputs) { i.readOnly = true; i.removeAttribute('aria-invalid'); $('.err', i.closest('.f'))?.remove(); }
      let kept = false, wrong;
      try {
        if (Object.keys(v).length) await send(v);
        // what the field shows now is what is kept: a key may have been covered
        for (const i of inputs) if (i.name in v) fields.set(i, i.value.trim());
        kept = true;
        say(button, t('Salvato'), 'fatto');
      } catch (x) {
        if (!(x instanceof ApiError)) console.error(x);
        wrong = inputs.find(i => i.name === x.data?.field);
        if (wrong) {
          const why = put(document.createElement('small'), h`${x.message}`);
          why.className = 'err'; wrong.setAttribute('aria-invalid', 'true'); wrong.closest('.f').append(why);
          $(':scope > [role=alert]', el).textContent = named(wrong) + ': ' + x.message;
        } else say(button, t('Non salvato: {m}', { m: x.message }), 'err');
      }
      for (const i of inputs) i.readOnly = false;
      wrong?.focus();
      mark();
      if (kept) await Promise.resolve(then?.(v)).catch(fail);
      button.removeAttribute('aria-busy');
    };
  };

  // ---- the sections, the index, the address
  const set = (id, on) => { bar(id).setAttribute('aria-expanded', String(on)); $(':scope > div', sec(id)).hidden = !on; if (on) open.add(id); else open.delete(id); };
  const words = x => x.toLocaleLowerCase().normalize('NFD').replace(/\p{M}/gu, '');
  // the index marks the section the page is at, and its arrows move among the names: as on every long page
  const { active, reach, stop } = follow(index, { ids: list.map(x => x.id), sec, beside: content, still: () => !!search.value });
  /** Opens a section and goes to it. On a phone one is open at a time. */
  const visit = (id, { target, focus = bar(id), move = true } = {}) => {
    if (phone.matches) for (const o of [...open]) if (o !== id) set(o, false);
    set(id, true); at = id;
    focus.focus({ preventScroll: true });
    if (move) reach(id, target);
    place(); active();
  };
  for (const x of list) bar(x.id).onclick = () => {
    // closing the others moves the page under the finger: the one opened is brought back up
    if (!open.has(x.id)) return visit(x.id, { move: phone.matches });
    set(x.id, false); if (at === x.id) at = null;
    place(); active();
  };
  for (const b of links) b.onclick = () => {
    const id = b.dataset.sezione, term = words(search.value.trim());
    visit(id, { target: term ? $$('.servizio', sec(id)).find(card => words(card.textContent).includes(term)) : null });
  };
  // the arrows of the chooser choose: the keyboard stays on it
  select.onchange = () => visit(select.value, { focus: select });
  search.oninput = () => {
    const term = words(search.value.trim());
    for (const b of links) b.hidden = !words(b.textContent + ' ' + sec(b.dataset.sezione).textContent).includes(term);
    links.forEach((b, i) => { select.options[i].hidden = b.hidden; });
    const match = links.find(b => !b.hidden);
    $('p', index).hidden = !!match;
    select.disabled = !match;
    select.value = match?.dataset.sezione ?? '';
    if (!term) active();
  };
  // the key is spent here: it must not also press the bar that the keyboard has just moved to
  search.onkeydown = e => { if (e.key === 'Enter') { e.preventDefault(); links.find(b => !b.hidden)?.click(); } };
  el.dispose = () => { stop(); if (live?.root === el) live = null; };

  live = { root: el, drawn, open, get at() { return at; }, drafts: () => Object.fromEntries(pending().map(i => [i.name, i.value])) };
  const c = { s, root: el, off: new Set((s.servizi_spenti || '').split(',').filter(Boolean)), pending, written, instant, note, say };
  for (const x of list) {
    const box = $(':scope > div', sec(x.id)), chip = (text, cls) => { chips.set(x.id, [text, cls]); mark(); };
    // a box that still draws a heading and a state of its own: the bar shows them in its place
    new MutationObserver(() => { const head = $(':scope > .testa', box); if (head) chip($('.stato', head)?.textContent, $('.stato', head)?.className.replace('stato', '')); }).observe(box, { childList: true });
    try { Promise.resolve(x.draw(box, { ...c, chip })).catch(fail); } catch (e) { fail(e); }
  }
  mark();
  // the page is put in the window after this: only then it has a place to go to
  let tries = 0;
  const once = () => {
    if (!el.isConnected) { if (el.current() && tries++ < 240) requestAnimationFrame(once); return; }
    if (arrive) visit(wanted); else active();
  };
  requestAnimationFrame(once);
}
