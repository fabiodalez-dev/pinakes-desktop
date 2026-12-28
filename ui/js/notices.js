// What there is to say today: loans about to come back or late, things of others to give back, somebody whose turn has come,
// subscriptions at their end, issues that did not arrive. The list is worked out by the library each time it is asked; here one
// opens a notice, does what it asks for, or sets it aside. The settings choose what the system is told as well.
import { $, $$, api, call, checkbox, count, fail, field, get, h, icon, native, plural, put, t, toast, today } from './lib.js';
import { go, render } from './app.js';
import { remindDialog, renewDialog } from './loans.js';
import { lendDialog } from './rest.js';

/** What a notice asks for, kind by kind: the word on its button, and what it does. A kind that is not here has its page alone. */
const DO = {
  scadenza: [() => t('Proroga'), async n => { if (await renewDialog([await get(`/loans/${n.prestito}`)])) render(); }],
  scaduto: [() => t('Promemoria'), async n => { if (await remindDialog([await get(`/loans/${n.prestito}`)])) render(); }],
  rendere: [() => t('Segna come restituito'), async n => { await api('PUT', `/borrowed/${n.preso}`, { reso: today() }); toast(t('Restituito.')); render(); }],
  prenotazione: [n => t('Presta a {p}', { p: n.persona }), async n => { if (await lendDialog(await get(`/books/${n.libro}`), undefined, { persona: n.persona })) render(); }],
  abbonamento: [() => t('Rinnova'), async n => { await api('POST', `/periodicals/subscriptions/${n.abbonamento}/renew`); toast(t('Rinnovato: controlla date e costo.')); go('/emeroteca/abbonamenti'); }],
};

export async function notices(el, _m, q) {
  const r = await get('/notices'), all = q.get('visti') === '1', items = r.items.filter(n => all || !n.visto);
  const row = n => h`<li><a href="#${n.pagina}">${n.titolo}</a><p>${n.testo}</p>
    <div class="azioni">${DO[n.tipo] ? h`<button type="button" class="b" data-fai="${n.chiave}" aria-label="${DO[n.tipo][0](n)}: ${n.titolo}">${DO[n.tipo][0](n)}</button>` : h`<a class="b" href="#${n.pagina}" aria-label="${t('Apri')}: ${n.titolo}">${t('Apri')}</a>`}
      ${n.visto ? h`<span class="stato letto">${t('Già visto')}</span>` : h`<button type="button" class="b q" data-visto="${n.chiave}" aria-label="${t('Segna come visto')}: ${n.titolo}">${icon('spunta')}${t('Segna come visto')}</button>`}</div></li>`;
  const tab = (k, name) => h`<a class="b ${all === k ? 'p' : ''}" href="#/avvisi${k ? '?visti=1' : ''}" ${all === k ? h`aria-current="page"` : ''}>${name}</a>`;
  put(el, h`<div class="testa"><div><h1>${t('Avvisi')}</h1><p>${t('Scadenze, restituzioni e arrivi. Un avviso sparisce da solo quando non c’è più niente da fare.')}</p></div>
      <div class="azioni">${r.da_vedere ? h`<button type="button" class="b" id="tutti">${icon('spunta')}${t('Segna tutti come visti')}</button>` : ''}<a class="b" href="#/impostazioni?s=avvisi">${icon('ruota')}${t('Impostazioni degli avvisi')}</a></div></div>
    <nav class="chips" aria-label="${t('Avvisi')}">${tab(false, t('Da vedere: {n}', { n: count(r.da_vedere) }))}${tab(true, t('Tutti: {n}', { n: count(r.items.length) }))}</nav>
    ${items.length ? r.tipi.filter(k => items.some(n => n.tipo === k.id)).map(k => h`<section class="sez"><h2>${k.nome}</h2><ul class="avvisi">${items.filter(n => n.tipo === k.id).map(row)}</ul></section>`)
      : h`<div class="vuoto"><h2>${t('Nessun avviso da vedere')}</h2><p>${r.items.length ? t('Quelli già visti restano nell’elenco finché sono attuali.') : t('Scadenze, restituzioni e arrivi compaiono qui quando c’è qualcosa da fare.')}</p></div>`}`);
  const one = k => r.items.find(n => n.chiave === k), seen = b => api('POST', '/notices/seen', b).then(render, fail);
  $$('[data-fai]', el).forEach(b => { b.onclick = () => { const n = one(b.dataset.fai); b.disabled = true; DO[n.tipo][1](n).catch(fail).finally(() => { b.disabled = false; }); }; });
  $$('[data-visto]', el).forEach(b => { b.onclick = () => seen({ chiavi: [b.dataset.visto] }); });
  $('#tutti', el)?.addEventListener('click', () => seen({ tutti: true }));
}

/** The bell beside the mark: how many notices are still to be seen, which is what its page shows. */
export async function bell() {
  const b = $('#campana');
  if (!b) return;
  const n = (await get('/notices')).da_vedere, words = n ? t('Avvisi da vedere: {n}', { n: count(n) }) : t('Avvisi');
  $('.n', b).textContent = n ? count(n) : '';
  b.setAttribute('aria-label', words); b.title = words;
}

// ---- the section of the settings ---------------------------------------------------
const before = n => n ? plural(n, '{n} giorno prima', '{n} giorni prima') : t('Il giorno stesso'), DAYS = () => [0, 1, 2, 3, 5, 7, 14, 30].map(n => [n, before(n)]);
/** What happened to a notice handed to the system, with where to look when it does not show: each system keeps that elsewhere. */
function outcome(s) {
  if (!s.sent) return s.system === 'linux' && !s.ready ? t('Nessun servizio di notifiche risponde in questa sessione. Gli avvisi restano nella pagina Avvisi.') : t('Il sistema non ha accettato la notifica. Gli avvisi restano nella pagina Avvisi.');
  if (!s.own) return s.system === 'macos' ? t('Notifica inviata a nome del Terminale: questa è una versione di sviluppo, non installata.') : t('Notifica inviata a nome di Windows PowerShell: il programma non risulta installato.');
  return { macos: t('Notifica inviata. Se non compare: Impostazioni di Sistema › Notifiche › Pinakes Desktop. Con la finestra in primo piano macOS può metterla solo nel Centro notifiche.'),
    windows: t('Notifica inviata. Se non compare: Impostazioni › Sistema › Notifiche, e «Non disturbare» spento.') }[s.system] ?? t('Notifica inviata. Se non compare: le notifiche nelle impostazioni del sistema, e «Non disturbare» spento.');
}
export async function noticesBox(box, c) {
  const r = await get('/notices'), hours = Array.from({ length: 24 }, (_, i) => `${String(i).padStart(2, '0')}:00`);
  put(box, h`<p>${t('Scadenze, restituzioni e arrivi si leggono nella pagina Avvisi. Il sistema può mostrarli anche come notifiche.')} <a class="link" href="#/avvisi">${t('Apri gli avvisi')}</a></p>
    <label class="check"><input type="checkbox" name="avvisi" ${native ? '' : h`disabled aria-describedby="senza-finestra"`}> ${t('Mostra gli avvisi anche come notifiche del computer')}</label>
    ${native ? h`<p class="nota">${t('Le notifiche arrivano mentre Pinakes Desktop è aperto.')} <a class="link" href="#/impostazioni?s=icona">${t('Per riceverle anche a finestra chiusa, lascialo aperto dietro la sua icona.')}</a></p>` : h`<p class="nota" id="senza-finestra">${t('Le notifiche del sistema richiedono l’applicazione installata. Qui resta l’elenco degli avvisi.')}</p>`}
    <div role="group" aria-labelledby="avvisi-tipi"><h3 id="avvisi-tipi">${t('Quali avvisi diventano notifiche')}</h3><div class="spunte">${r.tipi.map(k => checkbox('tipo_' + k.id, k.nome, k.acceso))}</div></div>
    <div class="griglia">${field('avvisi_anticipo', t('Avvisa di una scadenza'), r.anticipo, { options: DAYS().some(d => d[0] === r.anticipo) ? DAYS() : [...DAYS(), [r.anticipo, before(r.anticipo)]].sort((a, b) => a[0] - b[0]), help: t('Vale anche per la pagina Avvisi.') })}${field('avvisi_ora', t('Notifiche a partire dalle'), r.ora, { options: (hours.includes(r.ora) ? hours : [...hours, r.ora].sort()).map(x => [x, x]), help: t('Una prenotazione pronta viene notificata subito.') })}</div>
    <div class="azioni"><button type="button" class="b" id="prova" ${native ? '' : 'disabled'}>${icon('campana')}${t('Prova una notifica')}</button></div><p id="notifica-esito" role="status"></p>`);
  const on = $('[name=avvisi]', box), say = s => { $('#notifica-esito', box).textContent = outcome(s); }, chip = () => c.chip(on.checked ? t('Attive') : '', 'letto');
  const send = (title, text) => call('notify_test', { title, text, open: t('Apri') }).then(say);
  on.checked = r.acceso && native;
  chip();
  // the first one leaves as they are turned on: that is when macOS asks whether it may show them. The choice is kept whatever the system answers
  c.instant(on, async v => { await api('PUT', '/settings', { avvisi: v ? '1' : '' }); c.s.avvisi = v ? '1' : ''; chip(); if (v) send(t('Notifiche attive'), t('Gli avvisi di Pinakes Desktop arrivano qui.')).catch(fail); else $('#notifica-esito', box).textContent = ''; });
  // every kind of today is written, on or off: one that a later version adds is not there, and starts as that version says
  for (const k of r.tipi) c.instant($(`[name=tipo_${k.id}]`, box), () => api('PUT', '/settings', { avvisi_tipi: r.tipi.map(x => ($(`[name=tipo_${x.id}]`, box).checked ? '' : '-') + x.id).join(',') }));
  for (const k of ['avvisi_anticipo', 'avvisi_ora']) c.instant($(`[name=${k}]`, box), v => api('PUT', '/settings', { [k]: v }));
  $('#prova', box).onclick = e => { const b = e.currentTarget; b.setAttribute('aria-busy', 'true'); send(t('Notifica di prova'), t('Gli avvisi di Pinakes Desktop arrivano qui.')).catch(fail).finally(() => b.removeAttribute('aria-busy')); };
}
