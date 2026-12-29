// The queue belongs to the desktop window, not to the current page.
import { $, api, checkbox, count, fail, get, h, icon, inside, mini, plural, put, t, toast } from './lib.js';

let job, panel, refresh, startup = 0;
const sleep = ms => new Promise(resolve => setTimeout(resolve, ms));
const available = (q, opts) => q.items.filter(b => (!b.desiderio || opts.desideri) && (opts.copertina && b.copertina || opts.descrizione && b.descrizione));
const title = () => t('Descrizioni e copertine');
const totals = j => t('Descrizioni aggiunte: {d} · Copertine aggiunte: {c}', { d: count(j.text), c: count(j.art) });

export function fillStatus() {
  const running = job && !job.done;
  const progress = running ? job.paused ? t('In pausa') : t('{n} di {m}', { n: count(job.index), m: count(job.rows.length) }) : '';
  const menu = $('#side a[href="#/sistemare"] small');
  if (menu) menu.textContent = progress || t('Doppioni e dati mancanti');
}

export function resetFill() {
  startup++;
  job = panel = refresh = null;
  fillStatus();
}

export async function autoFill(s) {
  if (inside.is) return;
  const token = ++startup;
  const automatic = s.completa_automatico === '1';
  if (!automatic && job?.opts.automatico && !job.done) {
    job.stop = true;
    job.paused = false;
  }
  if (!automatic || job && !job.done) return;
  const q = await get('/books/missing-media');
  if (token !== startup || job && !job.done) return;
  const key = 'pinakes-media-' + q.profilo;
  if (localStorage.getItem(key) === q.oggi) return;
  const opts = { automatico: true, descrizione: true, copertina: true, desideri: false };
  if (!available(q, opts).length) return;
  localStorage.setItem(key, q.oggi);
  toast(t('Recupero in corso. Puoi seguirlo in «Da sistemare».'));
  begin(q, opts, key + '-ultimo');
}

function begin(q, opts, cursor) {
  if (job && !job.done) return;
  let rows = available(q, opts);
  if (!rows.length) return;
  // After an interrupted automatic run, start beyond the last processed ID.
  // This keeps a long list of unidentifiable books from starving new arrivals.
  if (cursor) {
    const last = Number(localStorage.getItem(cursor));
    const at = rows.findIndex(b => b.id > last);
    if (at > 0) rows = rows.slice(at).concat(rows.slice(0, at));
  }
  job = { rows, opts, cursor, profile: q.profilo, index: 0, text: 0, art: 0, misses: 0, results: [], wait: 0 };
  fillStatus();
  draw();
  const current = job;
  run(current).catch(e => {
    if (current !== job) return;
    current.stop = current.done = true;
    fillStatus();
    draw();
    fail(e);
  });
}

async function run(j) {
  let next = 0, attempts = 0, failures = 0;
  while (j === job && !j.stop && j.index < j.rows.length) {
    if (j.paused || Date.now() < next) {
      await sleep(250);
      if (j === job && j.wait) {
        j.wait = Math.max(0, Math.ceil((next - Date.now()) / 1000));
        update();
      }
      continue;
    }
    const row = j.rows[j.index];
    let r;
    try {
      r = await api('POST', '/books/' + row.id + '/fill-media', { ...j.opts, profilo: j.profile });
      if (j !== job) return;
      if (r.descrizione) j.text++;
      if (r.copertina) { j.art++; r.stamp = Date.now(); }
    } catch (e) {
      if (j !== job) return;
      if (e.status === 429 && attempts++ < 3) {
        j.wait = Math.min(300, Math.max(1, Number(e.data?.attesa) || 60));
        next = Date.now() + j.wait * 1000;
        update();
        continue;
      }
      r = { id: row.id, errore: true, incompleto: true, message: e.message, unavailable: !e.status || e.status >= 500 || e.status === 429 };
    }
    attempts = 0;
    next = Date.now() + (r.attesa || 1000);
    j.index++;
    if (j.cursor) {
      try { localStorage.setItem(j.cursor, String(row.id)); } catch { j.cursor = null; }
    }
    if (r.incompleto) j.misses++;
    j.results.push(r);
    failures = r.unavailable || r.errore && !r.message && !r.copertina && !r.descrizione ? failures + 1 : 0;
    if (failures >= 6 && j.index < j.rows.length) {
      failures = 0;
      j.paused = true;
      j.offline = true;
    }
    update();
  }
  if (job !== j) return;
  j.done = true;
  if (j.cursor && !j.stop) localStorage.removeItem(j.cursor);
  fillStatus();
  if (panel?.isConnected && !document.querySelector('dialog[open]')) await refresh();
  else { draw(); toast(totals(j)); }
}

function report(j) {
  const box = $('[data-lista]', panel);
  const rows = [...j.results].sort((a, b) => Number(b.incompleto) - Number(a.incompleto));
  let limit = 0;
  const more = $('[data-altri]', panel);
  const append = () => {
    const part = rows.slice(limit, limit + 50);
    for (const r of part) {
      const labels = [];
      if (r.descrizione) labels.push([t('Descrizione'), r.fonte_descrizione].filter(Boolean).join(' · '));
      if (r.copertina) labels.push([t('Copertina'), r.fonte_copertina].filter(Boolean).join(' · '));
      if (r.incompleto) labels.push(r.message || (r.errore ? t('Servizio non disponibile') : r.ambiguo ? t('Da ricontrollare') : r.copertina ? t('Senza descrizione') : r.descrizione ? t('Senza copertina') : t('Nessun risultato')));
      box.append(put(document.createElement('li'), h`<a href="#/libro/${r.id}">${r.copertina ? mini({ id: r.id, copertina: r.stamp }) : ''}${r.titolo || '#' + r.id}</a><span>${labels.join(' / ') || t('Fatto')}</span>`));
    }
    limit += part.length;
    more.hidden = limit >= rows.length;
  };
  more.onclick = append;
  append();
}

function update() {
  fillStatus();
  if (!panel || !job || job.done || !$('progress', panel)) return;
  const j = job;
  $('progress', panel).value = j.index;
  $('[data-fase]', panel).textContent = j.stop ? t('Arresto in corso…') : j.offline ? t('Servizio non disponibile') : j.paused ? t('In pausa') : j.wait ? plural(j.wait, 'I cataloghi hanno limitato le richieste: la ricerca riprende tra {n} secondo.', 'I cataloghi hanno limitato le richieste: la ricerca riprende tra {n} secondi.') : t('{n} di {m}', { n: count(j.index), m: count(j.rows.length) });
  $('[data-bilancio]', panel).textContent = totals(j);
  const pause = $('[data-pausa]', panel);
  pause.textContent = j.paused ? t('Riprendi') : t('Pausa');
  pause.disabled = $('[data-ferma]', panel).disabled = !!j.stop;
}

function draw() {
  if (!panel) return;
  const j = job, active = j && !j.done;
  const form = $('form', panel), status = $('[data-lavoro]', panel);
  form.hidden = !!active;
  for (const b of panel.parentElement.querySelectorAll('#completa,#ancora')) b.disabled = !!active;
  if (!j) return;
  if (active) {
    put(status, h`<div class="azioni"><strong data-fase role="status"></strong>
      <button class="b" data-pausa type="button"></button><button class="link" data-ferma type="button">${t('Ferma')}</button></div>
      <progress aria-label="${t('Avanzamento')}" max="${j.rows.length}" value="${j.index}"></progress><p data-bilancio></p>`);
    $('[data-pausa]', panel).onclick = () => { j.offline = false; j.paused = !j.paused; update(); };
    $('[data-ferma]', panel).onclick = () => { j.stop = true; update(); };
    update();
  } else {
    put(status, h`<details><summary>${j.stop ? t('Interrotto') : t('Fatto')} · ${totals(j)} · ${t('Da completare: {n}', { n: count(j.misses + j.rows.length - j.index) })}</summary>
      <ul data-lista></ul><button class="link" data-altri type="button">${t('Mostra altri')}</button></details>`);
    report(j);
  }
}

export function fillPanel(el, q, reload) {
  const root = $('[data-recupero]', el);
  panel = root;
  el.dispose = () => { if (panel === root) panel = refresh = null; };
  if (!panel) return;
  refresh = reload;
  if (job && job.profile !== q.profilo) job = null;
  if (!q.items.length && !job) { panel.hidden = true; return; }
  put(panel, h`<h2>${title()}</h2>
    <p>${t('La ricerca nei cataloghi attivi riguarda solo i dati mancanti. Puoi continuare a usare Pinakes.')}</p>
    <div data-lavoro></div>
    <form><div class="azioni">
      ${[['descrizione', t('Descrizioni')], ['copertina', t('Copertine')]].map(([k, label]) => h`<label class="check"><input type="checkbox" name="${k}" checked> ${label} <b data-tipo="${k}"></b></label>`)}
      ${q.items.some(x => x.desiderio) ? checkbox('desideri', t('Includi i desideri'), !!job?.opts.desideri) : ''}
    </div><div class="azioni"><span data-numero></span><button class="b p" type="submit">${icon('rete')}${t('Cerca in tutti i libri')}</button></div></form>`);
  const f = $('form', panel);
  const opts = () => ({ descrizione: f.elements.descrizione.checked, copertina: f.elements.copertina.checked, desideri: !!f.elements.desideri?.checked });
  const countRows = () => {
    const selected = opts();
    for (const k of ['descrizione', 'copertina']) {
      const n = q.items.filter(x => x[k] && (selected.desideri || !x.desiderio)).length;
      $('[data-tipo=' + k + ']', f).textContent = count(n);
      f.elements[k].disabled = !n;
    }
    const n = available(q, selected).length;
    $('button', f).disabled = !n;
    $('[data-numero]', f).textContent = t('Da completare: {n}', { n: count(n) });
  };
  f.onchange = countRows;
  f.onsubmit = e => { e.preventDefault(); begin(q, opts()); };
  countRows();
  draw();
  if (!q.items.length) f.hidden = true;
}
