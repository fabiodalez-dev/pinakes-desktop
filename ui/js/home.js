// The library on the phones at home: the box in the settings that opens it, and the page of who comes in.
import { $, $$, api, ask, checkbox, copy, fail, field, get, h, icon, moment, put, sure, t, toast } from './lib.js';

// ---- in the settings, on the computer of the library ---------------------------
/** Another door, when a program already has this one. */
export async function askPort(n) { let r = null; await ask({ title: t('Porta'), body: field('porta', t('Porta'), n, { type: 'number', attrs: 'min="1024" max="65535"', help: t('Cambiala solo se un altro programma usa già questa.') }), submit: async v => { r = await api('PUT', '/net', v); } }); return r; }
/** What to do when it does not turn on: with the door taken, another is chosen and it is tried again. */
export const orPort = again => async e => { fail(e); if (e.data?.field === 'porta' && await askPort((await get('/net')).porta)) again(); };
/** `c`: what the page of the settings gives to each of its sections. */
export async function homeBox(el, c) {
  const draw = async s => {
    const send = (method, path, body) => api(method, '/net' + path, body).then(draw, fail);
    // the state goes in the bar of the section, read also while it is closed
    c.chip(s.accesa ? s.aperta ? t('Accesa') : t('Non riesce ad aprirsi') : '', s.aperta ? 'letto' : 'scaduto');
    put(el, h`<p>${t('Apre la biblioteca su telefoni e tablet collegati alla stessa rete, senza installare niente. Chi entra guarda soltanto. Può modificare solo dai dispositivi che scegli tu.')}</p><br>
      ${s.accesa ? h`<div class="azioni"><button type="button" class="b p" id="invita">${icon('telefono')}${t('Fai entrare un dispositivo')}</button><button type="button" class="b" id="parola">${s.password ? t('Cambia la password') : t('Scegli una password')}</button><button type="button" class="b" id="porta">${t('Porta {n}', { n: s.porta })}</button><button type="button" class="b" id="spegni">${t('Spegni')}</button></div><br>
        ${s.indirizzi.length ? h`<p>${t('Indirizzo da scrivere sul telefono:')} ${s.indirizzi.map((u, i) => h`${i ? ', ' : ''}<b class="indirizzo">${u}</b>`)}. ${s.password ? '' : t('Finché non scegli una password si entra solo con il codice QR.')}</p>` : h`<p class="avviso">${t('Questo computer non è collegato a una rete di casa.')}</p>`}
        ${s.dispositivi.length ? h`<div class="tabw"><table class="tab" id="dispositivi"><thead><tr><th>${t('Dispositivo')}</th><th>${t('Ultima visita')}</th><th>${t('Può modificare')}</th><th><span class="sr">${t('Azioni')}</span></th></tr></thead><tbody>${s.dispositivi.map(d => h`<tr data-id="${d.id}"><td><button type="button" class="link" data-nome>${d.nome}</button>${d.persona ? h`<br><small>${t('di {p}', { p: d.persona })}</small>` : ''}</td><td>${moment(d.visto)}</td><td>${d.persona ? { guarda: t('No'), presta: t('Solo i prestiti'), gestisce: t('Sì') }[d.livello] : h`<label class="check"><input type="checkbox" ${d.gestisce ? h`checked` : ''}><span class="sr">${t('{n} può modificare', { n: d.nome })}</span></label>`}</td><td><div class="azioni"><button type="button" class="b" data-via>${t('Togli')}</button></div></td></tr>`)}</tbody></table></div>` : ''}<br>
        ${checkbox('file', t('Chi guarda può anche leggere e ascoltare i file digitali'), s.file)}
        <p>${t('Se il telefono non riesce ad aprirla, controlla che il computer accetti le connessioni in entrata per Pinakes Desktop: la prima volta il sistema lo chiede.')}</p><p>${t('Funziona finché il programma è aperto. Sulla rete i dati passano in chiaro: tienila accesa a casa, non su una rete pubblica.')}</p>`
    : h`<div class="azioni"><button type="button" class="b p" id="accendi">${icon('telefono')}${t('Accendi')}</button></div>`}`);
    const on = (id, f) => $(id, el)?.addEventListener('click', f);
    const turn = () => api('PUT', '/net', { accesa: true }).then(draw, orPort(turn));
    on('#accendi', turn);
    if (s.accesa) c.instant($('[name=file]', el), file => api('PUT', '/net', { file }));
    // it is off also when what was to stay open for the programs did not open
    on('#spegni', () => api('PUT', '/net', { accesa: false }).then(draw, async e => { fail(e); draw(await get('/net')); }));
    on('#invita', async () => { await invite(); draw(await get('/net')); });
    on('#parola', async () => {
      let r = null;
      await ask({ title: t('Password per entrare'), body: field('password', t('Password'), '', { type: 'password', help: t('Almeno 8 caratteri. Lasciala vuota per entrare solo con il codice QR. Chi è già entrato resta.'), attrs: 'autocomplete="new-password"' }), submit: async v => { r = await api('PUT', '/net', v); } });
      if (r) { toast(t('Salvato.')); draw(r); }
    });
    on('#porta', async () => { const r = await askPort(s.porta); if (r) draw(r); });
    $$('#dispositivi tbody tr', el).forEach((tr, i) => {
      const d = s.dispositivi[i], at = '/devices/' + d.id;
      if (!d.persona) c.instant($('input', tr), gestisce => api('PUT', '/net' + at, { gestisce }));
      $('[data-via]', tr).onclick = async () => { if (await sure(t('Togliere «{t}»?', { t: d.nome }), t('Per rientrare gli servirà la password o un nuovo codice.'), t('Togli'))) send('DELETE', at); };
      $('[data-nome]', tr).onclick = async () => { let r = null; await ask({ title: t('Nome del dispositivo'), body: field('nome', t('Nome'), d.nome, { attrs: 'maxlength="60"' }), submit: async v => { r = await api('PUT', '/net' + at, v); } }); if (r) draw(r); };
    });
  };
  await draw(await get('/net'));
}

export const qr = c => h`<svg viewBox="-3 -3 ${c.lato + 6} ${c.lato + 6}" shape-rendering="crispEdges" aria-hidden="true"><path d="${c.disegno}"/></svg>`;
/** A link for one person, to read with their phone or to send: it opens once, within a day. */
export async function inviteTo(p) {
  if (!(await get('/net')).aperta) { toast(t('Prima accendi la biblioteca sui telefoni di casa, qui sotto.'), true); $('[data-sezione=rete]')?.click(); return; }
  await invite(p);
}
/** The code to read with a phone. It is good for one device: once that has come in, the window closes. */
async function invite(p) {
  const before = new Set((await get('/net')).dispositivi.map(d => d.id));
  const d = put(document.createElement('dialog'), h`<h2 id="dq">${p ? t('Un collegamento per {p}', { p: p.nome }) : t('Inquadra questo codice con il telefono')}</h2><div class="qr" role="img" aria-label="${t('Codice QR')}"></div>
    <p class="indirizzo"></p><div class="f" hidden><label for="reti">${t('Rete')}</label><select id="reti"></select></div>
    ${p ? h`<div class="azioni"><button type="button" class="b" data-copia>${icon('foglio')}${t('Copia il collegamento')}</button></div><br>` : checkbox('gestisce', t('Può anche aggiungere e modificare'), false)}<p role="status"></p><div class="azioni"><button type="button" class="b" data-nuovo>${t('Fai un altro codice')}</button><button type="button" class="b p" data-no>${t('Chiudi')}</button></div>`);
  d.className = 'invito'; d.setAttribute('aria-labelledby', 'dq');
  document.body.append(d);
  const pick = $('select', d); let codes = [], open = true;
  const show = () => {
    const c = codes[pick.value || 0]; if (!c) return;
    put($('.qr', d), qr(c));
    $('.indirizzo', d).textContent = c.url;
  };
  const make = async () => {
    try {
      const r = await api('POST', '/net/invite', p ? { lettore: p.id, giorno: true } : { gestisce: $('[name=gestisce]', d).checked }); codes = r.codici;
      put(pick, codes.map((c, i) => h`<option value="${i}">${new URL(c.url).hostname}</option>`)); pick.parentNode.hidden = codes.length < 2;
      $('[role=status]', d).textContent = codes.length ? p ? t('Valido una sola volta, per un giorno, dalla rete di casa e con il programma aperto. Il telefono resta poi riconosciuto.') : t('Vale per un solo dispositivo e per {n} minuti. Il telefono deve essere sulla stessa rete.', { n: r.minuti }) : t('Questo computer non è collegato a una rete di casa.');
      show();
    } catch (e) { $('[role=status]', d).textContent = e.message; }
  };
  pick.onchange = show;
  $('[data-nuovo]', d).onclick = make;
  if (p) $('[data-copia]', d).onclick = () => copy($('.indirizzo', d), t('Collegamento copiato.'));
  else $('[name=gestisce]', d).onchange = make;
  $('[data-no]', d).onclick = () => d.close();
  const closed = new Promise(ok => d.addEventListener('close', () => { open = false; d.remove(); ok(); }));
  d.showModal();
  await make();
  (async () => {
    while (open) {
      await new Promise(ok => setTimeout(ok, 1500));
      const s = open && await get('/net').catch(() => null), x = s && s.dispositivi.find(x => !before.has(x.id));
      if (x && open) { toast(t('È entrato: {n}', { n: x.nome })); d.close(); }
    }
  })();
  await closed;
  await api('DELETE', '/net/invite').catch(() => {});
}

// ---- on the phone --------------------------------------------------------------
/** The door: the code of the QR opens it by itself, the password is typed. Resolves once inside. */
export function entrance(el, said, wrong) {
  return new Promise(done => {
    put(el, h`<div class="benvenuto"><img src="logo.png" alt="Pinakes"><h1>${said.nome || t('La biblioteca di casa')}</h1>
      ${wrong ? h`<p class="avviso male" role="alert">${wrong}</p>` : ''}
      ${said.password ? h`<form novalidate>${field('password', t('Password'), '', { type: 'password', attrs: 'autocomplete="current-password"' })}${field('nome', t('Come si chiama questo dispositivo?'), '', { ph: t('Telefono di Anna'), attrs: 'maxlength="60" autocomplete="off"' })}<p class="avviso male" role="alert" hidden></p><button class="b p">${t('Entra')}</button></form>` : h`<p class="sotto">${t('Sul computer della biblioteca apri Impostazioni e premi «Fai entrare un dispositivo»: poi inquadra il codice.')}</p>`}</div>`);
    const f = $('form', el); if (!f) return;
    f.onsubmit = async e => {
      e.preventDefault();
      const b = $('button', f), say = $('[role=alert]', f); b.disabled = true; say.hidden = true;
      try { await api('POST', '/net/enter', { password: f.password.value, nome: f.nome.value }); done(); }
      catch (x) { say.textContent = x.message; say.hidden = false; b.disabled = false; f.password.select(); }
    };
  });
}
