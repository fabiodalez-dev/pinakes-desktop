// The library away from home: a file to keep on the phone, and what was written down in it, brought back here.
import { $, $$, api, fail, field, get, h, icon, inside, put, save, t, toast } from './lib.js';

/** What the file sends in the address, or the lines copied from it. Anything else is left out: a page of others could have written it. */
function read(text) {
  let l;
  try { l = JSON.parse(text); } catch { l = null; }
  const s = (v, n) => typeof v === 'string' ? v.trim().slice(0, n) : '';
  if (!Array.isArray(l)) {
    const bought = [t('Comprato'), 'Comprato'].map(x => x.toLowerCase());
    l = text.split('\n').map(r => { const [title, a, c, p] = r.split('|').map(x => x.trim()); return { t: title, a, c, p: bought.includes((p ?? '').toLowerCase()) }; });
  }
  return l.filter(x => x && typeof x === 'object').slice(0, 200).map(x => ({ t: s(x.t, 300), a: s(x.a, 200), c: s(x.c, 20).replace(/[^\dXx]/g, ''), p: !!x.p, i: Number.isInteger(x.i) ? x.i : null })).filter(x => x.t || x.c);
}

/** What is already here for each: the wanted item it speaks of, or one with the same code or the same title. */
async function compare(x) {
  if (x.i) { const b = await get(`/books/${x.i}`).catch(() => null); if (b && b.is_desiderata && [b.titolo, b.sottotitolo].filter(Boolean).join('. ') === x.t) return { ...x, wish: b }; }
  if (x.c) { const b = (await get('/books', { q: x.c, per: 1 })).items[0]; if (b) return { ...x, [b.is_desiderata ? 'wish' : 'have']: b }; }
  else { const same = (await get('/books', { q: x.t, per: 20 })).items.find(b => b.titolo.toLowerCase() === x.t.toLowerCase()); if (same) return { ...x, [same.is_desiderata ? 'wish' : 'have']: same }; }
  return x;
}

export async function pocket(el, _m, q) {
  // whoever only looks may ask for something, if they are somebody here; nobody else adds
  const wishes = inside.looks && inside.name, may = !inside.looks || wishes, text = q.get('d');
  const list = text ? await Promise.all(read(text).map(compare)) : [];
  // `new`: added as it is; `buy`: a wish that has been bought; otherwise there is nothing to do
  const what = x => x.have ? '' : x.wish ? x.p && !wishes ? 'buy' : '' : 'new';
  const todo = list.filter(what);
  const says = x => x.have ? h`${t('È già nella biblioteca.')} <a class="link" href="#/scheda/${x.have.id}">${x.have.titolo}</a>` : what(x) === 'buy' ? t('Era un desiderio: passa nella collezione.') : x.wish ? t('È già nei desideri.')
    : x.p && !wishes ? t('Comprato: entra nella collezione.') : t('Entra nei desideri.');
  put(el, h`<div class="corpo">
    <div class="testa"><div><h1>${t('In tasca')}</h1><p>${t('L’elenco della biblioteca in un file da tenere sul telefono: si legge e si cerca anche senza connessione.')}</p></div></div>
    ${text ? h`<section class="blocco" id="arrivi"><h2>${t('Arrivati dal telefono')}</h2>${list.length ? h`<ul class="letti">${list.map((x, i) => h`<li><label class="check">${may && what(x) ? h`<input type="checkbox" data-n="${i}" checked>` : ''}<span><b>${x.t || x.c}</b>${x.a ? h`<br>${x.a}` : ''}<br><small>${says(x)}</small></span></label></li>`)}</ul>
      ${!may ? h`<p class="avviso">${t('Da questo dispositivo si può solo guardare. L’elenco va aperto da un dispositivo che può modificare la biblioteca.')}</p>` : todo.length ? h`<br><div class="azioni"><button type="button" class="b p" id="metti">${t('Aggiungi i titoli scelti')}</button></div>` : h`<p>${t('Non c’è altro da aggiungere.')}</p>`}` : h`<p>${t('L’elenco è vuoto o non si legge.')}</p>`}</section>` : ''}
    <section class="blocco"><h2>${t('Salva la copia')}</h2><p>${t('Contiene titoli, autori, editori, codici, posizioni e desideri. Prezzi, voti, note e nomi di chi ha un libro in prestito restano fuori.')}</p><br>
      <div class="azioni"><button type="button" class="b p" id="salva">${icon('telefono')}${t('Salva il file')}</button></div><br>
      <p>${t('Su Android e sui computer il file si apre nel browser: si cerca, e si annota ciò che si trova in libreria. Su iPhone e iPad si apre dall’app File e l’elenco si legge soltanto, perché lì i file non possono eseguire la ricerca.')}</p>
      <p>${t('È una copia di oggi: dopo aver aggiunto altri libri va salvata di nuovo.')} ${inside.is ? '' : t('Si può salvare anche dal telefono, aprendo questa pagina con la biblioteca sui telefoni di casa accesa.')}</p></section>
    ${may ? h`<section class="blocco"><h2>${t('Riporta l’elenco a casa')}</h2><p>${t('Nel file, «Apri la biblioteca con questo elenco» porta qui ciò che è stato annotato. In alternativa l’elenco copiato si incolla qui sotto.')}</p>
      <form id="incolla" novalidate>${field('elenco', t('Elenco copiato'), '', { area: 1 })}<div class="azioni"><button class="b">${t('Controlla l’elenco')}</button></div></form></section>` : ''}</div>`);
  $('#salva', el).onclick = () => save('/pocket').catch(fail);
  $('#incolla', el)?.addEventListener('submit', e => { e.preventDefault(); const v = e.target.elenco.value.trim(); if (v) location.hash = '#/catalogo/tasca?d=' + encodeURIComponent(JSON.stringify(read(v))); });
  $('#metti', el)?.addEventListener('click', async e => {
    e.target.disabled = true;
    let n = 0;
    for (const c of $$('[data-n]:checked', el)) {
      const x = list[c.dataset.n], buy = what(x) === 'buy';
      try {
        if (buy) await api('PUT', `/books/${x.wish.id}`, { is_desiderata: 0 });
        else await api('POST', '/books', await whole(x, x.p && !wishes));
        n++; c.closest('li').querySelector('small').textContent = t('Aggiunto.'); c.remove();
      } catch (z) { c.closest('li').querySelector('small').textContent = z.message; }
    }
    if (n) toast(t('Titoli aggiunti: {n}.', { n }));
    e.target.disabled = !$$('[data-n]', el).length;
  });
}
/** With a code the catalogues are asked, as when adding it by hand; without them what was written down is enough. */
async function whole(x, bought) {
  const is_desiderata = bought ? 0 : 1, b = x.c && !inside.looks ? (await get('/lookup', { isbn: x.c }).catch(() => ({}))).libro : null;
  if (b?.titolo) return { ...b, is_desiderata };
  return { titolo: x.t || t('Codice {c}', { c: x.c }), autori: x.a ? [{ nome: x.a }] : [], ...(x.c ? x.c.length === 10 ? { isbn10: x.c } : /^97[89]/.test(x.c) ? { isbn13: x.c } : { ean: x.c } : {}), is_desiderata, da_ricontrollare: 1 };
}
