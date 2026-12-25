// Folders of books that are only read: what is new in them, what is missing.
import { $, api, ask, checkbox, chooseFolder, count, fail, field, get, h, icon, moment, native, put, sure, t, toast } from './lib.js';
import { complete } from './books.js';
import { proposal } from './digital.js';

/** Goes through the folders until there is nothing left to open. */
async function scan(tell) {
  const sum = { spostati: 0, troppi: false };
  let read = 0;
  for (;;) {
    const r = await api('POST', '/folders/scan');
    sum.spostati += r.spostati; sum.troppi ||= r.troppi; read += r.letti;
    if (r.finito || !r.letti || !tell(read)) return sum;
  }
}

export async function followed(el) {
  const s = await get('/folders'), list = [], ids = [];
  let more = false, busy = false;
  put(el, h`<div data-sopra="/scambio" class="testa"><div><h1>${t('Cartelle seguite')}</h1><p>${t('I nuovi file vengono proposti per la biblioteca. Nelle cartelle nessun file viene modificato, spostato o eliminato.')}</p></div><div class="azioni">${s.cartelle.length ? h`<button type="button" class="b" id="leggi">${icon('rete')}${t('Controlla adesso')}</button>` : ''}<button type="button" class="b p" id="segui">${icon('piu')}${t('Segui una cartella')}</button></div></div>
    ${s.cartelle.length ? h`<ul class="righe" id="cartelle">${s.cartelle.map((c, i) => h`<li><div><b class="indirizzo">${c.percorso}</b>${c.raggiungibile ? '' : h`<br><small>${t('Cartella non raggiungibile: il disco non è collegato o la cartella è stata spostata.')}</small>`}</div><button type="button" class="b" data-via="${i}" aria-label="${t('Non seguire più')}: ${c.percorso}">${t('Non seguire più')}</button></li>`)}</ul>` : h`<div class="vuoto"><h2>${t('Nessuna cartella seguita')}</h2><p>${t('Scegli la cartella che contiene i tuoi file digitali, anche divisa in sottocartelle.')}</p></div>`}
    <p role="status" id="stato">${s.lette ? t('Ultimo controllo: {d}', { d: moment(s.lette) }) : ''}</p>
    <section class="sez" id="nuovi" hidden><div class="testa"><h2></h2><div class="azioni"><button type="button" class="b p" id="tutte">${t('Aggiungi le nuove schede visibili')}</button></div></div>${checkbox('copia', t('Copia i file nella biblioteca'), false)}${checkbox('completa', t('Completa i dati mancanti dai cataloghi'), true)}<ul class="righe"></ul><div class="altri" hidden><button type="button" class="b">${t('Mostra altri')}</button></div></section>
    ${s.mancanti.length ? h`<section class="sez" id="mancanti"><h2>${t('File non trovati: {n}', { n: count(s.mancanti.length) })}</h2><p>${t('Le schede restano nella biblioteca. Un file che torna in una cartella seguita viene ricollegato al controllo successivo.')}</p><ul class="righe">${s.mancanti.map(f => h`<li><div><a href="#/libro/${f.libro_id}"><b>${f.titolo}</b></a><br><small class="indirizzo">${f.percorso}</small></div></li>`)}</ul></section>` : ''}
    ${s.ignorati ? h`<p class="sez">${t('File ignorati: {n}.', { n: count(s.ignorati) })} <button type="button" class="link" id="ripeti">${t('Proponili di nuovo')}</button></p>` : ''}`);
  const again = () => followed(el), box = $('#nuovi', el), say = $('#stato', el);
  let left = s.nuovi;
  const draw = () => {
    box.hidden = !left;
    $('h2', box).textContent = t('File nuovi: {n}', { n: count(left) });
    $('#tutte', box).hidden = list.filter(p => p && !p.errore && !p.gia.length).length < 2;
    $('.altri', box).hidden = !more;
    put($('ul', box), list.map((p, i) => !p ? '' : p.errore ? h`<li data-i="${i}"><div><b>${p.nome}</b><br><small>${t(p.errore)}</small><br><small class="indirizzo">${p.percorso}</small></div><button type="button" class="b ico" data-scarta aria-label="${t('Ignora')}: ${p.nome}" title="${t('Ignora')}">${icon('x')}</button></li>` : proposal(p, i, h`<br><small class="indirizzo">${p.percorso}</small>`)));
  };
  const load = async () => {
    const r = await get('/folders/new', { dopo: list.at(-1)?.percorso ?? list.last ?? '' });
    list.push(...r.items); more = r.altri; list.last = r.items.at(-1)?.percorso ?? list.last;
    draw();
  };
  const change = async cartelle => { await api('PUT', '/folders', { cartelle }); await again(); if (cartelle.length > s.cartelle.length) $('#leggi', el)?.click(); };
  const now = () => s.cartelle.map(c => c.percorso);
  $('#segui', el).onclick = async () => {
    try {
      if (!native) return void await ask({ title: t('Segui una cartella'), body: field('cartella', t('Cartella')), submit: v => change([...now(), v.cartella]) });
      const d = await chooseFolder(); if (d) await change([...now(), d]);
    } catch (x) { fail(x); }
  };
  $('#cartelle', el)?.addEventListener('click', async e => {
    const b = e.target.closest('[data-via]');
    if (b && await sure(t('Non seguire più questa cartella?'), t('I libri già aggiunti e i file restano dove sono.'), t('Non seguire più'))) change(now().filter((_, i) => i !== +b.dataset.via)).catch(fail);
  });
  $('#leggi', el)?.addEventListener('click', async e => {
    e.currentTarget.disabled = true; say.textContent = t('Controllo in corso…');
    try {
      const r = await scan(n => { say.textContent = t('Controllo in corso: {n} file letti', { n: count(n) }); return el.isConnected; });
      if (!el.isConnected) return;
      await again();
      if (r.spostati) toast(t('File spostati e ricollegati: {n}', { n: count(r.spostati) }));
      if (r.troppi) toast(t('Le cartelle contengono troppi file: scegli cartelle più piccole.'), true);
    } catch (x) { fail(x); again().catch(fail); }
  });
  $('#ripeti', el)?.addEventListener('click', () => api('DELETE', '/folders/ignore').then(again).catch(fail));
  const drop = p => { list[list.indexOf(p)] = null; left--; draw(); };
  const body = p => ({ percorso: p.percorso, collega: !$('[name=copia]', el).checked });
  const fill = async () => { const l = ids.splice(0); if (l.length && $('[name=completa]', el).checked) await complete(l, true); };
  // a book in more files is one item: what the first has made is found by the second
  const make = async p => {
    const now = await api('POST', '/digital/read', { percorso: p.percorso }), one = now.gia[0];
    if (one?.perche === 'libro' && ids.includes(one.id)) await api('POST', '/digital', { libro_id: one.id, ...body(p) });
    else if (now.gia.length && !p.gia.length) { p.gia = now.gia; return draw(); } else ids.push((await api('POST', '/digital/new', body(p))).id);
    drop(p);
  };
  $('#tutte', box).onclick = async e => {
    if (busy) return;
    const b = e.currentTarget, wrong = []; busy = b.disabled = true;
    const n = list.filter(p => p && !p.errore && !p.gia.length);
    for (const p of n) { try { await make(p); } catch (x) { wrong.push(`${p.nome}: ${x.message}`); } }
    busy = b.disabled = false;
    toast(wrong.length ? wrong.join(' ') : t('Schede aggiunte: {n}', { n: count(ids.length) }), !!wrong.length);
    await fill();
    if (el.isConnected && !list.some(Boolean) && more) load().catch(fail);
  };
  $('.altri button', box).onclick = () => load().catch(fail);
  $('ul', box).onclick = async e => {
    const b = e.target.closest('button'), p = b && list[b.closest('li').dataset.i];
    if (!p || busy) return;
    b.disabled = true;
    try {
      if (b.matches('[data-scarta]')) { await api('POST', '/folders/ignore', { percorsi: [p.percorso] }); drop(p); }
      else if (b.matches('[data-allega]')) { await api('POST', '/digital', { libro_id: p.gia[0].id, ...body(p) }); toast(t('File aggiunto.')); drop(p); }
      else { await make(p); if (ids.length) { toast(t('Schede aggiunte: {n}', { n: count(1) })); await fill(); } }
    } catch (x) { b.disabled = false; fail(x); }
  };
  if (left) await load();
}
