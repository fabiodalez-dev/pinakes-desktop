// Who an author is: Wikidata and Wikipedia are asked only by the button in the box above their items.
import { api, ask, get, h, portrait, t, toast } from './lib.js';
import { render } from './app.js';
import { pickFields } from './changes.js';
import { outside } from './services.js';

/** Where the text and the portrait come from: the licences ask to say it. */
export const origin = a => [a.biografia_fonte && h`${t('Testo')}: ${outside(a.biografia_fonte, 'Wikipedia')}, ${a.biografia_licenza}`, a.ritratto && a.ritratto_fonte && h`${t('Ritratto')}: ${outside(a.ritratto_fonte, a.ritratto_autore || 'Wikimedia Commons')}, ${a.ritratto_licenza}`].filter(Boolean);

/** First who it is among those with the same name, then what to take of what is known of them. */
export async function askWikipedia(a) {
  const { items } = await get(`/authors/${a.id}/people`);
  if (!items.length) return toast(t('Wikidata non conosce nessuno con questo nome.'), true);
  const known = items.some(x => x.id === a.wikidata) ? a.wikidata : items[0].id;
  const v = await ask({
    title: t('Chi è {n}?', { n: a.nome }), ok: t('Avanti'),
    body: h`<div role="radiogroup" aria-label="${t('Persone con questo nome')}">${items.map(x => h`<label class="check"><input type="radio" name="chi" value="${x.id}" ${x.id === known ? h`checked` : ''}> <span><b>${x.nome}</b>${x.descrizione ? h`<br><small>${x.descrizione}</small>` : ''}</span></label>`)}</div>`,
    submit: v => get(`/authors/${a.id}/people/${v.chi}`),
  });
  if (!v) return;
  const campi = ['ritratto_url', 'biografia', 'data_nascita', 'data_morte', 'nazionalita', 'sito_web'].filter(k => v[k] && v[k] !== a[k]).map(k => ({ campo: k, ora: k === 'ritratto_url' ? a.ritratto : a[k], trovato: v[k] }));
  if (!campi.length) return toast(t('Wikidata non ha altro da aggiungere.'));
  const r = await pickFields({
    title: a.nome, now: k => k === 'ritratto_url' ? portrait(a) : null, there: t('Su Wikipedia e Wikidata'), campi,
    intro: h`<p>${[v.biografia_fonte && t('Testo: Wikipedia, {l}.', { l: v.biografia_licenza }), v.ritratto_url && t('Ritratto: {a}, {l}.', { a: v.ritratto_autore || 'Wikimedia Commons', l: v.ritratto_licenza })].filter(Boolean).join(' ')}</p>`,
    submit: set => {
      // the source and the licence go with what they belong to
      for (const k of ['biografia', 'ritratto']) if (set[k] || set[k + '_url']) for (const x of ['fonte', 'licenza', 'autore']) if (`${k}_${x}` in v) set[`${k}_${x}`] = v[`${k}_${x}`];
      return api('PUT', `/authors/${a.id}`, { ...set, wikidata: v.wikidata });
    },
  });
  if (r) { toast(t('Salvato.')); render(); }
}
