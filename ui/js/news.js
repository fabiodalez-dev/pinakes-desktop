// The news as books: the feeds one follows, and the issues made of them.
import { $, $$, api, ask, checkbox, count, day, fail, field, get, h, icon, locale, moment, plural, put, save, sure, t, toast } from './lib.js';
import { weight } from './digital.js';

const LIFE = () => [...['1', '3', '7', '14', '30'].map(n => [n, plural(+n, '{n} giorno', '{n} giorni')]), ['0', t('Mai')]];
/** Monday is 1: the 5th of January 2026 was one. */
const DAYS = () => [1, 2, 3, 4, 5, 6, 7].map(n => [n, new Date(2026, 0, 4 + n).toLocaleDateString(locale, { weekday: 'long' })]);
const how = m => m === 'posta' ? t('per posta') : t('con il cavo');
const state = n => n.fatto == null ? t('Da leggere') : n.fatto >= 0.99 ? t('Letto') : t('Letto al {n}%', { n: Math.round(n.fatto * 100) });

async function send(n) {
  const { lettori } = await get(`/news/issues/${n.id}/send`);
  let got;
  await ask({
    title: t('Invia a un lettore'), ok: lettori.length ? t('Invia') : t('Chiudi'), ready: d => { if (!lettori.length) $('[data-no]', d).remove(); $$('a', d).forEach(a => { a.onclick = () => d.close(); }); },
    body: lettori.length ? h`<fieldset><legend>${t('Lettore')}</legend>${lettori.map((r, i) => h`<label class="check"><input type="radio" name="a" value="${r.id}" ${i ? '' : 'checked'}> ${r.nome} · ${how(r.modo)}</label>`)}</fieldset>` : h`<p>${t('Nessun lettore che apre gli EPUB è collegato o ha un indirizzo di posta.')} <a href="#/dispositivi">${t('Imposta i lettori')}</a></p>`,
    submit: async (_, f) => { if (lettori.length) got = { ...await api('POST', `/news/issues/${n.id}/send`, { a: $('input[name=a]:checked', f).value }), cavo: !$('input[name=a]:checked', f).value.startsWith('posta:') }; },
  });
  if (got) toast(got.cavo ? t('Copiato su {n}. Espelli il lettore prima di staccare il cavo.', { n: got.lettore }) : t('Inviato a {n}.', { n: got.lettore }));
}

export async function news(el) {
  const s = await get('/news'), again = () => news(el), some = s.fonti.length > 0, on = s.fonti.some(f => f.attiva);
  const row = f => h`<li data-fonte="${f.id}"><div><b>${f.nome}</b><br><small class="indirizzo">${f.indirizzo}</small>${f.esito ? h`<br><small>${t(f.esito)} ${t('Ultimo tentativo: {d}', { d: moment(f.quando) })}</small>` : f.attiva ? '' : h`<br><small>${t('Sospesa')}</small>`}</div>
    <div class="azioni"><button type="button" class="b" data-f="nome" aria-label="${t('Rinomina')}: ${f.nome}">${t('Rinomina')}</button><button type="button" class="b" data-f="sospendi" aria-label="${f.attiva ? t('Sospendi') : t('Riattiva')}: ${f.nome}">${f.attiva ? t('Sospendi') : t('Riattiva')}</button><button type="button" class="b" data-f="togli" aria-label="${t('Togli')}: ${f.nome}">${t('Togli')}</button></div></li>`;
  const issue = n => h`<li data-numero="${n.id}"><div><a href="#/leggi/-${n.id}"><b>${n.titolo}</b></a><br><small>${t('Articoli: {n}', { n: count(n.articoli) })} · ${weight(n.dimensione)} · ${state(n)}${n.scade ? ' · ' + t('eliminazione: {d}', { d: day(n.scade) }) : ''}</small></div>
    <div class="azioni"><a class="b p" href="#/leggi/-${n.id}" aria-label="${t('Leggi')}: ${n.titolo}, ${moment(n.quando)}">${t('Leggi')}</a><button type="button" class="b" data-n="invia" aria-label="${t('Invia a un lettore')}: ${n.titolo}, ${moment(n.quando)}">${t('Invia')}</button><button type="button" class="b" data-n="salva" aria-label="${t('Salva una copia')}: ${n.titolo}, ${moment(n.quando)}">${t('Salva una copia')}</button><button type="button" class="b ico" data-n="elimina" aria-label="${t('Elimina')}: ${n.titolo}, ${moment(n.quando)}" title="${t('Elimina')}">${icon('cestino')}</button></div></li>`;
  put(el, h`<div data-sopra="/impostazioni" class="testa"><div><h1>${t('Notizie')}</h1><p>${t('Gli articoli nuovi delle fonti scelte, raccolti in un EPUB. I numeri restano separati dai libri.')}</p></div>${on ? h`<div class="azioni"><button type="button" class="b p" id="crea">${t('Crea un numero')}</button></div>` : ''}</div>
    <p role="status" id="stato"></p>
    ${some || s.numeri.length ? h`<section id="numeri"><h2>${t('Numeri')}</h2>${s.numeri.length ? h`<ul class="righe">${s.numeri.map(issue)}</ul>` : h`<p>${t('Nessun numero.')}</p>`}</section>` : ''}
    <section class="${some ? 'sez' : ''}" id="fonti"><h2>${t('Fonti')}</h2>${some ? h`<ul class="righe">${s.fonti.map(row)}</ul>` : ''}
      <form id="nuova" class="griglia" novalidate>${field('indirizzo', t('Indirizzo del sito o del feed'), '', { ph: 'https://…', attrs: 'autocomplete="off" spellcheck="false" inputmode="url"', help: t('Feed RSS o Atom. Dall’indirizzo di un sito viene cercato il suo feed.') })}<div class="azioni"><button class="b ${some ? '' : 'p'}">${t('Aggiungi')}</button></div></form></section>
    ${some ? h`<section class="sez" id="quando"><h2>${t('Creazione e durata')}</h2><form novalidate><fieldset><legend>${t('Crea un numero in questi giorni')}</legend><div class="azioni">${DAYS().map(([n, d]) => h`<label class="check"><input type="checkbox" data-giorno="${n}" ${s.giorni.includes(n) ? 'checked' : ''}> ${d}</label>`)}</div></fieldset>
      <p><small>${t('Il numero viene creato mentre il programma è aperto. Se nel giorno scelto è chiuso, alla prima apertura.')}</small></p>
      <div class="griglia">${field('durata', t('Elimina i numeri dopo'), String(s.durata), { options: LIFE() })}</div>${checkbox('immagini', t('Includi le immagini'), s.immagini)}<div class="azioni"><button class="b">${t('Salva')}</button></div></form></section>` : ''}
    <section class="sez"><p><small>${t('Ogni articolo contiene il testo presente nel feed: alcune fonti pubblicano solo un riassunto, con il collegamento al sito. Per ogni fonte vengono presi al massimo 30 articoli, i più recenti. Le fonti ricevono richieste solo durante la creazione, non durante la lettura. Le copie di sicurezza contengono le fonti, non i numeri.')}</small></p></section>`);
  const say = $('#stato', el);
  $('#crea', el)?.addEventListener('click', async e => {
    const b = e.currentTarget; b.disabled = true; say.textContent = t('Raccolta degli articoli in corso…');
    try {
      const r = await api('POST', '/news/issues');
      if (!el.isConnected) return;
      await again();
      const bad = r.errori ? ' ' + t('Fonti senza risposta: {n}.', { n: count(r.errori) }) : '';
      $('#stato', el).textContent = (r.numero ? t('Numero creato. Articoli: {n}.', { n: count(r.articoli) }) : t('Nessun articolo nuovo.')) + bad;
    } catch (x) { fail(x); say.textContent = ''; b.disabled = false; }
  });
  $('#nuova', el).onsubmit = async e => {
    e.preventDefault();
    const f = e.target, b = $('button', f); b.disabled = true; say.textContent = t('Ricerca del feed in corso…');
    try { await api('POST', '/news/sources', { indirizzo: f.elements.indirizzo.value }); toast(t('Fonte aggiunta.')); await again(); $('#nuova input', el)?.focus(); } catch (x) { say.textContent = ''; b.disabled = false; fail(x); f.elements.indirizzo.focus(); }
  };
  $('#quando form', el)?.addEventListener('submit', async e => {
    e.preventDefault();
    const f = e.target;
    try { await api('PUT', '/news/settings', { giorni: $$('[data-giorno]:checked', f).map(x => +x.dataset.giorno), durata: f.elements.durata.value, immagini: f.elements.immagini.checked }); await again(); toast(t('Salvato.')); } catch (x) { fail(x); }
  });
  $$('[data-f]', el).forEach(b => { b.onclick = async () => {
    const f = s.fonti.find(x => x.id === +b.closest('li').dataset.fonte), at = '/news/sources/' + f.id;
    try {
      if (b.dataset.f === 'nome') { if (!await ask({ title: t('Rinomina'), body: field('nome', t('Nome'), f.nome), submit: v => api('PUT', at, { nome: v.nome }) })) return; }
      else if (b.dataset.f === 'sospendi') await api('PUT', at, { attiva: !f.attiva });
      else { if (!await sure(t('Togliere la fonte?'), t('I numeri già creati restano fino alla loro scadenza.'), t('Togli'))) return; await api('DELETE', at); }
      await again();
    } catch (x) { fail(x); }
  }; });
  $$('[data-n]', el).forEach(b => { b.onclick = async () => {
    const n = s.numeri.find(x => x.id === +b.closest('li').dataset.numero);
    try {
      if (b.dataset.n === 'invia') await send(n);
      else if (b.dataset.n === 'salva') await save(`/news/issues/${n.id}/file`);
      else if (await sure(t('Eliminare il numero?'), t('Gli articoli già raccolti non vengono ripresi nei numeri successivi.'), t('Elimina'))) { await api('DELETE', '/news/issues/' + n.id); await again(); }
    } catch (x) { fail(x); }
  }; });
}
