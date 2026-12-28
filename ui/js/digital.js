// The files one reads or listens to: with an item, copied into the library or left where they are.
import { complete } from './books.js';
import { listen, resume } from './player.js';
import { sentTo, wireSend } from './ereaders.js';
import { $, $$, api, ask, call, checkbox, count, day, fail, field, h, icon, inside, kindName, locale, native, put, save, sure, t, toast, upload } from './lib.js';

/** What the program takes in: the endings, for the window that chooses. */
export const KINDS = ['epub', 'pdf', 'mobi', 'azw', 'azw3', 'cbz', 'cbr', 'fb2', 'mp3', 'm4b', 'm4a', 'ogg', 'flac', 'wav', 'aac'];
export const ACCEPT = KINDS.map(k => '.' + k).join(',');
export const weight = n => n >= 1073741824 ? `${count(Math.round(n / 107374182.4) / 10)} GB` : n < 1048576 ? `${count(Math.max(1, Math.round(n / 1024)))} KB` : `${count(Math.round(n / 104857.6) / 10)} MB`;
export const long = s => { const m = Math.round(s / 60); return m < 60 ? t('{n} min', { n: count(m) }) : t('{o} h {n} min', { o: count(Math.floor(m / 60)), n: m % 60 }); };
export const percent = x => new Intl.NumberFormat(locale, { style: 'percent' }).format(x);

/** Carries a file into the library a piece at a time, however large; gives the number by which it is called there. */
export async function carry(file, tell) {
  const PIECE = 8 << 20, { id } = await api('POST', '/digital/arrivals');
  try {
    for (let at = 0; at < file.size; at += PIECE) { tell?.(at / file.size); await upload(`/digital/arrivals/${id}?da=${at}`, file.slice(at, at + PIECE)); }
  } catch (e) { api('DELETE', '/digital/arrivals/' + id).catch(() => {}); throw e; }
  return id;
}

export const line = f => [f.formato.toUpperCase(), weight(f.dimensione), f.durata && long(f.durata), f.fatto > 0 && t('letto: {n}', { n: percent(f.fatto) }), f.letto_il && t('aperto il {d}', { d: day(f.letto_il) })].filter(Boolean).join(' · ');
/** Said beside a file that cannot be read here. */
export const cannot = f => f.da_confermare ? t('Collegato in un’altra biblioteca: scegli di nuovo il file su questo computer.') : f.manca ? t('File non trovato: è stato spostato o il disco non è collegato.') : f.protetto ? t('Protetto da DRM: si apre solo con il programma del venditore.') : f.si_legge === false && !f.ascolto ? t('Formato non leggibile qui: si apre con un altro programma.') : '';
/** With more than one recording, one button to go on from where one was. */
const goOn = b => { const v = (b.digitali ?? []).filter(f => f.ascolto), f = v.length > 1 && resume(b); return f ? h`<p class="riprendi"><button type="button" class="b p" data-riprendi="${f.id}">${icon('cuffie')}${v.some(x => x.fatto > 0) ? t('Riprendi l’ascolto') : t('Ascolta')}</button> <small>${f.nome}</small></p>` : ''; };
export const files = (b, more) => h`${goOn(b)}<ul class="righe">${(b.digitali ?? []).map(f => h`<li data-file="${f.id}"><div><b>${f.nome}</b><br><small>${line(f)}</small>${f.percorso ? h`<br><small class="indirizzo">${f.percorso}</small>` : ''}${cannot(f) ? h`<br><small>${cannot(f)}</small>` : ''}</div><div class="azioni">${f.si_legge && !f.manca ? h`<a class="b" href="#/leggi/${f.id}" aria-label="${f.fatto > 0 ? t('Continua a leggere') : t('Leggi')}: ${f.nome}">${f.fatto > 0 ? t('Continua') : t('Leggi')}</a>` : ''}${f.ascolto && !f.manca && !f.da_confermare && !f.protetto ? h`<button type="button" class="b" data-dig="ascolta" aria-label="${f.fatto > 0 && f.fatto < 0.995 ? t('Continua ad ascoltare') : t('Ascolta')}: ${f.nome}">${f.fatto > 0 && f.fatto < 0.995 ? t('Continua') : t('Ascolta')}</button>` : ''}${native && !f.manca && !f.da_confermare ? h`<button type="button" class="b" data-dig="apri" aria-label="${t('Apri con un altro programma')}: ${f.nome}" title="${t('Apri con un altro programma')}">${t('Apri')}</button>` : ''}${f.manca || f.da_confermare ? '' : h`<button type="button" class="b ico" data-dig="salva" aria-label="${t('Salva una copia')}: ${f.nome}" title="${t('Salva una copia')}">${icon('file')}</button>`}${more?.(f) ?? ''}</div></li>`)}</ul>`;
const tools = f => h`${native && f.collegato && (f.manca || f.da_confermare) ? h`<button type="button" class="b" data-dig="scegli" aria-label="${t('Scegli il file')}: ${f.nome}">${t('Scegli il file')}</button>` : ''}${f.collegato && !f.manca && !f.da_confermare ? h`<button type="button" class="b" data-dig="tieni" aria-label="${t('Copia nella biblioteca')}: ${f.nome}">${t('Copia nella biblioteca')}</button>` : ''}${f.manca || f.da_confermare ? '' : h`<a class="b" href="#/libro/${f.libro_id}/file/${f.id}" aria-label="${t('Dati e strumenti')}: ${f.nome}">${t('Dati e strumenti')}</a>`}<button type="button" class="b ico" data-dig="nome" aria-label="${t('Cambia nome')}: ${f.nome}" title="${t('Cambia nome')}">${icon('matita')}</button><button type="button" class="b ico" data-dig="togli" aria-label="${t('Togli')}: ${f.nome}" title="${t('Togli')}">${icon('cestino')}</button>`;
export const digitalSection = b => h`<section class="blocco" id="digitali"><div class="testa"><h2>${t('File da leggere e ascoltare')}</h2><div class="azioni">${native ? h`<button type="button" class="b" id="copia-file">${icon('piu')}${t('Aggiungi un file')}</button><button type="button" class="b q" id="collega-file">${t('Collega senza copiare')}</button>` : h`<label class="b">${icon('piu')}${t('Aggiungi un file')}<input type="file" class="sr" multiple accept="${ACCEPT}"></label>`}${!inside.is && b.digitali.some(f => !f.ascolto) ? h`<button type="button" class="b" id="invia">${t('Invia a un lettore')}</button>` : ''}</div></div>
  ${b.digitali.length ? files(b, tools) : h`<p>${t('Nessun file. Formati: EPUB, PDF, MOBI, AZW3, CBZ, CBR, FB2 e audio.')}</p>`}${sentTo(b)}<p role="status" id="arrivo"></p></section>`;

export function wireDigital(el, b, redraw) {
  const act = {
    ascolta: f => listen(b, f.id).catch(fail),
    apri: f => call('open_digital', { id: f.id }).catch(e => fail(new Error(t(String(e.message ?? e))))),
    salva: f => save(`/digital/${f.id}/file`).catch(fail),
    scegli: async f => { const [percorso] = await call('choose_files', { kinds: [f.formato] }); if (percorso) api('POST', `/digital/${f.id}/link`, { percorso }).then(() => { toast(t('Salvato.')); redraw(); }, fail); },
    tieni: f => api('POST', `/digital/${f.id}/keep`).then(() => { toast(t('File aggiunto.')); redraw(); }, fail),
    nome: async f => { if (await ask({ title: t('Nome del file'), body: field('nome', t('Nome'), f.nome), submit: v => api('PUT', `/digital/${f.id}`, v) })) redraw(); },
    togli: async f => {
      const what = f.collegato ? t('Il file originale non viene toccato. Vengono eliminati il collegamento e il punto di lettura.') : t('Il file viene tolto dalla biblioteca. Si recupera solo ripristinando una copia precedente.');
      if (await sure(t('Togliere «{t}»?', { t: f.nome }), what, t('Togli'))) api('DELETE', `/digital/${f.id}`).then(redraw, fail);
    },
  };
  $$('[data-dig]', el).forEach(x => { x.onclick = () => act[x.dataset.dig](b.digitali.find(f => f.id == x.closest('[data-file]').dataset.file)); });
  $('[data-riprendi]', el)?.addEventListener('click', e => listen(b, +e.currentTarget.dataset.riprendi).catch(fail));
  // what was heard has moved the bookmark: the page of the item says it, unless somebody is writing in it
  if (redraw) { const heard = () => { if (!el.isConnected) removeEventListener('ascolto', heard); else if (!$('dialog[open]')) redraw(); }; addEventListener('ascolto', heard); }
  const box = $('#digitali', el);
  if (!box) return;
  wireSend(box, b, redraw);
  const bring = async (list, name, one) => {
    const wrong = [], at = $('#arrivo', box); let n = 0;
    for (const f of list) { try { await one(f, p => { at.textContent = t('Copia in corso: {n}', { n: name(f) }) + (p ? ' ' + percent(p) : ''); }); n++; } catch (x) { wrong.push(`${name(f)}: ${x.message}`); } }
    at.textContent = '';
    if (wrong.length) toast(wrong.join(' '), true);
    if (n) { toast(n === 1 ? t('File aggiunto.') : t('File aggiunti: {n}', { n: count(n) })); redraw(); }
  };
  const choose = async collega => bring(await call('choose_files', { kinds: KINDS }), p => p.split(/[/\\]/).pop(), (percorso, tell) => { tell(0); return api('POST', '/digital', { libro_id: b.id, percorso, collega }); });
  $('#copia-file', box)?.addEventListener('click', () => choose(false).catch(fail));
  $('#collega-file', box)?.addEventListener('click', () => choose(true).catch(fail));
  $('input[type=file]', box)?.addEventListener('change', e => bring([...e.target.files], f => f.name, async (f, tell) => api('POST', '/digital', { libro_id: b.id, arrivo: await carry(f, tell), nome: f.name })));
}

// ---- items made from files -------------------------------------------------------
/** A file that has been read: what it would be in the library, and what is already here. */
const people = b => (b.autori ?? []).filter(a => a.ruolo === 'principale').map(a => a.nome).join(', ');
export const proposal = (p, i, extra = '') => {
  const b = p.libro, same = p.gia[0], file = same?.perche === 'file';
  const facts = [b.editori?.[0]?.nome, b.anno_pubblicazione, b.collana && [b.collana, b.numero_serie].filter(Boolean).join(' '), b.isbn13 ?? b.isbn10].filter(Boolean).join(' · ');
  return h`<li data-file data-i="${i}">${p.anteprima ? h`<img class="miniatura" src="${p.anteprima}" alt="">` : h`<span class="miniatura vuota" aria-hidden="true">${icon('foglio')}</span>`}
    <div><b>${b.titolo}</b>${people(b) ? h`<br>${people(b)}` : ''}<br><small>${[kindName(b.tipo_media ?? 'libro'), facts].filter(Boolean).join(' · ')}</small><br><small>${[p.nome, p.formato.toUpperCase(), weight(p.dimensione), p.durata && long(p.durata)].filter(Boolean).join(' · ')}</small>${p.protetto ? h`<br><small>${cannot(p)}</small>` : ''}${extra}
      ${same ? h`<p class="avviso">${file ? t('Questo file è già nella biblioteca:') : t('Titolo già presente:')} <a href="#/libro/${same.id}">${same.titolo}</a></p>` : ''}</div>
    <div class="azioni">${same && !file && p.formato !== 'opf' ? h`<button type="button" class="b p" data-allega aria-label="${t('Aggiungi alla scheda esistente')}: ${b.titolo}">${t('Aggiungi alla scheda esistente')}</button>` : ''}<button type="button" class="b ${same ? '' : 'p'}" data-crea aria-label="${same ? t('Crea una nuova scheda') : t('Aggiungi')}: ${b.titolo}">${same ? t('Crea una nuova scheda') : t('Aggiungi')}</button><button type="button" class="b ico" data-scarta aria-label="${t('Ignora')}: ${b.titolo}" title="${t('Ignora')}">${icon('x')}</button></div></li>`;
};

/** Files dropped anywhere on the window wait here for the page that shows them. */
const coming = [];
// what was read waits with them: the page left for an item and opened again shows it, and whoever is still reading draws the page on the screen
const waiting = [], unread = [];
let onScreen = null;
const known = f => [...KINDS, 'opf'].includes(f.name.split('.').pop().toLowerCase());
document.addEventListener('dragover', e => { if (e.dataTransfer?.types.includes('Files')) e.preventDefault(); });
// before the pages: a photograph or a list is theirs, a book is not
document.addEventListener('drop', e => {
  const list = [...e.dataTransfer?.files ?? []].filter(known);
  if (!list.length || document.querySelector('dialog[open]')) return;
  e.preventDefault(); e.stopPropagation();
  $$('.sopra').forEach(x => x.classList.remove('sopra'));
  const box = $('#digitali input[type=file]');
  if (e.target.closest?.('#digitali') && box) { box.files = e.dataTransfer.files; box.dispatchEvent(new Event('change')); return; }
  coming.push(...list);
  if (location.hash.startsWith('#/aggiungi/file')) dispatchEvent(new Event('file-in-arrivo')); else location.hash = '#/aggiungi/file';
}, true);

export async function fromFiles(el) {
  put(el, h`<div class="testa"><div><h1>${t('Aggiungi da file digitali')}</h1><p>${t('Titolo, autori, ISBN, collana, lingua e copertina vengono letti dai file. I titoli già presenti vengono segnalati prima di aggiungere.')}</p></div></div>
    <label class="carica" id="porta"><input type="file" class="sr" multiple accept="${ACCEPT},.opf"><b>${t('Scegli i file')}</b>${t('oppure trascinali qui')}<small>EPUB, PDF, MOBI, AZW3, CBZ, CBR, FB2, OPF, MP3, M4B</small></label>
    <p role="status" id="leggo"></p><div id="errori"></div>
    <section class="sez" id="proposte" hidden><div class="testa"><h2></h2><div class="azioni"><button type="button" class="b p" id="tutte"></button></div></div>${checkbox('completa', t('Completa i dati mancanti dai cataloghi'), true)}<ul class="righe"></ul></section>
    <section class="sez" id="aggiunte" hidden><h2>${t('Schede aggiunte')}</h2><ul class="righe"></ul></section>`);
  const list = waiting, wrong = unread, box = $('#proposte', el), say = $('#leggo', el);
  // with nothing left to decide, what could not be read is not said again
  if (!list.some(Boolean)) list.length = wrong.length = 0;
  const fresh = () => list.filter(p => p && !p.gia.length);
  const draw = () => onScreen?.();
  const paint = () => {
    const n = list.filter(Boolean).length, all = fresh().length;
    box.hidden = !n;
    $('h2', box).textContent = t('File letti: {n}', { n: count(n) });
    $('#tutte', box).hidden = all < 2; $('#tutte', box).textContent = t('Aggiungi le nuove schede: {n}', { n: count(all) });
    put($('ul', box), list.map((p, i) => p ? proposal(p, i, p.errore ? h`<p class="avviso male">${p.errore}</p>` : '') : ''));
    put($('#errori', el), wrong.length ? h`<details class="avviso male" open><summary>${t('File non letti: {n}', { n: count(wrong.length) })}</summary><ul>${wrong.map(x => h`<li>${x}</li>`)}</ul></details>` : '');
  };
  onScreen = paint; el.dispose = () => { if (onScreen === paint) onScreen = null; };
  paint();
  const added = b => { const s = $('#aggiunte', el); s.hidden = false; $('ul', s).append(...put(document.createElement('ul'), h`<li><a href="#/libro/${b.id}">${b.titolo}</a></li>`).children); };
  const body = p => ({ arrivo: p.arrivo, nome: p.nome });
  const make = async p => { const b = await api('POST', '/digital/new', body(p)); list[list.indexOf(p)] = null; added(b); return b.id; };
  const more = async ids => { if (ids.length && $('[name=completa]', el).checked) await complete(ids, true); };
  let busy = false;
  const read = async () => {
    if (busy) return;
    busy = true;
    while (coming.length && el.isConnected) {
      const f = coming.shift();
      try {
        const arrivo = await carry(f, p => { say.textContent = t('Lettura in corso: {n}', { n: f.name }) + (p ? ' ' + percent(p) : ''); });
        try { list.push({ ...await api('POST', '/digital/read', { arrivo, nome: f.name }), arrivo }); } catch (x) { api('DELETE', '/digital/arrivals/' + arrivo).catch(() => {}); throw x; }
      } catch (x) { wrong.push(`${f.name}: ${x.message}`); }
      draw();
    }
    busy = false; say.textContent = '';
  };
  $('input[type=file]', el).onchange = e => { coming.push(...e.target.files); e.target.value = ''; read(); };
  let seen = false;
  const again = () => { if (el.isConnected) { seen = true; read(); } else if (seen || !location.hash.startsWith('#/aggiungi/file')) removeEventListener('file-in-arrivo', again); else setTimeout(again, 50); };
  addEventListener('file-in-arrivo', again);
  $('#tutte', box).onclick = async e => {
    const b = e.currentTarget, ids = []; b.disabled = true;
    // two files of the same new book become one item with both
    for (const p of fresh()) {
      try {
        const now = await api('POST', '/digital/read', body(p));
        if (now.gia[0]?.perche === 'libro' && ids.includes(now.gia[0].id) && p.formato !== 'opf') { await api('POST', '/digital', { libro_id: now.gia[0].id, ...body(p) }); list[list.indexOf(p)] = null; } else if (now.gia.length) p.gia = now.gia; else ids.push(await make(p));
        delete p.errore;
        // refused, it is still a file that was read: it stays with the reason, to be tried again or ignored
      } catch (x) { p.errore = x.message; }
      draw();
    }
    b.disabled = false; toast(t('Schede aggiunte: {n}', { n: count(ids.length) }));
    // the button goes when nothing new is left: focus goes to what it made, or to what is left to decide
    if (b.hidden) (ids.length ? $('#aggiunte li:last-child a', el) : $('ul button', box))?.focus();
    await more(ids);
  };
  $('ul', box).onclick = async e => {
    const b = e.target.closest('button'), p = b && list[b.closest('li').dataset.i];
    if (!p) return;
    b.disabled = true;
    try {
      if (b.matches('[data-scarta]')) { await api('DELETE', '/digital/arrivals/' + p.arrivo); list[list.indexOf(p)] = null; draw(); }
      else if (b.matches('[data-allega]')) { await api('POST', '/digital', { libro_id: p.gia[0].id, ...body(p) }); list[list.indexOf(p)] = null; added(p.gia[0]); toast(t('File aggiunto.')); draw(); }
      else { const id = await make(p); toast(t('Schede aggiunte: {n}', { n: count(1) })); draw(); await more([id]); }
    } catch (x) { b.disabled = false; fail(x); }
  };
  // the page is not in its place yet
  setTimeout(again);
}
