// The library for the programs of whoever keeps it: turned on here, with keys that read or that also write.
import { $, $$, api, ask, checkbox, copy, fail, field, get, h, icon, moment, put, save, sure, t } from './lib.js';
import { orPort } from './home.js';

export async function programsBox(el) {
  const draw = s => {
    const send = (method, path, body) => api(method, '/api' + path, body).then(draw, fail);
    put(el, h`<div class="testa"><h2>${t('Per i tuoi programmi')}</h2>${s.accesa ? h`<span class="stato letto">${t('Accesso attivo')}</span>` : ''}</div>
      <p>${t('Script e altri programmi possono leggere la biblioteca, e modificarla se la chiave lo permette. Senza una chiave non si apre niente.')}</p><br>
      <div class="azioni">${s.accesa ? h`<button type="button" class="b p" id="chiave">${icon('piu')}${t('Crea una chiave')}</button><button type="button" class="b" id="descrizione">${t('Salva la descrizione (OpenAPI)')}</button><button type="button" class="b" id="spegni-api">${t('Disattiva l’accesso')}</button>` : h`<button type="button" class="b p" id="accendi-api">${t('Attiva l’accesso')}</button>`}</div>
      ${s.accesa ? h`<br><p>${t('Indirizzo:')} <b class="indirizzo">${s.indirizzo}</b>. ${s.rete ? t('Raggiungibile dai dispositivi della rete di casa che hanno una chiave.') : t('Raggiungibile solo da questo computer. Per gli altri dispositivi va accesa anche la biblioteca sui telefoni di casa.')}</p>` : ''}
      ${s.chiavi.length ? h`<div class="tabw"><table class="tab" id="chiavi"><thead><tr><th>${t('Chiave')}</th><th>${t('Permesso')}</th><th>${t('Ultimo uso')}</th><th><span class="sr">${t('Azioni')}</span></th></tr></thead><tbody>${s.chiavi.map(k => h`<tr><td>${k.nome}</td><td>${k.scrive ? t('Lettura e scrittura') : t('Sola lettura')}</td><td>${k.visto ? moment(k.visto) : t('Mai')}</td><td><button type="button" class="b" data-revoca="${k.id}">${t('Revoca')}</button></td></tr>`)}</tbody></table></div>` : ''}`);
    const on = (id, f) => $(id, el)?.addEventListener('click', f);
    const turn = () => api('PUT', '/api', { accesa: true }).then(draw, orPort(turn));
    on('#accendi-api', turn);
    on('#spegni-api', () => send('PUT', '', { accesa: false }));
    on('#descrizione', () => save('/api/openapi.json').catch(fail));
    on('#chiave', async () => {
      let r = null;
      await ask({ title: t('Crea una chiave'), ok: t('Crea'), body: h`${field('nome', t('Nome'), '', { ph: t('Lo script dei backup'), attrs: 'maxlength="60"' })}${checkbox('scrive', t('Può anche modificare la biblioteca'), false)}`, submit: async v => { r = await api('POST', '/api/tokens', { nome: v.nome, scrive: v.scrive === 1 }); } });
      if (r) { draw(r); shown(r.nuova); }
    });
    $$('[data-revoca]', el).forEach((b, i) => b.onclick = async () => { if (await sure(t('Revocare «{t}»?', { t: s.chiavi[i].nome }), t('Il programma che la usa smette subito di funzionare.'), t('Revoca'))) send('DELETE', '/tokens/' + b.dataset.revoca); });
  };
  draw(await get('/api'));
}

/** The key is seen this once: what is kept cannot give it back. */
function shown(key) {
  const d = put(document.createElement('dialog'), h`<h2 id="dk">${t('La nuova chiave')}</h2><p>${t('Copiala adesso: non verrà più mostrata.')}</p><br><p class="indirizzo">${key}</p>
    <br><p>${t('Va inviata con ogni richiesta, nell’intestazione Authorization:')} <code>Authorization: Bearer …</code></p><div class="azioni"><button type="button" class="b" data-copia>${icon('foglio')}${t('Copia')}</button><button type="button" class="b p" data-no>${t('Chiudi')}</button></div>`);
  d.setAttribute('aria-labelledby', 'dk');
  document.body.append(d);
  $('[data-copia]', d).onclick = () => copy($('.indirizzo', d), t('Copiato.'));
  $('[data-no]', d).onclick = () => d.close();
  d.onclose = () => d.remove();
  d.showModal();
}
