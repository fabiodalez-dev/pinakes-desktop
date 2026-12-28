// In questo giorno: a quotation of the diary for the day, and what happened on this day in other years. A card of the overview, of who looks at it.
import { $, api, checkbox, day, fail, get, h, plural, put, t } from './lib.js';

/** What a memory is of: its item, or the items that came in that day, which the collection lists. */
const what = m => m.n > 1 ? h`<a class="link" href="#/libri?entrati_da=${m.giorno}&entrati_a=${m.giorno}">${plural(m.n, '{n} titolo', '{n} titoli')}</a>` : h`<a class="link" href="#/libro/${m.libro_id}">${m.titolo}</a>`;
const said = m => ({ finito: t('Lettura finita'), iniziato: t('Lettura iniziata'), prestato: t('Prestato a {p}', { p: m.persona }), arrivato: m.n > 1 ? t('Entrati in biblioteca') : t('Entrato in biblioteca') }[m.tipo]);
const inner = d => { const q = d.citazione; return h`<h2 id="questo-giorno-t">${t('In questo giorno')}</h2>
  ${q ? h`<figure class="frase"><blockquote dir="auto">${q.testo}</blockquote><figcaption><a class="link" href="#/libro/${q.libro_id}">${q.titolo}</a>${[q.autore, q.pagina && (q.tipo_media === 'libro' ? t('pagina {n}', { n: q.pagina }) : q.pagina)].filter(Boolean).map(x => h` · ${x}`)}</figcaption></figure>
    <div class="azioni">${q.altre ? h`<button type="button" class="link" data-altra>${t('Un’altra citazione')}</button>` : ''}<button type="button" class="link" data-frase>${t('Anteprima dell’immagine')}</button></div>` : ''}
  ${d.ricordi.length ? h`<ul class="ricordi">${d.ricordi.map(m => h`<li><small>${plural(m.anni, '{n} anno fa', '{n} anni fa')} · ${said(m)}</small>${what(m)}</li>`)}</ul>` : ''}`; };

let shown = null;
/** The card, or nothing: for who put it away, and on a day with no quotation and no memory. */
export async function todayCard() {
  shown = await get('/overview/today');
  return shown.mostra && (shown.citazione || shown.ricordi.length) ? h`<section class="riquadro" id="questo-giorno" aria-labelledby="questo-giorno-t">${inner(shown)}</section>` : '';
}
export function wireToday(el) {
  const box = $('#questo-giorno', el);
  if (!box) return;
  const wire = () => {
    // another one takes the place of this, and the keyboard stays on the button that asked for it
    $('[data-altra]', box)?.addEventListener('click', async () => { try { shown = await api('POST', '/overview/today'); put(box, inner(shown)); wire(); ($('[data-altra]', box) ?? $('[data-frase]', box))?.focus(); } catch (e) { fail(e); } });
    $('[data-frase]', box)?.addEventListener('click', async () => { try { await (await import('./share.js')).reviewImage([], t('Citazione'), day(shown.giorno), shown.citazione); } catch (e) { fail(e); } });
  };
  wire();
}

/** The choice of the settings: each one has the card or puts it away. */
export const todayChoice = d => checkbox('in_questo_giorno', t('In questo giorno: una citazione del diario e i ricordi della giornata'), d.mostra);
export const wireTodayChoice = (box, c) => c.instant($('[name=in_questo_giorno]', box), on => api('PUT', '/overview/today', { mostra: on ? 1 : 0 }));
