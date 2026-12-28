// The shelf uses the catalogue page itself, including its filters and its lazy pages.
import { $, $$, api, ask, by, count, cover, day, fail, field, get, h, icon, inside, place, put, rating, state, statesOf, t, toast } from './lib.js';

import { libraryThing, wireLibraryThing } from './services.js';

let current = {}, serial = 0;
const personal = () => !inside.is || !!inside.name;
const change = body => api('PUT', '/browse', body);
const button = (action, label, glyph) => h`<button type="button" class="b ico" data-action="${action}" title="${label}" aria-label="${label}">${icon(glyph)}</button>`;

function paint() {
  const box = $('#biblioteca'), path = location.hash.slice(1), c = current.counts || {};
  const link = (i, label, url, n) => h`<a href="#${url}" ${path === url ? h`aria-current="page"` : ''}>${icon(i)}<span>${label}</span>${n != null ? h`<small>${count(n)}</small>` : ''}</a>`;
  const top = box.scrollTop;
  const focused = box.contains(document.activeElement) ? document.activeElement : null;
  const href = focused?.href, forget = focused?.dataset?.forget;
  put(box, h`
    ${personal() ? link('cerca', t('Scopri'), '/catalogo/scopri') : ''}
    ${link('segnalibro', t('In lettura'), '/catalogo?stato=in_lettura', c.lettura)}
    ${personal() && current.paused?.length ? link('pausa', t('In pausa'), '/catalogo/pausa', current.paused.length) : ''}
    ${personal() ? link('spunta', t('Prossime letture'), '/catalogo/prossimi', current.queue?.length) : ''}
    ${link('cuore', t('Preferiti'), '/catalogo?preferiti=1', c.preferiti)}
    ${personal() ? link('foglio', t('Citazioni'), '/catalogo/citazioni') : ''}
    ${link('collane', t('Volumi mancanti'), '/catalogo/collane?stato=incomplete')}
    ${current.views?.length ? h`<h2>${t('Ricerche salvate')}</h2>${current.views.map(([name, q], i) => h`<div class="ricerca-salvata">${link('filtro', name, '/catalogo?' + new URLSearchParams(q))}<button type="button" data-forget="${i}" aria-label="${t('Rimuovi')} ${name}">${icon('x')}</button></div>`)}` : ''}`);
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
    updateButton();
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
  if (!front) { current = {}; return; }
  const nav = $('#biblioteca'), toggle = $('#apri-biblioteca');
  toggle.onclick = () => {
    if (nav.hidden) {
      paint();
      if (!wall) refresh();
    }
    showMenu(nav.hidden);
  };
  nav.onclick = e => { if (e.target.closest('a')) showMenu(false); };
  if (wall) refresh();
}

export const jackets = books => h`<ul class="parete">${books.map(b => h`<li>
  <a href="#/scheda/${b.id}" data-libro="${b.id}" title="${[b.titolo, by(b)].filter(Boolean).join(' · ')}">
    <span>${cover(b)}</span>
    ${b.stato_lettura === 'letto' || b.stato_lettura === 'in_lettura' ? h`<span class="segno ${b.stato_lettura}" role="img" aria-label="${t(statesOf(b.tipo_media)[b.stato_lettura])}" title="${t(statesOf(b.tipo_media)[b.stato_lettura])}">${icon(b.stato_lettura === 'letto' ? 'spunta' : 'segnalibro')}</span>` : ''}
  </a></li>`)}</ul>`;

export const saveButton = () => personal() ? button('salva', t('Salva ricerca'), 'segnalibro') : '';

export const controls = () => h`<div class="comandi-parete">
  ${button('filtri', t('Filtri'), 'filtro')}
  ${saveButton()}
  ${button('dettagli', t('Dettagli'), 'schede')}
  <input type="range" dir="rtl" min="3" max="12" aria-label="${t('Dimensione delle copertine')}" value="${localStorage.getItem('pinakes-colonne') || '6'}">
</div>`;

function updateButton() {
  const selected = Number($('.parete [aria-current]')?.dataset.libro);
  const pause = $('#in-pausa');
  if (pause) {
    const paused = current.paused?.some(b => b.id === selected);
    pause.setAttribute('aria-pressed', String(!!paused));
    put(pause, h`${icon(paused ? 'suona' : 'pausa')}${paused ? t('Riprendi') : t('Metti in pausa')}`);
  }
  const btn = $('#in-coda');
  if (!btn) return;
  const on = current.queue?.some(b => b.id === selected);
  btn.setAttribute('aria-pressed', String(!!on));
  put(btn, h`${icon(on ? 'meno' : 'piu')}${t('Prossime letture')}`);
}

export function wireWall(el, books, params, selection) {
  const panel = $('.ispettore', el), slider = $('.comandi-parete input', el);
  const save = $('[data-action=salva]', el);
  if (save) save.onclick = async () => {
    const result = await ask({ title: t('Salva ricerca'), body: field('nome', t('Nome'), params.q || '', { attrs: 'required maxlength="80"' }),
      submit: v => change({ action: 'save', name: v.nome, query: new URLSearchParams(params).toString() }) });
    if (result) { refresh(); toast(t('Salvato.')); }
  };
  if (!panel) return;
  const toggle = $('[data-action=dettagli]', el), filters = $('[data-action=filtri]', el);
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
  const show = open => {
    filters.setAttribute('aria-expanded', String(open));
    el.classList.toggle('filtri-aperti', open);
  };
  show(false);
  filters.onclick = () => show(!el.classList.contains('filtri-aperti'));

  const entry = id => $(`#esito [data-libro="${id}"]`, el);
  const close = focus => {
    toggle.setAttribute('aria-pressed', 'false');
    panel.hidden = true;
    selection.open = false;
    if (focus) entry(selection.id)?.focus();
  };
  const select = (b, focus) => {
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
      <h2>${b.titolo}</h2><p>${by(b)}</p><p>${state(b)} ${rating(b.rating)}</p>
      <dl>${[[t('Editore'), b.editori[0]?.nome], [t('Anno'), b.anno_pubblicazione], [t('Genere'), b.genere], [t('Posizione'), place(b)], [t('Collana'), b.collana]].filter(x => x[1]).map(([k, v]) => h`<div><dt>${k}</dt><dd>${v}</dd></div>`)}</dl>
      <a class="b p" href="#/scheda/${b.id}">${t('Apri scheda')}${icon('giu')}</a>
      ${personal() && b.stato_lettura === 'da_leggere' ? h`<button type="button" class="b" id="in-coda"></button>` : ''}
      ${personal() && b.stato_lettura === 'in_lettura' ? h`<button type="button" class="b" id="in-pausa"></button>` : ''}
      ${b.descrizione ? h`<p class="testo">${b.descrizione}</p>` : ''}`);
    updateButton();
    const add = $('#in-coda, #in-pausa', el);
    if (add) add.onclick = async () => {
      add.disabled = true;
      const [off, on] = add.id === 'in-coda' ? ['remove', 'add'] : ['resume', 'pause'];
      try { await change({ action: add.getAttribute('aria-pressed') === 'true' ? off : on, id: b.id }); await refresh(); }
      catch (e) { fail(e); } finally { add.disabled = false; }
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
  const empty = { citazioni: t('Nessuna citazione'), prossimi: t('Scegli un libro da leggere nello scaffale e aggiungilo alle prossime letture.'), pausa: t('Nessuna lettura in pausa'), scopri: t('Nessun suggerimento disponibile') }[section];
  const reason = b => b.motivo === 1 ? [t('Prossimo da leggere'), b.collana, b.numero_serie].join(' · ') : b.motivo === 2 ? t('Preferiti') : t('Ti aspettano da più tempo');
  const action = (name, label, b) => h`<button type="button" class="b" data-action="${name}">${label}<span class="sr"> ${b.titolo}</span></button>`;
  const actions = (b, hidden) => {
    if (hidden) return action('show', t('Mostra'), b);
    if (paused) return action('resume', t('Riprendi'), b);
    if (discover) return h`${action('add', t('Prossime letture'), b)}${action('hide', t('Nascondi'), b)}`;
    return h`${action('start', t('Inizia'), b)}${button('up', t('Sposta su') + ' ' + b.titolo, 'sopra')}${button('down', t('Sposta giù') + ' ' + b.titolo, 'sotto')}${button('remove', t('Rimuovi') + ' ' + b.titolo, 'x')}`;
  };
  const entry = (b, hidden = false) => h`<li><a href="#/scheda/${b.libro_id ?? b.id}"><span aria-hidden="true">${cover({ ...b, id: b.libro_id ?? b.id })}</span><div>
    ${quotes ? h`<blockquote>${b.testo}</blockquote>` : ''}<b>${b.titolo}</b>
    <small>${quotes ? [b.autore, b.pagina, day(b.quando), origin(b)].filter(Boolean).join(' · ') : discover && !hidden ? reason(b) : b.ordine_autore}</small></div></a>
    ${quotes ? '' : h`<div class="azioni" data-id="${b.id}">${actions(b, hidden)}</div>`}</li>`;
  put(el, h`<div class="corpo taccuino"><h1>${title}</h1>${discover ? libraryThing() : ''}
    ${quotes ? h`<form class="barra"><label class="cerca">${icon('cerca')}<input type="search" aria-label="${t('Cerca')}" placeholder="${t('Cerca')}" name="q" value="${page}"></label>
      ${filter('anno', t('Anno'), [...new Set(data.items.map(b => b.quando.slice(0, 4)).concat(q.get('anno') || []).filter(Boolean))].sort().reverse().map(y => [y, y]))}
      ${filter('fonte', t('Origine'), [['0', t('Nota')], ['1', t('eBook')]])}
      <button class="b">${t('Cerca')}</button></form>${inside.is ? '' : h`<p><a class="link" href="#/aggiungi/evidenziazioni">${t('Importa le evidenziazioni da Kindle o Kobo')}</a></p>`}` : ''}
    ${list.length ? h`<ol>${list.map(b => entry(b))}</ol>` : h`<p class="vuoto">${empty}</p>`}
    ${data.hidden?.length ? h`<details><summary>${t('Suggerimenti nascosti')} · ${count(data.hidden.length)}</summary><ol>${data.hidden.map(b => entry(b, true))}</ol></details>` : ''}
  </div>`);
  if (discover) wireLibraryThing(el);
  if (quotes) $('form', el).onsubmit = e => { e.preventDefault(); location.hash = '/catalogo/citazioni?' + new URLSearchParams([...new FormData(e.target)].filter(([, v]) => v)); };
  else for (const [i, group] of $$('.azioni', el).entries()) {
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
        const focus = same || $$('.azioni', el)[Math.min(i, list.length - 2)];
        if (focus) ($('[data-action="' + action + '"]:enabled', focus) || $('button:enabled', focus))?.focus();
      } catch (err) { fail(err); } finally { btn.disabled = false; }
    };
  }
}
