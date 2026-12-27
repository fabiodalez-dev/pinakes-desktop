import { $, $$, api, checkbox, fail, field, frameTheme, get, h, icon, inside, LANGS, native, openFolder, openLink, put, showError, t, toast } from './lib.js';
import { wireUpdates } from './updates.js';
import { restart } from './app.js';
import { homeBox } from './home.js';
import { programsBox } from './programs.js';
import { readersBox } from './readers.js';
import { credits, switches, turnedOff } from './services.js';
import { UNDER } from './books.js';

/** One service of import: what it gives, whether it is set, its fields. */
const service = (id, name, what, on, fields, make) => h`<article class="servizio" data-fonte="${id}"><div><div class="capo"><h3>${name}</h3><span class="stato ${on ? 'in_lettura' : ''}" role="status">${on ? t('Configurato') : t('Da collegare')}</span></div><p>${what}</p></div><div class="credenziali">${fields}
  <p class="esito" hidden></p><div class="azioni"><button type="button" class="b" data-prova="${id}">${t('Salva e prova')}</button><button type="button" class="link" data-crea="${id}">${make}</button></div></div></article>`;
// what one's own server answered for the book it was tried with
const SAID = { ok: 'Il server risponde, ma per {c} non restituisce titolo, descrizione né copertina.', sconosciuto: 'Il server risponde, ma non trova {c}, il libro usato per la prova.', strano: 'A quell’indirizzo c’è qualcosa, ma non risponde in JSON.' };
const LOOK = () => ({
  tema: [t('Tema'), [['', t('Come il sistema')], ['chiaro', t('Chiaro')], ['scuro', t('Scuro')]]], testo: [t('Grandezza del testo'), [['piccolo', t('Piccolo')], ['', t('Normale')], ['grande', t('Grande')], ['enorme', t('Molto grande')]]],
  copertine: [t('Grandezza delle copertine'), [['piccole', t('Piccole')], ['', t('Normali')], ['grandi', t('Grandi')]]], densita: [t('Spazio negli elenchi'), [['fitta', t('Fitto')], ['', t('Normale')], ['larga', t('Largo')]]],
});
const ACCENTS = () => [['', t('Magenta di Pinakes')], ['#c62828', t('Rosso')], ['#b8560a', t('Arancio')], ['#8a6d00', t('Oro')], ['#1f7a3d', t('Verde')], ['#00747f', t('Petrolio')], ['#1f5fc4', t('Blu')], ['#7a3fc0', t('Viola')], ['#5f6368', t('Grigio')]];
/** How the pages look: each choice is seen, and kept, at once. */
function lookBox(el, s, dirty) {
  const known = ACCENTS(), own = s.accento && !known.some(a => a[0] === s.accento);
  put(el, h`<h2>${t('Aspetto')}</h2><p>${t('Ogni scelta vale subito, senza salvare.')}</p><br><div class="griglia">${Object.entries(LOOK()).map(([k, [name, options]]) => field(k, name, s[k], { options }))}
    ${field('accento', t('Colore di accento'), own ? 'mio' : s.accento, { options: [...known, ['mio', t('Un colore mio')]], help: t('Viene schiarito o scurito in automatico per restare leggibile.') })}<div id="mio" ${own ? '' : h`hidden`}>${field('mio', t('Il tuo colore'), own ? s.accento : '#d70161', { type: 'color' })}</div></div>
    <div role="group" aria-labelledby="sotto-cop"><h3 id="sotto-cop">${t('Sotto le copertine, oltre al titolo')}</h3><div class="spunte">${UNDER().map(([k, name]) => checkbox('sotto_' + k, name, window.aspetto.sotto(k)))}</div></div>`);
  let saving = Promise.resolve(), retry;
  const apply = async v => {
    await api('PUT', '/settings', v);
    window.aspetto(v);
    await frameTheme(v.tema);
    retry = null;
  };
  el.onchange = () => {
    const at = n => $(`[name=${n}]`, el), v = Object.fromEntries(['tema', 'testo', 'copertine', 'densita', 'accento'].map(k => [k, at(k).value]));
    $('#mio', el).hidden = v.accento !== 'mio';
    if (v.accento === 'mio') v.accento = at('mio').value;
    // "nessuno" is a choice too: an empty one means that nobody has chosen yet
    v.sotto_copertina = UNDER().map(u => u[0]).filter(k => at('sotto_' + k).checked).join(',') || 'nessuno';
    saving = saving.then(() => apply(v)).catch(e => {
      retry = v;
      fail(e);
    }).then(dirty);
  };
  return {
    pending: () => !!retry,
    async flush() {
      await saving;
      if (retry) await apply(retry);
    },
  };
}
export async function settings(el) {
  const s = await get('/settings');
  if (!el.current()) return;
  const sections = [
    ['generali', 'casa', t('Generali')], ['aspetto', 'barra', t('Aspetto')],
    ['servizi', 'rete', t('Servizi di importazione')], ['fonti', 'lista', t('Servizi interrogati')],
    ['casa', 'gente', t('Persone di casa')], ['rete', 'telefono', t('Sui telefoni di casa')],
    ['programmi', 'ruota', t('Per i tuoi programmi')], ['strumenti', 'scatola', t('Strumenti')],
    ...(native ? [['aggiornamenti', 'rete', t('Aggiornamento del programma')]] : []),
    ['info', 'bollo', t('Chi siamo')], ['crediti', 'foglio', t('Fonti e crediti')],
  ];
  el.className = 'preferenze';
  put(el, h`<div class="testa"><h1>${t('Impostazioni')}</h1></div>
    <div class="preferenze-layout">
    <nav class="indice" aria-label="${t('Impostazioni')}">
      <label class="cerca">${icon('cerca')}<input type="search" aria-label="${t('Cerca nelle impostazioni')}" placeholder="${t('Cerca')}"></label>
      <div>${sections.map(([id, i, name]) => h`<button type="button" data-sezione="${id}">${icon(i)}${name}</button>`)}</div>
      <select aria-label="${t('Sezioni')}">${sections.map(([id, , name]) => h`<option value="${id}">${name}</option>`)}</select>
      <p role="status" hidden>${t('Nessuna voce.')}</p>
    </nav>
    <div class="preferenze-contenuto"><form novalidate>
    <div class="salva-preferenze"><span role="status"></span><button class="b p">${icon('spunta')}${t('Salva')}</button></div>
    <fieldset id="generali"><legend>${t('Generali')}</legend><div class="griglia">${field('lingua', t('Lingua dell’interfaccia'), s.lingua, { options: [...LANGS, ...s.lingue] })}${field('nome', t('Nome della biblioteca'), s.nome, { help: t('Compare sulle etichette.') })}${field('giorni_prestito', t('Durata abituale di un prestito, in giorni'), s.giorni_prestito || 30, { type: 'number', attrs: 'min="1" max="999"' })}</div></fieldset>
    <section id="aspetto" class="blocco"></section>
    <fieldset id="servizi"><legend>${t('Servizi di importazione')}</legend><p>${t('Da qui arrivano i dati e le copertine quando aggiungi un libro, un disco o un film.')}</p>
      <h2>${t('Con una tua chiave')}</h2><div class="servizi">
        ${service('librarything', 'LibraryThing', t('Edizioni, consigli e ricerca Talpa. Solo su richiesta, per uso non commerciale.'), s.librarything_key, h`${field('librarything_key', t('Chiave di {s}', { s: 'LibraryThing' }), s.librarything_key, { type: 'password', attrs: 'dir="ltr" autocomplete="off" spellcheck="false"', help: t('Cancella il campo e salva per rimuovere la chiave.') })}`, t('Crea una chiave'))}
        ${service('bgg', 'BoardGameGeek', t('Meccaniche, espansioni e gioco base dal codice BoardGameGeek.'), s.bgg_token, h`${field('bgg_token', t('Token di BoardGameGeek'), s.bgg_token, { type: 'password', attrs: 'autocomplete="off" spellcheck="false"' })}`, t('Apri BoardGameGeek'))}
        ${service('discogs', 'Discogs', t('Dischi: edizioni, tracce, etichetta, codice a barre. Con il token è il primo servizio interrogato.'), s.discogs_token, h`${field('discogs_token', t('Token di Discogs'), s.discogs_token, { help: t('È gratuito: si crea nelle impostazioni sviluppatore del tuo account.'), type: 'password', attrs: 'autocomplete="off" spellcheck="false"' })}`, t('Crea il token sul sito di Discogs'))}
        ${service('tmdb', 'TMDB', t('Film e serie: trama, interpreti, locandina ed età consigliata nella tua lingua. Con la chiave è il primo servizio interrogato.'), s.tmdb_key, h`${field('tmdb_key', t('Chiave di TMDB'), s.tmdb_key, { help: t('È gratuita per uso personale: vanno bene sia la chiave API sia il token di lettura.'), type: 'password', attrs: 'autocomplete="off" spellcheck="false"' })}`, t('Crea la chiave sul sito di TMDB'))}
        ${service('omdb', 'OMDb', t('I voti di IMDb, Rotten Tomatoes e Metacritic nella scheda di ogni film.'), s.omdb_key, h`${field('omdb_key', t('Chiave di OMDb'), s.omdb_key, { help: t('È gratuita, fino a mille richieste al giorno: arriva per email.'), type: 'password', attrs: 'autocomplete="off" spellcheck="false"' })}`, t('Chiedi la chiave sul sito di OMDb'))}
        ${service('comicvine', 'Comic Vine', t('Fumetti: serie, numero, autori, personaggi e copertina. Il catalogo è in inglese.'), s.comicvine_key, h`${field('comicvine_key', t('Chiave di Comic Vine'), s.comicvine_key, { help: t('È gratuita per uso personale: la trovi nella pagina API del tuo account.'), type: 'password', attrs: 'autocomplete="off" spellcheck="false"' })}`, t('Crea la chiave sul sito di Comic Vine'))}
        ${service('google', 'Google Books', t('Libri: dati, descrizioni e copertine, anche di edizioni recenti.'), s.google_key, h`${field('google_key', t('Chiave Google Books'), s.google_key, { help: t('È gratuita: si crea nella console di Google Cloud, attivando Books API.'), type: 'password', attrs: 'autocomplete="off" spellcheck="false"' })}`, t('Crea la chiave sul sito di Google'))}
        ${service('europeana', 'Europeana', t('Libri antichi e rari, anche senza ISBN, dalle biblioteche d’Europa. Viene interrogata per ultima, se gli altri servizi non danno risultati.'), s.europeana_key, h`${field('europeana_key', t('Chiave di Europeana'), s.europeana_key, { help: t('È gratuita: si chiede dal proprio account.'), type: 'password', attrs: 'autocomplete="off" spellcheck="false"' })}`, t('Chiedi la chiave sul sito di Europeana'))}
        ${service('custom', t('Server API personale'), t('Titoli, descrizioni e copertine da un server personale, come il plugin API Book Scraper di Pinakes web. È interrogato prima degli altri servizi.'), s.custom_url, h`${field('custom_url', t('Indirizzo del server'), s.custom_url, { ph: 'https://…/{isbn}', help: t('{isbn} viene sostituito dal codice. Se manca, il codice è aggiunto alla fine come ?isbn=.') })}${field('custom_key', t('Chiave del server'), s.custom_key, { help: t('Viene inviata nell’intestazione X-API-Key. Lascia vuoto il campo se il server non la richiede.'), type: 'password', attrs: 'autocomplete="off" spellcheck="false"' })}${field('custom_timeout', t('Attesa massima, in secondi'), s.custom_timeout || 10, { type: 'number', attrs: 'min="5" max="60"' })}`, t('Come deve rispondere il server'))}</div>
      <section id="fonti">${switches((s.servizi_spenti || '').split(','))}
        <div class="riquadro indici-preferenze"><h3>${t('Descrizioni e copertine')}</h3>
          ${checkbox('completa_automatico', t('Cerca i dati mancanti dei libri all’avvio'), s.completa_automatico === '1')}
          <p>${t('Una volta al giorno, i cataloghi attivi ricevono ISBN oppure titolo, autore, editore e lingua dei libri in casa. Puoi seguire o fermare la ricerca in «Da sistemare».')}</p>
        </div>
        <div class="riquadro indici-preferenze"><h3>${t('Dati specifici')}</h3>
          ${checkbox('metadati_automatici', t('Completa i dati specifici all’avvio e dopo il salvataggio'), s.metadati_automatici === '1')}
          <p>${t('I cataloghi attivi ricevono i codici o il titolo e l’autore. Si aggiungono solo dati mancanti con una corrispondenza sicura.')}</p>
        </div>
        <div class="riquadro indici-preferenze"><h3>${t('Indici delle collane')}</h3>
          ${checkbox('indici_automatici', t('Cerca l’indice quando apro una collana'), s.indici_automatici !== '0')}
          <p>${t('Wikidata e Open Library ricevono il nome della collana. Il confronto con i libri avviene sul computer. Le correzioni manuali restano prioritarie.')}</p>
        </div></section></fieldset>
    </form>
    <section class="blocco" id="casa"></section>
    <section class="blocco" id="rete"></section>
    <section class="blocco" id="programmi"></section>
    <div id="strumenti"><section class="blocco"><h2>${t('Lettori e dispositivi')}</h2><p>${t('I libri digitali su Kindle, Kobo e altri lettori, con il cavo o per posta.')}</p><br><a class="b" href="#/dispositivi">${icon('libri')}${t('Apri lettori e dispositivi')}</a></section>
    <section class="blocco"><h2>${t('Notizie')}</h2><p>${t('Articoli delle fonti RSS e Atom raccolti in un EPUB, a richiesta o nei giorni scelti.')}</p><br><a class="b" href="#/notizie">${icon('giornale')}${t('Apri le notizie')}</a></section>
    <section class="blocco"><h2>${t('Cestino')}</h2><p>${t('I libri eliminati restano qui finché non lo svuoti.')}</p><br><a class="b" href="#/cestino">${icon('cestino')}${t('Apri il cestino')}</a></section>
    <section class="blocco"><h2>${t('Tipi e campi')}</h2><p>${t('Francobolli, riviste, attrezzi: aggiungi i tipi che ti servono, e i campi che mancano.')}</p><br><a class="b" href="#/tipi">${icon('matita')}${t('Apri tipi e campi')}</a></section>
    <section class="blocco"><h2>${t('Estensioni')}</h2><p>${t('Altri cataloghi, formati di importazione e di esportazione, temi e lingue, da un file.')}</p><br><a class="b" href="#/estensioni">${icon('piu')}${t('Apri le estensioni')}</a></section>
    <section class="blocco"><h2>${t('Servizi collegati')}</h2><p>${t('Un server Jellyfin per aprire i film e la musica da qui, un account Mastodon per pubblicare le proprie letture.')}</p><br><a class="b" href="#/collegati">${icon('rete')}${t('Apri i servizi collegati')}</a></section>
    </div>
    ${native ? h`<section class="blocco" id="aggiornamenti">
      <h2>${t('Aggiornamento del programma')}</h2>
      <p>Pinakes Desktop · ${s.versione}</p>
      <label class="check"><input id="auto-update" type="checkbox"> ${t('Cerca aggiornamenti su GitHub all’avvio, al massimo una volta al giorno')}</label>
      <div class="azioni"><button class="b" type="button" id="agg">${icon('rete')}${t('Controlla aggiornamenti')}</button></div>
      <p id="nuove" role="status"></p></section>` : ''}
    <section class="blocco" id="info">
      <h2>${t('Chi siamo')}</h2>
      <div class="identita"><img src="icon.png" alt=""><div><strong>Pinakes Desktop</strong><p>${t('Versione')} ${s.versione} · ${t('Autore')} <button type="button" class="link" id="autore-app">fabiodalez-dev</button></p></div></div>
      <p>${t('Pinakes Desktop è l’edizione di Pinakes per la biblioteca di casa. Puoi ritrovare un libro sullo scaffale, seguire le tue letture e ricordare a chi hai prestato un disco.')}</p>
      <dl><dt>${t('Licenza')}</dt><dd><button type="button" class="link" id="licenza">GPL-3.0-or-later</button></dd>
        <dt>${t('Cartella dei dati')}</dt><dd>${s.cartella}${native ? h` <button type="button" class="link" id="apri">${t('Apri la cartella')}</button>` : ''}</dd></dl>
      <div class="azioni">${native ? '' : h`<button class="b" id="agg">${icon('rete')}${t('Controlla aggiornamenti')}</button>`}
      <button class="link" id="progetto">${t('Codice sorgente')}</button><button class="link" id="segnala">${t('Segnala un problema')}</button></div>
      ${native ? '' : h`<p id="nuove" role="status"></p>`}<button class="link" id="web">${t('Pinakes web, il gestionale per biblioteche')}</button>
    </section>
    ${credits()}</div></div>`);
  wireIndex(el);
  homeBox($('#rete', el)).catch(fail); readersBox($('#casa', el)).catch(fail); programsBox($('#programmi', el)).catch(fail);
  $('#apri', el)?.addEventListener('click', () => openFolder().catch(fail));
  // The browser has no local installer.
  if (!native) $('#agg', el).onclick = async e => {
    const b = e.currentTarget, say = $('#nuove', el); b.disabled = true;
    try {
      const u = await get('/update');
      put(say, u.nuova ? t('È uscita la {v}. Scarica l’installatore e aprilo: la biblioteca resta dov’è.', { v: u.ultima }) : u.ultima ? t('Hai già l’ultima versione.') : t('Le versioni non sono pubbliche: le trovi nella pagina del progetto, se vi hai accesso.'));
      if (u.nuova || !u.ultima) { const l = put(document.createElement('span'), h` <button type="button" class="link">${t('Apri la pagina')}</button>`); $('button', l).onclick = () => openLink(u.pagina); say.append(l); }
    } catch (x) { fail(x); }
    b.disabled = false;
  };
  const author = 'https://github.com/fabiodalez-dev', repo = author + '/pinakes-desktop';
  const links = { web: author + '/Pinakes', progetto: repo, 'autore-app': author, licenza: repo + '/blob/main/LICENSE', segnala: repo + '/issues/new' };
  for (const [id, url] of Object.entries(links)) $('#' + id, el).onclick = async () => { try { await openLink(url); } catch (x) { fail(x); } };
  const SITE = { librarything: 'https://www.librarything.com/developer/tokens', bgg: 'https://boardgamegeek.com/applications', discogs: 'https://www.discogs.com/settings/developers', tmdb: 'https://www.themoviedb.org/settings/api', omdb: 'https://www.omdbapi.com/apikey.aspx', comicvine: 'https://comicvine.gamespot.com/api/', europeana: 'https://www.europeana.eu/account/api-keys', google: 'https://console.cloud.google.com/apis/library/books.googleapis.com', custom: 'https://github.com/fabiodalez-dev/Pinakes/tree/main/storage/plugins/api-book-scraper' };
  $$('[data-crea]', el).forEach(b => b.onclick = () => openLink(SITE[b.dataset.crea]));
  const form = $('form', el), save = $('.salva-preferenze button', form), pending = $('.salva-preferenze span', form);
  // Only changed fields go out. Appearance has its own live save.
  const entries = () => ({ ...Object.fromEntries($$('#generali [name], .servizio [name]', form).map(i => [i.name, i.value.trim()])), metadati_automatici: form.elements.metadati_automatici.checked ? '1' : '0', indici_automatici: form.elements.indici_automatici.checked ? '1' : '0', completa_automatico: form.elements.completa_automatico.checked ? '1' : '0' });
  const saved = { ...entries(), servizi_spenti: turnedOff(form) };
  const changes = () => Object.fromEntries(Object.entries({ ...entries(), servizi_spenti: turnedOff(form) }).filter(([k, v]) => saved[k] !== v));
  const dirty = () => { pending.textContent = appearance.pending() || Object.keys(changes()).length ? t('Da salvare') : ''; };
  const appearance = lookBox($('#aspetto', el), s, dirty);
  if (native) wireUpdates(el, () => save.disabled || appearance.pending() || Object.keys(changes()).length);
  form.addEventListener('input', dirty);
  for (const card of $$('.servizio', form)) {
    const id = card.dataset.fonte, button = $('[data-prova]', card), mark = $('.stato', card), note = $('.esito', card);
    const inputs = $$('input', card), toggle = $(`[data-servizio="${id}"]`, form);
    const show = (c, w) => { mark.className = 'stato ' + c; mark.textContent = w; };
    const status = () => {
      note.hidden = true;
      button.disabled = !toggle.checked || toggle.checked !== toggle.defaultChecked;
      if (!toggle.checked) show('', t('Disattivato'));
      else if (button.disabled || inputs.some(i => i.value.trim() !== saved[i.name])) show('fuori', t('Da salvare'));
      else if (inputs[0].value.trim()) show('in_lettura', t('Configurato'));
      else show('', t('Da collegare'));
    };
    status();
    toggle.onchange = status;
    card.oninput = status;
    const secret = $('input[type=password]', card);
    const reveal = put(document.createElement('button'), t('Mostra'));
    reveal.type = 'button'; reveal.className = 'link rivela'; reveal.setAttribute('aria-controls', secret.id);
    secret.before(reveal);
    if (id === 'librarything') {
      secret.onfocus = () => { if (secret.value === '••••••••') secret.select(); };
      const hideMask = () => { reveal.hidden = secret.value === '••••••••'; };
      secret.addEventListener('input', hideMask);
      hideMask();
    }
    reveal.onclick = () => {
      secret.type = secret.type === 'password' ? 'text' : 'password';
      reveal.textContent = secret.type === 'password' ? t('Mostra') : t('Nascondi');
    };
    button.onclick = async () => {
      if (save.disabled) return;
      const v = Object.fromEntries(inputs.map(i => [i.name, i.value.trim()]));
      save.disabled = button.disabled = toggle.disabled = true;
      note.hidden = true;
      inputs.forEach(i => { i.readOnly = true; i.removeAttribute('aria-invalid'); $('.err', i.closest('.f'))?.remove(); });
      try {
        await api('PUT', '/settings', v);
        if (id === 'librarything') inside.libraryThing = !!v.librarything_key && toggle.checked && !inside.is;
        if (id === 'librarything' && v.librarything_key) {
          v.librarything_key = secret.value = '••••••••';
          secret.type = 'password';
          reveal.textContent = t('Mostra');
          reveal.hidden = true;
        }
        Object.assign(saved, v);
        dirty();
        const r = await get('/settings/' + id), k = r.stato, got = [r.titolo && t('titolo'), r.descrizione && t('descrizione'), r.copertina && t('copertina')].filter(Boolean);
        if (r.codice && k in SAID) { note.hidden = false; note.textContent = k === 'ok' && got.length ? t('Per {c} ha dato: {n}.', { c: r.codice, n: got.join(', ') }) : t(SAID[k], { c: r.codice }); }
        show(...({ token: ['scaduto', t('Chiave non valida o limite raggiunto.')], spento: ['', t('Disattivato')], sconosciuto: ['letto', t('Collegato')], strano: ['scaduto', t('Risposta non valida')], ok: ['letto', t('Collegato')], rifiutato: ['scaduto', t('Chiave rifiutata')], finito: ['fuori', t('Finito per oggi')], muto: ['fuori', t('Non risponde')], assente: ['', t('Da collegare')] }[k] ?? ['scaduto', t('Risposta non valida')]));
      } catch (x) {
        status();
        showError(form, x);
      } finally {
        save.disabled = button.disabled = toggle.disabled = false;
        inputs.forEach(i => { i.readOnly = false; });
      }
    };
  }
  form.onsubmit = async e => {
    e.preventDefault();
    if (save.disabled) return;
    const v = changes();
    const fresh = v.discogs_token && $('[data-servizio=discogs]', form).checked;
    save.disabled = true;
    try {
      if (Object.keys(v).length) await api('PUT', '/settings', v);
      await appearance.flush();
      await restart();
      toast(t('Salvato.'));
      if (fresh) {
        const k = (await get('/settings/discogs')).stato;
        toast(k === 'ok' ? t('Discogs accetta il token.') : k === 'rifiutato' ? t('Discogs rifiuta il token: controlla di averlo copiato intero.') : t('Token salvato ma non verificato: Discogs non risponde.'), k !== 'ok');
      }
    } catch (x) { showError(form, x); }
    finally { save.disabled = false; }
  };
}

// Scroll to a section without rebuilding the form or losing unsaved input.
function wireIndex(el) {
  const main = $('#main'), index = $('.indice', el), search = $('input', index);
  const links = $$('[data-sezione]', index), select = $('select', index);
  select.onchange = () => links.find(b => b.dataset.sezione === select.value)?.click();
  const section = b => $('#' + b.dataset.sezione, el);
  const words = s => s.toLocaleLowerCase().normalize('NFD').replace(/\p{M}/gu, '');
  const active = () => {
    const line = main.getBoundingClientRect().top + 90;
    const current = main.scrollTop + main.clientHeight >= main.scrollHeight - 1 ? links.at(-1) : links.filter(b => section(b).getBoundingClientRect().top <= line).at(-1) || links[0];
    if (!search.value && document.activeElement !== select) select.value = current.dataset.sezione;
    for (const b of links) {
      if (b === current) b.setAttribute('aria-current', 'location');
      else b.removeAttribute('aria-current');
    }
  };
  main.addEventListener('scroll', active);
  el.dispose = () => main.removeEventListener('scroll', active);
  requestAnimationFrame(active);
  for (const b of links) b.onclick = () => {
    const term = words(search.value.trim());
    const target = term && b.dataset.sezione === 'servizi'
      ? $$('.servizio', el).find(card => words(card.textContent).includes(term)) ?? section(b)
      : section(b);
    target.tabIndex = -1;
    target.focus({ preventScroll: true });
    target.scrollIntoView({ block: 'start' });
  };
  search.oninput = () => {
    const term = words(search.value.trim());
    for (const b of links) {
      const area = section(b);
      const text = area.id === 'servizi' ? $('.servizi', area).textContent : area.textContent;
      b.hidden = !words(b.textContent + ' ' + text).includes(term);
    }
    for (const [i, option] of [...select.options].entries()) option.hidden = links[i].hidden;
    const match = links.find(b => !b.hidden);
    $('p', index).hidden = !!match;
    select.disabled = !match;
    select.value = match?.dataset.sezione ?? '';
  };
  search.onkeydown = e => { if (e.key === 'Enter') links.find(b => !b.hidden)?.click(); };
}
