// What is new from the authors and the series one follows. «Segui», on the page of an author or of a series, says that the catalogues
// may be asked about them: nobody else is asked about. The page «Novità» shows what they answered, which of them were asked and when,
// and never says that it is all there is. The asking is done by the library (`core/src/releases.rs`).
import { $, $$, api, ask, count, day, fail, field, get, h, icon, inside, locale, moment, put, t, toast, undoable } from './lib.js';
import { go, render } from './app.js';
import { outside } from './services.js';
import { command } from './palette.js';

// ---- «Segui», on the page of an author and of a series ---------------------------------
/** Whether an author (`{ autore: id }`) or a series (`{ collana: id }`) is followed. A phone at home neither follows nor asks: for it there is nothing. */
export const followState = which => inside.is ? null : get('/releases/follow', which).catch(() => null);
/** The button, and beside it the way to what was found: the number is the one of the rows that page shows. */
export const followButton = f => !f ? '' : h`<button type="button" class="b" id="segui">${icon('campana')}${f.id ? t('Non seguire più') : t('Segui')}</button>${f.id ? h`<a class="b" id="novita-di" href="#/novita?seguito=${f.id}">${t('Novità')}${f.nuove ? h` <b>${count(f.nuove)}</b>` : ''}</a>` : ''}`;
/** «Non seguire più»: what was found goes with it; «Annulla» follows again from the same day, and the catalogues say the rest again. */
async function stop(id, name) {
  const was = await api('DELETE', `/releases/follow/${id}`);
  undoable(t('Non più seguito: {n}', { n: name }), [['POST', '/releases/follow', was]]);
}
/** The catalogues are asked at once about who has just been followed, behind the page. */
function first(id) {
  const at = location.hash;
  // quietly: the notice that says «Annulla» stays, and what was found is the number beside «Novità» when the page is drawn again
  api('POST', '/releases/check', { id }).then(() => { if (location.hash === at && !$('dialog[open]')) render(); }, () => { /* followed no more, or no network: the page «Novità» says how it went */ });
}
/** `what`: `{ autore_id }` or `{ collana_id }`; `name`: who or what it is, for the notice. */
export function wireFollow(el, f, what, name) {
  const b = $('#segui', el);
  if (!b || !f) return;
  b.onclick = async () => {
    b.disabled = true;
    try {
      if (f.id) await stop(f.id, name);
      else { const r = await api('POST', '/releases/follow', what); undoable(t('Seguito: {n}', { n: name }), [['DELETE', `/releases/follow/${r.id}`]]); first(r.id); }
      render();
    } catch (e) { fail(e); b.disabled = false; }
  };
}
/** On the first page, only when there is something new: the number is the one of «Nuove» on the page it leads to. */
export async function releasesLine() {
  if (inside.is) return '';
  try { const r = await get('/releases/count'); return r.nuove ? h`<p class="avviso" id="novita-seguiti"><a href="#/novita">${t('Novità di autori e collane seguiti: {n}', { n: count(r.nuove) })}</a></p>` : ''; } catch { return ''; }
}

// ---- the page ----------------------------------------------------------------------
/** A date as precise as the catalogue was: a year stays a year, and is never dressed as a day. */
const when = s => !s ? '' : s.length === 4 ? s : s.length === 7 ? new Date(s + '-15T12:00').toLocaleDateString(locale, { month: 'long', year: 'numeric' }) : day(s);
/** How it went with one catalogue, the last time. One that answered is only named. */
const how = (s, f) => ({
  spenta: t('{f}: spento nelle impostazioni', { f: s.nome }), senza_chiave: t('{f}: non interrogato, serve una chiave propria', { f: s.nome }), errore: t('{f}: non raggiunto', { f: s.nome }),
  nessun_indice: t('{f}: nessun indice per questa collana', { f: s.nome }), da_scegliere: h`${t('{f}: l’indice va scelto nella pagina della collana', { f: s.nome })} <a class="link" href="#/serie/${f.collana_id}">${t('Apri la collana')}</a>`,
})[s.stato] ?? s.nome;
const asked = f => h`${f.controllato_il ? t('Interrogati il {d}', { d: moment(f.controllato_il.replace(' ', 'T') + 'Z') }) : t('Mai interrogati')}${(f.esito?.fonti ?? []).map(s => h`<span class="fonte">${how(s, f)}</span>`)}`;
const home = f => f.tipo === 'autore' ? `#/libri?autore=${f.autore_id}` : `#/serie/${f.collana_id}`;
// what the last «Controlla ora» said outlives the page drawn again, and not the page left behind
let told = '', wanted = false;
addEventListener('hashchange', () => { if (!location.hash.startsWith('#/novita')) told = ''; });

export async function releases(el, _m, q) {
  const r = await get('/releases'), only = +q.get('seguito') || 0, tab = ['viste', 'ignorate'].find(k => q.get(k) === '1') ?? '';
  if (!el.current()) return;
  const followed = r.seguiti.filter(f => !only || f.id === only), all = followed.flatMap(f => f.novita.map(n => ({ ...n, di: f })));
  const sets = { '': all.filter(n => n.stato === 'nuova'), viste: all.filter(n => n.stato !== 'ignorata'), ignorate: all.filter(n => n.stato === 'ignorata') }, rows = sets[tab];
  const to = k => '#/novita' + (only || k ? '?' + new URLSearchParams({ ...(only ? { seguito: only } : {}), ...(k ? { [k]: 1 } : {}) }) : '');
  const link = (k, name) => h`<a class="b ${tab === k ? 'p' : ''}" href="${to(k)}" ${tab === k ? h`aria-current="page"` : ''}>${name}</a>`;
  const act = (n, k, words, cls = 'b q') => h`<button type="button" class="${cls}" data-${k}="${n.id}" aria-label="${words}: ${n.titolo}">${words}</button>`;
  const row = n => h`<li><div><b>${n.titolo}</b><p>${[n.autori.split('; ').join(', '), n.lingua, n.numero && t('Numero {n}', { n: n.numero })].filter(Boolean).join(' · ')}</p></div>
    <span class="quando">${when(n.data) || h`<span class="sr">${t('Data non indicata')}</span>`}</span><span>${n.indirizzo ? outside(n.indirizzo, n.fonte) : n.fonte}</span>
    <div class="azioni">${n.stato === 'ignorata' ? act(n, 'nuova', t('Rimetti tra le novità'))
      : n.stato === 'desiderata' ? h`<a class="link" href="#/libro/${n.libro_id}" aria-label="${t('Nei desideri')}: ${n.titolo}">${t('Nei desideri')}</a>`
      : h`${act(n, 'desidera', t('Aggiungi ai desideri'), 'b')}${n.stato === 'vista' ? h`<span class="stato letto">${t('Già visto')}</span>` : act(n, 'vista', t('Già visto'))}${act(n, 'ignora', t('Ignora'))}`}</div></li>`;
  const groups = followed.filter(f => rows.some(n => n.di === f));
  put(el, h`<div class="testa"><div><h1>${t('Novità')}</h1><p>${t('Titoli nuovi di autori e collane seguiti, come li danno i cataloghi: possono essere in ritardo o incompleti, e una ristampa può comparire come nuova.')}</p></div>
      ${r.seguiti.length ? h`<div class="azioni"><button type="button" class="b p" id="controlla">${icon('rete')}${t('Controlla ora')}</button></div>` : ''}</div>
    ${only ? h`<p><a class="link" href="#/novita">${t('Tutte le novità')}</a></p>` : ''}<p id="novita-esito" role="status">${told}</p>
    ${!r.seguiti.length ? h`<div class="vuoto"><h2>${t('Nessun autore e nessuna collana seguiti')}</h2><p>${t('Nella pagina di un autore o di una collana, «Segui» fa cercare i titoli nuovi nei cataloghi. Nessun catalogo viene interrogato per chi non è seguito.')}</p><div class="azioni"><a class="b" href="#/archivio/autori">${t('Autori')}</a><a class="b" href="#/collane">${t('Collane')}</a></div></div>` : h`
    <nav class="chips" aria-label="${t('Novità')}">${link('', t('Nuove: {n}', { n: count(sets[''].length) }))}${link('viste', t('Tutte: {n}', { n: count(sets.viste.length) }))}${sets.ignorate.length || tab === 'ignorate' ? link('ignorate', t('Ignorate: {n}', { n: count(sets.ignorate.length) })) : ''}</nav>
    ${groups.length ? groups.map(f => h`<section class="sez"><h2><a href="${home(f)}">${f.nome}</a></h2><ul class="novita">${rows.filter(n => n.di === f).map(row)}</ul></section>`)
      : h`<div class="vuoto"><h2>${tab === 'ignorate' ? t('Nessuna novità ignorata') : t('Nessuna novità da vedere')}</h2><p>${followed.some(f => f.controllato_il) ? t('I cataloghi non hanno dato altri titoli nuovi.') : t('I cataloghi non sono ancora stati interrogati.')}</p></div>`}
    <section class="sez" id="seguiti"><h2>${t('Autori e collane seguiti')}</h2>
      <p>${t('Sono novità i titoli usciti dall’anno precedente a quello in cui si è cominciato a seguire, nelle lingue indicate, che non sono già in biblioteca. Open Library riceve il nome dell’autore; Google Books anche, se nelle impostazioni c’è una chiave propria. Per una collana, Wikidata e Open Library ricevono il suo nome.')}</p>
      <ul class="seguiti">${followed.map(f => h`<li data-seguito="${f.id}">
        <div><a href="${home(f)}"><b>${f.nome}</b></a><p>${f.tipo === 'autore' ? t('Autore') : t('Collana')} · ${t('Seguito dal {d}', { d: day(f.dal) })}</p></div>
        <div class="lingue-seguite">${f.tipo === 'autore' ? h`${f.lingue.join(', ')}<br><button type="button" class="link" data-lingue="${f.id}" aria-label="${t('Cambia le lingue')}: ${f.nome}">${t('Cambia le lingue')}</button>` : ''}</div>
        <div class="cataloghi">${asked(f)}</div>
        <div class="azioni"><button type="button" class="b q" data-controlla="${f.id}" aria-label="${t('Controlla ora')}: ${f.nome}">${t('Controlla ora')}</button><button type="button" class="b q" data-via="${f.id}" aria-label="${t('Non seguire più')}: ${f.nome}">${t('Non seguire più')}</button></div></li>`)}</ul>
      <label class="check"><input type="checkbox" name="novita_automatiche" ${r.automatico ? h`checked` : ''}> ${t('Interroga i cataloghi una volta alla settimana, senza che sia chiesto')}</label></section>`}`);
  if (!r.seguiti.length) return;
  const one = id => all.find(n => n.id === +id), who = id => r.seguiti.find(f => f.id === +id);
  // one after the other: the page says how far it is, and the window is never kept waiting
  const check = async list => {
    const say = $('#novita-esito', el), buttons = $$('#controlla, [data-controlla]', el);
    buttons.forEach(b => { b.disabled = true; });
    let found = 0, lost = 0;
    for (const [i, f] of list.entries()) {
      if (say.isConnected) say.textContent = t('Interrogazione dei cataloghi: {i} di {n}…', { i: i + 1, n: list.length });
      try { found += (await api('POST', '/releases/check', { id: f.id })).nuove; } catch (e) { if (e.status !== 404) lost++; }
    }
    told = t('Controllati: {n}. Novità trovate: {m}.', { n: count(list.length - lost), m: count(found) }) + (lost ? ' ' + t('Non riusciti: {n}.', { n: count(lost) }) : '');
    if (location.hash.startsWith('#/novita')) render();
  };
  $('#controlla', el).onclick = () => check(followed);
  if (wanted) { wanted = false; check(followed); }
  $$('[data-controlla]', el).forEach(b => { b.onclick = () => check([who(b.dataset.controlla)]); });
  $$('[data-via]', el).forEach(b => { b.onclick = async () => { const f = who(b.dataset.via); try { await stop(f.id, f.nome); only ? go('/novita') : render(); } catch (e) { fail(e); } }; });
  $$('[data-lingue]', el).forEach(b => {
    b.onclick = async () => {
      const f = who(b.dataset.lingue);
      if (await ask({ title: t('Lingue di {n}', { n: f.nome }), body: field('lingue', t('Lingue'), f.lingue_scelte ? f.lingue.join(', ') : '', { help: t('Separate da virgole. Vuoto: le lingue dei titoli di questo autore che sono in biblioteca.') }), submit: v => api('PUT', `/releases/follow/${f.id}`, { lingue: v.lingue }) })) render();
    };
  });
  const set = (k, stato, label) => $$(`[data-${k}]`, el).forEach(b => {
    b.onclick = async () => {
      const n = one(b.dataset[k]);
      try { await api('PUT', `/releases/${n.id}`, { stato }); undoable(label(n.titolo), [['PUT', `/releases/${n.id}`, { stato: n.stato === 'desiderata' ? 'nuova' : n.stato }]]); render(); } catch (e) { fail(e); }
    };
  });
  set('vista', 'vista', x => t('Già visto: {t}', { t: x })); set('ignora', 'ignorata', x => t('Ignorato: {t}', { t: x })); set('nuova', 'nuova', x => t('Rimesso tra le novità: {t}', { t: x }));
  $$('[data-desidera]', el).forEach(b => {
    b.onclick = async () => {
      const n = one(b.dataset.desidera);
      b.disabled = true;
      try {
        const w = await api('POST', `/releases/${n.id}/wish`);
        // taken back, the wish goes to the bin and the title is new again
        undoable(t('Aggiunto ai desideri: {t}', { t: n.titolo }), [['DELETE', `/books/${w.libro}`]], undefined, [t('Apri'), () => go(`/libro/${w.libro}`)]);
        // with a code, the catalogues fill in the rest, as «Completa i dati» does; one that cannot be completed is a wish all the same
        if (w.isbn) api('POST', `/books/${w.libro}/enrich`).catch(() => {});
        render();
      } catch (e) { fail(e); b.disabled = false; }
    };
  });
  $('[name=novita_automatiche]', el).onchange = async e => {
    const box = e.currentTarget;
    try { await api('PUT', '/settings', { novita_automatiche: box.checked ? '1' : '0' }); toast(t('Salvato.')); } catch (x) { box.checked = !box.checked; fail(x); }
  };
}

command({ id: 'novita-controlla', title: () => t('Controlla le novità di autori e collane seguiti'), hint: () => t('Novità'), words: () => t('uscite titoli nuovi autori collane seguiti'), when: ({ consulta }) => !consulta && !inside.is, run: () => { wanted = true; go('/novita'); } });
