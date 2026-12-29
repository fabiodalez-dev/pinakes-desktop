// What is done with an item while looking at it, each at one touch: how its reading goes, the heart, the vote, its place among what to read next.
import { $, $$, api, fail, h, icon, inside, quick, stars, statesOf, t, undoable, wireStars } from './lib.js';
import { propose } from './linked.js';
import { putDialog } from './groups.js';

/** Who has lists of their own: at the computer everybody, from a phone who was invited by name. */
export const personal = () => !inside.is || !!inside.name;
/** Whether the reading of an item is of who looks at it: a wish has none yet, and who came in without a name has none here. */
export const mayMark = b => !b.is_desiderata && (!inside.looks || !!inside.name);

/** `lists`: what `/browse` says, for the two of what to read; `more`: the buttons only the page of the item has room for. */
export const marks = (b, lists, more) => {
  const words = statesOf(b.tipo_media), has = l => l?.some(x => x.id === b.id), paused = has(lists?.paused), queued = has(lists?.queue);
  return h`<div class="gesti"><div class="stati" role="group" aria-label="${t('Stato di lettura')}">${Object.entries(words).map(([k, l]) => h`<button type="button" data-stato="${k}" aria-pressed="${String(k === b.stato_lettura)}">${t(l)}</button>`)}</div>
    ${stars(b.rating)}
    <div class="azioni"><button type="button" class="b" data-gesto="preferito" aria-pressed="${String(!!b.preferito)}">${icon('cuore')}${t('Preferito')}</button>
      ${lists && b.stato_lettura === 'da_leggere' ? h`<button type="button" class="b" id="in-coda" data-gesto="coda" aria-pressed="${String(!!queued)}">${icon(queued ? 'spunta' : 'piu')}${t('Prossime letture')}</button>` : ''}
      ${lists && b.stato_lettura === 'in_lettura' ? h`<button type="button" class="b" id="in-pausa" data-gesto="pausa" data-fermo="${paused ? 1 : ''}">${icon(paused ? 'suona' : 'pausa')}${paused ? t('Riprendi') : t('Metti in pausa')}</button>` : ''}${more ?? ''}</div></div>`;
};
/** The one that puts an item in a collection: for who may change the library. */
export const collect = () => h`<button type="button" class="b" data-gesto="raccolta">${icon('pila')}${t('Metti in una raccolta')}</button>`;

/** The state said by one button. It writes dates and a row of the diary too: the library says how to take back all of it. */
async function choose(b, stato_lettura) {
  const { annulla } = await api('POST', `/books/${b.id}/state`, { stato_lettura });
  undoable(t('Stato cambiato in «{s}»: {t}', { s: t(statesOf(b.tipo_media)[stato_lettura]), t: b.titolo }), [['PUT', `/books/${b.id}/state`, annulla]]);
  if (!inside.is) propose(b.id, b.stato_lettura);
}
/** `done` draws again what shows the item; it is given where the keyboard was, to be put back there. */
export function wireMarks(el, b, done) {
  const box = $('.gesti', el), at = `/books/${b.id}`;
  if (!box) return;
  let busy = false;
  const run = async (from, what) => {
    if (busy) return;
    busy = true;
    try { if (await what() !== false) await done('.gesti ' + from); } catch (e) { fail(e); } finally { busy = false; }
  };
  const change = x => async () => { await api('PUT', at, x); quick(b, x); };
  const touch = (name, what) => { const x = $(`[data-gesto=${name}]`, box); if (x) x.onclick = () => run(`[data-gesto=${name}]`, () => what(x)); };
  $$('[data-stato]', box).forEach(x => x.onclick = () => { const s = x.dataset.stato; if (s !== b.stato_lettura) run(`[data-stato=${s}]`, () => choose(b, s)); });
  touch('preferito', change({ preferito: b.preferito ? 0 : 1 }));
  touch('coda', x => api('PUT', '/browse', { action: x.getAttribute('aria-pressed') === 'true' ? 'remove' : 'add', id: b.id }));
  touch('pausa', x => api('PUT', '/browse', { action: x.dataset.fermo ? 'resume' : 'pause', id: b.id }));
  touch('raccolta', async () => !!await putDialog([b.id], b.raccolte.filter(x => !x.dinamica).map(x => x.id)));
  const star = () => { const a = document.activeElement; return a?.dataset?.voto ? `[data-voto="${a.dataset.voto}"]` : '[data-mezza]'; };
  wireStars(box, b.rating, rating => run(star(), change({ rating })));
}
