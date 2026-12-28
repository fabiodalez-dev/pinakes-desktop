// The people of the house: who they are and what they may do, chosen at the computer; and what each writes of their own.
import { $, $$, api, ask, checkbox, count, fail, field, get, h, icon, inside, put, statesOf, stars, sure, t, toast, waitFocus, wireStars } from './lib.js';
import { render, restart } from './app.js';
import { inviteTo } from './home.js';
import { shelfGrid } from './books.js';
import { resetFill } from './fill.js';
import { hush } from './player.js';
import { endBatch } from './tidy.js';

const MAY = () => ({ guarda: t('Guarda soltanto'), presta: t('Presta e riprende'), gestisce: t('Modifica tutto') });
/** What the one who keeps the library is called, here and in the choice on top. */
export const keeper = s => s.nome_lettore || t('Proprietario');

export async function readersBox(el) {
  const draw = async () => {
    const [{ items }, set, { items: tags }] = await Promise.all([get('/readers'), get('/settings'), get('/tags')]);
    put(el, h`<div class="testa"><h2>${t('Persone di casa')}</h2></div>
      <p>${t('Ogni persona ha letture, voti, note, obiettivi e desideri propri sugli stessi scaffali. I dati già presenti restano al proprietario.')}</p><br>
      ${items.length ? h`<div class="tabw"><table class="tab" id="lettori"><thead><tr><th>${t('Nome')}</th><th>${t('Dal suo telefono')}</th><th>${t('Non vede')}</th><th><span class="sr">${t('Azioni')}</span></th></tr></thead><tbody>
        <tr><td>${keeper(set)}</td><td>${t('Modifica tutto')}</td><td></td><td><div class="azioni"><button type="button" class="b ico" id="io" aria-label="${t('Cambia il tuo nome')}" title="${t('Cambia il tuo nome')}">${icon('matita')}</button></div></td></tr>
        ${items.map(p => h`<tr data-id="${p.id}"><td>${p.nome}</td><td>${MAY()[p.livello]}</td><td>${p.livello === 'gestisce' ? '' : [p.eta != null && t('titoli oltre i {n} anni', { n: p.eta }), ...p.tag.map(x => x.nome), p.nascosti && t('{n} scelti a mano', { n: count(p.nascosti) })].filter(Boolean).join(', ')}</td><td><div class="azioni"><button type="button" class="b" data-invita>${icon('telefono')}${t('Invita')}</button><button type="button" class="b ico" data-mod aria-label="${t('Modifica')} ${p.nome}">${icon('matita')}</button><button type="button" class="b ico" data-via aria-label="${t('Elimina')} ${p.nome}">${icon('cestino')}</button></div></td></tr>`)}</tbody></table></div><br>
        <p>${t('Su questo computer la persona si cambia dal menu in alto, senza password e senza limiti. I limiti valgono sui telefoni invitati per nome. Con la password o con un codice senza nome sono visibili tutti i titoli.')}</p><br>` : ''}
      <div class="azioni"><button type="button" class="b ${items.length ? '' : 'p'}" id="nuova">${icon('piu')}${t('Aggiungi una persona')}</button></div>`);
    const edit = async p => {
      const r = await ask({
        title: p ? t('Modifica persona') : t('Nuova persona'),
        body: h`${field('nome', t('Nome'), p?.nome, { attrs: 'required maxlength="60"' })}${field('livello', t('Dal suo telefono'), p?.livello ?? 'guarda', { options: Object.entries(MAY()) })}
          ${field('eta', t('Età'), p?.eta, { type: 'number', attrs: 'min="0" max="99"', help: t('I titoli con un’età consigliata più alta vengono nascosti. Se vuota, sono visibili tutti.') })}
          ${tags.length ? h`<fieldset><legend>${t('Tag nascosti')}</legend>${tags.map(x => checkbox('tag_' + x.id, x.nome, p?.tag.some(y => y.id === x.id)))}</fieldset>` : ''}<p>${t('Per nascondere un solo titolo, aprilo e premi «Chi lo vede».')}</p>`,
        submit: v => api(p ? 'PUT' : 'POST', '/readers' + (p ? '/' + p.id : ''), { nome: v.nome, livello: v.livello, eta: v.eta, tag: tags.filter(x => v['tag_' + x.id]).map(x => x.id) }),
      });
      if (r) { toast(t('Salvato.')); await restart(); }
    };
    $('#nuova', el).onclick = () => edit();
    $('#io', el)?.addEventListener('click', async () => { if (await ask({ title: t('Cambia il tuo nome'), body: field('nome_lettore', t('Nome'), set.nome_lettore, { attrs: 'maxlength="60"' }), submit: v => api('PUT', '/settings', v) })) await restart(); });
    $$('tbody tr[data-id]', el).forEach(tr => {
      const p = items.find(x => x.id == tr.dataset.id);
      $('[data-mod]', tr).onclick = () => edit(p);
      $('[data-invita]', tr).onclick = () => inviteTo(p).catch(fail);
      $('[data-via]', tr).onclick = async () => {
        if (!await sure(t('Eliminare «{t}»?', { t: p.nome }), t('Vengono eliminati letture, voti, note, obiettivi e desideri di questa persona. I suoi telefoni perdono l’accesso. I libri restano.'), t('Elimina'))) return;
        try { await api('DELETE', '/readers/' + p.id); toast(t('Eliminato.')); await restart(); } catch (e) { fail(e); }
      };
    });
  };
  await draw();
}

/** Who sits at the computer, chosen on top of every page. With nobody else at home there is nothing to choose. */
export async function chooser(el) {
  if (inside.is) return put(el, inside.name ? h`<span>${inside.name}</span>` : '');
  const { items, ora } = await get('/readers');
  inside.house = items;
  if (!items.length) return put(el, '');
  put(el, h`<label><span class="sr">${t('Chi usa la biblioteca adesso')}</span><select>${[[0, keeper(await get('/settings'))], ...items.map(p => [p.id, p.nome])].map(([k, l]) => h`<option value="${k}" ${k === (ora ?? 0) ? h`selected` : ''}>${l}</option>`)}</select></label>`);
  $('select', el).onchange = async e => {
    const id = +e.target.value || null;
    e.target.disabled = true;
    // what plays is of who was here: it stops, and its place is saved, before the name changes
    // the names are drawn again apart from the page, and may come after it: then the focus waits for them
    try { await endBatch(); resetFill(); await hush(); await api('PUT', '/readers/now', { id }); await restart(); const now = $('#lettore select'); now ? now.focus() : waitFocus('#lettore select'); } catch (x) { fail(x); render(); }
  };
}

/** For whom an item is there. */
export async function whoSees(b) {
  const { items } = await get(`/books/${b.id}/hidden`), limited = items.filter(p => p.livello !== 'gestisce');
  const r = await ask({
    title: t('Chi lo vede'),
    body: h`<p>${t('Il titolo non compare sui telefoni delle persone non selezionate: né nelle ricerche, né nei totali, né nei prestiti.')}</p>${items.map(p => p.livello === 'gestisce' ? h`<p>${t('{p}: nessun limite.', { p: p.nome })}</p>` : h`${checkbox('p' + p.id, p.nome, !p.nascosto)}${p.per_eta ? h`<small>${(p.eta_ignota ? t('Nascosto: la classificazione d’età non è riconosciuta.') : t('Nascosto per l’età consigliata.'))}</small>` : p.per_tag ? h`<small>${t('Nascosto dal tag «{t}».', { t: p.per_tag })}</small>` : ''}`)}`,
    submit: v => api('PUT', `/books/${b.id}/hidden`, { lettori: limited.filter(p => !v['p' + p.id]).map(p => p.id) }),
  });
  if (r) toast(t('Salvato.'));
}

/** On the phone of somebody invited by name: their own reading, on the page to look at an item. */
export const mineBox = b => !inside.name || !inside.looks ? '' : b.is_desiderata ? h`<section id="mia"><button type="button" class="b" data-voglio>${icon('cuore')}${b.desidera ? t('Togli dai miei desideri') : t('Aggiungi ai miei desideri')}</button></section>`
  : h`<section id="mia"><h2>${t('Lettura')}</h2><div class="griglia">${field('stato_lettura', t('Stato'), b.stato_lettura, { options: Object.entries(statesOf(b.tipo_media)).map(([k, l]) => [k, t(l)]) })}<div class="f">${t('Voto')}<br>${stars(b.rating)}</div></div>${field('private_comment', t('Nota personale'), b.private_comment, { area: 1, help: t('Non è visibile dagli altri telefoni.') })}</section>`;
export function wireMine(el, b) {
  const box = $('#mia', el); if (!box) return;
  // after a choice the page is drawn again, and focus goes back to the control that made it; a note changes nothing else on the page, and is saved on the way to another control, which keeps the focus
  const send = async (v, used) => { try { await api('PUT', `/books/${b.id}`, v); toast(t('Salvato.')); if (!used) return; waitFocus(used); render(); } catch (e) { fail(e); } };
  const star = () => { const a = document.activeElement; return !box.contains(a) ? '#mia .stelle' : a.dataset.voto ? `#mia [data-voto="${a.dataset.voto}"]` : '#mia [data-mezza]'; };
  $$('[name]', box).forEach(i => i.onchange = () => send({ [i.name]: i.value }, i.matches('select') && `#mia [name=${i.name}]`));
  if (!b.is_desiderata) wireStars(box, b.rating, rating => send({ rating }, star()));
  $('[data-voglio]', box)?.addEventListener('click', async () => { try { await api('PUT', `/books/${b.id}/wish`, { desidera: !b.desidera }); waitFocus('#mia [data-voglio]'); render(); } catch (e) { fail(e); } });
}

/** The wishes of who holds the phone, and the ones of the others to agree with. */
export async function wishes(el) {
  const all = (await get('/books', { desiderata: 'casa', per: 200 })).items, mine = all.filter(b => b.desidera), others = all.filter(b => !b.desidera);
  put(el, h`<div class="corpo"><div class="testa"><div><h1>${t('Desideri')}</h1><p>${t('Visibili anche al proprietario della biblioteca.')}</p></div><button type="button" class="b p" id="n">${icon('piu')}${t('Aggiungi un desiderio')}</button></div>
    ${mine.length ? shelfGrid(mine, null, 'scheda') : h`<div class="vuoto"><h2>${t('Nessun desiderio in lista')}</h2><p></p></div>`}
    ${others.length ? h`<section class="sez"><h2>${t('Desideri degli altri')}</h2><br>${shelfGrid(others, null, 'scheda')}</section>` : ''}</div>`);
  $('#n', el).onclick = async () => {
    const r = await ask({ title: t('Aggiungi un desiderio'), body: h`${field('titolo', t('Titolo'), '', { attrs: 'required' })}${field('autore', t('Autore'), '')}${field('isbn13', 'ISBN', '', { attrs: 'inputmode="numeric"' })}`,
      submit: v => api('POST', '/books', { titolo: v.titolo, ...(v.isbn13.trim() ? { isbn13: v.isbn13 } : {}), autori: v.autore.trim() ? [{ nome: v.autore.trim() }] : [], is_desiderata: 1 }) });
    if (r) { toast(t('Salvato.')); render(); }
  };
}
