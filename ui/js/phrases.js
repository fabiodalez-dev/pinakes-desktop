// Offer a second, structured search. Keep the literal results until a reader
// chooses the proposed filters, especially when a title looks like a request.
import { count, cover, get, h, icon, plural, shelf, t } from './lib.js';

const fold = s => s.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase();
const prep = /\b(?:in|nella|nello|nelle|negli|nel|sulla|sullo|sul|on)\s+(?:the\s+)?/gi;

export async function suggestions(input, to, noMatches) {
  if (!input || input.length > 300 || /["«»“”]/.test(input)) return '';
  const filters = {}, names = [];
  let text = input.trim().replace(/\s+/g, ' ');
  const take = (regex, apply) => {
    const m = regex.exec(text);
    if (!m) return;
    apply(m);
    text = text.replace(regex, ' ').trim().replace(/\s+/g, ' ');
  };
  if (/\b(da leggere|non lett[ioe]|unread|to read)\b/i.test(text)) {
    take(/\b(da leggere|non lett[ioe]|unread|to read)\b/i, () => { filters.stato = 'da_leggere'; names.push(t('Da leggere')); });
  } else if (/\b(in lettura|currently reading)\b/i.test(text)) {
    take(/\b(in lettura|currently reading)\b/i, () => { filters.stato = 'in_lettura'; names.push(t('In lettura')); });
  } else take(/\b(lett[ioe]|finished)\b/i, () => { filters.stato = 'letto'; names.push(t('Letto')); });
  take(/\b(preferit[ioe]|favou?rites?)\b/i, () => { filters.preferiti = 1; names.push(t('Preferiti')); });
  take(/\b(disponibil[ei](?: in casa)?|available)\b/i, () => { filters.disponibili = 1; names.push(t('Disponibili in casa')); });
  if (!filters.disponibili) take(/\b(in prestito|prestat[ioe]|on loan)\b/i, () => { filters.prestati = 1; names.push(t('In prestito')); });
  take(/\b(?:con )?(?:almeno |at least )?([1-5]) (?:stelle|stars?)\b/i, m => {
    filters.voto = m[1]; names.push(plural(+m[1], 'Almeno {n} stella', 'Almeno {n} stelle'));
  });
  take(/\b(?:pubblicat[ioe] nel|del|published in|from) ((?:1|2)\d{3})\b/i, m => {
    filters.anno_da = filters.anno_a = m[1]; names.push(m[1]);
  });
  const starts = [...text.matchAll(prep)];
  let places = [];
  if (starts.length) {
    // The literal search may have no matches, so its facets cannot supply the rooms.
    const all = await get('/overview').catch(() => null);
    for (const prefix of starts) {
      const first = prefix.index + prefix[0].length;
      const tail = fold(text.slice(first));
      places = (all?.posizioni || []).filter(p => p.nome && (tail === fold(p.nome) || tail.startsWith(fold(p.nome) + ' ')));
      if (!places.length) continue;
      const longest = places.reduce((n, p) => Math.max(n, p.nome.length), 0);
      places = places.filter(p => p.nome.length === longest);
      text = (text.slice(0, prefix.index) + text.slice(first + longest)).trim();
      break;
    }
  }
  if (!places.length && !names.length) return '';
  take(/\b(libr[oi]|books?)\b/i, () => { filters.media = 'libro'; names.unshift(t('Libri')); });
  filters.q = text.trim();
  if (filters.q) names.push('“' + filters.q + '”');
  const choices = (places.length ? places : [null]).map(p => ({
    url: to({ ...filters, ...(p ? { posizione: p.id } : {}) }),
    label: [...names, p && shelf(p)].filter(Boolean).join(' · '),
  }));
  let preview;
  if (noMatches && choices.length === 1) {
    const params = new URLSearchParams(choices[0].url.split('?')[1]);
    preview = await get('/books', { ...Object.fromEntries(params), desiderata: 0, per: 8 }).catch(() => null);
  }
  return { hits: preview?.total, html: h`<section class="frase-catalogo"><h2>${t('Filtri suggeriti')}</h2><div class="chips">
    ${choices.map(({ url, label }) => h`<a class="b" href="#${url}">${icon('filtro')}${label}${preview ? h`<small>${count(preview.total)}</small>` : ''}</a>`)}
  </div>
  ${preview?.total ? h`<ul>${preview.items.map(b => h`<li><a href="#/scheda/${b.id}" title="${b.titolo}">${cover(b)}<span>${b.titolo}</span></a></li>`)}</ul>` : ''}</section>` };
}
