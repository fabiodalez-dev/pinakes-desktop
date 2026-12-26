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

/** The whole tree laid open as an index: the main genres one under the other, and each of their branches with everything in it. */
export async function genreList(el, m, q) {
  const look = front(), p = Object.fromEntries(q), { items } = await get('/genres'), whole = genreTree(items);
  const known = look || p.usati ? items.filter(g => g.in_casa) : items, { kids, flat } = genreTree(known);
  const main = flat.filter(g => g.path.length === 1), under = g => (kids[g.id] || []).map(k => flat.find(x => x.id === k.id));
  // a genre with nothing in it has no books to show: its page is where it is put in order
  const to = g => look ? `#/catalogo?genere=${g.id}` : g.in_casa ? `#/libri?genere=${g.id}` : `#/genere/${g.id}`;
  const name = (g, over) => h`<span class="voce-g ${g.in_casa ? 'con' : ''}"><span><a href="${to(g)}">${g.nome}</a>${g.in_casa ? h` <small>${count(g.in_casa)}<span class="sr"> ${t('Libri')}</span></small>` : ''}${over ? h`<small class="dove-g">${over}</small>` : ''}</span>${look ? '' : h`<button type="button" class="b ico q" data-menu="${g.id}" aria-haspopup="true" aria-expanded="false" aria-label="${t('Azioni per {t}', { t: g.nome })}">${icon('puntini')}</button>`}</span>`;
  const names = l => h`<ul>${l.map(g => h`<li>${name(g)}</li>`)}</ul>`;
  const section = g => {
    const l = under(g), alone = l.filter(x => !kids[x.id]?.length), groups = l.filter(x => kids[x.id]?.length);
    return h`<section class="sez-g" aria-label="${g.nome}"><div class="capo-g"><h2>${name(g)}</h2>${g.opere?.length ? fan(g) : ''}</div>
      ${alone.length ? names(alone) : ''}${groups.map(x => h`<div class="ramo-g"><h3>${name(x)}</h3>${names(under(x))}</div>`)}</section>`;
  };
  put(el, h`<div class="${look ? 'corpo' : ''}"><div class="testa"><div><h1>${t('Generi')}</h1><p>${t('Classificazione della collezione. Apri una voce per vederne il contenuto.')} <span role="status">${t('{n} generi: {a} principali, {b} sottogeneri.', { n: count(known.length), a: count(main.length), b: count(known.length - main.length) })}</span></p></div>${look ? '' : h`<div class="azioni"><button type="button" class="b p" id="n">${icon('piu')}${t('Aggiungi')}</button><button type="button" class="b" id="gruppi">${icon('pila')}${t('Aggiungi altri generi')}</button></div>`}</div>
    ${look ? '' : genreTabs('generi')}
    <form class="barra" role="search" aria-label="${t('Generi')}"><label class="cerca">${icon('cerca')}<span class="sr">${t('Cerca')}</span><input type="search" name="q" value="${p.q}" placeholder="${t('Cerca un genere')}"></label>
      ${look ? '' : h`<label><span class="sr">${t('Mostra')}</span><select name="usati">${[['', t('Tutti i generi')], ['1', t('Solo quelli usati')]].map(([v, l]) => h`<option value="${v}" ${v === (p.usati || '') ? h`selected` : ''}>${l}</option>`)}</select></label>`}</form>
    <nav class="generi-cat" aria-label="${t('Primo livello')}"></nav><div class="indice-g" id="esito"></div></div>`);
  const bar = $('.barra', el), out = $('#esito', el), tabs = $('.generi-cat', el);
  let shut = () => {};
  const draw = () => {
    shut();
    const w = plain(bar.q.value).split(/\s+/).filter(Boolean), one = main.find(g => g.id == p.di);
    tabs.hidden = w.length > 0 || main.length < 2;
    put(tabs, h`${[{ id: '', nome: t('Tutti') }, ...main].map(g => h`<a href="#" data-di="${g.id}" ${g.id === (one?.id ?? '') ? h`aria-current="true"` : ''}>${g.nome}${g.in_casa ? h` <b>${count(g.in_casa)}</b>` : ''}</a>`)}`);
    const hits = flat.filter(g => { const s = plain(g.path.join(' ')); return w.every(x => s.includes(x)); });
    // the ones called so come before the ones that only stand under them
    if (w.length) hits.sort((a, b) => w.every(x => plain(b.nome).includes(x)) - w.every(x => plain(a.nome).includes(x)));
    put(out, !hits.length ? h`<div class="vuoto"><h2>${known.length ? t('Nessun risultato') : t('Nessun genere')}</h2><p></p></div>`
      : w.length ? h`<ul class="trovati-g">${hits.map(g => h`<li>${name(g, g.path.slice(0, -1).join(' › '))}</li>`)}</ul>` : (one ? [one] : main).map(section));
  };
  // the address keeps the search and the main genre, so that coming back finds them again; the list is all here and needs no new page
  const keep = n => { Object.assign(p, n); draw(); const u = new URLSearchParams(Object.entries(p).filter(([, v]) => v)).toString(); history.replaceState(history.state, '', location.hash.split('?')[0] + (u ? '?' + u : '')); };
  draw();
  bar.onsubmit = e => e.preventDefault();
  bar.q.oninput = () => keep({ q: bar.q.value.trim() });
  bar.usati?.addEventListener('change', e => { const u = new URLSearchParams(Object.entries({ ...p, q: bar.q.value.trim(), usati: e.target.value }).filter(([, v]) => v)).toString(); go('/archivio/generi' + (u ? '?' + u : '')); });
  tabs.onclick = e => { const a = e.target.closest('a'); if (!a) return; e.preventDefault(); keep({ di: a.dataset.di }); $('[aria-current]', tabs).focus(); };
  $('#n', el)?.addEventListener('click', async () => { if (await genreDialog(whole.flat, null, p.di)) render(); });
  $('#gruppi', el)?.addEventListener('click', () => more().catch(fail));

  const act = async (d, g) => {
    if (d.sub ? await genreDialog(whole.flat, null, g.id) : d.mod ? await genreDialog(whole.flat, g) : d.uni ? await merge(g, whole.flat) : await remove(g, whole.kids)) render();
  };
  const menu = b => {
    const g = whole.flat.find(x => x.id == b.dataset.menu), box = document.createElement('div');
    box.className = 'menu-g'; box.setAttribute('role', 'group'); box.setAttribute('aria-label', b.getAttribute('aria-label'));
    const item = (k, i, l, says) => h`<button type="button" data-${k}="${g.id}" aria-label="${says}">${icon(i)}${l}</button>`;
    put(box, h`${g.path.length < 3 ? item('sub', 'piu', t('Aggiungi un sottogenere'), t('Aggiungi sottogenere a {t}', { t: g.nome })) : ''}${item('mod', 'matita', t('Modifica'), `${t('Modifica')} ${g.nome}`)}${item('uni', 'unisci', t('Unisci'), `${t('Unisci')} ${g.nome}`)}${item('del', 'cestino', t('Elimina'), `${t('Elimina')} ${g.nome}`)}`);
    out.append(box);
    // under its button, inside the page on both sides, above it when there is no room below
    const r = b.getBoundingClientRect(), o = out.getBoundingClientRect(), high = box.offsetHeight, wide = box.offsetWidth;
    box.style.left = Math.max(0, Math.min(r.right - o.left - wide, o.width - wide)) + 'px';
    box.style.top = (r.bottom + high + 8 > innerHeight && r.top > high + 8 ? r.top - o.top - high - 4 : r.bottom - o.top + 4) + 'px';
    b.setAttribute('aria-expanded', 'true');
    // in Safari a click on a button gives the focus to what is around it
    const away = e => { if (!el.isConnected || !box.contains(e.target) && !b.contains(e.target) && !(e.type === 'focusin' && e.target.contains(box))) shut(); }, esc = e => { if (e.key === 'Escape') { shut(); b.focus(); } };
    document.addEventListener('pointerdown', away); document.addEventListener('focusin', away); document.addEventListener('keydown', esc);
    shut = () => { shut = () => {}; box.remove(); b.setAttribute('aria-expanded', 'false'); document.removeEventListener('pointerdown', away); document.removeEventListener('focusin', away); document.removeEventListener('keydown', esc); };
    $('button', box).focus({ preventScroll: true });
  };
  out.onclick = e => {
    const b = e.target.closest('button'); if (!b) return;
    if (b.dataset.menu) { const open = b.getAttribute('aria-expanded') === 'true'; shut(); if (!open) menu(b); return; }
    const d = { ...b.dataset }, g = whole.flat.find(x => x.id == (d.sub ?? d.mod ?? d.uni ?? d.del));
    // the menu goes, and what comes back from the window finds the button it came from
    shut(); $(`[data-menu="${g.id}"]`, out)?.focus({ preventScroll: true }); act(d, g);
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
