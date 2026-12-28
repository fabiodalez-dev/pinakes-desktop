// The people who borrow: the directory, the page of each one, and the desk where things go out and come back.
import { linkDialog } from './requests.js';
import { $, $$, api, ask, count, day, fail, faceUrl, field, get, h, icon, inside, put, suggest, sure, t, toast, undoWord, upload } from './lib.js';
import { go, render } from './app.js';
import { labelDialog } from './books.js';
import { backDialog, historyDialog, LATER, loanDays, loanTable, wireLoans } from './rest.js';
import { between } from './loans.js';
import { readButton, reader, whichCopy } from './places.js';

const face = p => h`<span class="volto">${p.foto ? h`<img src="${faceUrl(p)}" alt="">` : icon('gente')}</span>`;
function personDialog(p) {
  return ask({
    title: p?.id ? t('Modifica persona') : t('Nuova persona'),
    body: h`${field('nome', t('Nome'), p?.nome, { attrs: 'required maxlength="200"' })}${field('contatti', t('Contatti'), p?.contatti, { area: 1, help: t('Uno per riga: telefono, email, indirizzo.') })}${field('gruppi', t('Gruppi'), p?.gruppi?.join(', '), { ph: t('Famiglia, colleghi, 3B'), help: t('Separati da una virgola.') })}${field('nota', t('Nota'), p?.nota, { area: 1 })}`,
    submit: v => api(p?.id ? 'PUT' : 'POST', '/people' + (p?.id ? '/' + p.id : ''), { ...v, gruppi: v.gruppi.split(',').map(g => g.trim()).filter(Boolean) }),
  });
}

export async function people(el, _m, q) {
  const find = q.get('q') || '', group = q.get('gruppo') || '', r = await get('/people', { q: find, gruppo: group });
  const to = (gruppo, q) => '/persone' + (gruppo || q ? '?' + new URLSearchParams({ ...(gruppo ? { gruppo } : {}), ...(q ? { q } : {}) }) : '');
  put(el, h`<div class="testa"><div><h1>${t('Persone')}</h1><p>${t('Contatti, tessere e prestiti in corso di ogni persona.')}</p></div><div class="azioni"><a class="b" href="#/prestiti">${t('Prestiti')}</a>${r.items.length ? h`<button class="b" data-solo id="tessere">${icon('tag')}${t('Tessere')}</button>` : ''}<button class="b p" id="n">${icon('piu')}${t('Nuova persona')}</button></div></div>
    ${r.gruppi.length ? h`<div class="chips">${[{ nome: '' }, ...r.gruppi].map(g => h`<a class="b ${g.nome === group ? 'p' : ''}" href="#${to(g.nome, find)}" ${g.nome === group ? h`aria-current="true"` : ''}>${g.nome || t('Tutti')}</a>`)}</div>` : ''}
    <form class="barra" role="search"><label class="cerca">${icon('cerca')}<span class="sr">${t('Cerca tra le persone')}</span><input type="search" name="q" value="${find}" placeholder="${t('Nome o contatto')}"></label><button class="b" type="button" data-solo id="unisci" disabled>${icon('unisci')}${t('Unisci')}</button></form>
    ${r.items.length ? h`<div class="tabw"><table class="tab"><thead><tr><th><span class="sr">${t('Seleziona')}</span></th><th>${t('Nome')}</th><th>${t('Gruppi')}</th><th class="num">${t('Ha adesso')}</th><th class="num">${t('In tutto')}</th></tr></thead><tbody>${r.items.map(p => h`<tr><td><input type="checkbox" value="${p.id}" aria-label="${t('Seleziona')} ${p.nome}"></td><td><a href="#/persone/${p.id}">${p.nome}</a>${p.contatti ? h`<br><small>${p.contatti.split('\n')[0]}</small>` : ''}</td><td>${p.gruppi.join(', ')}</td><td class="num">${count(p.fuori)}</td><td class="num">${count(p.prestiti)}</td></tr>`)}</tbody></table></div>`
    : h`<div class="vuoto"><h2>${find || group ? t('Nessuna persona corrisponde') : t('Ancora nessuno')}</h2><p>${t('Chi riceve un prestito compare qui da sé.')}</p></div>`}`);
  $('#n', el).onclick = async () => { const p = await personDialog(); if (p) { toast(t('Salvato.')); go('/persone/' + p.id); } };
  $('form', el).onsubmit = e => { e.preventDefault(); go(to(group, e.target.q.value.trim())); };
  const sel = () => $$('tbody input:checked', el).map(c => r.items.find(x => x.id == c.value));
  el.addEventListener('change', e => { if (e.target.type === 'checkbox') $('#unisci', el).disabled = sel().length < 2; });
  $('#tessere', el)?.addEventListener('click', () => labelDialog({ tessere: true, ids: (sel().length ? sel() : r.items).map(p => p.id) }));
  $('#unisci', el).onclick = () => ask({
    title: t('Unisci'), ok: t('Unisci'), body: h`<p>${t('Sono la stessa persona scritta in più modi: prestiti, contatti e note passano al nome che scegli.')}</p>${field('tieni', t('Nome da tenere'), sel()[0].id, { options: sel().map(x => [x.id, x.nome]) })}`,
    submit: v => api('POST', '/people/merge', { tieni: +v.tieni, altri: sel().map(x => x.id).filter(i => i !== +v.tieni) }),
  }).then(o => { if (o) { toast(t('Persone unite.')); render(); } });
}

export async function person(el, m) {
  const id = +m[1], [p, { items }] = await Promise.all([get(`/people/${id}`), get('/loans', { persona: id })]);
  const now = items.filter(l => !l.data_restituzione), past = items.filter(l => l.data_restituzione);
  put(el, h`<div class="testa"><div class="barra">${face(p)}<div><h1>${p.nome}</h1><p>${p.codice}</p></div></div><div class="azioni"><a class="b p" href="#/banco?persona=${id}">${icon('mano')}${t('Presta')}</a><button class="b" id="mod">${icon('matita')}${t('Modifica')}</button><label class="b" data-solo>${icon('foto')}<span>${p.foto ? t('Cambia foto') : t('Aggiungi una foto')}</span><input type="file" class="sr" id="viso" accept="image/jpeg,image/png,image/webp,image/gif"></label>${p.foto ? h`<button class="b" data-solo id="senza">${t('Togli la foto')}</button>` : ''}${inside.is ? '' : h`<button class="b" id="pagina">${icon('telefono')}${t('La sua pagina')}</button>`}<button class="b" data-solo id="tes">${icon('tag')}${t('Tessera')}</button>${items.length && !inside.is ? h`<button class="b" id="storico">${icon('file')}${t('Esporta')}</button>` : ''}<button class="b d" data-solo id="canc">${icon('cestino')}${t('Elimina')}</button></div></div>
    ${p.gruppi.length ? h`<div class="chips">${p.gruppi.map(g => h`<a class="chip" href="#/persone?gruppo=${encodeURIComponent(g)}">${g}</a>`)}</div>` : ''}
    ${p.contatti ? h`<section class="blocco"><h2>${t('Contatti')}</h2><p class="testo">${p.contatti}</p></section>` : ''}${p.nota ? h`<section class="blocco"><h2>${t('Nota')}</h2><p class="testo">${p.nota}</p></section>` : ''}
    <section class="blocco" id="adesso"><h2>${t('Ha adesso')}</h2>${now.length ? loanTable(now, true) : h`<p>${t('Niente.')}</p>`}</section>
    ${past.length ? h`<section class="blocco" id="prima"><h2>${t('Ha avuto')}</h2>${loanTable(past, true)}</section>` : ''}<div id="fra"></div>`);
  wireLoans(el);
  await between($('#fra', el), id);
  $('#mod', el).onclick = async () => { if (await personDialog(p)) { toast(t('Salvato.')); render(); } };
  $('#viso', el).onchange = async e => { try { await upload(`/people/${id}/photo`, e.target.files[0]); render(); } catch (x) { fail(x); } };
  $('#senza', el)?.addEventListener('click', () => api('DELETE', `/people/${id}/photo`).then(render, fail));
  $('#pagina', el)?.addEventListener('click', () => linkDialog(p));
  $('#tes', el).onclick = () => labelDialog({ tessere: true, ids: [id] });
  $('#storico', el)?.addEventListener('click', () => historyDialog({ persona: id }));
  $('#canc', el).onclick = async () => {
    if (!await sure(t('Eliminare «{t}»?', { t: p.nome }), t('Contatti, nota e foto vengono eliminati. Nello storico dei prestiti resta solo il nome.'), t('Elimina'))) return;
    try { await api('DELETE', `/people/${id}`); toast(t('Eliminato.')); go('/persone'); } catch (e) { fail(e); }
  };
}

/** One page to lend and to take back: a card or a name, then the items one after the other. */
export async function desk(el, _m, q) {
  let who = q.get('persona') ? await get(`/people/${+q.get('persona')}`) : null;
  const done = [], due = LATER(await loanDays());
  put(el, h`<div class="testa"><div><h1>${t('Presta e riprendi')}</h1><p>${t('Leggi una tessera o scrivi un nome, poi i codici dei titoli da prestare. Un titolo già in prestito viene registrato come restituito.')}</p></div><div class="azioni"><a class="b" href="#/prestiti">${t('Prestiti')}</a><a class="b" href="#/persone">${t('Persone')}</a></div></div>
    <form id="lettura" class="barra"><label class="cerca sugg">${icon('cerca')}<span class="sr">${t('Tessera, nome o codice')}</span><input name="codice" spellcheck="false" data-primo placeholder="${t('Tessera, nome o codice')}"></label>${readButton()}<button class="b">${t('Registra')}</button></form>
    <section class="blocco" id="chi"></section><p class="avviso" role="status"></p><ul class="righe" id="fatti"></ul>`);
  const form = $('#lettura', el), box = $('#chi', el), say = m => ($('[role=status]', el).textContent = m);
  const see = () => {
    put(box, who ? h`<div class="testa"><div class="barra">${face(who)}<div><h2><a class="link" href="#/persone/${who.id}">${who.nome}</a></h2><p>${t('Ha adesso: {n}', { n: count(who.fuori) })}</p></div></div><button type="button" class="b" data-altri>${t('Ho finito con {p}', { p: who.nome })}</button></div>${field('scadenza', t('Rientro previsto'), $('[name=scadenza]', box)?.value ?? due, { type: 'date' })}`
      : h`<h2>${t('Nessuna persona scelta')}</h2><p>${t('Senza una persona si registrano solo le restituzioni.')}</p>`);
    $('[data-altri]', box)?.addEventListener('click', () => set(null));
    form.codice.focus();
  };
  const set = p => { who = p; see(); return say(p ? t('Leggi i codici dei titoli da prestare a {p}.', { p: p.nome }) : t('Leggi una tessera, scrivi un nome o leggi il codice di un titolo restituito.')); };
  const log = (x, text, ...acts) => {
    const li = put(document.createElement('li'), h`<div><a href="#/libro/${x.copia.libro_id}"><b>${x.copia.titolo}</b></a><br><small>${text}</small></div><div class="azioni">${acts.map(([l], i) => h`<button type="button" class="b" data-n="${i}">${l}</button>`)}</div>`);
    $$('[data-n]', li).forEach(b => b.onclick = async () => { try { await acts[b.dataset.n][1](li); } catch (e) { fail(e); } });
    done.push(li); $('#fatti', el).prepend(li); say(`${x.copia.titolo}: ${text}`);
  };
  const recount = async () => { if (who) { who = await get(`/people/${who.id}`); see(); } };
  const undone = f => [undoWord(), async li => { await f(); li.remove(); say(t('Annullato.')); await recount(); }];
  const take = async (codice, copia_id) => {
    const r = await api('POST', '/desk', { codice, copia_id, persona_id: who?.id, data_scadenza: who ? $('[name=scadenza]', box).value : '' });
    if (r.tipo === 'persona') return set(r.persona);
    if (r.tipo === 'scegli') { const k = await whichCopy(r.copie); return k ? take('', k) : ''; }
    if (r.tipo === 'ignoto') {
      // a word is a name; anything with a number in it is a code read badly
      if (/\d/.test(r.codice)) return say(t('Nessuna scheda ha il codice {c}.', { c: r.codice }));
      say(t('{p} non è tra le persone registrate.', { p: r.codice }));
      const p = await personDialog({ nome: r.codice, gruppi: [] });
      return p ? set(p) : '';
    }
    if (r.tipo === 'prestato') { const until = $('[name=scadenza]', box).value; log(r, until ? t('Prestato a {p} fino al {d}', { p: r.persona, d: day(until) }) : t('Prestato a {p}', { p: r.persona }), undone(() => api('DELETE', `/loans/${r.prestito}`))); }
    else {
      const loan = async () => (await get('/loans', { libro: r.copia.libro_id })).items.find(l => l.id === r.prestito);
      log(r, `${t('Restituito da {p}', { p: r.copia.persona })}${r.attesa ? `. ${t('Prenotato da {p}.', { p: r.attesa.persona })}` : ''}`, [t('Com’è tornato?'), async () => backDialog(await loan(), () => {})], undone(() => api('POST', `/loans/${r.prestito}/reopen`)));
    }
    const text = $('[role=status]', el).textContent;
    await recount();
    return text;
  };
  reader(form, c => take(c));
  suggest(form.codice, async s => s && !/\d/.test(s) ? (await get('/people', { q: s })).items.map(p => ({ label: p.nome, note: p.gruppi.join(', '), p })) : [], x => { form.codice.value = ''; set(x.p); });
  see(); set(who);
}
