// Extensions: files that add a catalogue, a way in or out, a look or a language. Each thing they do is a permission, off until it is given here.
import { $, $$, api, ask, count, fail, field, get, h, icon, openLink, put, showError, sure, t, toast, upload, values } from './lib.js';
import { render, restart } from './app.js';

const GUIDE = 'https://github.com/fabiodalez-dev/pinakes-desktop/blob/main/docs/EXTENSIONS.md';
const ROWS = {
  numero: 'Numero progressivo', titolo: 'Titolo', sottotitolo: 'Sottotitolo', autori: 'Autori', primo_autore: 'Autore', traduttori: 'Traduttore', traduttore: 'Traduttore', illustratori: 'Illustratore', illustratore: 'Illustratore', curatori: 'Curatore', curatore: 'Curatore',
  editore: 'Editore', anno: 'Anno', anno_pubblicazione: 'Anno', lingua: 'Lingua', genere: 'Genere', collana: 'Collana', numero_serie: 'Numero nella collana', luogo: 'Luogo di pubblicazione', luogo_pubblicazione: 'Luogo di pubblicazione', edizione: 'Edizione', pagine: 'Pagine', numero_pagine: 'Pagine',
  formato: 'Formato', descrizione: 'Descrizione', parole_chiave: 'Parole chiave', dewey: 'Classificazione Dewey', classificazione_dewey: 'Classificazione Dewey', tipo: 'Tipo', tipo_media: 'Tipo', prezzo: 'Prezzo', valore: 'Valore', value: 'Valore', posizione: 'Posizione', scaffale: 'Scaffale',
  stato_lettura: 'Stato di lettura', voto: 'Voto', rating: 'Voto', recensione: 'Recensione', review: 'Recensione', private_comment: 'Note', from_where: 'Provenienza', date_read: 'Data di fine lettura',
};
const named = l => [...new Set(l.map(k => ROWS[k] ? t(ROWS[k]) : /^(isbn|ean|issn)/.test(k) ? k.toUpperCase().replace(/(1[03])/, '-$1') : k.replace(/_/g, ' ')))].join(', ');
/** What is allowed, in the words of who has to decide. */
const says = p => ({
  rete: () => t('Inviare a {m} il codice dei libri cercati. Nessun altro dato viene inviato.', { m: p.macchine[0] }),
  copertine: () => t('Scaricare le copertine da {m}.', { m: p.macchine.join(', ') }),
  importa: () => t('Leggere i file scelti in «Importa ed esporta» e compilare: {c}.', { c: named(p.campi) }),
  esporta: () => t('Creare file .{f} con: {c}.', { f: p.file, c: named(p.campi) }),
  tema: () => t('Cambiare i colori delle pagine. È attivo un solo tema per volta.'),
  lingua: () => t('Aggiungere {l} alle lingue dell’interfaccia. Frasi tradotte: {n} su {m}; le altre restano in inglese.', { l: p.nome, n: count(p.frasi), m: count(p.su) }),
})[p.tipo]();
const KIND = { rete: 'Catalogo', copertine: 'Copertine', importa: 'Importazione', esporta: 'Esportazione', tema: 'Tema', lingua: 'Lingua' };
const wish = p => h`<label class="check permesso"><input type="checkbox" name="${p.id}" ${p.dato ? h`checked` : ''}> <span><b>${t(KIND[p.tipo])}: ${p.nome}</b><br>${says(p)}</span></label>`;
const given = v => Object.keys(v).filter(k => /^\w+:\d+$/.test(k) && v[k]);
const from = e => [e.autore && t('di {a}', { a: e.autore }), e.rilascio && t('versione {v}', { v: e.rilascio })].filter(Boolean).join(', ');
/** Colours and languages are seen everywhere: the page is made again. */
const seen = l => l.some(p => ['tema', 'lingua'].includes(p.tipo));

export async function extensions(el) {
  const { items } = await get('/extensions');
  put(el, h`<div class="testa"><div><h1>${t('Estensioni')}</h1><p>${t('Un’estensione è un file che aggiunge un catalogo, un formato, un tema o una lingua. Non contiene programmi: descrive soltanto che cosa fare, e fa solo ciò che viene permesso qui.')}</p></div></div>
    <label class="carica" id="nuova"><input type="file" class="sr" accept=".json"><b>${t('Scegli il file dell’estensione')}</b>${t('oppure trascinalo qui')}</label>
    <p class="sez"><button type="button" class="link" id="guida">${t('Come si scrive un’estensione, con tre esempi da scaricare')}</button></p>
    <section class="sez" id="estensioni">${items.length ? h`<div class="servizi">${items.map(e => h`<article class="servizio" data-id="${e.id}"><div class="capo"><h2>${e.nome}</h2></div>${from(e) ? h`<p>${from(e)}</p>` : ''}${e.descrizione ? h`<p>${e.descrizione}</p>` : ''}
      ${e.sito ? h`<p><button type="button" class="link indirizzo" data-sito="${e.sito}">${e.sito}</button></p>` : ''}
      <div role="group" aria-label="${t('Permessi')}">${e.permessi.map(wish)}</div>
      ${e.permessi.filter(p => p.tipo === 'rete' && p.dato).map(p => h`<form novalidate data-parte="${p.parte}">${p.chiave ? field('chiave', t('Chiave di {s}', { s: p.nome }), '', { attrs: 'autocomplete="off" spellcheck="false"', help: p.chiave_data ? t('Una chiave è già salvata: scrivendone un’altra viene sostituita.') : t('La chiave resta su questo computer.') }) : ''}
        ${field('isbn', t('ISBN per la prova'), '9788807900389', { attrs: 'inputmode="numeric"' })}<p class="esito" role="status"></p><div class="azioni"><button class="b">${p.chiave ? t('Salva e prova') : t('Prova il catalogo')}</button></div></form>`)}
      <div class="azioni"><button type="button" class="b d" data-via>${icon('cestino')}${t('Elimina')}</button></div></article>`)}</div>`
    : h`<div class="vuoto"><h2>${t('Nessuna estensione')}</h2><p>${t('Quelle installate restano su questo computer e non entrano nelle copie.')}</p></div>`}</section>`);
  const drop = $('#nuova', el), take = f => f && install(f).catch(fail);
  $('input', drop).onchange = e => { take(e.target.files[0]); e.target.value = ''; };
  drop.ondragover = e => { e.preventDefault(); drop.classList.add('sopra'); };
  drop.ondragleave = () => drop.classList.remove('sopra');
  drop.ondrop = e => { e.preventDefault(); drop.classList.remove('sopra'); take(e.dataTransfer.files[0]); };
  $('#guida', el).onclick = () => openLink(GUIDE);
  $$('[data-id]', el).forEach(card => {
    const e = items.find(x => x.id === card.dataset.id), at = `/extensions/${e.id}`;
    $('[data-sito]', card)?.addEventListener('click', () => openLink(e.sito));
    $('[role=group]', card).onchange = async x => {
      const l = $$('.permesso input', card).filter(i => i.checked).map(i => i.name), p = e.permessi.find(y => y.id === x.target.name);
      try { await api('PUT', at, { permessi: l }); if (seen([p])) await restart(); else await render(); toast(t('Salvato.')); $(`[data-id="${e.id}"] [name="${p.id}"]`)?.focus(); } catch (y) { x.target.checked = !x.target.checked; fail(y); }
    };
    $$('form', card).forEach(f => f.onsubmit = async x => {
      x.preventDefault();
      const v = values(f), b = $('.b', f), say = $('.esito', f), name = e.permessi.find(p => p.id === 'rete:' + f.dataset.parte).nome;
      b.disabled = true; say.textContent = '';
      try {
        if (v.chiave) await api('PUT', at, { parte: +f.dataset.parte, chiave: v.chiave });
        const r = (await api('POST', at + '/test', { isbn: v.isbn })).items.find(i => i.nome === name);
        say.textContent = r.stato === 'ok' ? t('Trovato: «{t}».', { t: r.titolo }) : r.stato === 'sconosciuto' ? t('Il catalogo risponde, ma non ha questo codice.') : t('Il catalogo non risponde, o risponde in un modo che l’estensione non prevede.');
      } catch (y) { showError(f, y); }
      b.disabled = false;
    });
    $('[data-via]', card).onclick = async () => {
      if (!await sure(t('Eliminare l’estensione «{n}»?', { n: e.nome }), t('Le schede già aggiunte restano. I permessi e la chiave vengono eliminati da questo computer.'), t('Elimina'))) return;
      try { await api('DELETE', at); if (seen(e.permessi.filter(p => p.dato))) await restart(); else await render(); toast(t('Estensione eliminata.')); } catch (x) { fail(x); }
    };
  });
}

/** What the file asks, one thing at a time and all of it off: installing allows nothing by itself. */
async function install(file) {
  let e;
  try { e = await upload('/extensions/look', file); } catch (x) { if (!x.data?.dove) throw x; return toast(`${x.message} ${t('Punto del file: {p}', { p: x.data.dove })}`, true); }
  const text = await file.text();
  const r = await ask({
    title: e.presente ? t('Aggiornare «{n}»?', { n: e.nome }) : t('Installare «{n}»?', { n: e.nome }), ok: e.presente ? t('Aggiorna') : t('Installa'),
    body: h`${from(e) ? h`<p>${from(e)}</p>` : ''}${e.descrizione ? h`<p>${e.descrizione}</p>` : ''}${e.presente ? h`<p class="avviso">${t('È già installata{v}. I permessi restano solo dove il file non è cambiato.', { v: e.presente.rilascio ? ', ' + t('versione {v}', { v: e.presente.rilascio }) : '' })}</p>` : ''}
      <h3>${t('Che cosa può fare')}</h3><p>${t('Ogni permesso si può dare o togliere anche in seguito.')}</p><div role="group" aria-label="${t('Permessi')}">${e.permessi.map(wish)}</div>`,
    submit: v => api('POST', '/extensions', { file: text, permessi: given(v) }),
  });
  if (!r) return;
  if (seen(r.permessi)) await restart(); else await render();
  toast(e.presente ? t('Estensione aggiornata.') : t('Estensione installata.'));
}
