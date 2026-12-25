import { showError, $, $$, api, ask, backup, by, checkbox, chooseFolder, count, cover, day, fail, field, frameTheme, genreTree, get, h, icon, locale, MEDIA, mini, moment, money, names, native, openFolder, openLink, pager, put, rating, restoreFrom, save, shelf, shown, suggest, sure, t, toast, today, upload, values, waitFocus } from './lib.js';
import { homeBox } from './home.js';
import { go, render, restart } from './app.js';
import { credits, discogsBox, switches, turnedOff, wireDiscogs } from './services.js';
import { bars, dots, wireCharts } from './charts.js';
import { complete, exportDialog, labelDialog, length, shelfDialog, shelfGrid, UNDER } from './books.js';
import { copyChoice } from './exemplars.js';
import { loanPhotos, photoField, sendPhotos, suggestCondition } from './diary.js';

// ---- loans -----------------------------------------------------------------
const status = l => l.data_restituzione ? h`<span class="stato letto">${t('Restituito il {d}', { d: day(l.data_restituzione) })}</span>` : l.scaduto ? h`<span class="stato scaduto">${t('Scaduto')}</span>` : h`<span class="stato fuori">${t('Fuori')}</span>`;
/** What was written about a loan, under the person. */
const about = l => [l.note, l.stato_uscita && t('Uscito: {s}', { s: l.stato_uscita }), l.stato_rientro && t('Rientrato: {s}', { s: l.stato_rientro }), l.nota_rientro].filter(Boolean);
export const loanTable = (items, title) => h`<div class="tabw"><table class="tab"><thead><tr>${title ? h`<th>${t('Libro')}</th>` : ''}<th>${t('A chi')}</th><th>${t('Dal')}</th><th>${t('Rientro')}</th><th>${t('Stato')}</th><th><span class="sr">${t('Azioni')}</span></th></tr></thead><tbody>${items.map(l => h`<tr>${title ? h`<td><a href="#/libro/${l.libro_id}">${l.titolo}</a>${l.copia ? h`<br><small>${t('Copia {n}', { n: l.copia })}</small>` : ''}</td>` : ''}<td>${l.persona}${!title && l.copia ? h`<br><small>${t('Copia {n}', { n: l.copia })}</small>` : ''}${l.contatto ? h`<br>${l.contatto}` : ''}${about(l).map(x => h`<br><small>${x}</small>`)}${l.foto ? h`<br><button class="link" data-foto="${l.id}">${t('Foto: {n}', { n: l.foto })}</button>` : ''}</td><td>${day(l.data_prestito)}</td><td>${day(l.data_scadenza)}</td><td>${status(l)}</td><td><div class="azioni">${l.data_restituzione ? '' : h`<button class="b" data-rit="${l.id}">${t('Restituito')}</button>${l.scaduto ? h`<button class="b" data-ric="${l.id}">${t('Promemoria')}</button>` : ''}`}<button class="b ico" data-mod="${l.id}" aria-label="${t('Modifica')}">${icon('matita')}</button><button class="b ico" data-del="${l.id}" aria-label="${t('Elimina')}">${icon('cestino')}</button></div></td></tr>`)}</tbody></table></div>`;
const LATER = days => new Date(Date.now() + days * 864e5 - new Date().getTimezoneOffset() * 6e4).toISOString().slice(0, 10);
const loanDays = async () => +(await get('/settings')).giorni_prestito || 30;
/** How it came back: after the fact, so that giving a book back stays one click. */
async function backDialog(l) {
  const r = await ask({
    title: t('Com’è tornato?'), body: h`${field('stato_rientro', t('Condizioni al rientro'), l.stato_rientro ?? l.stato_uscita, { sugg: 1 })}${field('nota_rientro', t('Nota'), l.nota_rientro, { area: 1 })}${photoField(t('Foto al rientro'))}`,
    ready: d => suggestCondition($('[name=stato_rientro]', d)),
    submit: async ({ foto, ...v }, f) => { await api('PUT', `/loans/${l.id}`, v); await sendPhotos(l.libro_id, [...f.foto.files], { prestito: l.id, momento: 'rientro' }); },
  });
  if (r) { toast(t('Salvato.')); render(); }
}
async function loanDialog(l) {
  const open = !l.data_restituzione, days = await loanDays(), b = open && l.copie_totali > 1 ? await get(`/books/${l.libro_id}`) : {};
  return !!await ask({
    title: t('Modifica prestito'),
    body: h`${open ? h`${field('persona', t('A chi'), l.persona, { attrs: 'required' })}<div class="griglia">${field('data_prestito', t('Dal'), l.data_prestito, { type: 'date' })}${field('data_scadenza', t('Rientro previsto'), l.data_scadenza, { type: 'date', help: h`<button type="button" class="link" data-proroga>${t('Altri {n} giorni da oggi', { n: days })}</button>` })}</div>` : h`<p>${l.persona}, ${day(l.data_prestito)} – ${day(l.data_restituzione)}</p>`}
      ${copyChoice(b, l.copia_id)}${field('contatto', t('Contatto'), l.contatto)}${field('stato_uscita', t('Condizioni all’uscita'), l.stato_uscita, { sugg: 1 })}${open ? '' : h`${field('stato_rientro', t('Condizioni al rientro'), l.stato_rientro, { sugg: 1 })}${field('nota_rientro', t('Nota al rientro'), l.nota_rientro)}`}${field('note', t('Note'), l.note, { area: 1 })}${photoField(open ? t('Foto all’uscita') : t('Foto al rientro'))}`,
    ready: d => { $$('[name=stato_uscita],[name=stato_rientro]', d).forEach(suggestCondition); $('[data-proroga]', d)?.addEventListener('click', () => { $('[name=data_scadenza]', d).value = LATER(days); }); },
    submit: async ({ foto, ...v }, f) => { await api('PUT', `/loans/${l.id}`, v); await sendPhotos(l.libro_id, [...f.foto.files], { prestito: l.id, momento: open ? 'uscita' : 'rientro' }); },
  });
}
export function wireLoans(el) {
  const act = f => async e => { try { if (await f(e.currentTarget.dataset) !== false) render(); } catch (x) { fail(x); } };
  const one = async id => (await get('/loans')).items.find(x => x.id == id);
  $$('[data-rit]', el).forEach(b => b.onclick = act(async d => { await api('POST', `/loans/${d.rit}/return`, { data: '' }); const l = await one(d.rit); toast(t('Restituzione registrata.'), false, [t('Com’è tornato?'), () => backDialog(l)]); }));
  $$('[data-del]', el).forEach(b => b.onclick = act(async d => await sure(t('Eliminare questo prestito?'), t('Sparisce anche dallo storico.'), t('Elimina')) ? api('DELETE', `/loans/${d.del}`) : false));
  $$('[data-mod]', el).forEach(b => b.onclick = act(async d => loanDialog(await one(d.mod))));
  $$('[data-foto]', el).forEach(b => b.onclick = async () => { try { await loanPhotos(await one(b.dataset.foto)); } catch (x) { fail(x); } });
  $$('[data-ric]', el).forEach(b => b.onclick = async () => {
    const l = await one(b.dataset.ric);
    // the text is only shown and copied: nothing is sent from here
    await ask({ title: t('Promemoria per {p}', { p: l.persona }), ok: t('Copia'), body: h`${field('testo', t('Messaggio'), t('Ciao {p}, ti ricordi di «{t}»? Te l’ho prestato il {d} e lo aspettavo per il {s}. Grazie!', { p: l.persona, t: l.titolo, d: day(l.data_prestito), s: day(l.data_scadenza) }), { area: 1, help: l.contatto ? t('Contatto: {c}', { c: l.contatto }) : t('Copialo e invialo come preferisci.') })}`,
      submit: async v => { try { await navigator.clipboard.writeText(v.testo); } catch { $('dialog [name=testo]').select(); document.execCommand('copy'); } toast(t('Messaggio copiato.')); } });
  });
}
export async function lendDialog(b, copia) {
  const due = LATER(await loanDays());
  return ask({
    title: b ? t('Presta «{t}»', { t: b.titolo }) : t('Nuovo prestito'), ok: t('Presta'),
    body: h`${b ? copyChoice(b, copia) : field('libro', t('Libro'), '', { sugg: 1 })}${field('persona', t('A chi'), '', { sugg: 1, attrs: 'required' })}${field('contatto', t('Contatto'), '', { ph: t('Telefono o email') })}<div class="griglia">${field('data_prestito', t('Dal'), today(), { type: 'date' })}${field('data_scadenza', t('Rientro previsto'), due, { type: 'date' })}</div>${field('stato_uscita', t('Condizioni all’uscita'), b?.condition_lt, { sugg: 1 })}${field('note', t('Note'), '', { area: 1 })}${photoField(t('Foto all’uscita'))}`,
    ready: d => {
      const f = $('form', d);
      if (!b) suggest(f.libro, async q => (await get('/books', { q, desiderata: 0, per: 12 })).items.map(x => ({ label: x.titolo + (x.sottotitolo ? `. ${x.sottotitolo}` : ''), note: by(x), id: x.id })), x => { f.libro.dataset.id = x.id; f.libro.dataset.v = f.libro.value; });
      suggest(f.persona, async q => (await get('/loans/people')).items.filter(x => x.persona.toLowerCase().includes(q.toLowerCase())).map(x => ({ label: x.persona, note: x.contatto, c: x.contatto })), x => { if (x.c && !f.contatto.value) f.contatto.value = x.c; });
      suggestCondition(f.stato_uscita);
    },
    submit: async ({ foto, ...v }, f) => {
      const id = b?.id ?? (f.libro.value === f.libro.dataset.v ? +f.libro.dataset.id : 0);
      if (!id) throw new Error(t('Scegli un libro.'));
      const l = await api('POST', '/loans', { ...v, libro_id: id }); toast(t('Prestito registrato.'));
      // the loan is made: a picture that does not arrive says so and does not ask for it again
      await sendPhotos(id, [...f.foto.files], { prestito: l.id, momento: 'uscita' });
    },
  });
}
export async function loans(el, _m, q) {
  const s = q.get('stato') || 'aperti', find = q.get('q') || '', r = await get('/loans', { stato: s === 'tutti' ? '' : s, q: find });
  const to = (stato, q) => '/prestiti?' + new URLSearchParams({ stato, ...(q ? { q } : {}) });
  put(el, h`<div class="testa"><div><h1>${t('Prestiti')}</h1><p>${t('I libri che hai dato ad amici e parenti.')}</p></div><button class="b p" id="n">${icon('piu')}${t('Nuovo prestito')}</button></div>
    <div class="chips">${[['aperti', t('Fuori')], ['scaduti', t('Scaduti')], ['chiusi', t('Restituiti')], ['tutti', t('Tutti')]].map(([k, l]) => h`<a class="b ${k === s ? 'p' : ''}" href="#${to(k, find)}" ${k === s ? h`aria-current="true"` : ''}>${l}</a>`)}</div>
    <form class="barra" role="search"><label class="cerca">${icon('cerca')}<span class="sr">${t('Cerca tra i prestiti')}</span><input type="search" name="q" value="${find}" placeholder="${t('Persona, titolo o nota')}"></label></form>
    ${r.items.length ? loanTable(r.items, true) : h`<div class="vuoto"><h2>${find ? t('Nessun prestito corrisponde') : s === 'aperti' ? t('Tutti i libri sono a casa') : t('Nessun prestito')}</h2><p></p></div>`}`);
  $('#n', el).onclick = async () => { if (await lendDialog()) render(); };
  $('form', el).onsubmit = e => { e.preventDefault(); go(to(s, e.target.q.value.trim())); waitFocus('#main [type=search]'); };
  wireLoans(el);
}

// ---- people, publishers, genres, series ------------------------------------
const KIND = { autori: ['authors', 'Autori', 'autore'], editori: ['publishers', 'Editori', 'editore'], generi: ['genres', 'Generi', 'genere'], collane: ['series', 'Collane', 'collana'] };
export async function archive(el, m, q) {
  const k = KIND[m[1]] ? m[1] : 'autori', [api_, , filter] = KIND[k];
  const r = await get('/' + api_, { q: q.get('q') || '' });
  const head = h`<div class="testa"><h1>${t(KIND[k][1])}</h1><button class="b p" id="n">${icon('piu')}${t('Aggiungi')}</button></div><div class="chips">${Object.entries(KIND).map(([x, v]) => h`<a class="b ${x === k ? 'p' : ''}" href="#/archivio/${x}" ${x === k ? h`aria-current="true"` : ''}>${t(v[1])}</a>`)}</div>`;
  if (k === 'generi') return genres(el, head, r.items);
  const MAX = 300;
  put(el, h`${head}<form class="barra"><label class="cerca">${icon('cerca')}<span class="sr">${t('Cerca')}</span><input type="search" name="q" value="${q.get('q')}" placeholder="${t('Cerca')}"></label><button class="b" type="button" id="unisci" disabled>${icon('unisci')}${t('Unisci')}</button></form>
    ${r.items.length ? h`<div class="tabw"><table class="tab"><thead><tr><th><span class="sr">${t('Seleziona')}</span></th><th>${t('Nome')}</th><th class="num">${t('Libri')}</th><th><span class="sr">${t('Azioni')}</span></th></tr></thead><tbody>${r.items.slice(0, MAX).map(x => h`<tr><td><input type="checkbox" value="${x.id}" aria-label="${t('Seleziona')} ${x.nome}"></td><td><a href="${k === 'collane' ? `#/serie/${x.id}` : `#/libri?${filter}=${x.id}`}">${k === 'autori' ? shown(x) : x.nome}</a>${x.descrizione || x.note ? h`<br>${x.descrizione || x.note}` : ''}</td><td class="num">${count(x.libri)}</td><td><div class="azioni" style="justify-content:flex-end"><button class="b ico" data-mod="${x.id}" aria-label="${t('Modifica')} ${x.nome}">${icon('matita')}</button><button class="b ico" data-del="${x.id}" aria-label="${t('Elimina')} ${x.nome}">${icon('cestino')}</button></div></td></tr>`)}</tbody></table></div>${r.items.length > MAX ? h`<p class="avviso">${t('Mostro i primi {n}: cerca un nome per trovare gli altri.', { n: MAX })}</p>` : ''}` : h`<div class="vuoto"><h2>${t('Nessun risultato')}</h2><p></p></div>`}`);
  const f = $('form', el);
  f.onsubmit = e => { e.preventDefault(); go(`/archivio/${k}?q=${encodeURIComponent(f.q.value)}`); };
  const FORM = x => k === 'autori' ? h`${field('nome', t('Nome'), x?.nome, { attrs: 'required' })}${field('pseudonimo', t('Pseudonimo'), x?.pseudonimo)}<div class="griglia">${field('data_nascita', t('Nascita'), x?.data_nascita)}${field('data_morte', t('Morte'), x?.data_morte)}</div>${field('nazionalita', t('Nazionalità'), x?.nazionalita)}${field('sito_web', t('Sito web'), x?.sito_web, { ph: 'https://' })}${field('biografia', t('Biografia'), x?.biografia, { area: 1 })}`
    : k === 'editori' ? h`${field('nome', t('Nome'), x?.nome, { attrs: 'required' })}${field('sito_web', t('Sito web'), x?.sito_web, { ph: 'https://' })}${field('note', t('Note'), x?.note, { area: 1 })}` : h`${field('nome', t('Nome'), x?.nome, { attrs: 'required' })}${field('descrizione', t('Descrizione'), x?.descrizione, { area: 1 })}`;
  const open = x => ask({ title: x ? t('Modifica') : t('Aggiungi'), body: FORM(x), submit: v => api(x ? 'PUT' : 'POST', `/${api_}${x ? '/' + x.id : ''}`, v) }).then(o => { if (o) { toast(t('Salvato.')); render(); } });
  $('#n', el).onclick = () => open();
  $$('[data-mod]', el).forEach(b => b.onclick = () => open(r.items.find(x => x.id == b.dataset.mod)));
  $$('[data-del]', el).forEach(b => b.onclick = () => remove(api_, r.items.find(x => x.id == b.dataset.del), k === 'collane' ? t('I libri restano, senza collana.') : t('L’operazione non si può annullare.')));
  const sel = () => $$('tbody input:checked', el).map(c => r.items.find(x => x.id == c.value));
  el.addEventListener('change', e => { if (e.target.type === 'checkbox') $('#unisci', el).disabled = sel().length < 2; });
  $('#unisci', el).onclick = () => merge(api_, sel(), x => k === 'autori' ? shown(x) : x.nome);
}
async function remove(kind, x, text) {
  if (!await sure(t('Eliminare «{t}»?', { t: x.nome || shelf(x) }), text, t('Elimina'))) return;
  try { await api('DELETE', `/${kind}/${x.id}`); toast(t('Eliminato.')); render(); } catch (e) { fail(e); }
}
function merge(kind, items, label) {
  return ask({
    title: t('Unisci'), ok: t('Unisci'), body: h`<p>${t('I libri passano tutti alla voce che scegli; le altre spariscono.')}</p>${field('tieni', t('Voce da tenere'), items[0].id, { options: items.map(x => [x.id, `${label(x)} (${x.libri})`]) })}`,
    submit: v => api('POST', `/${kind}/merge`, { tieni: +v.tieni, altri: items.map(x => x.id).filter(i => i !== +v.tieni) }),
  }).then(o => { if (o) { toast(t('Voci unite.')); render(); } });
}
const opened = new Set();
function genres(el, head, items) {
  const { kids, flat } = genreTree(items);
  const branch = p => kids[p]?.length ? h`<ul class="albero">${kids[p].map(g => h`<li>${kids[g.id]?.length ? h`<button class="b ico q apre" data-apri="${g.id}" aria-expanded="${String(opened.has(g.id))}" aria-label="${t('Sottogeneri di {t}', { t: g.nome })}">${icon('giu')}</button>` : ''}<div><a href="#/libri?genere=${g.id}">${g.nome}</a><small>${count(g.libri)}</small><button class="b ico q" data-sub="${g.id}" aria-label="${t('Aggiungi sottogenere a {t}', { t: g.nome })}" ${flat.find(x => x.id === g.id).path.length > 2 ? h`hidden` : ''}>${icon('piu')}</button><button class="b ico q" data-mod="${g.id}" aria-label="${t('Modifica')} ${g.nome}">${icon('matita')}</button><button class="b ico q" data-uni="${g.id}" aria-label="${t('Unisci')} ${g.nome}">${icon('unisci')}</button><button class="b ico q" data-del="${g.id}" aria-label="${t('Elimina')} ${g.nome}">${icon('cestino')}</button></div>${kids[g.id]?.length ? h`<div class="rami" ${opened.has(g.id) ? '' : h`hidden`}>${branch(g.id)}</div>` : ''}</li>`)}</ul>` : '';
  put(el, h`${head}${items.length ? branch(0) : h`<div class="vuoto"><h2>${t('Nessun genere')}</h2><p></p></div>`}`);
  $$('[data-apri]', el).forEach(b => b.onclick = () => { const id = +b.dataset.apri, on = !opened.has(id); on ? opened.add(id) : opened.delete(id); b.setAttribute('aria-expanded', String(on)); $(':scope > .rami', b.parentElement).hidden = !on; });
  const tree = (none, skip) => [['', none], ...flat.filter(g => g.path.length < 3 && g.id !== skip).map(g => [g.id, g.path.join(' › ')])];
  const open = (x, parent) => ask({ title: x ? t('Modifica') : t('Nuovo genere'), body: h`${field('nome', t('Nome'), x?.nome, { attrs: 'required' })}${field('parent_id', t('Dentro'), x ? x.parent_id : parent, { options: tree(t('Primo livello'), x?.id) })}`, submit: v => api(x ? 'PUT' : 'POST', '/genres' + (x ? '/' + x.id : ''), { nome: v.nome, parent_id: v.parent_id ? +v.parent_id : null }) }).then(o => { if (o) { toast(t('Salvato.')); render(); } });
  $('#n', el).onclick = () => open();
  const of = (k, f) => $$(`[data-${k}]`, el).forEach(b => b.onclick = () => f(items.find(x => x.id == b.dataset[k])));
  of('sub', x => open(null, x.id)); of('mod', x => open(x)); of('del', x => remove('genres', x, t('L’operazione non si può annullare.')));
  of('uni', x => ask({ title: t('Unisci «{t}»', { t: x.nome }), ok: t('Unisci'), body: h`<p>${t('I libri e i sottogeneri passano al genere che scegli.')}</p>${field('tieni', t('Voce da tenere'), '', { options: flat.filter(g => g.id !== x.id).map(g => [g.id, g.path.join(' › ')]) })}`, submit: v => api('POST', '/genres/merge', { tieni: +v.tieni, altri: [x.id] }) }).then(o => { if (o) { toast(t('Voci unite.')); render(); } }));
}
/** Moves a row with the pointer; the arrow buttons do the same from the keyboard. */
export function sortable(body, done) {
  let row = null;
  $$('tr', body).forEach(r => { r.draggable = true; r.ondragstart = e => { row = r; e.dataTransfer.effectAllowed = 'move'; r.classList.add('presa'); }; r.ondragend = () => { r.classList.remove('presa'); if (row) done(); row = null; }; });
  body.ondragover = e => { const over = e.target.closest('tr'); if (!row || !over || over.parentElement !== body) return; e.preventDefault(); if (over !== row) { const b = over.getBoundingClientRect(); over[e.clientY > b.top + b.height / 2 ? 'after' : 'before'](row); } };
  body.addEventListener('click', e => {
    const b = e.target.closest('[data-su],[data-giu]'); if (!b) return;
    const r = b.closest('tr'), other = 'su' in b.dataset ? r.previousElementSibling : r.nextElementSibling;
    if (!other) return;
    'su' in b.dataset ? other.before(r) : other.after(r);
    b.focus(); done();
  });
}
export const arrows = n => h`<button class="b ico q" data-su aria-label="${t('Sposta su')} ${n}">${icon('sopra')}</button><button class="b ico q" data-giu aria-label="${t('Sposta giù')} ${n}">${icon('sotto')}</button>`;
export async function shelves(el) {
  const [{ items }, genres] = await Promise.all([get('/shelves'), get('/genres')]), rooms = [...new Set(items.map(s => s.stanza))];
  put(el, h`<div class="testa"><div><h1>${t('Scaffali')}</h1><p>${t('Stanza, scaffale e mensola: per ritrovare un libro senza cercarlo.')}</p></div><div class="azioni">${items.length ? h`<button class="b" id="et">${icon('tag')}${t('Etichette')}</button>` : ''}<a class="b" href="#/libri?senza_posizione=1">${t('Libri senza posto')}</a><button class="b p" id="n">${icon('piu')}${t('Nuova posizione')}</button></div></div>
    ${items.length ? rooms.map(r => h`<section class="sez"><h2>${r || t('Senza stanza')}</h2><div class="tabw"><table class="tab"><thead><tr><th>${t('Scaffale')}</th><th>${t('Mensola')}</th><th>${t('Genere')}</th><th class="num">${t('Libri')}</th><th><span class="sr">${t('Azioni')}</span></th></tr></thead><tbody data-stanza>${items.filter(s => s.stanza === r).map(s => h`<tr data-id="${s.id}"><td><a href="#/scaffali/${s.id}">${s.scaffale}</a></td><td>${s.mensola}</td><td>${genres.items.find(g => g.id === s.genere_id)?.nome}</td><td class="num">${count(s.libri)}</td><td><div class="azioni" style="justify-content:flex-end">${arrows(shelf(s))}<button class="b ico" data-mod="${s.id}" aria-label="${t('Modifica')} ${shelf(s)}">${icon('matita')}</button><button class="b ico" data-del="${s.id}" aria-label="${t('Elimina')} ${shelf(s)}">${icon('cestino')}</button></div></td></tr>`)}</tbody></table></div></section>`) : h`<div class="vuoto"><h2>${t('Nessuno scaffale')}</h2><p>${t('Crea il primo, poi assegna i libri dalla loro scheda o selezionandoli nell’elenco.')}</p></div>`}`);
  $('#n', el).onclick = async () => { if (await shelfDialog()) render(); };
  $('#et', el)?.addEventListener('click', () => labelDialog({ scaffali: true }));
  $$('[data-stanza]', el).forEach(b => sortable(b, () => api('PUT', '/shelves/order', { ids: $$('[data-stanza] tr', el).map(r => +r.dataset.id) }).catch(fail)));
  $$('[data-mod]', el).forEach(b => b.onclick = async () => { if (await shelfDialog(items.find(s => s.id == b.dataset.mod))) render(); });
  $$('[data-del]', el).forEach(b => b.onclick = () => remove('shelves', items.find(s => s.id == b.dataset.del), t('I libri restano, senza posizione.')));
}
/** One shelf, with its books in the order they stand. */
export async function oneShelf(el, m) {
  const id = +m[1], s = await get(`/shelves/${id}`), q = { posizione: id, sort: 'posizione', per: 200 };
  let items = [], r;
  do { r = await get('/books', { ...q, page: r ? r.page + 1 : 1 }); items = items.concat(r.items); } while (items.length < r.total && r.items.length);
  // the other copies kept here follow no order of their own: they are said apart
  const others = items.filter(b => b.posizione_id !== id);
  items = items.filter(b => b.posizione_id === id);
  const also = others.length ? h`<section class="sez" id="altre-copie"><h2>${t('Altre copie che stanno qui')}</h2><ul class="righe">${others.map(b => h`<li><div><a href="#/libro/${b.id}"><b>${b.titolo}</b></a><br><small>${by(b)}</small></div></li>`)}</ul></section>` : '';
  put(el, h`<div class="testa"><div><h1>${shelf(s)}</h1><p>${t('Risultati: {n}', { n: count(items.length) })}. ${t('Trascina le righe per metterle nell’ordine in cui stanno sullo scaffale.')}</p></div><div class="azioni"><a class="b" href="#/scaffali">${t('Tutti gli scaffali')}</a>${items.length ? h`<button class="b" id="et">${icon('tag')}${t('Etichette')}</button><button class="b" id="inv">${icon('file')}${t('Inventario')}</button>` : ''}</div></div>
    ${items.length ? h`<div class="barra"><span>${t('Riordina per')}</span>${[['autore', t('Autore')], ['titolo', t('Titolo')], ['anno', t('Anno')], ['dewey', 'Dewey']].map(([k, l]) => h`<button class="b" data-per="${k}">${l}</button>`)}</div>
    <div class="tabw"><table class="tab"><thead><tr><th class="num">${t('N.')}</th><th><span class="sr">${t('Copertina')}</span></th><th>${t('Titolo')}</th><th>${t('Dewey')}</th><th><span class="sr">${t('Azioni')}</span></th></tr></thead><tbody>${items.map((b, i) => h`<tr data-id="${b.id}"><td class="num">${i + 1}</td><td>${mini(b)}</td><td><a href="#/libro/${b.id}">${b.titolo}</a><br>${by(b)}</td><td>${b.classificazione_dewey}</td><td><div class="azioni" style="justify-content:flex-end">${arrows(b.titolo)}</div></td></tr>`)}</tbody></table></div>` : h`<div class="vuoto"><h2>${t('Lo scaffale è ancora vuoto')}</h2><p>${t('Assegna i libri dalla loro scheda, o selezionali nell’elenco e scegli Modifica.')}</p><div class="azioni"><a class="b" href="#/libri?senza_posizione=1">${t('Libri senza posto')}</a></div></div>`}${also}`);
  const body = $('tbody', el);
  if (!body) return;
  sortable(body, () => { const rows = $$('tr', body); rows.forEach((r, i) => { r.cells[0].textContent = i + 1; }); api('PUT', `/shelves/${id}/order`, { ids: rows.map(r => +r.dataset.id) }).catch(fail); });
  $$('[data-per]', el).forEach(b => b.onclick = async () => { try { await api('PUT', `/shelves/${id}/order`, { per: b.dataset.per }); toast(t('Scaffale riordinato.')); render(); } catch (e) { fail(e); } });
  $('#et', el).onclick = () => labelDialog({ posizione: id });
  $('#inv', el).onclick = () => save('/export?' + new URLSearchParams({ formato: 'completo', posizione: id, sort: 'posizione' })).then(ok => ok && toast(t('File esportato.'))).catch(fail);
}

// ---- figures ---------------------------------------------------------------
const monthName = (i, month) => new Date(2024, i, 15).toLocaleDateString(locale, { month });
/** The months and the weeks of a year, and how one reads. */
function yearCharts(f, y) {
  const at = k => Array.from({ length: 12 }, (_, i) => f.storia.find(m => m.mese === `${y}-${String(i + 1).padStart(2, '0')}`)?.[k] ?? 0), W = f.settimane, R = f.ritmo, end = Math.max(0, ...W.map(w => w.n));
  const unit = W.some(w => w.pagine) ? 'pagine' : 'minuti', weeks = Array.from({ length: Math.max(end, 8) }, (_, i) => W.find(w => w.n === i + 1));
  const facts = [[R.mie && count(R.mie), t('pagine l’ora')], [R.giorni && R.pagine && count(Math.round(R.pagine / R.giorni)), t('pagine al giorno, quando leggi')], [R.minuti && length(R.minuti), t('di lettura')], [R.giorni && count(R.giorni), t('giorni con una sessione')], [R.giorni_libro && count(R.giorni_libro), t('giorni per finirne uno')]].filter(x => x[0]);
  return h`${bars(t('Finiti e lasciati nel {y}, mese per mese', { y }), t('Mese'), Array.from({ length: 12 }, (_, i) => monthName(i, 'short')), [[t('Finiti'), at('finiti')], [t('Lasciati'), at('lasciati')]], Array.from({ length: 12 }, (_, i) => monthName(i, 'long')))}
    ${facts.length ? h`<h3 class="sez" id="ritmo">${t('Il tuo ritmo')}</h3><br><ul class="cifre">${facts.map(([n, l]) => h`<li><b>${n}</b>${l}</li>`)}</ul>` : ''}
    ${W.length ? h`<h3 class="sez">${unit === 'pagine' ? t('Pagine per settimana') : t('Minuti per settimana')}</h3>` : ''}${W.length ? bars(unit === 'pagine' ? t('Pagine lette nel {y}, settimana per settimana', { y }) : t('Minuti di lettura nel {y}, settimana per settimana', { y }), t('Settimana'), weeks.map((_, i) => i + 1), [[unit === 'pagine' ? t('Pagine') : t('Minuti'), weeks.map(w => w?.[unit] ?? 0)]], weeks.map((w, i) => w ? t('settimana {n}, dal {d}', { n: i + 1, d: day(w.dal) }) : t('settimana {n}', { n: i + 1 }))) : h`<p class="nota" style="margin-top:18px">${t('Le pagine per settimana e il tuo ritmo arrivano dalle sessioni che segni nella pagina di un titolo.')}</p>`}`;
}
/** All the years: which months, which authors, which genres. The drawing holds the last years, the figures of the others are in the list by year. */
function longCharts(f) {
  const all = [...new Set(f.storia.map(x => x.mese.slice(0, 4)))], years = all.slice(innerWidth < 500 ? -5 : -12);
  if (!all.length) return '';
  const letters = Array.from({ length: 12 }, (_, i) => monthName(i, innerWidth < 700 ? 'narrow' : 'short')), names = Array.from({ length: 12 }, (_, i) => monthName(i, 'long'));
  const over = (name, first, l) => { const r = l.map(x => [x.nome, years.map(y => x.anni[y] ?? 0)]).filter(x => x[1].some(Boolean)); return r.length ? h`<section class="sez"><h2>${name}</h2>${dots(name, first, years, r)}</section>` : ''; };
  return h`<div id="storia"><section class="sez"><h2>${t('Finiti, anno per anno')}</h2>${dots(t('Finiti, anno per anno'), t('Anno'), letters, [...years].reverse().map(y => [y, names.map((_, i) => f.storia.find(x => x.mese === `${y}-${String(i + 1).padStart(2, '0')}`)?.finiti ?? 0)]), names)}</section>
    ${over(t('Autori negli anni'), t('Autore'), f.autori)}${over(t('Generi negli anni'), t('Genere'), f.generi)}</div>`;
}
export async function stats(el, _m, q) {
  const y = +(q.get('anno') || today().slice(0, 4)), [s, f] = await Promise.all([get('/stats', { anno: y }), get('/stats/reading', { anno: y })]), T = s.totali;
  const bars = (l, link) => { const max = Math.max(1, ...l.map(x => x.n)); return h`<ul class="barre">${l.map(x => h`<li><span>${link ? h`<a class="link" href="#/libri?autore=${x.id}">${x.nome}</a>` : x.nome}</span><i style="width:${x.n / max * 100}%"></i><span>${count(x.n)}</span></li>`)}</ul>`; };
  const read = s.letti_mese.reduce((a, m) => a + m.n, 0);
  const goal = s.obiettivo, now = today(), left = goal - read;
  // how many a month are still needed, while the year lasts
  const months = +now.slice(0, 4) === y ? 13 - +now.slice(5, 7) : 0;
  const pace = goal ? left <= 0 ? t('Obiettivo raggiunto.') : months ? t('Ne mancano {n}: circa {m} al mese.', { n: count(left), m: count(Math.ceil(left / months)) }) : t('Ne mancavano {n}.', { n: count(left) }) : '';
  put(el, h`<div class="testa"><h1>${t('Statistiche')}</h1></div>
    <ul class="cifre"><li><b>${count(T.libri)}</b>${t('titoli')}</li><li><b>${count(T.copie)}</b>${t('copie')}</li><li><b>${count(T.letti)}</b>${t('letti')}</li><li><b>${count(T.pagine_lette)}</b>${t('pagine lette')}</li>${T.voto ? h`<li><b>${money(T.voto)}</b>${t('voto medio')}</li>` : ''}${T.valore ? h`<li><b>${money(T.valore)}</b>${t('valore stimato')}</li>` : ''}</ul>
    <section><div class="testa"><h2>${t('Letti nel {n}: {m}', { n: y, m: count(read) })}</h2><div class="azioni"><a class="b ico" href="#/statistiche?anno=${y - 1}" aria-label="${y - 1}">${icon('su')}</a><a class="b ico" href="#/statistiche?anno=${y + 1}" aria-label="${y + 1}">${icon('giu')}</a></div></div>
      ${yearCharts(f, y)}</section>
    <section class="sez" id="anno"><div class="testa"><h2>${goal ? t('Obiettivo {y}: {n} su {m}', { y, n: count(read), m: count(goal) }) : t('Obiettivo dell’anno')}</h2><button type="button" class="b" id="meta">${goal ? t('Cambia l’obiettivo') : t('Scegli un obiettivo')}</button></div>
      ${goal ? h`<progress max="${goal}" value="${Math.min(read, goal)}" aria-label="${t('Avanzamento')}"></progress><p>${pace}</p>` : h`<p>${t('Quanti ne vuoi leggere? Tengo il conto io, riletture comprese.')}</p>`}
      ${s.diario.length ? h`<ul class="righe">${s.diario.map(r => h`<li><a href="#/libro/${r.id}">${cover({ ...r, autori: [] }, true)}</a><div><a href="#/libro/${r.id}"><b>${r.titolo}</b></a> ${rating(r.voto)}<br><small>${[r.autore, day(r.fine)].filter(Boolean).join(' · ')}</small>${r.nota ? h`<p class="testo">${r.nota}</p>` : ''}</div></li>`)}</ul>` : ''}</section>
    <div class="duecol sez"><section><h2>${t('Generi')}</h2><br>${s.generi.length ? bars(s.generi) : h`<p>${t('Assegna un genere ai libri per vederli qui.')}</p>`}</section><section><h2>${t('Autori più presenti')}</h2><br>${bars(s.autori, true)}</section><section><h2>${t('Che cosa c’è')}</h2><br>${bars(s.tipi.map(x => ({ ...x, nome: t(MEDIA[x.nome]) })))}</section><section><h2>${t('Lingue')}</h2><br>${bars(s.lingue)}</section>${s.letti_anno.length > 1 ? h`<section><h2>${t('Letti per anno')}</h2><br>${bars(s.letti_anno.map(x => ({ nome: x.anno, n: x.n })))}</section>` : ''}</div>${longCharts(f)}`);
  wireCharts(el);
  $('#meta', el).onclick = async () => { if (await ask({ title: t('Obiettivo {y}', { y }), body: field('n', t('Quanti in un anno'), goal || 12, { type: 'number', attrs: 'min="0" max="9999"', help: t('Zero lo toglie.') }), submit: v => api('PUT', `/goal/${y}`, { n: +v.n || 0 }) })) { toast(t('Salvato.')); render(); } };
}

// ---- files -----------------------------------------------------------------
const FAM = { titolo: 'Titolo', sottotitolo: 'Sottotitolo', autori: 'Autori', contributori: 'Altri collaboratori', editore: 'Editore', anno: 'Anno', edizione: 'Edizione', lingua: 'Lingua', pagine: 'Pagine', genere: 'Genere', dewey: 'Dewey', parole_chiave: 'Parole chiave', descrizione: 'Descrizione', formato: 'Formato', collana: 'Collana', prezzo: 'Prezzo', isbn: 'ISBN', ean: 'EAN', posizione: 'Posizione', supporto: 'Tracce, interpreti e durata', personali: 'Letture, voti e note' };
/** Why the program made a copy by itself. */
const WHY = { giornaliera: 'Prima modifica del giorno', importazione: 'Importazione', modifica: 'Modifica di più libri', unione: 'Unione', eliminazione: 'Eliminazione', cestino: 'Cestino svuotato', ripristino: 'Ripristino', aggiornamento: 'Aggiornamento del programma' };
export async function files(el) {
  const [s, todo, { items: copies }] = await Promise.all([get('/settings'), get('/books/incomplete'), get('/copies')]);
  put(el, h`<div class="testa"><h1>${t('Importa ed esporta')}</h1></div>
    <section><h2>${t('Importa un elenco')}</h2><p>${t('Un foglio Excel, OpenDocument o CSV con i titoli o anche solo gli ISBN, un CSV di Pinakes, un’esportazione di LibraryThing, Goodreads o StoryGraph.')}</p><br>
      <label class="carica" id="imp"><input type="file" class="sr" accept=".xlsx,.xlsm,.xls,.ods,.csv,.tsv,.txt"><b>${t('Scegli il file')}</b>${t('oppure trascinalo qui')}</label><p><button class="link" id="mod">${t('Scarica un foglio di esempio')}</button></p><div id="ant" aria-live="polite"></div></section>
    ${discogsBox(s)}
    <section class="sez"><div class="riquadro"><h2>${t('Completa la biblioteca')}</h2><p>${todo.ids.length ? t('Schede con copertina, autore, editore, anno o descrizione mancanti: {n}. Le cerco nei cataloghi per codice o per titolo, senza toccare quello che hai scritto tu.', { n: count(todo.ids.length) }) : t('Nessuna scheda ha dati da completare.')}</p>${todo.ids.length ? h`<button class="b p" id="tutti">${icon('rete')}${t('Completa la biblioteca')}</button>` : ''}</div></section>
    <section class="sez duecol"><div class="riquadro"><h2>${t('Esporta')}</h2><p>${t('Porta i libri su Pinakes web, su LibraryThing o in un foglio di calcolo.')}</p><button class="b p" id="esp">${t('Esporta')}</button></div>
      <div class="riquadro"><h2>${t('Copia di sicurezza')}</h2><p>${t('Un solo file con libri, copertine e prestiti. Tienilo su un altro disco.')} ${s.ultimo_backup ? t('Ultima copia: {d}', { d: day(s.ultimo_backup) }) : t('Non ne hai ancora fatta una.')}</p><div class="azioni"><button class="b p" id="bk">${t('Salva una copia')}</button>${native ? h`<button class="b" id="rip">${t('Ripristina una copia')}</button>` : h`<label class="b" id="rip"><input type="file" class="sr" accept=".zip">${t('Ripristina una copia')}</label>`}</div></div></section>
    <section class="sez"><h2>${t('Copie automatiche')}</h2><p>${t('Ne faccio una prima della prima modifica di ogni giorno, e prima di importare, unire, eliminare o modificare più libri insieme.')}</p><br>
      ${copies.length ? h`<div class="tabw"><table class="tab" id="copie"><thead><tr><th>${t('Quando')}</th><th>${t('Prima di che cosa')}</th><th class="num">${t('Libri')}</th><th><span class="sr">${t('Azioni')}</span></th></tr></thead><tbody>${copies.map((c, i) => h`<tr ${i > 4 ? h`hidden` : ''}><td>${moment(c.quando)}</td><td>${t(WHY[c.motivo] ?? c.motivo)}</td><td class="num">${c.libri == null ? t('non si legge') : count(c.libri)}</td><td><div class="azioni" style="justify-content:flex-end"><button class="b" data-copia="${c.nome}" aria-label="${t('Ripristina la copia del {d}', { d: moment(c.quando) })}">${t('Ripristina')}</button></div></td></tr>`)}</tbody></table></div>${copies.length > 5 ? h`<p id="resto"><button class="link" id="altre">${t('Mostra tutte: {n}', { n: copies.length })}</button></p>` : ''}` : h`<p>${t('Non ce n’è ancora nessuna: la prima arriva quando c’è qualcosa da salvare.')}</p>`}<br>
      <div class="riquadro"><h3>${t('Ogni settimana in un’altra cartella')}</h3><p>${s.cartella_copie ? h`${t('Scrivo la copia completa in {d}.', { d: s.cartella_copie })} ${s.ultima_copia_esterna ? t('Ultima copia: {d}', { d: day(s.ultima_copia_esterna) }) : t('Non ne hai ancora fatta una.')}` : t('Scegli un disco esterno o una cartella sincronizzata: ci metto la copia completa, copertine comprese, e tengo le ultime quattro. Chi legge quella cartella può leggere la tua biblioteca.')}</p>
        <div class="azioni"><button class="b" id="dove">${s.cartella_copie ? t('Cambia cartella') : t('Scegli la cartella')}</button>${s.cartella_copie ? h`<button class="b" id="ora">${t('Fai una copia adesso')}</button><button class="link" id="basta">${t('Non farla più')}</button>` : ''}</div></div></section>`);;
  const box = $('#ant', el), drop = $('#imp', el);
  $('#mod', el).onclick = () => save('/export?formato=modello').catch(fail);
  $('#tutti', el)?.addEventListener('click', () => complete(todo.ids));
  wireDiscogs(el, complete);
  $('input', drop).onchange = e => { if (e.target.files[0]) preview(e.target.files[0]); e.target.value = ''; };
  drop.ondragover = e => { e.preventDefault(); drop.classList.add('sopra'); };
  drop.ondragleave = () => drop.classList.remove('sopra');
  drop.ondrop = e => { e.preventDefault(); drop.classList.remove('sopra'); if (e.dataTransfer.files[0]) preview(e.dataTransfer.files[0]); };
  const errors = r => r.errori.length ? h`<details class="avviso male"><summary>${t('Righe con problemi: {n}', { n: r.errori.length })}</summary><ul>${r.errori.slice(0, 100).map(x => h`<li>${t('Riga {n}', { n: x.riga })}${x.titolo ? `, ${x.titolo}` : ''}: ${t(x.errore)}</li>`)}</ul></details>` : '';
  const codes = r => h`${r.senza_titolo ? h`<p class="avviso">${t('Righe con il solo codice: {n}. Il titolo arriva dai cataloghi.', { n: r.senza_titolo })}</p>` : ''}${r.isbn_errati.length ? h`<details class="avviso"><summary>${t('ISBN non validi, che non importo: {n}', { n: r.isbn_errati.length })}</summary><ul>${r.isbn_errati.slice(0, 100).map(x => h`<li>${t('Riga {n}', { n: x.riga })}, ${x.titolo}: ${x.valore}</li>`)}</ul></details>` : ''}`;
  async function preview(file) {
    put(box, h`<p class="attesa">${t('Leggo il file…')}</p>`);
    try {
      const r = await upload('/import', file);
      put(box, h`<br><h2>${file.name}</h2><p>${r.formato === 'librarything' ? t('Esportazione di LibraryThing') : /\.(xls\w?|ods)$/i.test(file.name) ? t('Foglio di calcolo') : t('Elenco CSV')}. ${t('Nuovi: {n}', { n: r.nuovi })}, ${t('già presenti: {n}', { n: r.aggiornati })}.</p>${errors(r)}${codes(r)}
        ${r.anteprima.length ? h`<div class="tabw"><table class="tab"><thead><tr><th>${t('Titolo')}</th><th>${t('Autore')}</th><th>${t('Editore')}</th><th>${t('Anno')}</th><th><span class="sr">${t('Esito')}</span></th></tr></thead><tbody>${r.anteprima.slice(0, 8).map(x => h`<tr><td>${x.titolo}</td><td>${x.autore}</td><td>${x.editore}</td><td>${x.anno}</td><td>${x.nuovo ? t('Nuovo') : t('Già presente')}</td></tr>`)}</tbody></table></div>` : ''}
        <form><br>${r.aggiornati ? h`${checkbox('aggiorna', t('Aggiorna i libri già presenti'), true)}<details><summary>${t('Scegli che cosa aggiornare')}</summary><div class="griglia">${Object.entries(FAM).map(([k, l]) => h`<div class="fam">${checkbox('f_' + k, t(l), true)}${r.cambi[k] ? h` <small title="${t('Schede che cambiano')}">${count(r.cambi[k])}</small>` : ''}</div>`)}</div></details><p>${t('Le celle vuote non cancellano mai quello che c’è già.')}</p>` : ''}${checkbox('completa', t('Poi cerca copertine e dati mancanti nei cataloghi'), r.formato !== 'librarything')}<br><button class="b p" ${r.nuovi + r.aggiornati ? '' : h`disabled`}>${t('Importa')}</button></form>`);
      $('form', box).onsubmit = async e => {
        e.preventDefault();
        const v = values(e.target);
        const q = { esegui: 1, ...(r.aggiornati && !v.aggiorna ? { aggiorna: 0 } : {}), ...(r.aggiornati ? { campi: Object.keys(FAM).filter(k => v['f_' + k]).join(',') } : {}) };
        const b = $('button', e.target);
        b.disabled = true;
        b.after(put(document.createElement('p'), h`<br>${t('Importo le schede…')}<progress aria-label="${t('Importo le schede…')}"></progress>`));
        try {
          const d = await upload('/import?' + new URLSearchParams(q), file);
          put(box, h`<p class="avviso">${t('Importazione finita.')} ${t('Nuovi: {n}', { n: d.nuovi })}, ${t('aggiornati: {n}', { n: d.aggiornati })}${d.saltati ? h`, ${t('saltati: {n}', { n: d.saltati })}` : ''}. <a href="#/libri">${t('Vedi i libri')}</a></p>${errors(d)}`);
          if (v.completa && d.ids.length) await complete(d.ids, true);
        } catch (x) { fail(x); b.disabled = false; $('progress', box)?.parentNode.remove(); }
      };
    } catch (e) { put(box, h`<p class="avviso male">${e.message}</p>`); }
  }
  $('#esp', el).onclick = () => exportDialog();
  $('#bk', el).onclick = async () => { try { if (await backup()) { await api('PUT', '/settings', { ultimo_backup: today() }); toast(t('Copia salvata.')); render(); } } catch (e) { fail(e); } };
  const back = async run => { try { const r = await run(); if (!r) return; toast(t('Biblioteca ripristinata. Libri: {n}', { n: count(r.libri) })); await restart(); } catch (x) { fail(x); } };
  const agree = () => sure(t('Ripristinare questa copia?'), t('Sostituisce tutta la biblioteca attuale. Prima ne faccio una copia, che trovi tra quelle automatiche.'), t('Ripristina'));
  if (native) $('#rip', el).onclick = async () => { if (await agree()) await back(restoreFrom); };
  else $('#rip input', el).onchange = async e => { const f = e.target.files[0]; e.target.value = ''; if (f && await agree()) await back(() => restoreFrom(f)); };
  $$('[data-copia]', el).forEach(b => b.onclick = async () => { if (await agree()) await back(() => api('POST', '/copies/restore', { nome: b.dataset.copia })); });
  $('#altre', el)?.addEventListener('click', () => { $$('#copie tr[hidden]', el).forEach(r => { r.hidden = false; }); $('#resto', el).hidden = true; });
  const folder = async cartella_copie => { await api('PUT', '/settings', { cartella_copie }); if (cartella_copie) await api('POST', '/copies/external', { ora: true }); toast(cartella_copie ? t('Copia salvata.') : t('Salvato.')); render(); };
  $('#dove', el).onclick = async () => {
    try {
      if (!native) return void await ask({ title: t('Scegli la cartella'), body: field('cartella_copie', t('Cartella'), s.cartella_copie), submit: v => folder(v.cartella_copie) });
      const d = await chooseFolder(); if (d) await folder(d);
    } catch (x) { fail(x); }
  };
  $('#ora', el)?.addEventListener('click', async e => { e.currentTarget.disabled = true; try { await api('POST', '/copies/external', { ora: true }); toast(t('Copia salvata.')); } catch (x) { fail(x); } render(); });
  $('#basta', el)?.addEventListener('click', () => folder('').catch(fail));
}

// ---- settings and trash ----------------------------------------------------
/** One service of import: what it gives, whether it is set, its fields. */
const service = (id, name, what, on, fields, make) => h`<article class="servizio"><div class="capo"><h3>${name}</h3><span class="stato ${on ? 'in_lettura' : ''}" role="status">${on ? t('Configurato') : t('Da collegare')}</span></div><p>${what}</p>${fields}
  <p class="esito" hidden></p><div class="azioni"><button type="button" class="b" data-prova="${id}">${t('Salva e prova')}</button><button type="button" class="link" data-crea="${id}">${make}</button></div></article>`;
// what one's own server answered for the book it was tried with
const SAID = { ok: 'Risponde, ma per {c} non ha dato titolo, descrizione né copertina.', sconosciuto: 'Risponde, ma non conosce {c}, il libro che ho usato per la prova.', strano: 'A quell’indirizzo c’è qualcosa, ma non risponde in JSON.' };
const LOOK = () => ({
  tema: [t('Tema'), [['', t('Come il sistema')], ['chiaro', t('Chiaro')], ['scuro', t('Scuro')]]], testo: [t('Grandezza del testo'), [['piccolo', t('Piccolo')], ['', t('Normale')], ['grande', t('Grande')], ['enorme', t('Molto grande')]]],
  copertine: [t('Grandezza delle copertine'), [['piccole', t('Piccole')], ['', t('Normali')], ['grandi', t('Grandi')]]], densita: [t('Spazio negli elenchi'), [['fitta', t('Fitto')], ['', t('Normale')], ['larga', t('Largo')]]],
});
const ACCENTS = () => [['', t('Magenta di Pinakes')], ['#c62828', t('Rosso')], ['#b8560a', t('Arancio')], ['#8a6d00', t('Oro')], ['#1f7a3d', t('Verde')], ['#00747f', t('Petrolio')], ['#1f5fc4', t('Blu')], ['#7a3fc0', t('Viola')], ['#5f6368', t('Grigio')]];
/** How the pages look: each choice is seen, and kept, at once. */
function lookBox(el, s) {
  const known = ACCENTS(), own = s.accento && !known.some(a => a[0] === s.accento);
  put(el, h`<h2>${t('Aspetto')}</h2><p>${t('Ogni scelta vale subito, senza salvare.')}</p><br><div class="griglia">${Object.entries(LOOK()).map(([k, [name, options]]) => field(k, name, s[k], { options }))}
    ${field('accento', t('Colore di accento'), own ? 'mio' : s.accento, { options: [...known, ['mio', t('Un colore mio')]], help: t('Lo schiarisco o lo scurisco quanto serve perché si legga sempre.') })}<div id="mio" ${own ? '' : h`hidden`}>${field('mio', t('Il tuo colore'), own ? s.accento : '#d70161', { type: 'color' })}</div></div>
    <div role="group" aria-labelledby="sotto-cop"><h3 id="sotto-cop">${t('Sotto le copertine, oltre al titolo')}</h3><div class="spunte">${UNDER().map(([k, name]) => checkbox('sotto_' + k, name, window.aspetto.sotto(k)))}</div></div>`);
  el.onchange = async () => {
    const at = n => $(`[name=${n}]`, el), v = Object.fromEntries(['tema', 'testo', 'copertine', 'densita', 'accento'].map(k => [k, at(k).value]));
    $('#mio', el).hidden = v.accento !== 'mio';
    if (v.accento === 'mio') v.accento = at('mio').value;
    // "nessuno" is a choice too: an empty one means that nobody has chosen yet
    v.sotto_copertina = UNDER().map(u => u[0]).filter(k => at('sotto_' + k).checked).join(',') || 'nessuno';
    try { await api('PUT', '/settings', v); window.aspetto(v); await frameTheme(v.tema); } catch (x) { fail(x); }
  };
}
export async function settings(el) {
  const s = await get('/settings');
  put(el, h`<div class="testa"><h1>${t('Impostazioni')}</h1></div><section id="aspetto"></section><form class="blocco" novalidate>
    <fieldset><legend>${t('Generali')}</legend><div class="griglia">${field('lingua', t('Lingua dell’interfaccia'), s.lingua, { options: [['it', 'Italiano'], ['en', 'English'], ['fr', 'Français'], ['de', 'Deutsch'], ['da', 'Dansk']] })}${field('nome', t('Nome della biblioteca'), s.nome, { help: t('Compare sulle etichette.') })}${field('giorni_prestito', t('Durata abituale di un prestito, in giorni'), s.giorni_prestito || 30, { type: 'number', attrs: 'min="1" max="999"' })}</div></fieldset>
    <fieldset id="servizi"><legend>${t('Servizi di importazione')}</legend><p>${t('Da qui arrivano i dati e le copertine quando aggiungi un libro, un disco o un film.')}</p>
      <h2>${t('Con una tua chiave')}</h2><div class="servizi">
        ${service('discogs', 'Discogs', t('Dischi: edizioni, tracce, etichetta, codice a barre. Con il token lo interrogo per primo.'), s.discogs_token, h`${field('discogs_token', t('Token di Discogs'), s.discogs_token, { help: t('È gratuito: si crea nelle impostazioni sviluppatore del tuo account.'), attrs: 'autocomplete="off" spellcheck="false"' })}`, t('Crea il token sul sito di Discogs'))}
        ${service('tmdb', 'TMDB', t('Film e serie: trama, interpreti, locandina ed età consigliata nella tua lingua. Con la chiave lo interrogo per primo.'), s.tmdb_key, h`${field('tmdb_key', t('Chiave di TMDB'), s.tmdb_key, { help: t('È gratuita per uso personale: vanno bene sia la chiave API sia il token di lettura.'), attrs: 'autocomplete="off" spellcheck="false"' })}`, t('Crea la chiave sul sito di TMDB'))}
        ${service('omdb', 'OMDb', t('I voti di IMDb, Rotten Tomatoes e Metacritic nella scheda di ogni film.'), s.omdb_key, h`${field('omdb_key', t('Chiave di OMDb'), s.omdb_key, { help: t('È gratuita, fino a mille richieste al giorno: arriva per email.'), attrs: 'autocomplete="off" spellcheck="false"' })}`, t('Chiedi la chiave sul sito di OMDb'))}
        ${service('google', 'Google Books', t('Libri: dati, descrizioni e copertine, anche di edizioni recenti.'), s.google_key, h`${field('google_key', t('Chiave Google Books'), s.google_key, { help: t('È gratuita: si crea nella console di Google Cloud, attivando Books API.'), attrs: 'autocomplete="off" spellcheck="false"' })}`, t('Crea la chiave sul sito di Google'))}
        ${service('custom', t('Server API personale'), t('Titoli, descrizioni e copertine da un tuo server, come il plugin API Book Scraper di Pinakes web. Lo interrogo prima degli altri.'), s.custom_url, h`${field('custom_url', t('Indirizzo del server'), s.custom_url, { ph: 'https://…/{isbn}', help: t('Al posto di {isbn} metto il codice. Se non c’è, lo aggiungo in fondo come ?isbn=.') })}${field('custom_key', t('Chiave del server'), s.custom_key, { help: t('La mando nell’intestazione X-API-Key. Lasciala vuota se il server non la chiede.'), attrs: 'autocomplete="off" spellcheck="false"' })}${field('custom_timeout', t('Attesa massima, in secondi'), s.custom_timeout || 10, { type: 'number', attrs: 'min="5" max="60"' })}`, t('Come deve rispondere il server'))}</div>
      ${switches((s.servizi_spenti || '').split(','))}</fieldset>
    <button class="b p">${t('Salva')}</button></form>
    <section class="blocco" id="rete"></section>
    <section class="blocco"><h2>${t('Cestino')}</h2><p>${t('I libri eliminati restano qui finché non lo svuoti.')}</p><br><a class="b" href="#/cestino">${icon('cestino')}${t('Apri il cestino')}</a></section>
    ${credits()}
    <section class="blocco"><h2>${t('Informazioni')}</h2><dl><dt>${t('Versione')}</dt><dd>${s.versione}</dd><dt>${t('Cartella dei dati')}</dt><dd>${s.cartella}${native ? h` <button type="button" class="link" id="apri">${t('Apri la cartella')}</button>` : ''}</dd></dl><br><p id="nuove" role="status"></p><div class="azioni"><button type="button" class="b" id="agg">${icon('rete')}${t('Controlla aggiornamenti')}</button></div><br><button class="link" id="web">${t('Pinakes web, il gestionale per biblioteche')}</button></section>`);
  lookBox($('#aspetto', el), s);
  homeBox($('#rete', el)).catch(fail);
  $('#apri', el)?.addEventListener('click', () => openFolder().catch(fail));
  // only when asked: the program calls nobody by itself
  $('#agg', el).onclick = async e => {
    const b = e.currentTarget, say = $('#nuove', el); b.disabled = true;
    try {
      const u = await get('/update');
      put(say, u.nuova ? t('È uscita la {v}. Scarica l’installatore e aprilo: la biblioteca resta dov’è.', { v: u.ultima }) : u.ultima ? t('Hai già l’ultima versione.') : t('Le versioni non sono pubbliche: le trovi nella pagina del progetto, se vi hai accesso.'));
      if (u.nuova || !u.ultima) { const l = put(document.createElement('span'), h` <button type="button" class="link">${t('Apri la pagina')}</button>`); $('button', l).onclick = () => openLink(u.pagina); say.append(l); }
    } catch (x) { fail(x); }
    b.disabled = false;
  };
  $('#web', el).onclick = () => openLink('https://github.com/fabiodalez-dev/Pinakes');
  const SITE = { discogs: 'https://www.discogs.com/settings/developers', tmdb: 'https://www.themoviedb.org/settings/api', omdb: 'https://www.omdbapi.com/apikey.aspx', google: 'https://console.cloud.google.com/apis/library/books.googleapis.com', custom: 'https://github.com/fabiodalez-dev/Pinakes/tree/main/storage/plugins/api-book-scraper' };
  $$('[data-crea]', el).forEach(b => b.onclick = () => openLink(SITE[b.dataset.crea]));
  $$('[data-prova]', el).forEach(b => b.onclick = async () => {
    const card = b.closest('.servizio'), inputs = $$('input', card), note = $('.esito', card), mark = $('.stato', card), show = (c, w) => { mark.className = 'stato ' + c; mark.textContent = w; };
    b.disabled = true; note.hidden = true;
    try {
      const v = Object.fromEntries(inputs.map(i => [i.name, i.value.trim()]));
      await api('PUT', '/settings', v); Object.assign(s, v);
      const r = await get('/settings/' + b.dataset.prova), k = r.stato, got = [r.titolo && t('titolo'), r.descrizione && t('descrizione'), r.copertina && t('copertina')].filter(Boolean);
      if (r.codice && k in SAID) { note.hidden = false; note.textContent = k === 'ok' && got.length ? t('Per {c} ha dato: {n}.', { c: r.codice, n: got.join(', ') }) : t(SAID[k], { c: r.codice }); }
      show(...{ sconosciuto: ['letto', t('Collegato')], strano: ['scaduto', t('Risposta non valida')], ok: ['letto', t('Collegato')], rifiutato: ['scaduto', t('Chiave rifiutata')], finito: ['fuori', t('Finito per oggi')], muto: ['fuori', t('Non risponde')], assente: ['', t('Da collegare')] }[k]);
    } catch (x) { showError(b.form, x); }
    b.disabled = false;
  });
  $('form', el).onsubmit = async e => {
    e.preventDefault();
    const v = { ...values(e.target), servizi_spenti: turnedOff(e.target) }, fresh = v.discogs_token?.trim() && v.discogs_token.trim() !== s.discogs_token;
    try {
      await api('PUT', '/settings', v); await restart(); toast(t('Salvato.'));
      // a wrong token is told here, not at the next record
      if (fresh) { const k = (await get('/settings/discogs')).stato; toast(k === 'ok' ? t('Discogs accetta il token.') : k === 'rifiutato' ? t('Discogs rifiuta il token: controlla di averlo copiato intero.') : t('Il token è salvato, ma Discogs ora non risponde: non ho potuto provarlo.'), k !== 'ok'); }
    } catch (x) { showError(e.target, x); }
  };
}
export async function trash(el, _m, q) {
  const r = await get('/books', { cestino: 1, page: q.get('page') || 1 });
  if (!r.items.length && r.page > 1) return go('/cestino?page=' + (r.page - 1));
  put(el, h`<div class="testa"><div><h1>${t('Cestino')}</h1><p>${t('Risultati: {n}', { n: count(r.total) })}</p></div>${r.total ? h`<button class="b d" id="svuota">${t('Svuota il cestino')}</button>` : ''}</div>
    ${r.items.length ? h`<div class="tabw"><table class="tab"><thead><tr><th>${t('Titolo')}</th><th>${t('Eliminato il')}</th><th><span class="sr">${t('Azioni')}</span></th></tr></thead><tbody>${r.items.map(b => h`<tr><td>${b.titolo}<br>${by(b)}</td><td>${day(b.deleted_at)}</td><td><div class="azioni"><button class="b" data-rip="${b.id}">${t('Recupera')}</button><button class="b d" data-via="${b.id}">${t('Elimina per sempre')}</button></div></td></tr>`)}</tbody></table></div>` : h`<div class="vuoto"><h2>${t('Il cestino è vuoto')}</h2><p></p></div>`}${pager(r)}`);
  $$('[data-p]', el).forEach(b => b.onclick = () => go('/cestino?page=' + b.dataset.p));
  $$('[data-rip]', el).forEach(b => b.onclick = async () => { try { await api('POST', `/books/${b.dataset.rip}/restore`); toast(t('Libro recuperato.')); render(); } catch (e) { fail(e); } });
  const gone = async (p, n) => { if (await sure(t('Eliminare per sempre?'), `${n > 1 ? t('Spariscono {n} libri, anche quelli nelle altre pagine.', { n: count(n) }) + ' ' : ''}${t('Le copie automatiche li conservano ancora per qualche tempo.')}`, t('Elimina per sempre'))) try { await api('DELETE', p); render(); } catch (e) { fail(e); } };
  $$('[data-via]', el).forEach(b => b.onclick = () => gone('/trash/' + b.dataset.via));
  $('#svuota', el)?.addEventListener('click', () => gone('/trash', r.total));
}
export { shelfGrid, names };
