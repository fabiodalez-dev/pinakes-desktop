// One work in more than one edition. The library works out which items are the same work (`core/src/works.rs`); here they are shown on
// the page of each of them and said while one is added, and the person has the last word: «È la stessa opera di…», «Non è la stessa opera».
import { $, api, ask, by, count, cover, fail, field, get, h, icon, mini, put, statesOf, suggest, t, undoable } from './lib.js';
import { render } from './app.js';
import { recordSection } from './sections.js';

/** What tells an edition from another: «Bompiani · 1980 · Italiano». */
const facts = e => [e.editori?.[0], e.anno_pubblicazione, e.lingua, e.formato].filter(Boolean).join(' · ');
/** What an edition is to the library, when it is not simply on a shelf: a wish, gone, or the one that was read. */
const said = e => e.stato === 'desiderio' ? h`<span class="stato">${t('Desiderato')}</span>` : e.stato === 'uscito' ? h`<span class="stato">${t('Non più in biblioteca')}</span>`
  : e.letto ? h`<span class="stato letto">${t(statesOf(e.tipo_media).letto)}${e.letto_il ? ` · ${e.letto_il.slice(0, 4)}` : ''}</span>` : '';
/** The other editions of a work, each leading to its own page: `to` is "libro" where one manages and "scheda" where one looks. */
export const editionList = (d, to = 'libro') => h`<ul class="edizioni">${d.items.map(e => h`<li>${mini(e)}<div><a href="#/${to}/${e.id}">${e.titolo}</a><p>${[by(e), facts(e)].filter(Boolean).join(' · ')}</p></div>${said(e)}</li>`)}</ul>`;
/** «Letto in un’altra edizione nel 2019»: said of the item one is looking at, which itself was never read. */
export const readElsewhere = (b, d, to = 'libro') => d?.letta ? h`<a href="#/${to}/${d.letta.id}">${d.letta.quando ? t('{s} in un’altra edizione nel {a}', { s: t(statesOf(b.tipo_media).letto), a: d.letta.quando.slice(0, 4) }) : t('{s} in un’altra edizione', { s: t(statesOf(b.tipo_media).letto) })}</a>` : '';

/** The line that says, while something is added, that its work is already here. It stops nobody: another edition is a good reason to add. */
export function already(list, to = 'libro') {
  if (!list?.length) return '';
  const e = list.find(x => x.stato === 'posseduto') ?? list[0], rest = list.length - 1, what = [e.editori?.[0], e.anno_pubblicazione].filter(Boolean).join(' ');
  const lead = e.stato === 'posseduto' ? t('Hai già quest’opera:') : e.stato === 'desiderio' ? t('Quest’opera è già tra i desideri:') : t('Quest’opera è già stata in biblioteca:');
  return h`<p class="gia-opera">${lead} <a href="#/${to}/${e.id}">${e.titolo}</a>${what ? `, ${what}` : ''}${rest ? ` · ${t('Altre edizioni: {n}', { n: count(rest) })}` : ''}</p>`;
}

/** In the form of a new item written by hand: once the title and who made it are there, the line says whether the work is already here. */
export function watchWork(form) {
  const line = document.createElement('div'), people = $('#persone', form);
  // across the whole grid of the form; it is there from the start, so that what comes into it is read aloud
  line.className = 'due gia-riga';
  line.setAttribute('aria-live', 'polite');
  people.after(line);
  let asked = '';
  const look = async () => {
    const titolo = form.titolo.value.trim(), autore = $('[data-nome]', people)?.value.trim() ?? '', q = { titolo, autore, tipo_media: form.tipo_media.value };
    const key = JSON.stringify(q);
    if (key === asked) return;
    asked = key;
    try { const r = titolo && autore ? await get('/works/known', q) : { items: [] }; if (key === asked && line.isConnected) put(line, already(r.items)); } catch { /* a line that only helps: without it the form is as it always was */ }
  };
  form.addEventListener('focusout', e => { if (e.target.matches('[name=titolo], [data-nome]')) look(); });
  form.tipo_media.addEventListener('change', look);
  look();
}

// ---- the person's word ---------------------------------------------------------
/** What is done is said with «Annulla», which puts every item back as the library had it. */
const done = (label, replies) => undoable(label, replies.filter(r => r.prima?.length).reverse().map(r => ['PUT', `/books/${r.prima[0].id}/work`, { ripristina: r.prima }]));
/** «È la stessa opera di…»: another item is chosen by its title, and the two are one work from then on, whatever their titles say. */
async function sameAs(b) {
  let other = null;
  const r = await ask({
    title: t('È la stessa opera di…'), ok: t('Sono la stessa opera'),
    body: h`<p>${t('Per due edizioni che il titolo o l’autore non fanno riconoscere: una traduzione, un titolo cambiato. Le schede restano due.')}</p>${field('q', t('Titolo, autore o codice'), '', { sugg: 1, cls: 'alto' })}<p id="scelta" aria-live="polite"></p>`,
    ready: d => {
      const f = $('form', d);
      suggest(f.q, async q => q ? (await get('/books', { q, per: 12 })).items.filter(x => x.id !== b.id).map(x => ({ label: x.titolo, note: [by(x), x.editori?.[0]?.nome, x.anno_pubblicazione].filter(Boolean).join(' · '), id: x.id })) : [], x => { other = x; $('#scelta', d).textContent = [x.label, x.note].filter(Boolean).join(' — '); });
      f.q.addEventListener('input', () => { other = null; $('#scelta', d).textContent = ''; });
    },
    submit: () => { if (!other) throw new Error(t('Scegli un’altra scheda.')); return api('PUT', `/books/${b.id}/work`, { stessa: other.id }); },
  });
  if (r) { done(t('Stessa opera: {t}', { t: other.label }), [r]); render(); }
}
/** «Non è la stessa opera»: this item stands alone, and is not put with the others again by its title. */
async function alone(b) {
  try { const r = await api('PUT', `/books/${b.id}/work`, { sola: true }); done(t('Separata dalle altre edizioni: {t}', { t: b.titolo }), [r]); render(); } catch (e) { fail(e); }
}
/** The two things in the menu «Altro» of an item. The second is there only when the item has other editions to be parted from. */
export const workActions = () => h`<button type="button" id="stessa-opera">${icon('unisci')}${t('È la stessa opera di…')}</button><button type="button" id="altra-opera" hidden disabled>${icon('x')}${t('Non è la stessa opera')}</button>`;

recordSection({
  id: 'altre-edizioni',
  title: () => t('Altre edizioni'),
  load: b => get(`/books/${b.id}/editions`),
  empty: (_b, d) => !d.items.length,
  draw: (b, d) => h`${d.letta ? h`<p class="gia-opera">${readElsewhere(b, d)}</p>` : ''}${d.items.length ? h`${editionList(d)}<p class="come">${d.fissa ? t('Riunite a mano.') : t('Riconosciute dal titolo e dall’autore, o dai codici dei cataloghi.')}</p>` : h`<p class="gia-opera">${d.fissa === 'sola' ? t('Separata a mano dalle altre edizioni.') : t('Nessun’altra edizione di quest’opera in biblioteca.')}</p>`}`,
  wire: (box, b, d) => {
    const page = box.closest('.scheda') ?? document, same = $('#stessa-opera', page), not = $('#altra-opera', page);
    if (same) same.onclick = () => sameAs(b).catch(fail);
    // hidden and off: the arrows of the menu go only where there is something to do
    if (not) { not.hidden = not.disabled = !d.items.length; not.onclick = () => alone(b); }
  },
  after: 'edizione',
});

// ---- «Da sistemare» -------------------------------------------------------------
/** Items with the same title and author that are not one item written twice: they are offered as editions of one work, never to be merged. */
export const editionTasks = o => !o.edizioni ? '' : h`<section class="sez" id="stesse-opere"><h2>${t('Stessa opera, edizioni diverse: {n}', { n: count(o.edizioni) })}</h2><p>${t('Stesso titolo e stesso autore, ma editore, anno, lingua o formato diversi. Non si uniscono: restano schede distinte, e ognuna mostra le altre tra le «Altre edizioni».')}</p>
  ${o.gruppi_edizioni.map((g, i) => h`<article class="doppi" data-e="${i}"><ul>${g.map(b => h`<li>${cover(b)}<div><a href="#/libro/${b.id}">${b.titolo}</a><p>${by(b)}</p><p>${[b.editori[0]?.nome, b.anno_pubblicazione, b.lingua, b.formato, b.is_desiderata ? t('Desiderato') : ''].filter(Boolean).join(' · ')}</p></div></li>`)}</ul>
    <div class="azioni"><button type="button" class="b p" data-stessa>${t('È la stessa opera')}</button><button type="button" class="b" data-altra>${t('Non è la stessa opera')}</button></div></article>`)}</section>`;
export function wireEditionTasks(el, o) {
  for (const box of el.querySelectorAll('[data-e]')) {
    const g = o.gruppi_edizioni[box.dataset.e], act = async (label, calls) => {
      const replies = [];
      try { for (const [id, body] of calls) replies.push(await api('PUT', `/books/${id}/work`, body)); } catch (e) { fail(e); }
      if (replies.length) done(label, replies);
      render();
    };
    $('[data-stessa]', box).onclick = () => act(t('Stessa opera: {t}', { t: g[0].titolo }), g.slice(1).map(b => [b.id, { stessa: g[0].id }]));
    $('[data-altra]', box).onclick = () => act(t('Opere diverse: {t}', { t: g[0].titolo }), g.map(b => [b.id, { sola: true }]));
  }
}
