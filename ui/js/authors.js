// The page of an author: who they are, what is at home and what is still wanted. Wikidata and Wikipedia are asked only by the button.
import { $, api, ask, count, field, get, h, icon, locale, portrait, put, shown, sure, t, toast } from './lib.js';
import { render } from './app.js';
import { shelfGrid } from './books.js';
import { whole } from './groups.js';
import { pickFields } from './changes.js';
import { outside } from './services.js';

export const authorForm = x => h`${field('nome', t('Nome'), x?.nome, { attrs: 'required' })}${field('pseudonimo', t('Pseudonimo'), x?.pseudonimo)}<div class="griglia">${field('data_nascita', t('Nascita'), x?.data_nascita)}${field('data_morte', t('Morte'), x?.data_morte)}</div>${field('nazionalita', t('Nazionalità'), x?.nazionalita)}${field('sito_web', t('Sito web'), x?.sito_web, { ph: 'https://' })}${field('biografia', t('Biografia'), x?.biografia, { area: 1 })}`;

/** First who it is among those with the same name, then what to take of what is known of them. */
async function askWikipedia(a) {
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

export async function author(el, m) {
  const id = +m[1], look = location.hash.startsWith('#/catalogo/');
  const [a, home, want] = await Promise.all([get(`/authors/${id}`), whole({ autore: id, desiderata: 0, sort: 'anno' }), whole({ autore: id, desiderata: 1, sort: 'anno' })]);
  // written by hand it may be only a year, or anything else
  const when = s => /^\d{4}-\d\d-\d\d$/.test(s) ? new Date(s + 'T12:00').toLocaleDateString(locale, { dateStyle: 'long' }) : s;
  const life = [a.data_nascita, a.data_morte].some(Boolean) ? `${when(a.data_nascita ?? '?')} – ${when(a.data_morte ?? '')}`.trim() : '';
  const from = [a.biografia_fonte && h`${t('Testo')}: ${outside(a.biografia_fonte, 'Wikipedia')}, ${a.biografia_licenza}`, a.ritratto && a.ritratto_fonte && h`${t('Ritratto')}: ${outside(a.ritratto_fonte, a.ritratto_autore || 'Wikimedia Commons')}, ${a.ritratto_licenza}`].filter(Boolean);
  const part = (title, l) => l.length ? h`<section class="sez"><h2>${title} <small>${count(l.length)}</small></h2><br>${shelfGrid(l, null, look ? 'scheda' : 'libro')}</section>` : '';
  put(el, h`<div class="${look ? 'corpo' : ''}">${look ? '' : h`<nav class="dove"><a href="#/archivio/autori">${icon('su')}${t('Autori')}</a></nav>`}
    <div class="persona">${a.ritratto ? h`<img src="${portrait(a)}" alt="${t('Ritratto di {n}', { n: a.nome })}">` : ''}<div>
      <h1>${shown(a)}</h1>${life || a.nazionalita ? h`<p>${[life, a.nazionalita].filter(Boolean).join(', ')}</p>` : ''}${a.sito_web ? h`<p>${outside(a.sito_web, t('Sito web'))}</p>` : ''}
      ${a.biografia ? h`<p class="testo">${a.biografia}</p>` : ''}${from.length ? h`<p class="origine"><small>${from.map((x, i) => h`${i ? '. ' : ''}${x}`)}</small></p>` : ''}
      <div class="azioni">${look ? h`<a class="b" href="#/catalogo?autore=${id}">${t('Filtra il catalogo')}</a>` : h`<button type="button" class="b p" id="wiki">${icon('rete')}${t('Cerca su Wikipedia')}</button><button type="button" class="b" id="mod">${icon('matita')}${t('Modifica')}</button>${a.ritratto ? h`<button type="button" class="b" id="via">${icon('x')}${t('Togli il ritratto')}</button>` : ''}`}</div></div></div>
    ${part(t('In casa'), home)}${part(t('Ancora da trovare'), want)}${home.length + want.length ? '' : h`<div class="vuoto"><h2>${t('Qui non c’è ancora niente')}</h2><p></p></div>`}</div>`);
  if (look) return;
  const wait = async (b, f) => { b.disabled = true; try { await f(); } catch (e) { toast(e.message, true); } finally { b.disabled = false; } };
  $('#wiki', el).onclick = e => wait(e.currentTarget, () => askWikipedia(a));
  $('#mod', el).onclick = async () => { if (await ask({ title: t('Modifica'), body: authorForm(a), submit: v => api('PUT', `/authors/${id}`, v) })) { toast(t('Salvato.')); render(); } };
  $('#via', el)?.addEventListener('click', async e => { const b = e.currentTarget; if (await sure(t('Togliere il ritratto?'), t('Puoi cercarlo di nuovo quando vuoi.'), t('Togli'))) wait(b, async () => { await api('PUT', `/authors/${id}`, { ritratto: '' }); render(); }); });
}
