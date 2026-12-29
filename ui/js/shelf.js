// The shelf uses the catalogue page itself, including its filters and its lazy pages.
import { $, $$, api, ask, by, count, cover, day, fail, field, get, h, icon, inside, place, put, rating, state, statesOf, t, toast } from './lib.js';
import { marks, mayMark, personal, wireMarks } from './marks.js';

import { libraryThing, wireLibraryThing } from './services.js';

let current = {}, serial = 0, unfolded = false, redrawMarks = () => {};
const change = body => api('PUT', '/browse', body);
const button = (action, label, glyph) => h`<button type="button" class="b ico" data-action="${action}" title="${label}" aria-label="${label}">${icon(glyph)}</button>`;

const where = () => { const [path, qs] = location.hash.slice(1).split('?'); return [path, new URLSearchParams(qs)]; };
const to = q => '/catalogo' + (q.size ? '?' + q : ''), sorted = q => { const u = new URLSearchParams(q); u.sort(); return u.toString(); };
/** The filters of the catalogue one asks for most: the choice, as the address says it, then its name and how many items it gives. */
const FILTERS = () => [['stato', 'in_lettura', 'segnalibro', t('In lettura'), 'lettura'], ['preferiti', '1', 'cuore', t('Preferiti'), 'preferiti']];
/** The pages of the same menu: they are places to go to, and choose nothing in the catalogue. */
const PLACES = () => [['prossimi', 'spunta', t('Prossime letture'), current.queue?.length], ['pausa', 'pausa', t('In pausa'), current.paused?.length], ['citazioni', 'foglio', t('Citazioni')], ['scopri', 'cerca', t('Scopri')]];

/** The button of the menu says what of it is on: a filter wherever else it was put on, a saved search, or the page one is at. */
function lit() {
  const btn = $('#apri-biblioteca'), [path, q] = where();
  if (!btn) return;
  const all = path === '/catalogo', saved = all && q.size && current.views?.find(([, s]) => sorted(s) === sorted(q))?.[0];
  const on = saved || (all ? FILTERS().filter(([k, v]) => q.get(k) === v).map(x => x[3]).join(', ') : ''), page = PLACES().find(([k]) => path === '/catalogo/' + k);
  btn.classList.toggle('filtra', !!on);
  page ? btn.setAttribute('aria-current', 'page') : btn.removeAttribute('aria-current');
  put(btn, h`${icon(on ? 'filtro' : page ? page[1] : 'segnalibro')}<span>${on ? h`<span class="sr">${t('Filtro attivo')}: </span>${on}` : page ? page[2] : t('Lettura')}</span>${icon('sotto')}`);
}

function paint() {
  const box = $('#biblioteca'), [path, q] = where(), c = current.counts || {};
  const link = (i, label, url, n, on) => h`<a href="#${url}" ${on ? h`aria-current="page"` : ''}>${icon(i)}<span>${label}</span>${n != null ? h`<small>${count(n)}</small>` : ''}</a>`;
  // one that is on is taken away, and what else was chosen stays; one that is off starts anew, so that it gives as many items as the menu says
  const filter = (i, label, on, off, url, n) => on ? h`<a href="#${off}" aria-current="true" title="${t('Togli il filtro')}">${icon(i)}<span>${label}</span><span class="sr">, ${t('Togli il filtro')}</span>${icon('x')}</a>` : link(i, label, url, n);
  const without = k => { const u = new URLSearchParams(q); u.delete(k); return to(u); };
  const top = box.scrollTop;
  const focused = box.contains(document.activeElement) ? document.activeElement : null;
  const href = focused?.href, forget = focused?.dataset?.forget;
  put(box, h`<h2>${t('Filtra il catalogo')}</h2>
    ${FILTERS().map(([k, v, i, label, n]) => filter(i, label, path === '/catalogo' && q.get(k) === v, without(k), `/catalogo?${k}=${v}`, c[n]))}
    ${current.views?.length ? h`<h2>${t('Ricerche salvate')}</h2>${current.views.map(([name, s], i) => h`<div class="ricerca-salvata">${filter('filtro', name, path === '/catalogo' && sorted(s) === sorted(q), '/catalogo', '/catalogo?' + new URLSearchParams(s))}<button type="button" data-forget="${i}" aria-label="${t('Rimuovi')} ${name}" title="${t('Rimuovi')}">${icon('cestino')}</button></div>`)}` : ''}
    <h2>${t('Vai a')}</h2>
    ${personal() ? PLACES().filter(([k, , , n]) => k !== 'pausa' || n).map(([k, i, label, n]) => link(i, label, '/catalogo/' + k, n, path === '/catalogo/' + k)) : ''}
    ${link('collane', t('Volumi mancanti'), '/catalogo/collane?stato=incomplete', null, path === '/catalogo/collane' && q.get('stato') === 'incomplete')}`);
  box.scrollTop = top;
  if (focused) {
    const next = href ? $$('a', box).find(a => a.href === href) : $$('[data-forget]', box).find(b => b.dataset.forget === forget);
    (next || $('#apri-biblioteca')).focus({ preventScroll: true });
  }
  for (const b of $$('[data-forget]', box)) b.onclick = async () => {
    const name = current.views[+b.dataset.forget][0];
    if (await ask({ title: t('Rimuovi'), body: h`<p>${name}</p>`, ok: t('Rimuovi'), submit: () => change({ action: 'forget', name }) })) refresh();
  };
}

async function refresh() {
  const n = ++serial;
  if (!personal()) return;
  try {
    const data = await get('/browse');
    if (n !== serial) return;
    current = data;
    paint();
    lit();
    redrawMarks();
  } catch (e) { if (n === serial) fail(e); }
}

const narrow = matchMedia('(max-width: 900px)');
function showMenu(open) {
  $('#biblioteca').hidden = !open;
  $('#apri-biblioteca').setAttribute('aria-expanded', String(open));
}
function dismiss(e) {
  const menu = $('#biblioteca');
  if (menu && !menu.hidden && !menu.contains(e.target) && !$('#apri-biblioteca').contains(e.target)) showMenu(false);
}
document.addEventListener('click', dismiss);
document.addEventListener('focusin', dismiss);
document.addEventListener('keydown', e => {
  if (!document.body.classList.contains('pieno') || $('dialog[open]')) return;
  if (e.key === 'Escape' && $('#biblioteca:not([hidden])')) {
    e.preventDefault();
    showMenu(false);
    $('#apri-biblioteca').focus();
    return;
  }
  if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'f') {
    e.preventDefault();
    $('#trova input').focus();
    $('#trova input').select();
  }
  if (e.key === 'Escape' && !e.defaultPrevented && !e.target.closest?.('input,select,details')) {
    $('.ispettore:not([hidden]) [data-action=chiudi]')?.click();
  }
});

export function desktop(front, wall) {
  document.body.classList.toggle('scaffale-aperto', wall);
  showMenu(false);
  serial++;
  redrawMarks = () => {};
  if (!front) { current = {}; return; }
  lit();
  const nav = $('#biblioteca'), toggle = $('#apri-biblioteca');
  toggle.onclick = () => {
    if (nav.hidden) {
      paint();
      if (!wall) refresh();
    }
    showMenu(nav.hidden);
  };
  nav.onclick = e => { if (e.target.closest('a')) showMenu(false); };
  // the names of the saved searches are asked once, for the button to say which of them is on
  if (wall || !current.counts) refresh();
}

const jacket = b => h`
  <a href="#/scheda/${b.id}" data-libro="${b.id}" title="${[b.titolo, by(b)].filter(Boolean).join(' · ')}">
    <span>${cover(b)}</span>
    ${b.stato_lettura === 'letto' || b.stato_lettura === 'in_lettura' ? h`<span class="segno ${b.stato_lettura}" role="img" aria-label="${t(statesOf(b.tipo_media)[b.stato_lettura])}" title="${t(statesOf(b.tipo_media)[b.stato_lettura])}">${icon(b.stato_lettura === 'letto' ? 'spunta' : 'segnalibro')}</span>` : ''}
    ${b.preferito ? h`<span class="segno cuore" role="img" aria-label="${t('Nei preferiti')}" title="${t('Nei preferiti')}">${icon('cuore')}</span>` : ''}
  </a>`;
export const jackets = books => h`<ul class="parete">${books.map(b => h`<li>${jacket(b)}</li>`)}</ul>`;

export const saveButton = () => personal() ? h`<button type="button" class="link" data-action="salva">${t('Salva ricerca')}</button>` : '';

/** On the shelf and on a phone the boxes of the filters are folded behind this one. */
export const folder = () => h`<button type="button" class="b" data-action="filtri">${icon('filtro')}${t('Filtri')}</button>`;
export function wireFolder(el) {
  const filters = $('[data-action=filtri]', el);
  const show = open => {
    filters.setAttribute('aria-expanded', String(open));
    el.classList.toggle('filtri-aperti', open);
  };
  // a choice draws the page again: the boxes stay as they were left, for the next one
  show(unfolded);
  filters.onclick = () => show(unfolded = !unfolded);
}
export const controls = () => h`<div class="comandi-parete">
  ${button('dettagli', t('Dettagli'), 'pannello')}
  <input type="range" dir="rtl" min="3" max="12" aria-label="${t('Dimensione delle copertine')}" value="${localStorage.getItem('pinakes-colonne') || '6'}">
</div>`;

export function wireWall(el, books, params, selection) {
  const panel = $('.ispettore', el), slider = $('.comandi-parete input', el);
  const save = $('[data-action=salva]', el);
  if (save) save.onclick = async () => {
    const result = await ask({ title: t('Salva ricerca'), body: field('nome', t('Nome'), params.q || '', { attrs: 'required maxlength="80"' }),
      submit: v => change({ action: 'save', name: v.nome, query: new URLSearchParams(params).toString() }) });
    if (result) { refresh(); toast(t('Salvato.')); }
  };
  if (!panel) return;
  const toggle = $('[data-action=dettagli]', el);
  const wall = $('#esito', el);
  const size = () => {
    wall.style.removeProperty('--formato');
    wall.style.setProperty('--colonne', slider.value);
    const label = t('Colonne: {n}', { n: slider.value });
    slider.title = label;
    slider.setAttribute('aria-valuetext', label);
  };
  slider.oninput = size;
  slider.onchange = () => localStorage.setItem('pinakes-colonne', slider.value);
  // Keep the old pixel preference until the reader chooses a column count.
  const pixels = Number(localStorage.getItem('pinakes-formato'));
  if ($('.parete', wall) && !localStorage.getItem('pinakes-colonne') && pixels >= 78 && pixels <= 204) {
    wall.style.setProperty('--formato', pixels + 'px');
    // The catalogue is attached only after this function returns.
    const measure = new ResizeObserver(([{ target, contentRect }]) => {
      if (!contentRect.width) return;
      measure.disconnect();
      if (wall.style.getPropertyValue('--formato')) slider.value = getComputedStyle(target).gridTemplateColumns.split(' ').length;
    });
    measure.observe($('.parete', wall));
  } else size();
  const entry = id => $(`#esito [data-libro="${id}"]`, el);
  const close = focus => {
    toggle.setAttribute('aria-pressed', 'false');
    panel.hidden = true;
    selection.open = false;
    if (focus) entry(selection.id)?.focus();
  };
  const select = (b, focus, back) => {
    if (!b) return;
    $('[aria-current]', $('#esito', el))?.removeAttribute('aria-current');
    selection.id = b.id;
    selection.open = true;
    const a = entry(b.id);
    a?.setAttribute('aria-current', 'true');
    toggle.setAttribute('aria-pressed', 'true');
    panel.hidden = false;
    const at = books.indexOf(b);
    put(panel, h`<div class="strumenti-libro"><strong>${t('Dettagli')}</strong>
      ${button('prima', t('Precedente'), 'su')}${button('dopo', t('Successivo'), 'giu')}${button('chiudi', t('Chiudi'), 'x')}</div>
      <a class="cop-grande" href="#/scheda/${b.id}" title="${b.titolo}">${cover(b, true)}</a>
      <h2>${b.titolo}</h2><p>${by(b)}</p>${mayMark(b) ? h`${b.prestate ? h`<p>${state(b)}</p>` : ''}${marks(b, personal() ? current : null)}` : h`<p>${state(b)} ${rating(b.rating)}</p>`}
      <dl>${[[t('Editore'), b.editori[0]?.nome], [t('Anno'), b.anno_pubblicazione], [t('Genere'), b.genere], [t('Posizione'), place(b)], [t('Collana'), b.collana]].filter(x => x[1]).map(([k, v]) => h`<div><dt>${k}</dt><dd>${v}</dd></div>`)}</dl>
      <a class="b p" href="#/scheda/${b.id}">${t('Apri scheda')}${icon('giu')}</a>
      ${b.descrizione ? h`<p class="testo">${b.descrizione}</p>` : ''}`);
    // after a touch the item is asked again, and only what shows it is drawn: the shelf stays as it is, also when the item no longer answers to its filters
    const wire = () => wireMarks(panel, b, async from => {
      Object.assign(b, await get('/books/' + b.id));
      if (selection.id !== b.id || panel.hidden) return;
      const top = panel.scrollTop, on = entry(b.id);
      if (on) { put(on.parentElement, jacket(b)); entry(b.id).setAttribute('aria-current', 'true'); }
      select(b, false, from);
      panel.scrollTop = top;
      await refresh();
    });
    wire();
    // the lists of what to read come after the panel: only the buttons are drawn again, and the keyboard stays on the one it was on
    redrawMarks = () => {
      const old = $('.gesti', panel), was = old?.contains(document.activeElement) && document.activeElement;
      if (!old || !el.isConnected) return;
      const key = was && (was.dataset.gesto ? `[data-gesto=${was.dataset.gesto}]` : was.dataset.stato ? `[data-stato=${was.dataset.stato}]` : was.dataset.voto ? `[data-voto="${was.dataset.voto}"]` : '[data-mezza]');
      old.replaceWith($('.gesti', put(document.createElement('div'), marks(b, personal() ? current : null))));
      wire();
      if (key) $('.gesti ' + key, panel)?.focus({ preventScroll: true });
    };
    panel.scrollTop = 0;
    for (const [which, step] of [['prima', -1], ['dopo', 1]]) {
      const btn = $(`[data-action=${which}]`, panel);
      btn.disabled = !books[at + step];
      btn.onclick = () => { select(books[at + step], false); $(`[data-action=${which}]:enabled`, panel)?.focus(); };
    }
    $('[data-action=chiudi]', panel).onclick = () => close(true);
    if (!el.isConnected) return;
    a?.scrollIntoView({ block: 'nearest' });
    if (back) { $(back, panel)?.focus({ preventScroll: true }); return; }
    if (focus || !narrow.matches) a?.focus({ preventScroll: true });
    if (narrow.matches) $('[data-action=chiudi]', panel).focus();
  };
  const restored = books.find(b => b.id === selection.id);
  if (restored && selection.open) select(restored, false);
  else {
    close(false);
    if (restored) entry(restored.id)?.setAttribute('aria-current', 'true');
    else selection.id = null;
  }
  toggle.disabled = !books.length;
  toggle.onclick = () => panel.hidden ? select(books.find(b => b.id === selection.id) ?? books[0], true) : close(true);
  wall.onclick = e => {
    const a = e.target.closest('[data-libro]');
    if (a && a.getAttribute('aria-current') && !panel.hidden) return;
    if (!a || e.ctrlKey || e.metaKey || e.shiftKey || e.altKey || !e.detail || e.detail > 1) return;
    e.preventDefault();
    select(books.find(b => b.id == a.dataset.libro), false);
  };
  el.onkeydown = e => {
    if (e.key === 'Escape' && !panel.hidden) { e.preventDefault(); close(true); return; }
    const a = e.target.closest('[data-libro]');
    if (!a) return;
    const cols = getComputedStyle(a.closest('ul')).gridTemplateColumns.split(' ').length;
    const sign = document.dir === 'rtl' ? -1 : 1;
    const step = { ArrowLeft: -sign, ArrowRight: sign, ArrowUp: -cols, ArrowDown: cols, ' ': 0 }[e.key];
    if (step === undefined) return;
    e.preventDefault();
    const b = books[books.findIndex(x => x.id == a.dataset.libro) + step];
    if (panel.hidden && step) entry(b?.id)?.focus(); else select(b, true);
  };
}

export async function personalPage(el, m, q) {
  const section = m[1], quotes = section === 'citazioni', discover = section === 'scopri', paused = section === 'pausa';
  const page = q.get('q') || '';
  const data = await get(quotes ? '/browse/quotes' : discover ? '/browse/discover' : '/browse', { q: page });
  const origin = b => b.da_file ? t('eBook') : t('Nota');
  const filter = (k, label, options) => h`<label>${label}<select name="${k}">${[['', t('Tutti')], ...options].map(([value, name]) => h`<option value="${value}" ${q.get(k) === value ? h`selected` : ''}>${name}</option>`)}</select></label>`;
  const list = quotes ? data.items.filter(b => (!q.get('anno') || b.quando.slice(0, 4) === q.get('anno')) && (!q.get('fonte') || String(b.da_file) === q.get('fonte'))) : data.items ?? (paused ? data.paused : data.queue);
  const title = { citazioni: t('Citazioni'), prossimi: t('Prossime letture'), pausa: t('In pausa'), scopri: t('Scopri') }[section];
  const empty = { citazioni: t('Nessuna citazione'), prossimi: t('Il tasto «Prossime letture», nella pagina di un libro da leggere, lo aggiunge qui.'), pausa: t('Nessuna lettura in pausa'), scopri: t('Nessun suggerimento disponibile') }[section];
  const reason = b => b.motivo === 1 ? [t('Prossimo da leggere'), b.collana, b.numero_serie].join(' · ') : b.motivo === 2 ? t('Nei preferiti') : t('In attesa da più tempo');
  const action = (name, label, b) => h`<button type="button" class="b" data-action="${name}">${label}<span class="sr"> ${b.titolo}</span></button>`;
  const actions = (b, hidden) => {
    if (hidden) return action('show', t('Mostra'), b);
    if (paused) return action('resume', t('Riprendi'), b);
    if (discover) return h`${action('add', t('Prossime letture'), b)}${action('hide', t('Nascondi'), b)}`;
    return h`${action('start', t('Inizia'), b)}${button('up', t('Sposta su') + ' ' + b.titolo, 'sopra')}${button('down', t('Sposta giù') + ' ' + b.titolo, 'sotto')}${button('remove', t('Rimuovi') + ' ' + b.titolo, 'x')}`;
  };
  const entry = (b, hidden = false) => h`<li><a href="#/scheda/${b.libro_id ?? b.id}"><span aria-hidden="true">${cover({ ...b, id: b.libro_id ?? b.id })}</span><div>
    ${quotes ? h`<blockquote>${b.testo}</blockquote>` : ''}<b>${b.titolo}</b>
    <small>${quotes ? [b.autore, b.pagina, day(b.quando), origin(b)].filter(Boolean).join(' · ') : [b.autore, discover && !hidden && reason(b)].filter(Boolean).join(' · ')}</small></div></a>
    ${quotes ? '' : h`<div class="azioni" data-id="${b.id}">${actions(b, hidden)}</div>`}</li>`;
  put(el, h`<div class="corpo taccuino"><h1>${title}</h1>${discover ? libraryThing() : ''}
    ${quotes ? h`<form class="barra"><label class="cerca">${icon('cerca')}<input type="search" aria-label="${t('Cerca')}" placeholder="${t('Cerca')}" name="q" value="${page}"></label>
      ${filter('anno', t('Anno'), [...new Set(data.items.map(b => b.quando.slice(0, 4)).concat(q.get('anno') || []).filter(Boolean))].sort().reverse().map(y => [y, y]))}
      ${filter('fonte', t('Origine'), [['0', t('Nota')], ['1', t('eBook')]])}
      <button class="b">${t('Cerca')}</button></form>${inside.is ? '' : h`<p><a class="link" href="#/aggiungi/evidenziazioni">${t('Importa le evidenziazioni da Kindle o Kobo')}</a></p>`}` : ''}
    ${list.length ? h`<ol>${list.map(b => entry(b))}</ol>` : h`<div class="vuoto"><p>${empty}</p>${section === 'prossimi' ? h`<div class="azioni"><a class="b" href="#/catalogo?stato=da_leggere">${t('Da leggere')}</a><a class="b" href="#/catalogo/scopri">${t('Scopri')}</a></div>` : ''}</div>`}
    ${data.hidden?.length ? h`<details><summary>${t('Suggerimenti nascosti')} · ${count(data.hidden.length)}</summary><ol>${data.hidden.map(b => entry(b, true))}</ol></details>` : ''}
  </div>`);
  if (discover) wireLibraryThing(el);
  if (quotes) $('form', el).onsubmit = e => { e.preventDefault(); location.hash = '/catalogo/citazioni?' + new URLSearchParams([...new FormData(e.target)].filter(([, v]) => v)); };
  else for (const [i, group] of $$('.azioni[data-id]', el).entries()) {
    if (section === 'prossimi') {
      $('[data-action=up]', group).disabled = !i;
      $('[data-action=down]', group).disabled = i === list.length - 1;
    }
    group.onclick = async e => {
      const btn = e.target.closest('button'), action = btn?.dataset.action, id = +group.dataset.id;
      if (!action) return;
      btn.disabled = true;
      try {
        if (action === 'start') await api('PUT', '/books/' + id, { stato_lettura: 'in_lettura' });
        else await change({ action, id });
        if (!el.isConnected) return;
        await personalPage(el, m, q);
        refresh();
        if (action === 'start' || action === 'resume') { location.hash = '/scheda/' + id; return; }
        const same = $('[data-id="' + id + '"]', el);
        const focus = same || $$('.azioni[data-id]', el)[Math.min(i, list.length - 2)];
        if (focus) ($('[data-action="' + action + '"]:enabled', focus) || $('button:enabled', focus))?.focus();
      } catch (err) { fail(err); } finally { btn.disabled = false; }
    };
  }
}
