// Sending a file to an e-reader: with a cable, or by e-mail.
import { $, $$, api, ask, chooseFolder, day, fail, field, get, h, icon, inside, moment, native, put, sure, t, toast, undoable } from './lib.js';
import { weight } from './digital.js';

const FORMATS = ['epub', 'azw3', 'mobi', 'pdf', 'fb2', 'cbz'].map(k => [k, k.toUpperCase()]);
const names = l => l.map(k => k.toUpperCase()).join(', ');
const how = m => m === 'posta' ? t('per posta') : t('con il cavo');
/** A dialog that only says something has one way out. */
const only = d => $('[data-no]', d).remove();
/** Where the files of an item were sent. */
export const sentTo = b => b.invii?.length ? h`<div id="invii"><h3>${t('Inviato a')}</h3><ul class="righe">${b.invii.map(x => h`<li><div>${x.lettore}<br><small>${x.formato.toUpperCase()} · ${how(x.modo)} · ${day(x.quando.slice(0, 10))}</small></div>${inside.is ? '' : h`<button type="button" class="b q ico" data-invio="${x.id}" aria-label="${t('Togli dall’elenco')}: ${x.lettore}" title="${t('Togli dall’elenco')}">${icon('x')}</button>`}</li>`)}</ul></div>` : '';

async function sendDialog(b, redraw) {
  const { lettori, posta_pronta } = await get(`/books/${b.id}/send`), can = lettori.filter(r => r.file);
  const said = r => `${r.nome} · ${how(r.modo)} · ${r.converti ? t('{a} convertito in {b} con Calibre', { a: r.file.formato.toUpperCase(), b: r.converti.toUpperCase() }) : r.file.formato.toUpperCase()}`;
  const set = h`<a href="#/dispositivi">${t('Imposta i lettori')}</a>`, leave = d => $$('a', d).forEach(a => { a.onclick = () => d.close(); });
  if (!can.length) {
    return void await ask({ title: t('Invia a un lettore'), ok: t('Chiudi'), ready: d => { leave(d); only(d); }, submit: () => {}, body: h`<p>${lettori.length ? t('Nessun file dell’elemento è in un formato adatto a questi lettori. Con Calibre installato il file viene convertito.') : t('Nessun lettore collegato. Collega il lettore con il cavo e sbloccalo, oppure aggiungi il suo indirizzo di posta.')}</p>${lettori.map(r => h`<p><b>${r.nome}</b><br><small>${t('Formati ammessi: {f}', { f: names(r.formati) })}</small></p>`)}<p>${set}</p>` });
  }
  let got;
  await ask({
    title: t('Invia a un lettore'), ok: t('Invia'), ready: leave,
    body: h`<fieldset><legend>${t('Lettore')}</legend>${can.map((r, i) => h`<label class="check"><input type="radio" name="a" value="${r.id}" ${i ? '' : 'checked'}> ${said(r)}</label>`)}</fieldset>
      ${can.some(r => r.file.protetto) ? h`<p>${t('Il file è protetto da DRM: sul lettore si apre solo con l’account con cui è stato acquistato.')}</p>` : ''}
      ${can.some(r => r.modo === 'posta') ? h`<p><small>${t('Con la posta il file passa dal server del mittente e da quello del lettore.')}</small></p>` : ''}<p>${posta_pronta ? '' : h`<small>${t('Per l’invio per posta serve un server di posta.')}</small> `}${set}</p>`,
    submit: async (_, f) => { got = await api('POST', `/books/${b.id}/send`, { a: $('input[name=a]:checked', f).value }); },
  });
  if (got) { toast(got.invii[0].modo === 'cavo' ? t('Copiato su {n}. Espelli il lettore prima di staccare il cavo.', { n: got.lettore }) : t('Inviato a {n}.', { n: got.lettore })); redraw(); }
}
export function wireSend(el, b, redraw) {
  $('#invia', el)?.addEventListener('click', () => sendDialog(b, redraw).catch(fail));
  $$('[data-invio]', el).forEach(x => { x.onclick = () => api('DELETE', `/books/${b.id}/send/${x.dataset.invio}`).then(redraw, fail); });
}

/** Who has a key, when it was last used, and the button that takes it back. */
const keys = (l, more = () => '') => l.length ? h`<ul class="righe">${l.map(a => h`<li><div><b>${a.nome}</b><br><small>${a.visto ? t('Ultima visita: {d}', { d: moment(a.visto) }) : t('Mai usato')}${a.persona ? ` · ${t('di {p}', { p: a.persona })}` : a.persona === null ? ` · ${t('La persona non è in questa biblioteca: l’accesso non funziona.')}` : ''}</small>${more(a)}</div><div class="azioni">${a.tipo === 'kobo' ? h`<button type="button" class="b" data-scelta="${a.id}" aria-label="${t('Modifica')}: ${a.nome}">${t('Modifica')}</button>` : ''}<button type="button" class="b" data-revoca="${a.id}" aria-label="${t('Revoca')}: ${a.nome}">${t('Revoca')}</button></div></li>`)}</ul>` : '';
const needsHome = s => s.rete ? '' : h`<p class="avviso">${t('Funziona con la rete di casa accesa.')} <a href="#/impostazioni?s=rete">${t('Apri le impostazioni')}</a></p>`;
const catalogue = (s, p) => { const l = s.accessi.filter(a => a.tipo === 'opds'); return h`<section class="sez" id="opds"><h2>${t('Catalogo OPDS')}</h2><p>${t('KOReader, Thorium, Moon+ Reader e gli altri programmi che leggono un catalogo OPDS trovano i libri digitali per titolo, autore, collana, tag, raccolta e scaffale, e li scaricano. Il catalogo è spento finché non esiste un accesso.')}</p>
      ${needsHome(s)}${l.length && s.rete ? h`<p>${t('Indirizzo:')} ${s.indirizzi.map((u, i) => h`${i ? ', ' : ''}<b class="indirizzo">${u}/opds</b>`)}</p>` : ''}${keys(l)}
      <form id="opds-nuovo" class="griglia" novalidate>${field('nome', t('Nome del programma o del dispositivo'), '', { attrs: 'autocomplete="off" maxlength="60"' })}${whose(p)}<div class="azioni"><button class="b">${t('Crea un accesso')}</button></div></form>
      <p><small>${t('Un accesso vede tutti i libri con un file EPUB, PDF, MOBI, AZW3, CBZ o FB2 senza DRM, anche se i file sono chiusi agli altri dispositivi di casa. Sulla rete i dati passano in chiaro.')}</small></p></section>`; };
/** Whose the reader is, when more than one lives here. */
const whose = p => p.length ? field('lettore', t('Persona'), '', { options: [['', t('Nessuna: tutti i libri')], ...p.map(x => [x.id, x.nome])], help: t('Con una persona, il dispositivo trova solo i libri che quella persona può vedere, e il punto di lettura è il suo.') }) : '';
const person = f => +f.elements.lettore?.value || null;
/** Which collections a Kobo takes; none is all. */
const picks = (lists, on = []) => lists.length ? h`<fieldset><legend>${t('Raccolte da inviare')}</legend>${lists.map(r => h`<label class="check"><input type="checkbox" data-raccolta="${r.id}" ${on.includes(r.id) ? 'checked' : ''}> ${r.nome}</label>`)}<p><small>${t('Senza una scelta vengono inviati tutti gli EPUB e tutte le raccolte.')}</small></p></fieldset>` : '';
const picked = f => $$('[data-raccolta]:checked', f).map(x => +x.dataset.raccolta);
const what = (a, lists) => { const l = lists.filter(x => a.raccolte.includes(x.id)).map(x => x.nome); return a.raccolte.length ? l.join(', ') || t('Nessuna raccolta') : t('Tutti gli EPUB'); };
const kobos = (s, lists, p) => { const l = s.accessi.filter(a => a.tipo === 'kobo'), on = s.cavo.filter(r => r.su_pinakes); return h`<section class="sez" id="kobo"><h2>${t('Sincronizzazione Kobo')}</h2><p>${t('Un Kobo riceve dalla rete di casa gli EPUB e le raccolte. Pinakes riceve dal Kobo la percentuale letta e lo stato di lettura.')}</p>
      ${needsHome(s)}${keys(l, a => h`<br><small>${t('Invio: {r}', { r: what(a, lists) })}</small>`)}
      <form id="kobo-nuovo" class="griglia" novalidate>${field('nome', t('Nome del Kobo'), '', { attrs: 'autocomplete="off" maxlength="60"' })}${whose(p)}<div class="azioni"><button class="b">${t('Aggiungi un Kobo')}</button></div></form>
      ${on.map(r => h`<p>${t('Il Kobo collegato con il cavo è impostato su una biblioteca Pinakes.')}</p><div class="azioni"><button type="button" class="b" data-negozio="${r.id}">${t('Ripristina il negozio Kobo')}</button></div>`)}
      <p><small>${t('Finché il Kobo è impostato su Pinakes, il negozio e gli acquisti Kobo non si sincronizzano. PDF, fumetti, audiolibri e file con DRM non vengono inviati. Le raccolte si modificano da Pinakes: i cambiamenti fatti sul Kobo restano sul Kobo.')}</small></p></section>`; };
/** The address to write on the reader: by itself with the cable, or by hand. */
async function setKobo(s, name) {
  const k = s.cavo.find(r => r.nome === 'Kobo' && r.id !== 'cavo:scelta'), l = s.da_scrivere;
  await ask({ title: t('Impostazione di {n}', { n: name }), ok: t('Chiudi'), submit: () => {}, ready: d => {
    only(d);
    $('#scrivi', d)?.addEventListener('click', async e => {
      const b = e.currentTarget; b.disabled = true;
      try { await api('POST', '/ereaders/kobo', { lettore: k.id, indirizzo: $('#quale', d)?.value || l[0] }); $('#esito', d).textContent = t('Il Kobo è impostato. Espelli il lettore, stacca il cavo e avvia la sincronizzazione dal Kobo.'); } catch (x) { $('#esito', d).textContent = x.message; b.disabled = false; }
    });
  }, body: !l.length ? h`<p>${t('Questo computer non è collegato a una rete di casa.')} ${t('Revoca questo accesso e creane un altro quando la rete è disponibile.')}</p>` : h`${k ? h`${l.length > 1 ? h`<div class="f"><label for="quale">${t('Indirizzo di questo computer')}</label><select id="quale">${l.map(u => h`<option value="${u}">${new URL(u).host}</option>`)}</select></div>` : ''}<div class="azioni"><button type="button" class="b p" id="scrivi">${t('Imposta il Kobo collegato')}</button></div><p id="esito" role="status"></p><p>${t('Oppure a mano:')}</p>` : h`<p>${t('Nessun Kobo collegato con il cavo. L’impostazione si può scrivere a mano:')}</p>`}
      <p>${t('Nel file .kobo/Kobo/Kobo eReader.conf del lettore, sotto [OneStoreServices], la riga api_endpoint diventa:')}</p>${l.map(u => h`<p><b class="indirizzo" data-riga>api_endpoint=${u}</b></p>`)}
      <p><small>${t('L’indirizzo contiene la chiave del Kobo e non viene mostrato di nuovo. Con il pulsante, la configurazione precedente resta sul lettore nel file Kobo eReader.conf.pinakes. Se l’indirizzo del computer cambia, serve un nuovo accesso.')}</small></p>` });
}
/** The key is told once: whoever loses it makes another. */
const told = (s, name) => ask({ title: t('Accesso per {n}', { n: name }), ok: t('Chiudi'), submit: () => {}, ready: only, body: h`<p>${t('Dati da scrivere nel programma di lettura:')}</p><ul class="righe"><li><div><small>${t('Indirizzo')}</small><br>${s.indirizzi.length ? s.indirizzi.map((u, i) => h`${i ? h`<br>` : ''}<b class="indirizzo">${u}/opds</b>`) : t('Questo computer non è collegato a una rete di casa.')}</div></li><li><div><small>${t('Nome utente')}</small><br><b class="indirizzo">pinakes</b></div></li><li><div><small>${t('Password')}</small><br><b class="indirizzo" id="chiave">${s.chiave}</b></div></li></ul><p>${t('La password non viene mostrata di nuovo. Se si perde, revoca l’accesso e creane un altro.')}</p>` });

/** Where the focus is on a page, kept in a way that finds it again once the page is drawn anew: the same control, else the one of its kind that took its place, else the first of its section. */
const spot = el => {
  const a = document.activeElement;
  if (!el.contains(a)) return () => null;
  const d = [...a.attributes].find(x => x.name.startsWith('data-')), kind = d && `[${d.name}]`, n = kind ? $$(kind, el).indexOf(a) : 0, part = a.closest('section')?.id;
  const same = a.form?.id ? `#${a.form.id} ${a.name ? `[name="${a.name}"]` : 'button:not([type=button])'}` : a.id ? '#' + a.id : d ? `[${d.name}="${d.value}"]` : '';
  return () => (same && $(same, el)) || (kind && ($$(kind, el)[n] ?? $$(kind, el).at(-1))) || (part && $(`#${part} :is(input, select, button)`, el));
};
/** The page of the readers: those on a cable, those with an address, and the server the mail goes out from. */
export async function devices(el) {
  const [s, { items: lists }, { items: people }] = await Promise.all([get('/ereaders'), get('/collections'), get('/readers')]), m = s.server;
  // every change draws the page again: the focus goes back to where it was
  const again = async (at = spot(el)) => { await devices(el); at()?.focus(); }, done = p => { const at = spot(el); return p.then(() => { toast(t('Salvato.')); return again(at); }).catch(fail); };
  put(el, h`<div data-sopra="/impostazioni" class="testa"><div><h1>${t('Lettori e dispositivi')}</h1><p>${t('I file della biblioteca su un lettore di e-book. L’invio parte dalla scheda di ogni libro.')}</p></div></div>
    <section class="sez" id="cavo"><div class="testa"><h2>${t('Con il cavo')}</h2><button type="button" class="b" id="aggiorna">${t('Cerca di nuovo')}</button></div>
      ${s.cavo.length ? h`<ul class="righe">${s.cavo.map(r => h`<li><div><b>${r.nome}</b><br><small>${names(r.formati)}${r.libero != null ? ' · ' + t('spazio libero: {n}', { n: weight(r.libero) }) : ''}</small><br><small class="indirizzo">${r.percorso}</small></div>${r.id === 'cavo:scelta' ? h`<button type="button" class="b" id="togli-cartella">${t('Togli')}</button>` : ''}</li>`)}</ul>` : h`<p>${t('Nessun lettore collegato.')}</p>`}
      <p><small>${t('Vengono riconosciuti i lettori Kindle, Kobo, PocketBook e Tolino che compaiono come un disco. I Kindle più recenti e i lettori con Android non compaiono così: usa la posta o il programma del produttore.')}</small></p>
      ${s.cartella ? '' : h`<div class="azioni"><button type="button" class="b" id="cartella">${t('Scegli la cartella di un altro lettore')}</button></div>`}</section>
    <section class="sez" id="posta"><h2>${t('Per posta')}</h2><p>${t('Kindle e alcuni PocketBook hanno un indirizzo di posta. Per Kindle, l’indirizzo del mittente va autorizzato nelle impostazioni dell’account Amazon.')}</p>
      ${s.posta.length ? h`<ul class="righe">${s.posta.map(p => h`<li><div><b>${p.nome}</b><br><small class="indirizzo">${p.indirizzo}</small></div><button type="button" class="b" data-togli="${p.id}" aria-label="${t('Togli')}: ${p.nome}">${t('Togli')}</button></li>`)}</ul>` : ''}
      <form id="nuovo" class="griglia" novalidate>${field('nome', t('Nome del lettore'), '', { attrs: 'autocomplete="off"' })}${field('indirizzo', t('Indirizzo del lettore'), '', { type: 'email', attrs: 'autocomplete="off"' })}${field('formato', t('Formato preferito'), 'epub', { options: FORMATS, help: t('Un indirizzo Kindle riceve EPUB o PDF.') })}<div class="azioni"><button class="b">${t('Aggiungi')}</button></div></form></section>
    <section class="sez" id="smtp"><h2>${t('Server della posta')}</h2><p>${t('I messaggi partono dal tuo indirizzo. I dati si trovano nelle istruzioni del tuo servizio di posta, alla voce SMTP. Restano su questo computer e non entrano nelle copie.')}</p>
      <form id="server" class="griglia" novalidate>${field('server', t('Server'), m.server, { ph: 'smtp.example.com', attrs: 'autocomplete="off" spellcheck="false"' })}${field('porta', t('Porta'), m.porta, { attrs: 'inputmode="numeric" autocomplete="off"' })}${field('mittente', t('Indirizzo del mittente'), m.mittente, { type: 'email', attrs: 'autocomplete="off"' })}${field('utente', t('Nome utente'), m.utente, { attrs: 'autocomplete="off" spellcheck="false"' })}${field('password', t('Password'), '', { type: 'password', ph: m.password ? t('Salvata') : '', attrs: 'autocomplete="new-password"' })}
        <div class="azioni"><button class="b p">${t('Salva')}</button>${m.server ? h`<button type="button" class="b" id="prova">${t('Prova la connessione')}</button><button type="button" class="b" id="via-server">${t('Togli')}</button>` : ''}</div></form></section>
    ${catalogue(s, people)}${kobos(s, lists, people)}`);
  $('#aggiorna', el).onclick = () => again().catch(fail);
  $('#cartella', el)?.addEventListener('click', async () => {
    if (!native) return void (await ask({ title: t('Cartella del lettore'), body: field('cartella', t('Cartella'), ''), submit: v => api('PUT', '/ereaders/folder', v) }) && again().catch(fail));
    try { const cartella = await chooseFolder(); if (cartella) done(api('PUT', '/ereaders/folder', { cartella })); } catch (e) { fail(e); }
  });
  $('#togli-cartella', el)?.addEventListener('click', () => done(api('PUT', '/ereaders/folder', { cartella: '' })));
  // an address taken off comes back as it was from its notice; only its place in the list becomes the last
  $$('[data-togli]', el).forEach(x => { x.onclick = async () => {
    const { id, ...p } = s.posta.find(y => y.id === x.dataset.togli), at = spot(el);
    try { await api('DELETE', '/ereaders/mail/' + id); undoable(t('Lettore tolto: {n}', { n: p.nome }), [['POST', '/ereaders/mail', p]]); await again(at); } catch (e) { fail(e); }
  }; });
  // one request for each press: the button waits for the answer, and comes back with the focus if it is a refusal
  const once = (f, send) => { const b = $('button:not([type=button])', f); f.onsubmit = async e => { e.preventDefault(); if (b.disabled) return; const at = spot(el); b.disabled = true; try { await send(); await again(at); } catch (x) { b.disabled = false; fail(x); (f.elements[x.data?.field] ?? at())?.focus(); } }; };
  const sender = (id, verb, to) => { const f = $(id, el); once(f, async () => { await api(verb, to, Object.fromEntries(new FormData(f))); toast(t('Salvato.')); }); };
  sender('#nuovo', 'POST', '/ereaders/mail');
  sender('#server', 'PUT', '/ereaders/server');
  once($('#opds-nuovo', el), async () => { const f = $('#opds-nuovo', el), nome = f.elements.nome.value; await told(await api('POST', '/ereaders/access', { nome, lettore: person(f) }), nome); });
  $('#kobo-nuovo', el).onsubmit = async e => {
    e.preventDefault();
    const f = e.target, nome = f.elements.nome.value.trim();
    if (!nome) { fail(new Error(t('Scrivi il nome.'))); return void f.elements.nome.focus(); }
    let raccolte = [];
    if (lists.length && !await ask({ title: t('Libri per {n}', { n: nome }), ok: t('Continua'), body: picks(lists), submit: (_, d) => { raccolte = picked(d); } })) return;
    try { await setKobo(await api('POST', '/ereaders/access', { tipo: 'kobo', nome, raccolte, lettore: person(f) }), nome); await again(); } catch (x) { fail(x); }
  };
  $$('[data-scelta]', el).forEach(x => { x.onclick = async () => {
    const a = s.accessi.find(y => y.id === x.dataset.scelta);
    if (await ask({ title: a.nome, body: h`${picks(lists, a.raccolte)}<label class="check"><input type="checkbox" name="di_nuovo"> ${t('Invia di nuovo tutto, anche i libri eliminati sul Kobo')}</label>`, submit: (v, d) => api('PUT', '/ereaders/access/' + a.id, { raccolte: picked(d), di_nuovo: v.di_nuovo === 1 }) })) { toast(t('Salvato.')); again().catch(fail); }
  }; });
  $$('[data-negozio]', el).forEach(x => { x.onclick = () => done(api('POST', '/ereaders/kobo', { lettore: x.dataset.negozio, indirizzo: '' })); });
  $$('[data-revoca]', el).forEach(x => { x.onclick = async () => { if (await sure(t('Revocare l’accesso?'), t('Il dispositivo non trova più la biblioteca finché non riceve un nuovo accesso. I libri già scaricati restano dove sono.'), t('Revoca'))) done(api('DELETE', '/ereaders/access/' + x.dataset.revoca)); }; });
  $('#prova', el)?.addEventListener('click', async e => { const x = e.currentTarget; x.disabled = true; try { await api('POST', '/ereaders/server/test'); toast(t('Il server risponde e accetta i dati.')); } catch (y) { fail(y); } x.disabled = false; });
  $('#via-server', el)?.addEventListener('click', async () => { if (await sure(t('Togliere il server della posta?'), t('Anche la password salvata viene eliminata.'), t('Togli'))) done(api('PUT', '/ereaders/server', { server: '' })); });
}
