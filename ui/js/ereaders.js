// Sending a file to an e-reader: with a cable, or by e-mail.
import { $, $$, api, ask, chooseFolder, day, fail, field, get, h, icon, inside, native, put, sure, t, toast } from './lib.js';
import { weight } from './digital.js';

const FORMATS = ['epub', 'azw3', 'mobi', 'pdf', 'fb2', 'cbz'].map(k => [k, k.toUpperCase()]);
const names = l => l.map(k => k.toUpperCase()).join(', ');
const how = m => m === 'posta' ? t('per posta') : t('con il cavo');
/** Where the files of an item were sent. */
export const sentTo = b => b.invii?.length ? h`<div id="invii"><h3>${t('Inviato a')}</h3><ul class="righe">${b.invii.map(x => h`<li><div>${x.lettore}<br><small>${x.formato.toUpperCase()} · ${how(x.modo)} · ${day(x.quando.slice(0, 10))}</small></div>${inside.is ? '' : h`<button type="button" class="b q ico" data-invio="${x.id}" aria-label="${t('Togli dall’elenco')}: ${x.lettore}" title="${t('Togli dall’elenco')}">${icon('x')}</button>`}</li>`)}</ul></div>` : '';

async function sendDialog(b, redraw) {
  const { lettori, posta_pronta } = await get(`/books/${b.id}/send`), can = lettori.filter(r => r.file);
  const said = r => `${r.nome} · ${how(r.modo)} · ${r.converti ? t('{a} convertito in {b} con Calibre', { a: r.file.formato.toUpperCase(), b: r.converti.toUpperCase() }) : r.file.formato.toUpperCase()}`;
  const set = h`<a href="#/dispositivi">${t('Imposta i lettori')}</a>`, leave = d => $$('a', d).forEach(a => { a.onclick = () => d.close(); });
  if (!can.length) {
    return void await ask({ title: t('Invia a un lettore'), ok: t('Chiudi'), ready: leave, submit: () => {}, body: h`<p>${lettori.length ? t('Nessun file dell’elemento è in un formato adatto a questi lettori. Con Calibre installato il file viene convertito.') : t('Nessun lettore collegato. Collega il lettore con il cavo e sbloccalo, oppure aggiungi il suo indirizzo di posta.')}</p>${lettori.map(r => h`<p><b>${r.nome}</b><br><small>${t('Formati ammessi: {f}', { f: names(r.formati) })}</small></p>`)}<p>${set}</p>` });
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

/** The page of the readers: those on a cable, those with an address, and the server the mail goes out from. */
export async function devices(el) {
  const s = await get('/ereaders'), m = s.server;
  const again = () => devices(el), done = p => p.then(() => { toast(t('Salvato.')); return again(); }).catch(fail);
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
        <div class="azioni"><button class="b p">${t('Salva')}</button>${m.server ? h`<button type="button" class="b" id="prova">${t('Prova la connessione')}</button><button type="button" class="b" id="via-server">${t('Togli')}</button>` : ''}</div></form></section>`);
  $('#aggiorna', el).onclick = () => again().catch(fail);
  $('#cartella', el)?.addEventListener('click', async () => {
    if (!native) return void (await ask({ title: t('Cartella del lettore'), body: field('cartella', t('Cartella'), ''), submit: v => api('PUT', '/ereaders/folder', v) }) && again().catch(fail));
    try { const cartella = await chooseFolder(); if (cartella) done(api('PUT', '/ereaders/folder', { cartella })); } catch (e) { fail(e); }
  });
  $('#togli-cartella', el)?.addEventListener('click', () => done(api('PUT', '/ereaders/folder', { cartella: '' })));
  $$('[data-togli]', el).forEach(x => { x.onclick = () => done(api('DELETE', '/ereaders/mail/' + x.dataset.togli)); });
  const sender = (id, verb, to) => { const f = $(id, el); f.onsubmit = async e => { e.preventDefault(); try { await api(verb, to, Object.fromEntries(new FormData(f))); toast(t('Salvato.')); await again(); } catch (x) { fail(x); f.elements[x.data?.field]?.focus(); } }; };
  sender('#nuovo', 'POST', '/ereaders/mail');
  sender('#server', 'PUT', '/ereaders/server');
  $('#prova', el)?.addEventListener('click', async e => { const x = e.currentTarget; x.disabled = true; try { await api('POST', '/ereaders/server/test'); toast(t('Il server risponde e accetta i dati.')); } catch (y) { fail(y); } x.disabled = false; });
  $('#via-server', el)?.addEventListener('click', async () => { if (await sure(t('Togliere il server della posta?'), t('Anche la password salvata viene eliminata.'), t('Togli'))) done(api('PUT', '/ereaders/server', { server: '' })); });
}
