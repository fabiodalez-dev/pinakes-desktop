// The page of who borrows, opened on their phone by the link they were given: what they have, when it is due, what they ask.
import { $, $$, api, ask, count, day, fail, field, get, h, icon, put, setLocale, t, toast } from './lib.js';

const el = $('#main');
const pic = b => h`<div class="cop k${b.id % 5}">${b.copertina ? h`<img src="/api/borrower/covers/${b.id}?v=${b.copertina}" alt="">` : ''}</div>`;
const words = b => h`<b>${b.titolo}</b><p>${[b.autori, b.anno_pubblicazione].filter(Boolean).join(', ')}</p>`;
const SAID = () => ({ aperta: ['fuori', t('In attesa di risposta')], accolta: ['letto', t('Accettata')], rifiutata: ['scaduto', t('Rifiutata')] });
// one request a tap: the button waits for the answer, and a second tap meanwhile sends nothing
let busy = false;
const send = async (body, b) => { if (busy) return; busy = b.disabled = true; try { await api('POST', '/borrower/ask', body); toast(t('Richiesta inviata.')); await draw(); } catch (e) { fail(e); } finally { busy = b.disabled = false; } };

function loan(l, waits) {
  const due = !l.data_scadenza ? t('Nessuna data di rientro.') : h`<span class="stato ${l.scaduto ? 'scaduto' : 'fuori'}">${l.scaduto ? t('Scaduto il {d}', { d: day(l.data_scadenza) }) : t('Da rendere entro il {d}', { d: day(l.data_scadenza) })}</span>`;
  return h`<li>${pic(l)}<div>${words(l)}<p>${due}</p>${waits ? h`<p>${t('Chiesto fino al {d}', { d: day(waits.fino) })}</p>` : ''}</div>${l.data_scadenza ? h`<button type="button" class="b" data-tempo="${l.prestito}">${t('Chiedi più tempo')}</button>` : h`<span></span>`}</li>`;
}
function question(r) {
  const [look, said] = SAID()[r.stato];
  return h`<li><div><b>${r.titolo ?? r.testo}</b><p>${r.tipo === 'proroga' ? t('Più tempo, fino al {d}', { d: day(r.fino) }) : t('Prestito')}</p>${r.titolo && r.testo ? h`<p>${r.testo}</p>` : ''}<span class="stato ${look}">${said}</span>${r.risposta ? h`<p>${r.risposta}</p>` : ''}</div>${r.stato === 'aperta' ? h`<div class="azioni"><button type="button" class="b" data-via="${r.id}">${t('Ritira')}</button></div>` : ''}</li>`;
}

async function draw() {
  const p = await get('/borrower'), open = p.richieste.filter(r => r.stato === 'aperta');
  document.title = [p.biblioteca, 'Pinakes'].filter(Boolean).join(' · ');
  put(el, h`<div class="testa"><div><h1>${p.biblioteca || t('La biblioteca di casa')}</h1><p>${t('Prestiti di {p}', { p: p.nome })}</p></div></div>
    <section class="blocco" id="miei"><h2>${t('In prestito')}</h2>${p.prestiti.length ? h`<ul class="letti">${p.prestiti.map(l => loan(l, open.find(r => r.prestito_id === l.prestito)))}</ul>` : h`<p>${t('Nessun prestito in corso.')}</p>`}</section>
    <section class="blocco" id="chiedi"><h2>${t('Chiedi un titolo')}</h2>
      ${p.catalogo ? h`<form id="cerca" class="barra" role="search"><label class="cerca">${icon('cerca')}<span class="sr">${t('Cerca nella collezione')}</span><input type="search" name="q" placeholder="${t('Titolo o autore')}"></label><button class="b">${t('Cerca')}</button></form><div id="esito" aria-live="polite"></div>` : ''}
      <form id="scrivi">${field('testo', p.catalogo ? t('Oppure scrivi un messaggio') : t('Quale titolo?'), '', { area: 1, attrs: 'maxlength="500"' })}<br><button class="b ${p.catalogo ? '' : 'p'}">${t('Invia la richiesta')}</button></form></section>
    ${p.richieste.length ? h`<section class="blocco" id="richieste"><h2>${t('Richieste')}</h2><ul class="righe">${p.richieste.map(question)}</ul></section>` : ''}`);
  $$('[data-tempo]', el).forEach(b => b.onclick = () => more(p.prestiti.find(l => l.prestito == b.dataset.tempo)));
  $$('[data-via]', el).forEach(b => b.onclick = async () => { try { await api('DELETE', '/borrower/ask/' + b.dataset.via); toast(t('Richiesta ritirata.')); await draw(); } catch (e) { fail(e); } });
  $('#scrivi', el).onsubmit = e => { e.preventDefault(); send({ testo: e.target.testo.value }, $('button', e.target)); };
  $('#cerca', el)?.addEventListener('submit', e => { e.preventDefault(); find(e.target.q.value.trim(), open).catch(fail); });
}

async function more(l) {
  const from = Math.max(Date.now(), +new Date(l.data_scadenza + 'T12:00')), at = n => new Date(from + n * 864e5).toISOString().slice(0, 10);
  const sent = await ask({
    title: t('Chiedi più tempo'), ok: t('Invia la richiesta'),
    body: h`<p>${l.titolo}</p>${field('fino', t('Fino al'), at(14), { type: 'date', attrs: `required min="${at(1)}"` })}${field('testo', t('Messaggio (facoltativo)'), '', { area: 1, attrs: 'maxlength="500"' })}`,
    submit: v => api('POST', '/borrower/ask', { ...v, prestito: l.prestito }),
  });
  if (sent) { toast(t('Richiesta inviata.')); await draw(); }
}

async function find(q, open) {
  if (!q) return void put($('#esito', el), '');
  const r = await get('/borrower/books', { q }), asked = new Set(open.filter(x => x.tipo === 'prestito').map(x => x.titolo));
  const act = b => asked.has(b.titolo) ? h`<span class="stato fuori">${t('Già chiesto')}</span>` : b.disponibile ? h`<button type="button" class="b" data-chiedi="${b.id}">${t('Chiedi in prestito')}</button>` : h`<span class="stato">${t('Non disponibile')}</span>`;
  put($('#esito', el), r.items.length ? h`<ul class="letti">${r.items.map(b => h`<li>${pic(b)}<div>${words(b)}</div>${act(b)}</li>`)}</ul>${r.total > r.items.length ? h`<p>${t('Mostrati {a} di {n}. Aggiungi una parola alla ricerca.', { a: count(r.items.length), n: count(r.total) })}</p>` : ''}` : h`<p>${t('Nessun titolo trovato.')}</p>`);
  $$('[data-chiedi]', el).forEach(b => b.onclick = () => send({ libro_id: +b.dataset.chiedi }, b));
}

async function start() {
  // the code goes in a cookie of this page alone: it does not stay in the address
  const code = location.hash.slice(1);
  try {
    if (code) { history.replaceState(null, '', location.pathname); await api('POST', '/borrower/enter', { codice: code }); }
    await setLocale((await get('/borrower')).lingua || 'it');
    await draw();
  } catch (e) {
    if (e.status !== 401) throw e;
    await setLocale(e.data?.lingua || 'it');
    put(el, h`<div class="vuoto"><h1>${e.data?.nome || t('La biblioteca di casa')}</h1><p>${t('Il collegamento non è più valido.')} ${t('Per averne un altro serve chiederlo al proprietario della biblioteca.')}</p></div>`);
  }
}
start().catch(e => put(el, h`<div class="vuoto"><h1>Pinakes</h1><p>${e.message}</p></div>`));
