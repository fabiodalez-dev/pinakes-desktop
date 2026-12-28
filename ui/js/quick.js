// The small window of the icon beside the clock (app/src/tray.rs): one field that says at once whether something is already
// here, and adds it if it is not. The same page opens in the large window, at #/rapida. With it, the section of the settings
// where the icon is turned on.
import { $, $$, api, by, call, checkbox, cover, day, fail, get, h, icon, inside, native, put, t, toast } from './lib.js';
import { go } from './app.js';
import { timer } from './sessions.js';

/** This is the small window: its pages open in the large one, and Esc closes it. */
const small = () => window.__TAURI_INTERNALS__?.metadata?.currentWindow?.label === 'rapida';
const open = page => small() ? call('show_main', { page }).catch(fail) : go(page);
const CODE = /^(isbn[\s:-]*)?[\d\s.\-–]{8,}x?$/i;
const name = x => typeof x === 'string' ? x : x?.nome;
/** Which edition it is: what tells one printing from another. */
const edition = b => [name(b.editori?.[0]), b.anno_pubblicazione, b.formato, b.isbn13 || b.isbn10 || b.ean].filter(Boolean).join(' · ');

/** Something that is here: which edition, where it stands, and who has it now. */
function mine(b, loans) {
  const out = loans.filter(l => l.libro_id === b.id);
  return h`<article class="trovato">${cover(b)}<div>
    <p class="stato ${b.is_desiderata ? 'in_lettura' : 'letto'}">${b.is_desiderata ? t('È nei tuoi desideri') : t('Ce l’hai')}</p>
    <h2><a href="#/libro/${b.id}">${b.titolo}</a></h2><p>${by(b)}</p>${edition(b) ? h`<p class="edizione">${edition(b)}</p>` : ''}
    ${b.is_desiderata ? '' : h`<p>${b.posizione ? t('Posizione: {p}', { p: b.posizione }) : t('Senza posizione')}</p>`}
    ${out.map(l => h`<p class="stato fuori">${l.data_scadenza ? t('In prestito a {p}, fino al {d}', { p: l.persona, d: day(l.data_scadenza) }) : t('In prestito a {p}', { p: l.persona })}</p>`)}
  </div></article>`;
}

export async function quickPage(el) {
  el.className = 'rapida';
  put(el, h`<h1>${t('Aggiungi o cerca')}</h1>
    <form class="barra" role="search"><label class="cerca">${icon('cerca')}<span class="sr">${t('Codice o titolo')}</span><input name="q" type="search" data-primo autocomplete="off" autocapitalize="off" spellcheck="false" placeholder="${t('ISBN, codice a barre o titolo')}"></label><button class="b p">${t('Cerca')}</button></form>
    <div id="rapida-esito" aria-live="polite"></div><section id="rapida-lettura" aria-labelledby="rapida-lettura-t"></section>`);
  const f = $('form', el), out = $('#rapida-esito', el), now = $('#rapida-lettura', el);
  let run = 0, wait = 0;

  /** What one is reading, to start its timer from here. While the timer goes, its bar is at the bottom of every page. */
  const reading = async () => {
    if (inside.looks) return;
    const [c, r] = await Promise.all([get('/timer'), get('/books', { stato: 'in_lettura', desiderata: 0, per: 50 })]);
    if (!el.isConnected && !el.current()) return;
    // the one begun last first, as the menu of the icon has it
    const l = c.cronometro ? [] : r.items.sort((a, b) => (b.date_started || '').localeCompare(a.date_started || '')).slice(0, 3);
    put(now, l.length ? h`<h2 id="rapida-lettura-t">${t('In lettura')}</h2><ul class="righe">${l.map(b => h`<li><div><b>${b.titolo}</b><p>${by(b)}</p></div><div class="azioni"><button type="button" class="b" data-crono="${b.id}" aria-label="${t('Avvia il cronometro')}: ${b.titolo}">${icon('orologio')}${t('Avvia il cronometro')}</button></div></li>`)}</ul>` : '');
    $$('[data-crono]', now).forEach(b => b.onclick = async () => {
      b.disabled = true;
      try { await api('POST', '/timer', { azione: 'avvia', libro_id: +b.dataset.crono }); await timer(); await reading(); f.q.focus(); } catch (e) { fail(e); b.disabled = false; }
    });
  };

  /** What the catalogues know of a code, or of one of the titles they have found: to add here, or to the wishes. */
  const found = async (box, q, me) => {
    // what they do not know is written by hand, in the large window, starting from the code
    const byHand = () => open('/nuovo' + (q.isbn ? '?codice=' + encodeURIComponent(q.isbn.replace(/^isbn[\s:-]*/i, '').replace(/[\s.\-–]/g, '')) : ''));
    put(box, h`<p class="attesa">${t('Interrogazione dei cataloghi…')}</p>`);
    try {
      const r = await get('/lookup', q);
      if (me !== run) return;
      const b = r.libro, seen = { ...b, autori: b.autori || [] };
      if (r.posseduto) return void put(box, h`<p class="avviso">${r.posseduto.is_desiderata ? t('È già nei tuoi desideri.') : t('Ce l’hai già.')} <a href="#/libro/${r.posseduto.id}">${r.posseduto.titolo}</a></p>`);
      // the same title in another edition is another code: what there is with these words is said beside it
      const like = b.titolo ? (await get('/books', { q: b.titolo, per: 3 }).catch(() => ({ items: [] }))).items : [];
      if (me !== run) return;
      put(box, h`<article class="trovato">${cover(seen)}<div><h2>${b.titolo || t('Titolo da scrivere')}</h2>${b.titolo ? '' : h`<p>${t('Trovati altri dati, ma non il titolo.')}</p>`}<p>${by(seen)}</p>${edition(b) ? h`<p class="edizione">${edition(b)}</p>` : ''}
        <div class="azioni">${b.titolo ? h`<button type="button" class="b p" data-fai="0">${icon('piu')}${t('Aggiungi')}</button><button type="button" class="b" data-fai="1">${icon('cuore')}${t('Ai desideri')}</button>` : h`<button type="button" class="b" data-mano>${t('Inserisci a mano')}</button>`}</div></div></article>
        ${like.length ? h`<h2 class="simili">${t('Con un titolo simile hai già')}</h2>${like.map(x => mine(x, []))}` : ''}`);
      $('[data-mano]', box)?.addEventListener('click', byHand);
      $$('[data-fai]', box).forEach(button => button.onclick = async () => {
        $$('[data-fai]', box).forEach(x => { x.disabled = true; });
        try {
          const s = await api('POST', '/books', { ...b, is_desiderata: +button.dataset.fai });
          toast((+button.dataset.fai ? t('Aggiunto ai desideri: {t}', { t: s.titolo }) : t('Aggiunto: {t}', { t: s.titolo })) + (s.avviso ? '. ' + t(s.avviso) : ''));
          // what was added is shown as it is now here, and the field is ready for the next one
          run++; put(out, mine(await get(`/books/${s.id}`), [])); f.q.value = ''; f.q.focus();
        } catch (e) { fail(e); $$('[data-fai]', box).forEach(x => { x.disabled = false; }); }
      });
    } catch (e) {
      if (me !== run) return;
      put(box, h`<div class="avviso"><p>${e.message}</p><br><button type="button" class="b" data-mano>${t('Inserisci a mano')}</button></div>`);
      $('[data-mano]', box).onclick = byHand;
    }
  };
  /** The titles the catalogues have for some words: one is chosen, and then looked up whole. */
  const search = async (box, s, me) => {
    put(box, h`<p class="attesa">${t('Interrogazione dei cataloghi…')}</p>`);
    try {
      const r = await get('/lookup/search', { q: s, tipo: 'libro' });
      if (me !== run) return;
      const l = r.items.slice(0, 8);
      put(box, h`${r.avviso ? h`<p class="avviso male">${t(r.avviso)}</p>` : ''}${l.length ? h`<ul class="righe">${l.map((x, i) => h`<li><div><b>${x.titolo}</b><p>${[x.autore, x.editore, x.anno].filter(Boolean).join(' · ')}</p></div><div class="azioni">${x.posseduto ? h`<span class="stato letto">${x.posseduto.is_desiderata ? t('È nei tuoi desideri') : t('Ce l’hai')}</span>` : h`<button type="button" class="b" data-i="${i}" aria-label="${t('Scegli')}: ${x.titolo}">${t('Scegli')}</button>`}</div></li>`)}</ul>` : h`<p class="avviso">${t('I cataloghi non hanno trovato niente con queste parole.')}</p>`}`);
      $$('[data-i]', box).forEach(b => b.onclick = () => { const x = l[b.dataset.i]; found(box, x.rif ? { rif: x.rif } : { isbn: x.isbn, tipo: 'libro' }, me); });
    } catch (e) { if (me === run) put(box, h`<p class="avviso male">${e.message}</p>`); }
  };
  /** The answer: first what is here, which needs nobody; the catalogues only for what is not. */
  const answer = async sure => {
    const s = f.q.value.trim(), me = ++run;
    if (!s) return void put(out, '');
    const coded = CODE.test(s);
    // a code is answered once it is whole: the Enter of who types it, or of the reader of barcodes. Until then the answer to something else does not stay
    if (coded && !sure) return void put(out, '');
    try {
      const r = await get('/books', { q: coded ? s.replace(/^isbn[\s:-]*/i, '').replace(/[\s.\-–]/g, '') : s, per: 6 });
      const lent = r.items.filter(b => b.prestate > 0), loans = (await Promise.all(lent.map(b => get('/loans', { stato: 'aperti', libro: b.id })))).flatMap(x => x.items);
      if (me !== run) return;
      put(out, h`${r.items.length ? r.items.map(b => mine(b, loans)) : h`<div class="manca"><p class="stato">${t('Non ce l’hai')}</p><p>${coded ? t('Nessun titolo della biblioteca ha questo codice.') : t('Nessun titolo della biblioteca contiene queste parole.')}</p></div>`}
        ${r.total > r.items.length ? h`<p class="nota">${t('Ce ne sono altri: {n}.', { n: r.total - r.items.length })} <a class="link" href="#/libri?q=${encodeURIComponent(s)}">${t('Vedi tutti')}</a></p>` : ''}
        <div id="rapida-cataloghi">${coded || !sure ? '' : h`<button type="button" class="b">${icon('rete')}${t('Cerca nei cataloghi')}</button>`}</div>`);
      const box = $('#rapida-cataloghi', out);
      $('button', box)?.addEventListener('click', () => search(box, s, me));
      if (coded && !r.items.length) await found(box, { isbn: s }, me);
    } catch (e) { if (me === run) put(out, h`<p class="avviso male">${e.message}</p>`); }
  };
  // words are answered while they are written; Enter also offers the catalogues
  f.q.oninput = () => { clearTimeout(wait); wait = setTimeout(() => answer(false), 250); };
  f.onsubmit = e => { e.preventDefault(); clearTimeout(wait); answer(true); };

  // in the small window a page of the library opens in the large one, also from the bar of the timer
  const link = e => {
    const a = e.target.closest?.('a[href^="#/"]');
    if (a && small() && document.body.classList.contains('rapida')) { e.preventDefault(); open(a.getAttribute('href').slice(1)); }
  };
  const esc = e => {
    if (e.key !== 'Escape' || e.defaultPrevented || $('dialog[open]') || !document.body.classList.contains('rapida')) return;
    if (small()) call('quick_close').catch(() => {}); else if (f.q.value) { f.q.value = ''; answer(false); }
  };
  // coming back to the window: the timer may have been started or stopped from elsewhere
  const back = () => { timer().catch(() => {}); reading().catch(() => {}); };
  document.addEventListener('click', link, true); document.addEventListener('keydown', esc); addEventListener('focus', back);
  el.dispose = () => { document.removeEventListener('click', link, true); document.removeEventListener('keydown', esc); removeEventListener('focus', back); clearTimeout(wait); };
  await reading();
}

// ---- the section of the settings -----------------------------------------------------
const SYSTEM = /Mac|iP(hone|ad|od)/.test(navigator.platform) ? 'macos' : /Win/.test(navigator.platform) ? 'windows' : 'linux';
/** How each system calls the place where the icon is. */
export const trayName = () => ({ macos: t('Barra dei menu'), windows: t('Area di notifica') }[SYSTEM] ?? t('Vassoio di sistema'));
export async function trayBox(box, c) {
  // what the window says of its icon; a window that says nothing has none
  const desk = async (what, a) => (await call(what, a)) ?? {};
  const s = c.s, first = native ? await desk('desk').catch(() => ({})) : {};
  const where = { macos: t('L’icona sta nella barra dei menu, in alto, accanto all’orologio.'), windows: t('L’icona sta nell’area di notifica, accanto all’orologio. Windows può tenerla sotto la freccia: trascinala fuori per averla sempre in vista.') }[SYSTEM] ?? t('L’icona sta nel vassoio di sistema, se il desktop ne mostra uno. GNOME lo fa solo con un’estensione come AppIndicator.');
  put(box, h`<p>${t('Un’icona accanto all’orologio per aprire Pinakes Desktop, cercare o aggiungere un titolo al volo, avviare il cronometro di lettura e sapere se ci sono avvisi.')} ${where}</p>
    ${native ? '' : h`<p class="nota" id="senza-icona">${t('L’icona richiede l’applicazione installata.')}</p>`}
    ${checkbox('icona_barra', t('Mostra l’icona di Pinakes Desktop'), s.icona_barra === '1')}
    ${checkbox('resta_aperto', t('Lascia Pinakes Desktop aperto quando chiudi la finestra'), s.resta_aperto === '1')}
    <p class="nota">${t('La finestra si riapre dall’icona, e gli avvisi arrivano anche a finestra chiusa. Per chiudere il programma: «Esci da Pinakes» nel menu dell’icona.')}</p>
    ${checkbox('accesso', t('Apri Pinakes Desktop all’accesso al computer'), first.login === true)}
    <p class="nota">${t('Parte con la sola icona, senza aprire la finestra.')}</p>
    <p id="icona-esito" role="status"></p>`);
  const shown = $('[name=icona_barra]', box), stays = $('[name=resta_aperto]', box), login = $('[name=accesso]', box);
  /** The switches follow what the system did with the icon, which is not always what was asked. */
  const sync = d => {
    const on = shown.checked, there = native && on && d.icon === true;
    shown.disabled = !native; stays.disabled = login.disabled = !there;
    if (!native) for (const x of [shown, stays, login]) x.setAttribute('aria-describedby', 'senza-icona');
    if (d.login != null) login.checked = d.login === true;
    c.chip(on && (there || !native) ? t('Attiva') : '', 'letto');
    $('#icona-esito', box).textContent = !native || !on ? '' : !d.icon ? d.why === 'libreria' ? t('Manca la libreria di sistema che disegna l’icona (libayatana-appindicator3). Installala, poi spegni e riaccendi questa scelta.') : t('Il sistema non ha creato l’icona.')
      : !d.sight ? t('Questo desktop non mostra icone di questo tipo: chiudendo la finestra il programma si chiude, come sempre.') : '';
  };
  sync(first);
  c.instant(shown, async v => { await api('PUT', '/settings', { icona_barra: v ? '1' : '' }); s.icona_barra = v ? '1' : ''; sync(native ? await desk('desk') : {}); });
  c.instant(stays, async v => { await api('PUT', '/settings', { resta_aperto: v ? '1' : '' }); s.resta_aperto = v ? '1' : ''; });
  c.instant(login, async v => sync(await desk('desk_login', { on: v })));
}
