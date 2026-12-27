// Authors and publishers: the whole list, to search and put in order or only to look at, and a page for each one.
import { $, $$, api, ask, count, cover, fail, field, get, h, icon, locale, portrait, put, ROLES, shown, sure, t, toast, upload, waitFocus } from './lib.js';
import { instead, go, render } from './app.js';
import { genreOf } from './genres.js';
import { outside } from './services.js';
import { askWikipedia, origin } from './authors.js';

const KIND = { autori: ['authors', 'Autori', 'autore', 'Autori, traduttori, illustratori e interpreti della collezione.'], editori: ['publishers', 'Editori', 'editore', 'Case editrici, etichette e distributori della collezione.'] };
const looking = () => location.hash.startsWith('#/catalogo/');
const called = (k, x) => k === 'autori' ? shown(x) : x.nome;
// written by hand a date may be only a year, or anything else
const when = s => /^\d{4}-\d\d-\d\d$/.test(s) ? new Date(s + 'T12:00').toLocaleDateString(locale, { dateStyle: 'long' }) : s;
const life = x => x.data_nascita || x.data_morte ? `${when(x.data_nascita || '?')} – ${when(x.data_morte || '')}`.trim() : '';
/** Up to three covers, one over the other: a list of names has something to be known by. */
export const fan = x => h`<span class="ventaglio" aria-hidden="true">${(x.opere ?? []).map(b => cover(b))}</span>`;
const works = x => (x.opere ?? []).map(b => b.titolo).join(', ') + (x.in_casa > 3 ? '…' : '');
// who wrote or signed at least one thing, or has nothing yet; the others translated, drew, edited
const wrote = x => !Object.keys(x.ruoli ?? {}).length || !!(x.ruoli.principale || x.ruoli['co-autore']);
const did = x => Object.keys(ROLES).filter(r => x.ruoli?.[r] && !['principale', 'co-autore'].includes(r)).map(r => t(ROLES[r])).join(', ');

// A portrait when available, otherwise the initials in the spelling used by the library.
const signature = (k, x) => {
  const author = k === 'autori';
  if (!author && x.logo) return h`<img class="marchio-editore" loading="lazy" src="${portrait({ ritratto: x.logo })}" alt="${t('Logo di {n}', { n: x.nome })}">`;
  if (author && x.ritratto) return h`<img class="ritratto" loading="lazy" src="${portrait(x)}" alt="${t('Ritratto di {n}', { n: x.nome })}">`;
  const words = (x.pseudonimo || x.nome).trim().split(/\s+/u);
  const initials = (author && words.length > 1 ? [words[0], words.at(-1)] : [words[0]]).map(w => [...w][0]).join('').toLocaleUpperCase(locale);
  return h`<span class="sigla ${author ? 'monogramma' : 'edizione'} tinta${x.id % 5}" aria-hidden="true">${initials}</span>`;
};

function directory(out, k, list, p, set) {
  const letters = [...new Set(list.map(x => x.iniziale))];
  const initial = letters.includes(p.lettera) ? p.lettera : '';
  const shown = initial ? list.filter(x => x.iniziale === initial) : list;
  const author = k === 'autori', one = KIND[k][2];
  const item = (x, i) => {
    const books = (x.opere ?? []).slice(0, x.in_casa);
    const facts = author ? [did(x), life(x), x.nazionalita].filter(Boolean).join(' · ') : '';
    const n = x.in_casa === 1 ? t('1 titolo') : t('{n} titoli', { n: count(x.in_casa) });
    return h`<li>${!p.sort && shown[i - 1]?.iniziale !== x.iniziale ? h`<div class="lettera sr"><h2>${x.iniziale}</h2></div>` : ''}
      <a href="#/catalogo?${one}=${x.id}">
        ${signature(k, x)}
        <span class="dati-nome"><strong>${called(k, x)}</strong>
          <small>${n}${facts ? ' · ' + facts : ''}</small>
          ${books.length ? h`<span class="opere">${books.map(b => b.titolo).join(' · ')}</span>` : ''}
        </span>
        <span class="esempi" aria-hidden="true">${books.map(b => cover(b))}</span>${icon('giu')}
      </a></li>`;
  };
  put(out, h`${letters.length > 1 ? h`<div class="alfabeto" role="group" aria-label="${t('Iniziale')}">${['', ...letters].map((l, i) => h`<button type="button" data-iniziale="${i}" aria-pressed="${String(initial === l)}">${l || t('Tutti')}</button>`)}</div>` : ''}
    <ul class="nomi">${shown.map(item)}</ul>`);
  $('[role=status]', out.parentElement).textContent = t('Risultati: {n}', { n: count(shown.length) });
  $$('[data-iniziale]', out).forEach(b => b.onclick = () => {
    const i = +b.dataset.iniziale;
    set({ lettera: i ? letters[i - 1] : '' });
    waitFocus(`main [data-iniziale="${i}"]`);
  });
}

const uploadLabel = k => k === 'autori' ? t('Carica ritratto') : t('Carica logo');
const photoButton = (k, x, small) => h`<button type="button" class="b${small ? ' ico' : ''}" data-immagine="${x.id}" aria-label="${uploadLabel(k)} ${x.nome}" title="${uploadLabel(k)}">${icon('foto')}${small ? '' : uploadLabel(k)}</button>`;
async function changePhoto(k, x) {
  const path = `/${KIND[k][0]}/${x.id}/photo`;
  const done = await ask({
    title: uploadLabel(k),
    body: h`<p>${called(k, x)}</p><div class="foto-nome">${signature(k, x)}</div>${field('immagine', t('Immagine dal computer'), '', { type: 'file', attrs: 'accept="image/jpeg,image/png,image/webp,image/gif" required' })}`,
    ready: d => {
      const file = $('input[type=file]', d), save = $('.azioni .p', d);
      save.disabled = true;
      let url;
      const release = () => { if (url) URL.revokeObjectURL(url); };
      d.addEventListener('close', release, { once: true });
      file.onchange = () => {
        release();
        save.disabled = !file.files.length;
        if (save.disabled) return;
        url = URL.createObjectURL(file.files[0]);
        put($('.foto-nome', d), h`<img alt="" src="${url}">`);
      };
    },
    submit: (_, f) => upload(path, f.elements.immagine.files[0]),
  });
  if (done) { toast(t('Salvato.')); render(); }
}
const form = (k, x) => k === 'autori' ? h`${field('nome', t('Nome'), x?.nome, { attrs: 'required' })}${field('pseudonimo', t('Pseudonimo'), x?.pseudonimo)}<div class="griglia">${field('data_nascita', t('Nascita'), x?.data_nascita)}${field('data_morte', t('Morte'), x?.data_morte)}</div>${field('nazionalita', t('Nazionalità'), x?.nazionalita)}${field('sito_web', t('Sito web'), x?.sito_web, { ph: 'https://' })}${field('biografia', t('Biografia'), x?.biografia, { area: 1 })}`
  : h`${field('nome', t('Nome'), x?.nome, { attrs: 'required' })}${field('sito_web', t('Sito web'), x?.sito_web, { ph: 'https://' })}${field('indirizzo', t('Indirizzo'), x?.indirizzo)}<div class="griglia">${field('telefono', t('Telefono'), x?.telefono)}${field('email', t('Email'), x?.email, { type: 'email' })}${field('referente_nome', t('Referente'), x?.referente_nome)}${field('referente_telefono', t('Telefono del referente'), x?.referente_telefono)}${field('referente_email', t('Email del referente'), x?.referente_email, { type: 'email' })}${field('codice_fiscale', t('Codice fiscale'), x?.codice_fiscale)}</div>${field('note', t('Note'), x?.note, { area: 1 })}`;
const edit = (k, x) => ask({ title: x ? t('Modifica') : t('Aggiungi'), body: form(k, x), submit: v => api(x ? 'PUT' : 'POST', `/${KIND[k][0]}${x ? '/' + x.id : ''}`, v) }).then(o => { if (o) toast(t('Salvato.')); return o; });
async function remove(k, l) {
  const used = l.filter(x => x.libri);
  if (used.length) return void toast(t('Ci sono libri collegati: spostali o unisci questa voce a un\'altra.'), true);
  if (!await sure(l.length === 1 ? t('Eliminare «{t}»?', { t: l[0].nome }) : t('Eliminare {n} voci?', { n: count(l.length) }), t('L’operazione non si può annullare.'), t('Elimina'))) return false;
  try { await api('POST', `/${KIND[k][0]}/delete`, { ids: l.map(x => x.id) }); toast(t('Eliminato.')); return true; } catch (e) { fail(e); }
}
/** Several names of the same person or house become one. */
export const join = (kind, l, label) => ask({
  title: t('Unisci'), ok: t('Unisci'), body: h`<p>${t('Tutti i libri passano alla voce scelta; le altre vengono eliminate.')}</p>${field('tieni', t('Voce da tenere'), l[0].id, { options: l.map(x => [x.id, `${label(x)} (${x.libri})`]) })}`,
  submit: v => api('POST', `/${kind}/merge`, { tieni: +v.tieni, altri: l.map(x => x.id).filter(i => i !== +v.tieni) }),
}).then(o => { if (o) { toast(t('Voci unite.')); render(); } });

export async function namesList(el, m, q) {
  const k = m[1], [kind, title, one, words] = KIND[k], look = looking(), p = Object.fromEntries(q);
  const all = (await get('/' + kind, { q: p.q || '' })).items, people = look ? all.filter(x => x.in_casa) : all;
  // a search looks among everybody; otherwise only who wrote is an author
  const others = k === 'autori' && people.some(x => !wrote(x)), known = !others || p.ruolo === 'tutti' || p.q && !p.ruolo ? people : people.filter(x => wrote(x) !== (p.ruolo === 'altri'));
  const from = [...new Set(known.map(x => x.nazionalita).filter(Boolean))].sort((a, b) => a.localeCompare(b, locale));
  const list = known.filter(x => (!p.paese || x.nazionalita === p.paese) && (!p.quanti || (p.quanti === '0') === !x.in_casa));
  if (p.sort === 'libri') list.sort((a, b) => b.in_casa - a.in_casa);
  const path = `${look ? '/catalogo' : '/archivio'}/${k}`;
  const set = n => { const u = new URLSearchParams(Object.entries({ ...p, ...(look && !('sort' in n) ? { lettera: '' } : {}), ...n }).filter(([, v]) => v)).toString(); go(path + (u ? '?' + u : '')); };
  const pick = (name, label, l) => h`<label><span class="sr">${label}</span><select name="${name}">${l.map(([v, w]) => h`<option value="${v}" ${v === (p[name] || '') ? h`selected` : ''}>${w}</option>`)}</select></label>`;
  const many = !look && known.some(x => !x.in_casa) || p.quanti;
  put(el, h`<div class="${look ? 'corpo indice-consulta ' + k : ''}"><div class="testa"><div><h1>${t(title)}</h1><p>${look ? '' : t(words)} <span role="status">${t('Risultati: {n}', { n: count(list.length) })}</span></p></div>${look ? '' : h`<div class="azioni"><button type="button" class="b p" id="n">${icon('piu')}${t('Aggiungi')}</button></div>`}</div>
    <form class="barra" role="search" aria-label="${k === 'autori' ? t('Autori') : t('Editori')}"><label class="cerca">${icon('cerca')}<span class="sr">${t('Cerca')}</span><input type="search" name="q" value="${p.q}" placeholder="${k === 'autori' ? t('Nome, pseudonimo o nazionalità') : t('Nome o sito')}"></label>
      ${others ? pick('ruolo', t('Ruolo'), [['', p.q ? t('Autori e collaboratori') : t('Autori')], ['altri', t('Altri collaboratori')], ['tutti', t('Tutti')]]) : ''}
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

  if (look) return directory(out, k, list, p, set);
  const STEP = 300, chosen = new Set(), box = $('.scelti', el);
  let upto = STEP;
  const table = () => put(out, h`<div class="tabw"><table class="tab nomi-tab"><thead><tr><th><span class="sr">${t('Seleziona')}</span></th><th>${t('Nome')}</th>${k === 'autori' ? h`<th>${t('Vita')}</th><th>${t('Nazionalità')}</th>` : h`<th>${t('Sito web')}</th>`}<th class="num">${t('Libri')}</th><th><span class="sr">${t('Azioni')}</span></th></tr></thead><tbody>${list.slice(0, upto).map(x => h`<tr><td><input type="checkbox" value="${x.id}" ${chosen.has(x.id) ? h`checked` : ''} aria-label="${t('Seleziona')} ${x.nome}"></td><td><div class="chi-e">${x.ritratto || x.logo ? signature(k, x) : fan(x)}<div><a href="#/libri?${one}=${x.id}">${called(k, x)}</a><small>${[did(x), works(x)].filter(Boolean).join(' · ')}</small></div></div></td>${k === 'autori' ? h`<td>${life(x)}</td><td>${x.nazionalita}</td>` : h`<td>${x.sito_web ? outside(x.sito_web, x.sito_web.replace(/^https?:\/\/|\/$/g, '')) : ''}</td>`}<td class="num">${count(x.in_casa)}${x.libri > x.in_casa ? h`<br><small>${t('Desideri')} ${count(x.libri - x.in_casa)}</small>` : ''}</td><td><div class="azioni" style="justify-content:flex-end">${photoButton(k, x, true)}<button type="button" class="b ico" data-mod="${x.id}" aria-label="${t('Modifica')} ${x.nome}">${icon('matita')}</button><button type="button" class="b ico" data-del="${x.id}" aria-label="${t('Elimina')} ${x.nome}">${icon('cestino')}</button></div></td></tr>`)}</tbody></table></div>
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
    const x = list.find(i => i.id == (b.dataset.mod ?? b.dataset.del ?? b.dataset.immagine));
    if (b.dataset.immagine) return changePhoto(k, x);
    if (b.dataset.mod ? await edit(k, x) : await remove(k, [x])) render();
  };
  box.onclick = async e => {
    const a = e.target.closest('[data-a]')?.dataset.a;
    if (a === 'unisci') join(kind, picked(), x => called(k, x));
    else if (a === 'elimina') { if (await remove(k, picked())) render(); }
    else if (a) { list.forEach(x => a === 'tutti' ? chosen.add(x.id) : chosen.delete(x.id)); table(); draw(); }
  };
}

/** The old address of the page of a name: now the collection says it by itself. */
export const oneName = (_el, m) => instead(`/${looking() ? 'catalogo' : 'libri'}?${m[1]}=${m[2]}`);

/** Above a collection narrowed to an author or a publisher: whose items these are, and who that is. `look`: nothing to change. */
export async function heading(p, look, wish) {
  const one = p.autore ? 'autore' : p.editore ? 'editore' : '', id = p[one];
  if (!one) return p.genere ? genreOf(+p.genere, look, wish) : null;
  const k = one === 'autore' ? 'autori' : 'editori', other = one === 'autore' ? 'editore' : 'autore', base = look ? '/catalogo' : wish ? '/desideri' : '/libri';
  const [x, near, there] = await Promise.all([get(`/${KIND[k][0]}/${id}`).catch(() => null), get('/overview/' + other, { [one]: id, desiderata: wish ? 1 : 0 }), get('/books', { [one]: id, desiderata: wish ? 0 : 1, per: look ? 12 : 1 })]);
  if (!x) return null;
  const facts = [did(x), life(x), x.nazionalita].filter(Boolean).join(', '), words = x.biografia || !look && x.note;
  // how to reach a publisher: only where one manages
  const reach = look || one === 'autore' ? [] : [x.indirizzo, x.telefono, x.email, x.referente_nome && [`${t('Referente')}: ${x.referente_nome}`, x.referente_telefono, x.referente_email].filter(Boolean).join(', '), x.codice_fiscale && `${t('Codice fiscale')}: ${x.codice_fiscale}`].filter(Boolean);
  const from = one === 'autore' ? origin(x) : [];
  const html = h`<section class="filtrato${look ? ' profilo' : ''}" aria-labelledby="di-chi">${look || x.ritratto || x.logo ? signature(k, x) : ''}<div>${look ? h`<a class="ritorno-indice" href="#/catalogo/${k}">${icon('su')}${t(KIND[k][1])}</a>` : ''}<p class="${look ? 'sr' : ''}">${one === 'autore' ? wrote(x) ? t('Filtrato per autore') : t('Filtrato per collaboratore') : t('Filtrato per editore')}</p><h2 id="di-chi">${called(k, x)}</h2>${facts ? h`<p>${facts}</p>` : ''}${reach.map(r => h`<p>${r}</p>`)}${words ? h`<p class="testo breve">${words}</p>` : ''}${words?.length > 260 ? h`<button type="button" class="link" id="di-piu" aria-expanded="false">${t('Leggi tutto')}</button>` : ''}
      ${from.length ? h`<p class="origine"><small>${from.map((s, i) => h`${i ? '. ' : ''}${s}`)}</small></p>` : ''}${!p[other] && near.items.length > 1 ? h`<div class="vicini" role="group" aria-label="${other === 'editore' ? t('Pubblicato da') : t('Autori pubblicati')}">${near.items.slice(0, 12).map(o => h`<a class="chip" href="#${base}?${one}=${id}&${other}=${o.id}">${o.pseudonimo || o.nome} <small>${count(o.n)}</small></a>`)}</div>` : ''}
      ${look && there.total ? h`<p>${t('Desideri')}: ${there.items.map((b, i) => h`${i ? ', ' : ''}<a href="#/scheda/${b.id}">${b.titolo}</a>`)}${there.total > there.items.length ? '…' : ''}</p>` : ''}</div>
    <div class="azioni"><button type="button" class="b" data-off="${one}">${icon('x')}${t('Togli il filtro')}</button>${there.total && !look ? h`<a class="b" href="#${wish ? '/libri' : '/desideri'}?${one}=${id}">${icon(wish ? 'libri' : 'cuore')}${wish ? t('In casa') : t('Desideri')} ${count(there.total)}</a>` : ''}${x.sito_web ? outside(x.sito_web, t('Sito web')) : ''}${look ? '' : h`${one === 'autore' ? h`<button type="button" class="b" id="wiki">${icon('rete')}${t('Cerca su Wikipedia')}</button>` : ''}${photoButton(k, x, false)}${x.ritratto || x.logo ? h`<button type="button" class="b" id="di-foto">${icon('foto')}${x.logo ? t('Togli il logo') : t('Togli il ritratto')}</button>` : ''}<button type="button" class="b" id="di-mod">${icon('matita')}${t('Modifica')}</button><button type="button" class="b d" id="di-via">${icon('cestino')}${t('Elimina')}</button>`}</div></section>`;
  const wire = el => {
    $('#di-mod', el)?.addEventListener('click', async () => { if (await edit(k, x)) render(); });
    $('#di-via', el)?.addEventListener('click', async () => { if (await remove(k, [x])) go('/archivio/' + k); });
    const wait = async (b, f) => { b.disabled = true; try { await f(); } catch (e) { fail(e); } finally { b.disabled = false; } };
    $('#wiki', el)?.addEventListener('click', e => wait(e.currentTarget, () => askWikipedia(x)));
    $('[data-immagine]', el)?.addEventListener('click', () => changePhoto(k, x));
    $('#di-foto', el)?.addEventListener('click', async e => { const b = e.currentTarget; if (await sure(x.logo ? t('Togliere il logo?') : t('Togliere il ritratto?'), t('Puoi cercarlo di nuovo quando vuoi.'), t('Togli'))) wait(b, async () => { await api('DELETE', `/${KIND[k][0]}/${id}/photo`); render(); }); });
    $('#di-piu', el)?.addEventListener('click', e => { const on = $('.filtrato .testo', el).classList.toggle('breve'); e.target.setAttribute('aria-expanded', String(!on)); e.target.textContent = on ? t('Leggi tutto') : t('Riduci'); });
  };
  return { html, wire };
}
