// Who borrows and their page: the link given to one person, and what is asked through it, to answer on the page of the loans.
import { $, $$, api, ask, checkbox, copy, count, cover, day, fail, field, get, h, icon, inside, moment, put, sure, t, toast } from './lib.js';
import { qr } from './home.js';
import { render } from './app.js';

/** The link of one person. It is shown once: later only a new one can be made, which closes the one before. */
export async function linkDialog(p) {
  const at = `/people/${p.id}/link`, s = await get(at).catch(fail), had = s?.collegamento;
  if (!s) return;
  if (!s.aperta) return void toast(t('Prima accendi la biblioteca sui telefoni di casa, nelle impostazioni.'), true);
  const d = put(document.createElement('dialog'), h`<h2 id="dq">${t('La pagina di {p}', { p: p.nome })}</h2>
    <p>${t('Un collegamento personale mostra a {p} i suoi prestiti e le scadenze, e permette di chiedere più tempo o un altro titolo. Non mostra note, prezzi, posizioni né i prestiti degli altri.', { p: p.nome })}</p>
    ${had ? h`<p>${t('Collegamento creato il {d}.', { d: moment(had.creato) })} ${had.visto ? t('Ultima visita: {d}.', { d: moment(had.visto) }) : t('Mai aperto.')}</p>` : ''}
    ${checkbox('catalogo', t('Può cercare nella collezione e chiedere un titolo in prestito'), had ? had.catalogo : true)}
    <div id="nato" hidden><div class="qr" role="img" aria-label="${t('Codice QR')}"></div><p class="indirizzo"></p><div class="f" hidden><label for="reti">${t('Rete')}</label><select id="reti"></select></div>
      <div class="azioni"><button type="button" class="b" data-copia>${icon('foglio')}${t('Copia il collegamento')}</button></div></div>
    <p role="status">${t('Funziona dalla rete di casa e con il programma aperto. Vale finché non viene revocato.')}</p>
    <div class="azioni">${had ? h`<button type="button" class="b d" data-via>${t('Revoca')}</button>` : ''}<button type="button" class="b" data-no>${t('Chiudi')}</button><button type="button" class="b p" data-crea>${had ? t('Crea un nuovo collegamento') : t('Crea il collegamento')}</button></div>`);
  d.className = 'invito'; d.setAttribute('aria-labelledby', 'dq');
  document.body.append(d);
  d.addEventListener('close', () => d.remove());
  $('[data-no]', d).onclick = () => d.close();
  $('[data-via]', d)?.addEventListener('click', async () => {
    if (!await sure(t('Revocare il collegamento?'), t('La pagina di {p} smette subito di aprirsi. Le richieste già ricevute restano.', { p: p.nome }), t('Revoca'))) return;
    try { await api('DELETE', at); toast(t('Collegamento revocato.')); d.close(); } catch (e) { fail(e); }
  });
  $('[data-crea]', d).onclick = async e => {
    const say = $('[role=status]', d), pick = $('select', d);
    // the link in use cannot be had again: asked first, saying what stops working
    if (had && !await sure(t('Creare un nuovo collegamento?'), t('Quello in uso smette subito di aprirsi: a {p} va dato il nuovo. Le richieste già ricevute restano.', { p: p.nome }), t('Crea'))) return;
    try {
      const { codici } = await api('POST', at, { catalogo: $('[name=catalogo]', d).checked });
      if (!codici.length) return void (say.textContent = t('Questo computer non è collegato a una rete di casa.'));
      const show = () => { const c = codici[pick.value || 0]; put($('.qr', d), qr(c)); $('.indirizzo', d).textContent = c.url; };
      put(pick, codici.map((c, i) => h`<option value="${i}">${new URL(c.url).hostname}</option>`));
      pick.parentNode.hidden = codici.length < 2; pick.onchange = show;
      show();
      $('#nato', d).hidden = false;
      for (const x of [e.target, $('.check', d), $('[data-via]', d)]) if (x) x.hidden = true;
      say.textContent = t('Questo collegamento compare una volta sola: copialo adesso o fallo inquadrare. Quelli creati prima non funzionano più.');
      $('[data-copia]', d).focus();
    } catch (x) { say.textContent = x.message; }
  };
  $('[data-copia]', d).onclick = () => copy($('.indirizzo', d), t('Collegamento copiato.'));
  d.showModal();
}

const said = r => r.tipo === 'proroga' ? t('{p} chiede di tenerlo fino al {d}. Scadenza attuale: {s}.', { p: r.persona, d: day(r.fino), s: day(r.data_scadenza) })
  : r.libro_id ? t('{p} lo chiede in prestito.', { p: r.persona }) : t('{p} chiede un titolo.', { p: r.persona });

/** What waits for an answer, above the loans. Nothing at all when nobody has asked. */
export async function requestsBox(el) {
  if (inside.looks) return;
  const { items } = await get('/requests');
  if (!items.length) return;
  put(el, h`<section class="blocco" id="richieste"><div class="testa"><h2>${t('Richieste')}</h2><span class="stato fuori">${count(items.length)}</span></div><ul class="letti">${items.map(r => h`<li>${r.libro_id ? cover({ ...r, id: r.libro_id }) : h`<div class="cop k1"></div>`}
    <div><b>${r.libro_id ? h`<a href="#/libro/${r.libro_id}">${r.titolo}</a>` : r.testo}</b><p>${said(r)}</p>${r.libro_id && r.testo ? h`<p>«${r.testo}»</p>` : ''}</div>
    <button type="button" class="b" data-r="${r.id}">${t('Rispondi')}</button></li>`)}</ul></section>`);
  $$('[data-r]', el).forEach(b => b.onclick = () => reply(items.find(r => r.id == b.dataset.r)));
}

async function reply(r) {
  const more = r.tipo === 'proroga', loan = !more && r.libro_id;
  const yes = more ? t('Accetta: la scadenza cambia') : loan ? t('Accetta: il prestito viene registrato') : t('Accetta');
  const done = await ask({
    title: t('Rispondi a {p}', { p: r.persona }), ok: t('Rispondi'),
    body: h`<p>${r.titolo ?? r.testo}</p>${field('accetta', t('Risposta'), 'si', { options: [['si', yes], ['no', t('Rifiuta')]] })}
      ${more || loan ? field('data_scadenza', t('Da rendere entro il'), r.fino, { type: 'date' }) : ''}
      ${field('risposta', t('Messaggio (facoltativo)'), '', { area: 1, attrs: 'maxlength="500"', help: t('Compare sulla pagina di {p}.', { p: r.persona }) })}`,
    submit: v => api('PUT', `/requests/${r.id}`, { ...v, accetta: v.accetta === 'si' }),
  });
  if (done) { toast(t('Risposta salvata.')); render(); }
}
