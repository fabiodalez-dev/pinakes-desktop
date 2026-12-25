// Genres: the whole tree, to search and put in order or only to look at, and a page for each one.
import { $, $$, api, ask, count, fail, field, genreTree, get, h, icon, put, sure, t, toast } from './lib.js';
import { go, render } from './app.js';
import { shelfGrid } from './books.js';
import { fan } from './names.js';

const front = () => location.hash.startsWith('#/catalogo/'), at = () => front() ? '#/catalogo' : '#';
const plain = s => s.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase();
export const genreTabs = k => h`<div class="chips">${[['generi', t('Generi')], ['collane', t('Collane')], ['tag', t('Tag')]].map(([x, l]) => h`<a class="b ${x === k ? 'p' : ''}" href="#/archivio/${x}" ${x === k ? h`aria-current="true"` : ''}>${l}</a>`)}</div>`;

/** A new genre, or `x` changed: `all` is the tree laid flat, `parent` where it starts from. */
export const genreDialog = (all, x, parent, name = '') => ask({
  title: x ? t('Modifica') : t('Nuovo genere'),
  body: h`${field('nome', t('Nome'), x?.nome ?? name, { attrs: 'required' })}${field('parent_id', t('Dentro'), x ? x.parent_id : parent, { options: [['', t('Primo livello')], ...all.filter(g => g.path.length < 3 && g.id !== x?.id).map(g => [g.id, g.path.join(' › ')])] })}`,
  submit: v => api(x ? 'PUT' : 'POST', '/genres' + (x ? '/' + x.id : ''), { nome: v.nome, parent_id: v.parent_id ? +v.parent_id : null }),
}).then(o => { if (o) toast(t('Salvato.')); return o; });
const below = (x, kids) => (kids[x.id] || []).reduce((n, g) => n + 1 + below(g, kids), 0);
async function remove(x, kids) {
  const under = below(x, kids);
  const text = [under && t('Vengono eliminati anche i sottogeneri: {n}.', { n: count(under) }), x.libri && t('Restano senza genere: {n}.', { n: count(x.libri) }), t('L’operazione non si può annullare.')].filter(Boolean).join(' ');
  if (!await sure(t('Eliminare «{t}»?', { t: x.nome }), text, t('Elimina'))) return false;
  try { await api('DELETE', `/genres/${x.id}${under || x.libri ? '?tutto=1' : ''}`); toast(t('Eliminato.')); return true; } catch (e) { fail(e); }
}
const merge = (x, all) => ask({
  title: t('Unisci «{t}»', { t: x.nome }), ok: t('Unisci'),
  body: h`<p>${t('I libri e i sottogeneri passano al genere che scegli.')}</p>${field('tieni', t('Voce da tenere'), '', { options: all.filter(g => g.id !== x.id).map(g => [g.id, g.path.join(' › ')]) })}`,
  submit: v => api('POST', '/genres/merge', { tieni: +v.tieni, altri: [x.id] }),
}).then(o => { if (o) toast(t('Voci unite.')); return o; });

async function more() {
  const { items } = await get('/genres/groups'), left = items.filter(g => g.mancano);
  if (!left.length) return void toast(t('Ci sono già tutti.'));
  const r = await ask({
    title: t('Aggiungi altri generi'), ok: t('Aggiungi'),
    body: h`<p>${t('L’elenco di partenza è quello della letteratura. Scegli che cosa aggiungere: quello che c’è già resta com’è.')}</p>${left.map(g => h`<div class="gruppo-g"><label class="check"><input type="checkbox" name="${g.id}" checked> ${g.nome}</label><small>${g.voci.join(', ')}</small></div>`)}`,
    submit: v => api('POST', '/genres/groups', { gruppi: left.map(g => g.id).filter(k => v[k]) }),
  });
  if (r) { toast(t('Generi aggiunti: {n}', { n: count(r.aggiunti) })); render(); }
}

// the branches one has opened or shut stay so while the program is open; at first the main ones are open
const opened = new Map();
export async function genreList(el, m, q) {
  const look = front(), p = Object.fromEntries(q), { items } = await get('/genres');
  const known = look || p.usati ? items.filter(g => g.in_casa) : items, { kids, flat } = genreTree(known), whole = genreTree(items);
  const isOpen = g => opened.get(g.id) ?? g.parent_id == null;
  const tools = g => look ? '' : h`<div class="attrezzi"><button type="button" class="b ico q" data-sub="${g.id}" aria-label="${t('Aggiungi sottogenere a {t}', { t: g.nome })}" ${g.path.length > 2 ? h`hidden` : ''}>${icon('piu')}</button><button type="button" class="b ico q" data-mod="${g.id}" aria-label="${t('Modifica')} ${g.nome}">${icon('matita')}</button><button type="button" class="b ico q" data-uni="${g.id}" aria-label="${t('Unisci')} ${g.nome}">${icon('unisci')}</button><button type="button" class="b ico q" data-del="${g.id}" aria-label="${t('Elimina')} ${g.nome}">${icon('cestino')}</button></div>`;
  const by = new Map(flat.map(g => [g.id, g]));
  const line = (g, over) => h`<div class="${g.in_casa ? '' : 'zero'}">${g.opere && !over ? fan(g) : ''}<a href="#${look ? '/catalogo' : '/libri'}?genere=${g.id}">${over ? h`<small>${over} › </small>` : ''}${g.nome}</a><small>${count(g.in_casa)}<span class="sr"> ${t('Libri')}</span></small>${tools(g)}</div>`;
  const branch = pid => h`<ul class="albero ${pid ? '' : 'radici'}">${kids[pid].map(k => by.get(k.id)).map(g => { const on = kids[g.id]?.length && isOpen(g); return h`<li>${kids[g.id]?.length ? h`<button type="button" class="b ico q apre" data-apri="${g.id}" aria-expanded="${String(!!on)}" aria-label="${t('Sottogeneri di {t}', { t: g.nome })}">${icon('giu')}</button>` : ''}${line(g)}${kids[g.id]?.length ? h`<div class="rami" ${on ? '' : h`hidden`}>${branch(g.id)}</div>` : ''}</li>`; })}</ul>`;
  const main = known.filter(g => g.parent_id == null).length;
  put(el, h`<div class="${look ? 'corpo' : ''}"><div class="testa"><div><h1>${t('Generi')}</h1><p>${t('Classificazione della collezione. Apri una voce per vederne il contenuto.')} <span role="status">${t('{n} generi: {a} principali, {b} sottogeneri.', { n: count(known.length), a: count(main), b: count(known.length - main) })}</span></p></div>${look ? '' : h`<div class="azioni"><button type="button" class="b p" id="n">${icon('piu')}${t('Aggiungi')}</button><button type="button" class="b" id="gruppi">${icon('pila')}${t('Aggiungi altri generi')}</button></div>`}</div>
    ${look ? '' : genreTabs('generi')}
    <form class="barra" role="search" aria-label="${t('Generi')}"><label class="cerca">${icon('cerca')}<span class="sr">${t('Cerca')}</span><input type="search" name="q" value="${p.q}" placeholder="${t('Cerca un genere')}"></label>
      ${look ? '' : h`<label><span class="sr">${t('Mostra')}</span><select name="usati">${[['', t('Tutti i generi')], ['1', t('Solo quelli usati')]].map(([v, l]) => h`<option value="${v}" ${v === (p.usati || '') ? h`selected` : ''}>${l}</option>`)}</select></label>`}
      <button type="button" class="b" id="tutto"></button></form>
    <div id="esito"></div></div>`);
  const bar = $('.barra', el), out = $('#esito', el), all = $('#tutto', el), parents = flat.filter(g => kids[g.id]?.length);
  const draw = () => {
    const w = plain(bar.q.value).split(/\s+/).filter(Boolean), open = parents.every(isOpen);
    all.hidden = w.length > 0 || !parents.length; all.textContent = open ? t('Chiudi tutto') : t('Apri tutto');
    const hits = w.length ? flat.filter(g => { const s = plain(g.path.join(' ')); return w.every(x => s.includes(x)); }) : flat;
    put(out, !hits.length ? h`<div class="vuoto"><h2>${known.length ? t('Nessun risultato') : t('Nessun genere')}</h2><p></p></div>`
      : w.length ? h`<ul class="albero">${hits.map(g => h`<li>${line(g, g.path.slice(0, -1).join(' › '))}</li>`)}</ul>` : branch(0));
  };
  draw();
  bar.onsubmit = e => e.preventDefault();
  // the address keeps the search, so that coming back finds it again; the list is all here and needs no new page
  bar.q.oninput = () => { draw(); const u = new URLSearchParams(Object.entries({ ...p, q: bar.q.value.trim() }).filter(([, v]) => v)).toString(); history.replaceState(history.state, '', location.hash.split('?')[0] + (u ? '?' + u : '')); };
  bar.usati?.addEventListener('change', e => { const u = new URLSearchParams(Object.entries({ q: bar.q.value.trim(), usati: e.target.value }).filter(([, v]) => v)).toString(); go('/archivio/generi' + (u ? '?' + u : '')); });
  all.onclick = () => { const on = !parents.every(isOpen); parents.forEach(g => opened.set(g.id, on)); draw(); };
  $('#n', el)?.addEventListener('click', async () => { if (await genreDialog(whole.flat)) render(); });
  $('#gruppi', el)?.addEventListener('click', () => more().catch(fail));
  out.onclick = async e => {
    const b = e.target.closest('button'); if (!b) return;
    const d = b.dataset, g = whole.flat.find(x => x.id == (d.apri ?? d.sub ?? d.mod ?? d.uni ?? d.del));
    if (d.apri) { const on = !isOpen(g); opened.set(g.id, on); b.setAttribute('aria-expanded', String(on)); $(':scope > .rami', b.parentElement).hidden = !on; all.textContent = parents.every(isOpen) ? t('Chiudi tutto') : t('Apri tutto'); return; }
    if (d.sub) { if (await genreDialog(whole.flat, null, g.id)) { opened.set(g.id, true); render(); } }
    else if (d.mod ? await genreDialog(whole.flat, g) : d.uni ? await merge(g, whole.flat) : await remove(g, whole.kids)) render();
  };
}

export async function oneGenre(el, m) {
  const id = +m[1], look = front(), { items } = await get('/genres'), { kids, flat } = genreTree(items), g = flat.find(x => x.id === id);
  if (!g) throw new Error(t('Elemento non trovato.'));
  const PER = 60, books = desiderata => get('/books', { genere: id, desiderata, per: PER });
  const [home, want, who] = await Promise.all([books(0), books(1), get('/overview/autore', { genere: id })]);
  const over = []; for (let x = flat.find(y => y.id === g.parent_id); x; x = flat.find(y => y.id === x.parent_id)) over.unshift(x);
  const sub = (kids[id] || []).filter(x => !look || x.in_casa), whole = (look ? '/catalogo' : '/libri') + `?genere=${id}`;
  // the empty ones can be dozens: they wait behind a line, so that the books are in sight
  const used = sub.filter(x => x.in_casa), shown = sub.length > 12 ? used : sub, rest = sub.length > 12 ? sub.filter(x => !x.in_casa) : [];
  const chip = x => h`<a class="chip" href="${at()}/genere/${x.id}">${x.nome} <small>${count(x.in_casa)}</small></a>`;
  const part = (name, r, to) => r.total ? h`<section class="sez"><div class="testa"><h2>${name} <small>${count(r.total)}</small></h2>${to && r.total > r.items.length ? h`<a class="link" href="#${to}">${t('Vedi tutti')}</a>` : ''}</div>${shelfGrid(r.items, null, look ? 'scheda' : 'libro')}</section>` : '';
  put(el, h`<div class="${look ? 'corpo' : ''}"><nav class="dove"><a href="${look ? '#/catalogo' : '#/archivio'}/generi">${icon('su')}${t('Generi')}</a>${over.map(x => h`<a href="${at()}/genere/${x.id}">${x.nome}</a>`)}</nav>
    <div class="testa"><div><h1>${g.nome}</h1><p>${home.total === 1 ? t('1 elemento') : t('{n} elementi', { n: count(home.total) })}</p></div>
      <div class="azioni"><a class="b" href="#${whole}">${icon('filtro')}${look ? t('Filtra il catalogo') : t('Filtra la collezione')}</a>${look ? '' : h`<button type="button" class="b" id="mod">${icon('matita')}${t('Modifica')}</button><button type="button" class="b" id="uni">${icon('unisci')}${t('Unisci')}</button><button type="button" class="b d" id="via">${icon('cestino')}${t('Elimina')}</button>`}</div></div>
    ${sub.length || !look && g.path.length < 3 ? h`<section class="sez"><h2>${t('Sottogeneri')} ${sub.length ? h`<small>${count(sub.length)}</small>` : ''}</h2><br><div class="chips">${shown.map(chip)}${look ? '' : h`<button type="button" class="b" id="sub">${icon('piu')}${t('Aggiungi un sottogenere')}</button>`}</div>${rest.length ? h`<details class="vuoti"><summary>${t('Sottogeneri senza niente: {n}', { n: count(rest.length) })}</summary><div class="chips">${rest.map(chip)}</div></details>` : ''}</section>` : ''}
    ${who.items.length ? h`<section class="sez"><h2>${t('Autori')}</h2><br><div class="chips">${who.items.slice(0, 30).map(o => h`<a class="chip" href="${look ? '#/catalogo' : '#/libri'}?genere=${id}&autore=${o.id}">${o.pseudonimo || o.nome} <small>${count(o.n)}</small></a>`)}</div></section>` : ''}
    ${part(t('In casa'), home, whole)}${part(t('Desideri'), want, look ? '' : `/desideri?genere=${id}`)}
    ${home.total + want.total ? '' : h`<div class="vuoto"><h2>${t('Qui non c’è ancora niente')}</h2><p></p></div>`}</div>`);
  const on = (s, f) => $$(s, el).forEach(b => { b.onclick = f; });
  on('#mod', async () => { if (await genreDialog(flat, g)) render(); });
  on('#sub', async () => { if (await genreDialog(flat, null, id)) render(); });
  on('#uni', async () => { const r = await merge(g, flat); if (r) go('/genere/' + r.id); });
  on('#via', async () => { if (await remove(g, kids)) go(g.parent_id ? '/genere/' + g.parent_id : '/archivio/generi'); });
}

/** Above a collection narrowed to a genre: where it stands, and what is under it. */
export async function genreOf(id, look, wish) {
  const { kids, flat } = genreTree((await get('/genres')).items), g = flat.find(x => x.id === id), base = look ? '/catalogo' : wish ? '/desideri' : '/libri';
  if (!g) return null;
  const to = x => `#${base}?genere=${x.id}`, over = [], sub = (kids[id] || []).filter(x => x.in_casa);
  for (let x = flat.find(y => y.id === g.parent_id); x; x = flat.find(y => y.id === x.parent_id)) over.unshift(x);
  return { wire() {}, html: h`<section class="filtrato" aria-labelledby="di-chi"><div><p>${t('Filtrato per genere')}</p><h2 id="di-chi">${g.nome}</h2>${over.length ? h`<p>${over.map((x, i) => h`${i ? ' › ' : ''}<a class="link" href="${to(x)}">${x.nome}</a>`)}</p>` : ''}
      ${sub.length ? h`<div class="vicini" role="group" aria-label="${t('Sottogeneri')}">${sub.map(x => h`<a class="chip" href="${to(x)}">${x.nome} <small>${count(x.in_casa)}</small></a>`)}</div>` : ''}</div>
    <div class="azioni"><button type="button" class="b" data-off="genere">${icon('x')}${t('Togli il filtro')}</button>${look ? '' : h`<a class="b" href="#/genere/${id}">${icon('matita')}${t('Gestisci il genere')}</a>`}</div></section>` };
}
