// Changes one looks at before they are made: what the catalogues say of an item, and a text put in place of another.
import { $, $$, api, ask, checkbox, count, coverUrl, field, get, h, locale, MEDIA, put, remoteCover, ROLES, t } from './lib.js';
import { siteName } from './services.js';

const label = k => ({
  titolo: t('Titolo'), sottotitolo: t('Sottotitolo'), autori: t('Autori'), editori: t('Editore'), anno_pubblicazione: t('Anno'), collana: t('Collana'), numero_serie: t('Numero nella collana'), edizione: t('Edizione'),
  luogo_pubblicazione: t('Luogo di pubblicazione'), lingua: t('Lingua'), original_languages: t('Lingua originale'), numero_pagine: t('Pagine'), formato: t('Formato'), tipo_media: t('Tipo'), durata_minuti: t('Durata'), numero_catalogo: t('Numero di catalogo'),
  paese: t('Paese'), isbn13: 'ISBN-13', isbn10: 'ISBN-10', ean: 'EAN', classificazione_dewey: 'Dewey', classificazione_eta: t('Età consigliata'), prezzo: t('Prezzo'), parole_chiave: t('Parole chiave'), interpreti: t('Interpreti'), tracce: t('Tracce'),
  descrizione: t('Descrizione'), identificatori: t('Su altri siti'), copertina_url: t('Copertina'), sottotitoli: t('Sottotitoli'), dimensioni: t('Dimensioni'), from_where: t('Provenienza'), condition_lt: t('Condizioni'), proprietario: t('Di chi è'),
  dedica: t('Dedica'), review: t('Recensione'), private_comment: t('Note'),
})[k];

const empty = v => v == null || v === '' || (typeof v === 'object' && !Object.keys(v).length);
/** A value as it is read, whatever it is made of. */
function say(k, v, b) {
  if (empty(v)) return h`<p>${t('Niente')}</p>`;
  if (k === 'copertina_url') return h`<img class="prova" src="${/^https?:/.test(v) ? remoteCover(v) : coverUrl(b)}" alt="">`;
  const s = k === 'autori' ? v.map(a => a.ruolo === 'principale' ? a.nome : `${a.nome} (${t(ROLES[a.ruolo])})`).join(', ') : k === 'editori' ? v.join(', ')
    : k === 'identificatori' ? Object.entries(v).map(([s, n]) => `${siteName(s)}: ${n}`).join('\n') : k === 'tipo_media' ? t(MEDIA[v]) : k === 'prezzo' ? new Intl.NumberFormat(locale, { minimumFractionDigits: 2 }).format(v) : String(v);
  return h`<p class="testo">${s}</p>`;
}
/** Each field where the catalogues say something else, to accept or to leave: what is empty is proposed, what is written is not.
 *  False when they say nothing else, null when it was given up. */
export async function compareDialog(b) {
  const r = await get(`/books/${b.id}/compare`);
  if (!r.campi.length) return false;
  return ask({
    title: t('Confronta con i cataloghi'), ok: t('Prendi i campi scelti'),
    body: h`<p>${t('Fonti')}: ${r.fonti.map(f => f === 'Fonte personale' ? t('Fonte personale') : f).join(', ')}. ${r.sicuro ? '' : t('Controlla che sia la tua edizione.')}</p>
      ${r.campi.map((c, i) => h`<div class="confronto" role="group" aria-labelledby="cn${i}"><label class="check"><input type="checkbox" name="c${i}" ${empty(c.ora) ? h`checked` : ''}> <b id="cn${i}">${label(c.campo)}</b></label><div><small>${t('Adesso')}</small>${say(c.campo, c.ora, b)}</div><div><small>${t('Nei cataloghi')}</small>${say(c.campo, c.trovato, b)}</div></div>`)}`,
    ready: d => d.classList.add('largo'),
    submit: async v => {
      const set = Object.fromEntries(r.campi.filter((_, i) => v['c' + i]).map(c => [c.campo, c.trovato])), presi = Object.keys(set).length;
      if (!presi) throw new Error(t('Scegli almeno un campo, oppure annulla.'));
      return { ...await api('PUT', `/books/${b.id}`, set), presi };
    },
  });
}

const FREE = ['titolo', 'sottotitolo', 'descrizione', 'parole_chiave', 'edizione', 'luogo_pubblicazione', 'formato', 'original_languages', 'paese', 'interpreti', 'tracce', 'sottotitoli', 'dimensioni', 'from_where', 'condition_lt', 'proprietario', 'dedica', 'review', 'private_comment'];
/** `ids`: only these items; without, the whole library. Gives back how many have changed, or null. */
export async function replaceDialog(ids) {
  let v = { campo: 'titolo' };
  for (;;) {
    const r = await ask({
      title: ids ? t('Trova e sostituisci nei selezionati') : t('Trova e sostituisci'), ok: t('Mostra le modifiche'),
      body: h`${field('campo', t('Campo'), v.campo, { options: FREE.map(k => [k, label(k)]), help: t('Autori, editori e collane si rinominano in «Autori e generi».') })}
        ${field('cerca', t('Testo da cercare'), v.cerca, { attrs: 'autocomplete="off"' })}${field('metti', t('Testo da mettere al suo posto'), v.metti, { attrs: 'autocomplete="off"', help: t('Lascia vuoto per togliere quello trovato.') })}
        <div class="spunte">${checkbox('maiuscole', t('Distingui maiuscole e minuscole'), v.maiuscole)}${checkbox('parola', t('Solo parole intere'), v.parola)}</div>`,
      submit: async x => {
        v = x;
        const r = await api('POST', '/books/replace', { ...v, ...(ids ? { ids } : {}), prova: 1 });
        if (!r.cambiati.length && !r.errori.length) throw new Error(t('Non c’è niente da cambiare.'));
        return r;
      },
    });
    if (!r) return null;
    const named = v.campo !== 'titolo';
    const done = await ask({
      title: t('Modifiche: {n}', { n: count(r.cambiati.length) }), ok: t('Sostituisci'),
      body: h`<p>${t('Togli la spunta a quelle che non vuoi. Prima di cambiare faccio una copia della biblioteca.')}</p>
        ${r.errori.length ? h`<p class="avviso male">${t('Non riusciti: {n}', { n: r.errori.length })}. ${r.errori[0].titolo}: ${t(r.errori[0].errore)}</p>` : ''}
        <div class="tabw"><table class="tab"><thead><tr><th><span class="sr">${t('Seleziona')}</span></th>${named ? h`<th>${t('Titolo')}</th>` : ''}<th>${t('Prima')}</th><th>${t('Dopo')}</th></tr></thead><tbody>${r.cambiati.map(c => h`<tr><td><input type="checkbox" data-id="${c.id}" checked aria-label="${t('Seleziona')} ${c.titolo}"></td>${named ? h`<td>${c.titolo}</td>` : ''}<td class="testo">${c.prima}</td><td class="testo">${c.dopo || t('Niente')}</td></tr>`)}</tbody></table></div>`,
      ready: d => {
        d.classList.add('largo');
        const b = $('.azioni .b:last-child', d), see = () => { const n = $$('[data-id]:checked', d).length; put(b, h`${t('Sostituisci')} (${count(n)})`); b.disabled = !n; };
        d.addEventListener('change', see); see();
      },
      submit: (_, f) => api('POST', '/books/replace', { ...v, ids: $$('[data-id]:checked', f).map(c => +c.dataset.id) }),
    });
    if (done) return done.cambiati.length;
  }
}
