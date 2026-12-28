// What happens to an item over the years: readings, notes and photographs, on its own page.
import { $, $$, api, ask, checkbox, day, fail, field, get, h, HALVES, icon, inside, photoUrl, put, rating, starry, suggest, sure, t, toast, today, upload } from './lib.js';
import { render } from './app.js';

const VOTES = () => [['', t('Nessuno')], ...[...HALVES].reverse().map(n => [n, starry(n)])];
/** How a copy is kept: proposed, never imposed. */
export const conditions = () => [t('Come nuovo'), t('Ottimo'), t('Buono'), t('Segni d’uso'), t('Rovinato'), t('Da riparare')];
export const suggestCondition = input => suggest(input, async q => conditions().filter(x => x.toLowerCase().includes(q.toLowerCase())).map(x => ({ label: x })));
export const photoField = label => inside.lends ? '' : field('foto', label, '', { type: 'file', attrs: 'accept="image/jpeg,image/png,image/webp,image/gif" multiple', help: t('JPEG, PNG o WebP. Le foto vengono ridotte e la posizione dello scatto rimossa.') });
/** Sends the pictures one by one; the ones that fail are named, the others stay. */
export async function sendPhotos(book, files, q = {}) {
  const wrong = [];
  for (const f of files) { try { await upload(`/books/${book}/photos?` + new URLSearchParams(q), f); } catch (e) { wrong.push(`${f.name}: ${e.message}`); } }
  if (wrong.length) toast(wrong.join(' '), true);
  return files.length - wrong.length;
}

// the words follow the kind: one reads a book, hears a record, sees a film
const WORDS = kind => kind === 'disco' || kind === 'audiolibro' ? { title: t('Diario di ascolto'), add: t('Aggiungi un ascolto'), edit: t('Modifica l’ascolto'), none: t('Nessun ascolto annotato.') }
  : kind === 'dvd' ? { title: t('Diario di visione'), add: t('Aggiungi una visione'), edit: t('Modifica la visione'), none: t('Nessuna visione annotata.') }
    : kind === 'videogioco' || kind === 'gioco' ? { title: t('Diario di gioco'), add: t('Aggiungi una partita'), edit: t('Modifica la partita'), none: t('Nessuna partita annotata.') }
    : { title: t('Diario di lettura'), add: t('Aggiungi una lettura'), edit: t('Modifica la lettura'), none: t('Nessuna lettura annotata.') };

function readingDialog(b, r) {
  const W = WORDS(b.tipo_media);
  return ask({
    title: r ? W.edit : W.add,
    body: h`<div class="griglia">${field('inizio', t('Iniziato il'), r?.inizio, { type: 'date' })}${field('fine', t('Finito il'), r ? r.fine : today(), { type: 'date' })}</div>${field('voto', t('Voto'), r?.voto, { options: VOTES() })}${checkbox('abbandonata', t('Non finito'), r?.abbandonata)}${field('nota', t('Com’è andata'), r?.nota, { area: 1 })}`,
    submit: v => api(r ? 'PUT' : 'POST', r ? `/readings/${r.id}` : `/books/${b.id}/readings`, v),
  });
}
function noteDialog(b, n) {
  return ask({
    title: n ? t('Modifica la nota') : t('Nuova nota'),
    body: h`${field('testo', t('Nota'), n?.testo, { area: 1, attrs: 'required' })}<div class="griglia">${field('pagina', b.tipo_media === 'libro' ? t('Pagina') : t('Punto'), n?.pagina)}${field('quando', t('Data'), n?.quando ?? today(), { type: 'date' })}</div>${checkbox('citazione', t('È una citazione'), n?.citazione)}`,
    submit: v => api(n ? 'PUT' : 'POST', n ? `/notes/${n.id}` : `/books/${b.id}/notes`, v),
  });
}
export const span = r => r.abbandonata ? [r.inizio && t('dal {d}', { d: day(r.inizio) }), t('non finito')].filter(Boolean).join(', ')
  : r.fine ? r.inizio ? `${day(r.inizio)} – ${day(r.fine)}` : t('finito il {d}', { d: day(r.fine) }) : t('in corso dal {d}', { d: day(r.inizio) });
const ways = (kind, id, name) => h`<div class="azioni"><button class="b ico" data-mod-${kind}="${id}" aria-label="${t('Modifica')}: ${name}" title="${t('Modifica')}">${icon('matita')}</button><button class="b ico" data-del-${kind}="${id}" aria-label="${t('Elimina')}: ${name}" title="${t('Elimina')}">${icon('cestino')}</button></div>`;
export const photoMoment = f => f.momento === 'uscita' ? t('Prima del prestito a {p}', { p: f.persona || '…' }) : f.momento === 'rientro' ? t('Al rientro da {p}', { p: f.persona || '…' }) : '';

export const diarySections = (b, d) => h`${b.is_desiderata ? '' : h`<section class="blocco" id="letture"><div class="testa"><h2>${WORDS(b.tipo_media).title}</h2><button class="b" data-nuova-lettura>${icon('piu')}${WORDS(b.tipo_media).add}</button></div>
  ${d.letture.length ? h`<ul class="righe">${d.letture.map(r => h`<li><div><b>${span(r)}</b> ${rating(r.voto)}${r.nota ? h`<p class="testo">${r.nota}</p>` : ''}</div>${ways('lettura', r.id, day(r.fine || r.inizio))}</li>`)}</ul>` : h`<p>${WORDS(b.tipo_media).none}</p>`}</section>`}
  <section class="blocco" id="appunti"><div class="testa"><h2>${t('Note e citazioni')}</h2><button class="b" data-nuova-nota>${icon('piu')}${t('Aggiungi una nota')}</button></div>
  ${d.appunti.length ? h`<ul class="righe">${d.appunti.map(n => h`<li><div>${n.citazione ? h`<blockquote class="testo">${n.testo}</blockquote>` : h`<p class="testo">${n.testo}</p>`}<small>${[n.pagina && (b.tipo_media === 'libro' && /^\d/.test(n.pagina) ? t('pagina {n}', { n: n.pagina }) : n.pagina), day(n.quando)].filter(Boolean).join(' · ')}${n.segno_id ? h` · <a class="link" href="#/leggi/${n.digitale_id}?segno=${n.segno_id}">${t('Apri nel libro')}</a>` : ''}</small></div>${ways('nota', n.id, n.testo.slice(0, 40))}</li>`)}</ul>` : h`<p>${t('Scrivi un pensiero o copia una frase: resta qui, con la pagina e la data.')}</p>`}</section>
  <section class="blocco" id="foto"><div class="testa"><h2>${t('Foto')}</h2><label class="b">${icon('foto')}${t('Aggiungi foto')}<input type="file" class="sr" accept="image/jpeg,image/png,image/webp,image/gif" multiple></label></div>
  ${d.foto.length ? h`<ul class="foto">${d.foto.map(f => h`<li><button type="button" data-apri="${f.id}" aria-label="${t('Apri la foto')}${f.didascalia ? ': ' + f.didascalia : ''}"><img src="${photoUrl(f, true)}" alt="" loading="lazy"></button>${f.didascalia || photoMoment(f) ? h`<small>${f.didascalia || photoMoment(f)}</small>` : ''}</li>`)}</ul>` : h`<p>${t('Foto della dedica, dei difetti o della collocazione, collegate a questa copia.')}</p>`}</section>`;

/** The photographs of an item, one at a time. */
export async function photoDialog(b, list, id) {
  let at = Math.max(0, list.findIndex(f => f.id === +id)), again = false;
  const d = document.createElement('dialog');
  d.className = 'vista'; d.setAttribute('aria-label', t('Foto'));
  const draw = () => {
    const f = list[at];
    put(d, h`<img src="${photoUrl(f)}" alt="${f.didascalia || t('Foto')}"><form><label class="f"><span class="sr">${t('Didascalia')}</span><input name="didascalia" value="${f.didascalia}" placeholder="${t('Didascalia')}" maxlength="300"></label><button class="b">${t('Salva')}</button></form>
      <p>${[photoMoment(f), day(f.quando), list.length > 1 ? t('{n} di {m}', { n: at + 1, m: list.length }) : ''].filter(Boolean).join(' · ')}</p>
      <div class="azioni">${list.length > 1 ? h`<button class="b ico" data-prima aria-label="${t('Foto precedente')}" title="${t('Foto precedente')}">${icon('su')}</button><button class="b ico" data-dopo aria-label="${t('Foto successiva')}" title="${t('Foto successiva')}">${icon('giu')}</button>` : ''}<button class="b" data-cop>${t('Usa come copertina')}</button><button class="b d" data-via>${t('Elimina')}</button><button class="b p" data-chiudi>${t('Chiudi')}</button></div>`);
    const go = n => { at = (at + n + list.length) % list.length; draw(); };
    $('[data-prima]', d)?.addEventListener('click', () => go(-1)); $('[data-dopo]', d)?.addEventListener('click', () => go(1));
    $('[data-chiudi]', d).onclick = () => d.close();
    $('form', d).onsubmit = async e => { e.preventDefault(); try { f.didascalia = e.target.didascalia.value; await api('PUT', `/photos/${f.id}`, { didascalia: f.didascalia }); again = true; toast(t('Salvato.')); } catch (x) { fail(x); } };
    $('[data-cop]', d).onclick = async () => { try { await api('POST', `/photos/${f.id}/cover`); again = true; toast(t('Copertina cambiata.')); d.close(); } catch (x) { fail(x); } };
    $('[data-via]', d).onclick = async () => {
      if (!await sure(t('Eliminare questa foto?'), t('L’operazione non si può annullare.'), t('Elimina'))) return;
      try { await api('DELETE', `/photos/${f.id}`); again = true; list.splice(at, 1); if (!list.length) return d.close(); at = Math.min(at, list.length - 1); draw(); } catch (x) { fail(x); }
    };
  };
  draw(); document.body.append(d); d.showModal(); $('[data-chiudi]', d).focus();
  await new Promise(ok => d.addEventListener('close', ok));
  d.remove();
  if (again) render();
}

export function wireDiary(el, b, d) {
  const done = async (x, say = t('Salvato.')) => { if (await x) { toast(say); render(); } };
  const drop = async (path, title) => { if (!await sure(title, t('L’operazione non si può annullare.'), t('Elimina'))) return; try { await api('DELETE', path); render(); } catch (e) { fail(e); } };
  $('[data-nuova-lettura]', el)?.addEventListener('click', () => done(readingDialog(b)));
  $('[data-nuova-nota]', el).onclick = () => done(noteDialog(b));
  $$('[data-mod-lettura]', el).forEach(x => x.onclick = () => done(readingDialog(b, d.letture.find(r => r.id === +x.dataset.modLettura))));
  $$('[data-del-lettura]', el).forEach(x => x.onclick = () => drop(`/readings/${x.dataset.delLettura}`, t('Eliminare questa voce del diario?')));
  $$('[data-mod-nota]', el).forEach(x => x.onclick = () => done(noteDialog(b, d.appunti.find(r => r.id === +x.dataset.modNota))));
  $$('[data-del-nota]', el).forEach(x => x.onclick = () => drop(`/notes/${x.dataset.delNota}`, t('Eliminare questa nota?')));
  $('#foto input', el).onchange = async e => { const n = await sendPhotos(b.id, [...e.target.files]); if (n) { toast(t('Foto aggiunte: {n}', { n })); render(); } };
  $$('[data-apri]', el).forEach(x => x.onclick = () => photoDialog(b, d.foto, x.dataset.apri));
}

/** The photographs taken of a loan, from the list of the loans. */
export async function loanPhotos(l) {
  const list = (await get(`/books/${l.libro_id}/diary`)).foto.filter(f => f.prestito_id === l.id);
  if (list.length) await photoDialog({ id: l.libro_id }, list, list[0].id);
}
