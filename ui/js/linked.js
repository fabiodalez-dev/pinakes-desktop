// What the owner links outside: a Jellyfin server, to open there what is here, and a Mastodon account, to tell what is read.
import { $, $$, api, ask, count, fail, field, get, h, icon, inside, kindName, openLink, put, showError, sure, t, toast, values } from './lib.js';
import { render } from './app.js';

const SEEN = { public: 'Tutti', unlisted: 'Tutti, ma non negli elenchi pubblici', private: 'Solo chi segue l’account', direct: 'Solo le persone nominate' };
const seenBy = v => field('visibilita', t('Chi lo legge'), v, { options: Object.entries(SEEN).map(([k, l]) => [k, t(l)]) });
const secret = 'autocomplete="off" spellcheck="false"';

export async function linked(el) {
  const [jelly, { conto }] = await Promise.all([get('/jellyfin'), get('/mastodon')]);
  put(el, h`<div class="testa"><div><h1>${t('Servizi collegati')}</h1><p>${t('Facoltativi, e spenti finché non si collegano. Indirizzi e chiavi restano su questo computer: non entrano nelle copie né nei file esportati.')}</p></div></div>
    <section class="blocco" id="jellyfin"><h2>Jellyfin</h2><p>${t('Film, serie, dischi e audiolibri presenti anche sul server Jellyfin di casa si aprono dalla loro scheda. Il server viene solo letto.')}</p><br>
      ${jelly.indirizzo ? h`<dl><dt>${t('Server')}</dt><dd>${jelly.nome}</dd><dt>${t('Indirizzo')}</dt><dd class="indirizzo">${jelly.indirizzo}</dd><dt>${t('Titoli collegati')}</dt><dd>${count(jelly.collegati)}</dd></dl><br>
        <div class="azioni"><a class="b p" href="#/collegati/jellyfin">${icon('rete')}${t('Confronta con il server')}</a><button type="button" class="b" data-via>${t('Scollega')}</button></div>`
    : h`<form novalidate><div class="griglia">${field('indirizzo', t('Indirizzo del server'), '', { ph: 'http://192.168.1.20:8096', attrs: secret })}${field('chiave', t('Chiave API'), '', { attrs: secret, help: t('Si crea nel pannello di controllo di Jellyfin, alla voce Chiavi API.') })}</div><br><button class="b p">${t('Collega')}</button></form>`}</section>
    <section class="blocco" id="mastodon"><h2>Mastodon</h2><p>${t('L’inizio e la fine di un libro, pubblicati sul proprio account. Il testo si può cambiare, e parte solo dopo averlo visto e confermato.')}</p><br>
      ${conto ? h`<dl><dt>${t('Account')}</dt><dd>${conto.nome}</dd></dl><br><div class="griglia">${seenBy(conto.visibilita)}</div>
        <label class="check"><input type="checkbox" name="proponi" ${conto.proponi ? h`checked` : ''}> ${t('Proponi il testo quando un libro viene iniziato o finito')}</label>
        <p>${t('In ogni caso il pulsante «Pubblica su Mastodon» è nella scheda del libro.')}</p><br><div class="azioni"><button type="button" class="b" data-via>${t('Scollega')}</button></div>`
    : h`<form novalidate><div class="griglia">${field('indirizzo', t('Indirizzo del server'), '', { ph: 'https://mastodon.social', attrs: secret })}${field('chiave', t('Token di accesso'), '', { attrs: secret, help: t('Si crea su Mastodon in Preferenze, Sviluppo, Nuova applicazione, con i soli permessi read:accounts e write:statuses.') })}</div><br><button class="b p">${t('Collega')}</button></form>`}</section>`);
  for (const k of ['jellyfin', 'mastodon']) {
    const box = $('#' + k, el), form = $('form', box);
    if (form) form.onsubmit = async e => {
      e.preventDefault(); const b = $('button.p', form); b.disabled = true;
      try { await api('PUT', '/' + k, values(form)); toast(t('Collegato.')); render(); } catch (x) { b.disabled = false; showError(form, x); }
    };
    $('[data-via]', box)?.addEventListener('click', async () => {
      if (!await sure(t('Scollegare {s}?', { s: k === 'jellyfin' ? 'Jellyfin' : 'Mastodon' }), k === 'jellyfin' ? t('L’indirizzo e la chiave vengono eliminati da questo computer. Collegando di nuovo lo stesso server tornano anche i titoli collegati.') : t('L’indirizzo e il token vengono eliminati da questo computer. Quello che è già pubblicato resta. Il token si revoca nelle preferenze di Mastodon.'), t('Scollega'))) return;
      try { await api('DELETE', '/' + k); render(); } catch (x) { fail(x); }
    });
  }
  $$('#mastodon [name=visibilita],#mastodon [name=proponi]', el).forEach(i => { if (conto) i.onchange = () => api('PUT', '/mastodon/options', i.type === 'checkbox' ? { proponi: i.checked } : { visibilita: i.value }).then(() => toast(t('Salvato.')), fail); });
}

const SURE = { numero: 'Stesso numero di catalogo', titolo: 'Stesso titolo, e stesso anno o autore', dubbio: 'Solo il titolo è uguale: da controllare' };
export async function jellyfin(el) {
  put(el, h`<div class="testa"><h1>${t('Confronto con Jellyfin')}</h1></div><p class="attesa" role="status">${t('Ricerca in corso…')}</p>`);
  const m = await get('/jellyfin/matches');
  if (!$('.attesa', el)) return;
  const line = x => [x.nome, x.anno].filter(Boolean).join(', ');
  put(el, h`<div class="testa"><div><h1>${t('Confronto con Jellyfin')}</h1><p>${t('Titoli sul server: {n}. Già collegati: {m}. Da confermare: {k}.', { n: count(m.sul_server), m: count(m.gia), k: count(m.items.length) })}</p></div></div>
    ${m.items.length ? h`<form><ul class="letti" id="coppie">${m.items.map((x, i) => h`<li><label class="check"><input type="checkbox" name="c${i}" ${x.certezza === 'dubbio' ? '' : h`checked`}> <span><b>${line({ nome: x.titolo, anno: x.anno })}</b><br>${[kindName(x.tipo_media), x.autori].filter(Boolean).join(', ')}</span></label><div><p>${t('Sul server: {t}', { t: line(x.la) })}</p><span class="stato ${x.certezza === 'dubbio' ? '' : 'letto'}">${t(SURE[x.certezza])}</span></div></li>`)}</ul>
      <div class="azioni"><button class="b p">${t('Collega i selezionati')}</button></div></form>`
    : h`<div class="vuoto"><h2>${t('Nessun titolo da collegare')}</h2><p>${t('Un titolo si collega anche a mano: in Modifica, tra i siti, si incolla l’indirizzo della sua pagina su Jellyfin.')}</p></div>`}`);
  $('form', el)?.addEventListener('submit', async e => {
    e.preventDefault();
    const v = values(e.target), items = m.items.filter((_, i) => v['c' + i]).map(x => ({ libro: x.libro, id: x.la.id }));
    if (!items.length) return toast(t('Nessun titolo selezionato.'), true);
    try { const r = await api('POST', '/jellyfin/links', { items }); toast(t('Titoli collegati: {n}.', { n: count(r.collegati) })); render(); } catch (x) { fail(x); }
  });
}

const READ = ['libro', 'fumetto', 'audiolibro'], TOLD = ['in_lettura', 'letto'];
const account = async () => inside.is ? null : (await get('/mastodon').catch(() => ({}))).conto;
/** The account, when there is one and the item is something one reads. */
export const teller = b => READ.includes(b.tipo_media) && TOLD.includes(b.stato_lettura) && !b.is_desiderata ? account() : null;

/** The words as they will be read, to be changed or thrown away: only the button sends them. */
export async function tell(b, c) {
  const a = b.autori.filter(x => x.ruolo === 'principale').map(x => x.nome).join(', '), v = { t: b.titolo, a };
  const words = b.stato_lettura === 'letto' ? a ? t('Lettura finita: «{t}» di {a}.', v) : t('Lettura finita: «{t}».', v) : a ? t('In lettura: «{t}» di {a}.', v) : t('In lettura: «{t}».', v);
  const volta = crypto.randomUUID?.() ?? `${Date.now()}-${Math.random().toString(36).slice(2)}`;
  const r = await ask({
    title: t('Pubblica su Mastodon'), ok: t('Pubblica'),
    body: h`<p>${t('Viene pubblicato come {c}, così com’è scritto qui.', { c: c.nome })}</p><br>${field('testo', t('Testo'), words, { area: 1, attrs: 'rows="5"' })}<p id="conta" aria-live="off"></p>${seenBy(c.visibilita)}`,
    ready: d => { const x = $('[name=testo]', d), say = () => { $('#conta', d).textContent = t('Caratteri: {n} su {m}', { n: count([...x.value].length), m: count(c.massimo) }); }; x.oninput = say; say(); },
    submit: s => api('POST', '/mastodon/posts', { testo: s.testo, visibilita: s.visibilita, volta }),
  });
  if (r) toast(t('Pubblicato.'), false, r.url ? [t('Apri'), () => openLink(r.url)] : undefined);
}
/** After a change: a book just begun or finished is proposed, when the account asks for it. */
export async function propose(id, before) {
  const b = await get(`/books/${id}`).catch(() => null);
  if (!b || b.stato_lettura === before) return;
  const c = await teller(b);
  if (c?.proponi) await tell(b, c);
}
