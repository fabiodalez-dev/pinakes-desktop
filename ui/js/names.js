// Authors and publishers: the whole list, to search and put in order or only to look at, and a page for each one.
import { $, $$, api, ask, count, fail, field, get, h, icon, locale, put, shown, sure, t, toast, waitFocus } from './lib.js';
import { go, render } from './app.js';
import { shelfGrid } from './books.js';
import { outside } from './services.js';

const KIND = { autori: ['authors', 'Autori', 'autore', 'Chi ha scritto, tradotto, illustrato o inciso quello che hai.'], editori: ['publishers', 'Editori', 'editore', 'Case editrici, etichette e distributori di quello che hai.'] };
const front = () => location.hash.startsWith('#/catalogo/'), at = () => front() ? '#/catalogo' : '#';
const called = (k, x) => k === 'autori' ? shown(x) : x.nome;
// written by hand a date may be only a year, or anything else
const when = s => /^\d{4}-\d\d-\d\d$/.test(s) ? new Date(s + 'T12:00').toLocaleDateString(locale, { dateStyle: 'long' }) : s;
const life = x => x.data_nascita || x.data_morte ? `${when(x.data_nascita || '?')} – ${when(x.data_morte || '')}`.trim() : '';
const items = n => n === 1 ? t('1 elemento') : t('{n} elementi', { n: count(n) });

const form = (k, x) => k === 'autori' ? h`${field('nome', t('Nome'), x?.nome, { attrs: 'required' })}${field('pseudonimo', t('Pseudonimo'), x?.pseudonimo)}<div class="griglia">${field('data_nascita', t('Nascita'), x?.data_nascita)}${field('data_morte', t('Morte'), x?.data_morte)}</div>${field('nazionalita', t('Nazionalità'), x?.nazionalita)}${field('sito_web', t('Sito web'), x?.sito_web, { ph: 'https://' })}${field('biografia', t('Biografia'), x?.biografia, { area: 1 })}`
  : h`${field('nome', t('Nome'), x?.nome, { attrs: 'required' })}${field('sito_web', t('Sito web'), x?.sito_web, { ph: 'https://' })}${field('note', t('Note'), x?.note, { area: 1 })}`;
const edit = (k, x) => ask({ title: x ? t('Modifica') : t('Aggiungi'), body: form(k, x), submit: v => api(x ? 'PUT' : 'POST', `/${KIND[k][0]}${x ? '/' + x.id : ''}`, v) }).then(o => { if (o) toast(t('Salvato.')); return o; });
async function remove(k, l) {
  const used = l.filter(x => x.libri);
  if (used.length) return void toast(t('Ci sono libri collegati: spostali o unisci questa voce a un\'altra.'), true);
  if (!await sure(l.length === 1 ? t('Eliminare «{t}»?', { t: l[0].nome }) : t('Eliminare {n} voci?', { n: count(l.length) }), t('L’operazione non si può annullare.'), t('Elimina'))) return false;
  try { await api('POST', `/${KIND[k][0]}/delete`, { ids: l.map(x => x.id) }); toast(t('Eliminato.')); return true; } catch (e) { fail(e); }
}
/** Several names of the same person or house become one. */
export const join = (kind, l, label) => ask({
  title: t('Unisci'), ok: t('Unisci'), body: h`<p>${t('I libri passano tutti alla voce che scegli; le altre spariscono.')}</p>${field('tieni', t('Voce da tenere'), l[0].id, { options: l.map(x => [x.id, `${label(x)} (${x.libri})`]) })}`,
  submit: v => api('POST', `/${kind}/merge`, { tieni: +v.tieni, altri: l.map(x => x.id).filter(i => i !== +v.tieni) }),
}).then(o => { if (o) { toast(t('Voci unite.')); render(); } });

export async function namesList(el, m, q) {
  const k = m[1], [kind, title, one, words] = KIND[k], look = front(), p = Object.fromEntries(q);
  const all = (await get('/' + kind, { q: p.q || '' })).items, known = look ? all.filter(x => x.libri) : all;
  const from = [...new Set(known.map(x => x.nazionalita).filter(Boolean))].sort((a, b) => a.localeCompare(b, locale));
  const list = known.filter(x => (!p.paese || x.nazionalita === p.paese) && (!p.quanti || (p.quanti === '0') === !x.libri));
  if (p.sort === 'libri') list.sort((a, b) => b.libri - a.libri);
  const path = `${look ? '/catalogo' : '/archivio'}/${k}`;
  const set = n => { const u = new URLSearchParams(Object.entries({ ...p, ...n }).filter(([, v]) => v)).toString(); go(path + (u ? '?' + u : '')); };
  const pick = (name, label, l) => h`<label><span class="sr">${label}</span><select name="${name}">${l.map(([v, w]) => h`<option value="${v}" ${v === (p[name] || '') ? h`selected` : ''}>${w}</option>`)}</select></label>`;
  const many = !look && known.some(x => !x.libri) || p.quanti;
  put(el, h`<div class="${look ? 'corpo' : ''}"><div class="testa"><div><h1>${t(title)}</h1><p>${t(words)} <span role="status">${t('Risultati: {n}', { n: count(list.length) })}</span></p></div>${look ? '' : h`<div class="azioni"><button type="button" class="b p" id="n">${icon('piu')}${t('Aggiungi')}</button></div>`}</div>
    <form class="barra" role="search" aria-label="${k === 'autori' ? t('Autori') : t('Editori')}"><label class="cerca">${icon('cerca')}<span class="sr">${t('Cerca')}</span><input type="search" name="q" value="${p.q}" placeholder="${k === 'autori' ? t('Nome, pseudonimo o nazionalità') : t('Nome o sito')}"></label>
      ${from.length || p.paese ? pick('paese', t('Nazionalità'), [['', t('Ogni nazionalità')], ...from.map(x => [x, x])]) : ''}
      ${many ? pick('quanti', t('Libri'), [['', t('Tutti')], ['1', t('Con qualcosa in catalogo')], ['0', t('Senza niente in catalogo')]]) : ''}
      ${pick('sort', t('Ordina per'), [['', t('Nome')], ['libri', t('Più presenti')]])}</form>
    <div id="esito"></div>${look ? '' : h`<div class="scelti" hidden></div>`}</div>`);
  const bar = $('.barra', el), out = $('#esito', el);
  let timer;
  bar.onsubmit = e => { e.preventDefault(); clearTimeout(timer); set({ q: bar.q.value.trim() }); };
  bar.q.oninput = () => { clearTimeout(timer); timer = setTimeout(() => { if (!bar.isConnected) return; set({ q: bar.q.value.trim() }); waitFocus('main .cerca input'); }, 350); };
  $$('select', bar).forEach(s => s.onchange = () => { set({ [s.name]: s.value }); waitFocus(`main .barra [name=${s.name}]`); });
  $('#n', el)?.addEventListener('click', async () => { if (await edit(k)) render(); });
  if (!list.length) return void put(out, h`<div class="vuoto"><h2>${t('Nessun risultato')}</h2><p>${all.length ? '' : t('Arrivano da soli quando aggiungi qualcosa.')}</p></div>`);

  if (look) {
    const link = x => h`<li><a href="#/catalogo/${one}/${x.id}"><span>${called(k, x)}${x.nazionalita ? h`<small>${x.nazionalita}</small>` : ''}</span><b>${count(x.libri)}<span class="sr"> ${t('Libri')}</span></b></a></li>`;
    if (p.sort === 'libri') return void put(out, h`<ul class="nomi">${list.map(link)}</ul>`);
    const letters = new Map();
    list.forEach(x => letters.set(x.iniziale, [...letters.get(x.iniziale) ?? [], x]));
    return void put(out, [...letters].map(([l, xs]) => h`<section class="lettera"><h2>${l}</h2><ul class="nomi">${xs.map(link)}</ul></section>`));
  }
  const STEP = 300, chosen = new Set(), box = $('.scelti', el);
  let upto = STEP;
  const table = () => put(out, h`<div class="tabw"><table class="tab"><thead><tr><th><span class="sr">${t('Seleziona')}</span></th><th>${t('Nome')}</th>${k === 'autori' ? h`<th>${t('Vita')}</th><th>${t('Nazionalità')}</th>` : h`<th>${t('Sito web')}</th>`}<th class="num">${t('Libri')}</th><th><span class="sr">${t('Azioni')}</span></th></tr></thead><tbody>${list.slice(0, upto).map(x => h`<tr><td><input type="checkbox" value="${x.id}" ${chosen.has(x.id) ? h`checked` : ''} aria-label="${t('Seleziona')} ${x.nome}"></td><td><a href="#/${one}/${x.id}">${called(k, x)}</a></td>${k === 'autori' ? h`<td>${life(x)}</td><td>${x.nazionalita}</td>` : h`<td>${x.sito_web ? outside(x.sito_web, x.sito_web.replace(/^https?:\/\/|\/$/g, '')) : ''}</td>`}<td class="num">${count(x.libri)}</td><td><div class="azioni" style="justify-content:flex-end"><button type="button" class="b ico" data-mod="${x.id}" aria-label="${t('Modifica')} ${x.nome}">${icon('matita')}</button><button type="button" class="b ico" data-del="${x.id}" aria-label="${t('Elimina')} ${x.nome}">${icon('cestino')}</button></div></td></tr>`)}</tbody></table></div>
    ${list.length > upto ? h`<div class="altri"><button type="button" class="b" id="altri">${t('Mostra altri')}</button></div>` : ''}`);
  const picked = () => list.filter(x => chosen.has(x.id));
  const draw = () => {
    box.hidden = !chosen.size;
    put(box, h`<span role="status">${t('Selezionati: {n}', { n: chosen.size })}</span><button type="button" class="b" data-a="tutti">${t('Tutti i {n} risultati', { n: count(list.length) })}</button>${chosen.size > 1 ? h`<button type="button" class="b" data-a="unisci">${t('Unisci')}</button>` : ''}<button type="button" class="b d" data-a="elimina">${t('Elimina')}</button><button type="button" class="b" data-a="niente">${t('Annulla')}</button>`);
  };
  table();
  out.onchange = e => { if (e.target.type !== 'checkbox') return; e.target.checked ? chosen.add(+e.target.value) : chosen.delete(+e.target.value); draw(); };
  out.onclick = async e => {
    const b = e.target.closest('button'); if (!b) return;
    if (b.id === 'altri') { upto += STEP; table(); $$('tbody tr', out)[upto - STEP]?.querySelector('a').focus(); return; }
    const x = list.find(i => i.id == (b.dataset.mod ?? b.dataset.del));
    if (b.dataset.mod ? await edit(k, x) : await remove(k, [x])) render();
  };
  box.onclick = async e => {
    const a = e.target.closest('[data-a]')?.dataset.a;
    if (a === 'unisci') join(kind, picked(), x => called(k, x));
    else if (a === 'elimina') { if (await remove(k, picked())) render(); }
    else if (a) { list.forEach(x => a === 'tutti' ? chosen.add(x.id) : chosen.delete(x.id)); table(); draw(); }
  };
}

export async function oneName(el, m) {
  const one = m[1], id = +m[2], k = one === 'autore' ? 'autori' : 'editori', [kind, title] = KIND[k], look = front();
  const other = k === 'autori' ? ['editore', t('Pubblicato da')] : ['autore', t('Autori pubblicati')], PER = 60;
  const books = desiderata => get('/books', { [one]: id, desiderata, per: PER, sort: 'anno', dir: 'desc' });
  const [x, home, want, near] = await Promise.all([get(`/${kind}/${id}`), books(0), books(1), get('/overview/' + other[0], { [one]: id })]);
  const part = (name, r, to) => r.total ? h`<section class="sez"><div class="testa"><h2>${name} <small>${count(r.total)}</small></h2>${to && r.total > r.items.length ? h`<a class="link" href="#${to}">${t('Vedi tutti')}</a>` : ''}</div>${shelfGrid(r.items, null, look ? 'scheda' : 'libro')}</section>` : '';
  const facts = [life(x), x.nazionalita, items(home.total)].filter(Boolean).join(', '), whole = (look ? '/catalogo' : '/libri') + `?${one}=${id}`;
  put(el, h`<div class="${look ? 'corpo' : ''}"><nav class="dove"><a href="${look ? '#/catalogo' : '#/archivio'}/${k}">${icon('su')}${t(title)}</a></nav>
    <div class="testa"><div><h1>${called(k, x)}</h1><p>${facts}</p>${x.sito_web ? h`<p>${outside(x.sito_web, t('Sito web'))}</p>` : ''}${x.biografia || !look && x.note ? h`<p class="testo">${x.biografia || x.note}</p>` : ''}</div>
      <div class="azioni"><a class="b" href="#${whole}">${icon('filtro')}${look ? t('Filtra il catalogo') : t('Filtra la collezione')}</a>${look ? '' : h`<button type="button" class="b" id="mod">${icon('matita')}${t('Modifica')}</button><button type="button" class="b d" id="via">${icon('cestino')}${t('Elimina')}</button>`}</div></div>
    ${near.items.length ? h`<section class="sez"><h2>${other[1]}</h2><br><div class="chips">${near.items.slice(0, 30).map(o => h`<a class="chip" href="${at()}/${other[0]}/${o.id}">${o.pseudonimo || o.nome} <small>${count(o.n)}</small></a>`)}</div></section>` : ''}
    ${part(t('In casa'), home, whole)}${part(t('Desideri'), want, look ? '' : `/desideri?${one}=${id}`)}
    ${home.total + want.total ? '' : h`<div class="vuoto"><h2>${t('Qui non c’è ancora niente')}</h2><p></p></div>`}</div>`);
  $('#mod', el)?.addEventListener('click', async () => { if (await edit(k, x)) render(); });
  $('#via', el)?.addEventListener('click', async () => { if (await remove(k, [x])) go('/archivio/' + k); });
}
