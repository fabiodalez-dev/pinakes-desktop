// Archives: papers, photographs and recordings in a tree, with the people, the activities and the places around them.
// One area puts them in order; the other shows only what is not kept back.
import { $, $$, api, arrow, ask, checkbox, count, fail, fileUrl, field, get, h, icon, names, native, openFile, put, save, showError, suggest, sure, t, toast, upload, values } from './lib.js';
import { go, render } from './app.js';
import { saved, unsaved } from './books.js';
import { arrows, sortable } from './rest.js';
import { outside } from './services.js';

const LEVELS = { fonds: 'Fondo', series: 'Serie', file: 'Fascicolo d’archivio', item: 'Unità documentaria' };
const FORMATS = { text: 'Carte e manoscritti', photograph: 'Fotografia', poster: 'Manifesto', postcard: 'Cartolina', drawing: 'Disegno', audio: 'Registrazione sonora', video: 'Video', map: 'Carta geografica', picture: 'Stampa o dipinto', object: 'Oggetto', film: 'Pellicola', microform: 'Microfilm', electronic: 'Documento digitale', mixed: 'Materiali misti', other: 'Altro' };
const STATES = { unclassified: 'Da ordinare', cataloguing: 'In ordinamento', completed: 'Ordinato' };
const ENTITY = { person: 'Persona', corporate: 'Ente', family: 'Famiglia', function: 'Funzione', activity: 'Attività', transaction: 'Transazione', task: 'Compito', mandate: 'Mandato', country: 'Paese', region: 'Regione', province: 'Provincia', municipality: 'Comune', locality: 'Località', building: 'Edificio', room: 'Stanza', geographic_feature: 'Elemento geografico', other: 'Altro' };
const AGENT = { creator: 'Chi l’ha prodotto', subject: 'Di chi parla', recipient: 'Destinatario', custodian: 'Chi l’ha conservato', associated: 'Collegato' };
const RELS = { isAssociatedWith: 'È collegato a', isRelatedTo: 'Ha a che fare con', documents: 'Documenta', resultsFrom: 'Nasce da', isSuccessorOf: 'Viene dopo', isPartOf: 'Fa parte di', isLocatedAt: 'Si trova a', wasCreatedAt: 'È stato fatto a', isAboutPlace: 'Parla del luogo', performs: 'Svolge', isMemberOf: 'È membro di' };
const options = (o, none) => [...(none === undefined ? [] : [['', none]]), ...Object.entries(o).map(([k, l]) => [k, t(l)])];

/** The four lists by their name in a relation: address of the page, address of the library. */
const LISTS = { unita: ['', 'units'], soggetti: ['/soggetti', 'agents'], attivita: ['/attivita', 'activities'], luoghi: ['/luoghi', 'places'] };
const title_ = k => ({ unita: t('Archivi'), soggetti: t('Persone ed enti'), attivita: t('Attività'), luoghi: t('Luoghi') })[k];
const front = () => location.hash.startsWith('#/catalogo/'), at = () => (front() ? '#/catalogo' : '#') + '/archivi';
const link = (k, id) => `${at()}${LISTS[k][0]}/${id}`;
const only = () => front() ? { pubblici: 1 } : {};

/** 1912–1915, 44 a.C. */
const year = n => n < 0 ? t('{n} a.C.', { n: -n }) : String(n);
export const years = u => u.date_start == null && u.date_end == null ? '' : u.date_end == null || u.date_end === u.date_start ? year(u.date_start) : u.date_start == null ? t('fino al {n}', { n: year(u.date_end) }) : `${year(u.date_start)}–${year(u.date_end)}`;
const facts = u => [years(u), u.extent, u.specific_material === 'text' ? '' : t(FORMATS[u.specific_material])].filter(Boolean).join(', ');
const face = u => h`<span class="volto">${u.immagine ? h`<img src="${fileUrl({ unita_id: u.id, file: u.immagine }, true)}" alt="" loading="lazy">` : icon(u.level === 'fonds' || u.level === 'series' ? 'carte' : u.specific_material === 'photograph' ? 'foto' : 'foglio')}</span>`;
const hidden = u => u.published ? '' : h` <span class="stato">${t('Riservato')}</span>`;

/** One row of the tree: it opens in its place, and what stands inside is read only then. */
const row = u => h`<li data-id="${u.id}"><div class="ramo_">${u.dentro ? h`<button type="button" class="b ico q" data-apri aria-expanded="false" aria-label="${t('Mostra che cosa contiene')}: ${u.constructed_title}">${icon('giu')}</button>` : h`<span class="posto"></span>`}${face(u)}<div><a href="${link('unita', u.id)}">${u.constructed_title}</a>${hidden(u)}<small>${[t(LEVELS[u.level]), u.reference_code, facts(u)].filter(Boolean).join(' · ')}</small>${u.sopra?.length ? h`<small>${u.sopra.map(s => s.nome).join(' › ')}</small>` : ''}</div>${u.allegati ? h`<span class="quanti" title="${t('File')}">${icon('foglio')}${count(u.allegati)}</span>` : ''}</div></li>`;
const tree = items => h`<ul class="fondi">${items.map(row)}</ul>`;
function open_(el) {
  el.addEventListener('click', async e => {
    const b = e.target.closest('[data-apri]'); if (!b || !el.contains(b)) return;
    const li = b.closest('li'), on = b.getAttribute('aria-expanded') !== 'true';
    try {
      if (on && !$('ul', li)) { const box = document.createElement('div'); put(box, tree((await get('/archives/units', { dentro: li.dataset.id, per: 5000, ...only() })).items)); li.append(box.firstElementChild); }
      if ($('ul', li)) $('ul', li).hidden = !on;
      b.setAttribute('aria-expanded', String(on));
    } catch (x) { fail(x); }
  });
}

const tabs = k => h`<nav class="chips" aria-label="${t('Archivi')}">${Object.keys(LISTS).map(x => h`<a class="b ${x === k ? 'p' : ''}" href="${at()}${LISTS[x][0]}" ${x === k ? h`aria-current="true"` : ''}>${x === 'unita' ? t('Documenti') : title_(x)}</a>`)}</nav>`;

export async function archives(el, m, q) {
  const k = m[1] || 'unita', look = front(), units = k === 'unita', p = Object.fromEntries([...q].filter(([, v]) => v)), kinds = k === 'soggetti' ? ['person', 'corporate', 'family'] : k === 'attivita' ? ['function', 'activity', 'transaction', 'task', 'mandate'] : ['country', 'region', 'province', 'municipality', 'locality', 'building', 'room', 'geographic_feature', 'other'];
  const r = await get('/archives/' + LISTS[k][1], { ...p, per: 1000, ...only() }), chosen = Object.keys(p).length > 0;
  const pick = (name, label, o) => h`<label><span class="sr">${label}</span><select name="${name}" class="${p[name] ? 'on' : ''}">${options(o, label).map(([v, l]) => h`<option value="${v}" ${v === (p[name] || '') ? h`selected` : ''}>${l}</option>`)}</select></label>`;
  put(el, h`<div class="${look ? 'corpo' : ''}"><div class="testa"><div><h1>${title_(k)}</h1><p>${units ? t('Carte, lettere, fotografie e registrazioni, ognuna al suo posto: dal fondo al singolo documento.') : k === 'soggetti' ? t('Chi ha scritto, ricevuto o conservato le carte, e di chi parlano.') : k === 'attivita' ? t('Che cosa si faceva quando le carte sono nate.') : t('Dove le carte sono nate, o di che luogo parlano.')}</p></div>
    ${look ? '' : h`<div class="azioni">${units ? h`<button type="button" class="b" id="imp">${t('Importa')}</button>${r.total ? h`<button type="button" class="b" id="esp">${t('Esporta')}</button>` : ''}<a class="b p" href="#/archivi/nuova">${icon('piu')}${t('Nuovo fondo')}</a>` : h`<button type="button" class="b p" id="n">${icon('piu')}${t('Aggiungi')}</button>`}</div>`}</div>
    ${tabs(k)}
    ${r.total || chosen ? h`<form class="barra" role="search"><label class="cerca">${icon('cerca')}<span class="sr">${t('Cerca')}</span><input type="search" name="q" value="${p.q}" placeholder="${units ? t('Titolo, segnatura, contenuto o anno') : t('Nome')}"></label>${units ? h`${pick('livello', t('Livello'), LEVELS)}${pick('materiale', t('Materiale'), FORMATS)}${look ? '' : pick('stato', t('Stato'), STATES)}` : pick('tipo', t('Tipo'), Object.fromEntries(kinds.map(x => [x, ENTITY[x]])))}${chosen ? h`<a class="link" href="${at()}${LISTS[k][0]}">${t('Rimuovi tutti i filtri')}</a>` : ''}</form>${chosen ? h`<p role="status">${t('Risultati: {n}', { n: count(r.total) })}</p>` : ''}` : ''}
    ${!r.total ? h`<div class="vuoto"><h2>${chosen ? t('Niente corrisponde') : units ? t('Nessun archivio, per ora') : t('Qui non c’è ancora niente')}</h2><p>${chosen ? t('Prova con meno parole o togli qualche filtro.') : units && !look ? t('Le carte di famiglia, le lettere di un nonno, le fotografie di un’associazione: comincia da un fondo e mettici dentro il resto.') : ''}</p></div>`
    : units ? tree(r.items) : h`<div class="tabw"><table class="tab"><thead><tr><th>${t('Nome')}</th><th>${t('Tipo')}</th><th>${k === 'soggetti' ? t('Date') : ''}</th>${k === 'soggetti' ? h`<th class="num">${t('Documenti')}</th>` : ''}</tr></thead><tbody>${r.items.map(x => h`<tr><td><a href="${link(k, x.id)}">${x.nome}</a></td><td>${t(ENTITY[x.tipo])}</td><td>${k === 'soggetti' ? x.dates_of_existence : [x.date_start, x.date_end].filter(Boolean).join('–')}</td>${k === 'soggetti' ? h`<td class="num">${count(x.unita)}</td>` : ''}</tr>`)}</tbody></table></div>`}</div>`);
  open_(el);
  const f = $('form.barra', el), look_ = () => { const u = new URLSearchParams(Object.entries(values(f)).filter(([, v]) => v)).toString(); go(`${at().slice(1)}${LISTS[k][0]}${u ? '?' + u : ''}`); };
  if (f) { f.onsubmit = e => { e.preventDefault(); look_(); }; $$('select', f).forEach(s => { s.onchange = look_; }); }
  $('#n', el)?.addEventListener('click', async () => { const x = await other(k); if (x) go(`/archivi/${k}/${x.id}`); });
  $('#esp', el)?.addEventListener('click', () => exportDialog([]));
  $('#imp', el)?.addEventListener('click', importDialog);
}

// ---- in and out ------------------------------------------------------------
// the proper names of the formats are the same in every language
const WAYS = [['marcxml', 'MARCXML (MARC 21)'], ['danmarc2', 'MARCXML (danMARC2)'], ['ead3', 'EAD3'], ['dc', 'Dublin Core'], ['mets', 'METS'], ['rico', 'RiC-O (JSON-LD)']];
const exportDialog = ids => ask({ title: t('Esporta'), ok: t('Esporta'), body: h`${field('formato', t('Formato'), 'marcxml', { options: WAYS, help: t('Per riportare tutto qui o in Pinakes web scegli MARC 21. Gli altri servono a chi cataloga e ai portali.') })}`,
  submit: async v => { if (await save('/archives/export?' + new URLSearchParams({ formato: v.formato, ids: ids.join(',') }))) toast(t('Esportato.')); } });
async function importDialog() {
  let file, ready;
  const r = await ask({
    title: t('Importa un archivio'), ok: t('Importa'), body: h`${field('file', t('File MARCXML'), '', { type: 'file', attrs: 'accept=".xml,text/xml,application/xml" required', help: t('Uno esportato da Pinakes web o da un altro programma di archivi.') })}<div id="prova" aria-live="polite"></div>`,
    ready: d => { $('[type=file]', d).onchange = async e => {
      [file] = e.target.files; ready = null; const box = $('#prova', d); if (!file) return put(box, '');
      try { const x = ready = await upload('/archives/import', file); put(box, h`<p>${t('Nuovi: {n}. Già presenti, da aggiornare: {m}. Persone ed enti nuovi: {p}.', { n: count(x.nuovi), m: count(x.aggiornati), p: count(x.soggetti) })}</p><ul class="righe">${x.anteprima.slice(0, 6).map(u => h`<li>${u.reference_code} · ${u.constructed_title}</li>`)}</ul>${x.errori.length ? h`<p class="avviso">${t('Non leggibili: {n}.', { n: count(x.errori.length) })} ${x.errori.slice(0, 3).map(w => `${t('Riga {n}', { n: w.riga })}: ${t(w.errore)}`).join(' ')}</p>` : ''}`); }
      catch (x) { put(box, h`<p class="avviso male">${x.message}</p>`); }
    }; },
    submit: async () => { if (!file || !ready) throw new Error(t('Scegli un file.')); return upload('/archives/import?esegui=1', file); },
  });
  if (r) { toast(t('Importati: {n}. Aggiornati: {m}.', { n: count(r.nuovi), m: count(r.aggiornati) })); render(); }
}

// ---- one unit --------------------------------------------------------------
const plain = s => h`<p class="testo">${s}</p>`;
const part = (on, title, body) => on ? h`<section><h2>${title}</h2>${body}</section>` : '';
const web = (u, words) => /^https?:\/\//.test(u || '') ? outside(u, words) : '';
const path = (k, x) => h`<nav class="dove" aria-label="${t('Dove sta')}"><a href="${at()}${LISTS[k][0]}">${icon('su')}${title_(k)}</a>${x.sopra.map(s => h`<a href="${link(k, s.id)}">${s.nome}</a>`)}</nav>`;
const relations = (k, x, look) => x.relazioni.length || !look ? h`<section id="relazioni"><div class="testa"><h2>${t('Collegamenti')}</h2>${look ? '' : h`<button type="button" class="b" data-lega>${icon('piu')}${t('Collega')}</button>`}</div>${x.relazioni.length ? h`<ul class="righe">${x.relazioni.map(r => h`<li><div>${r.arriva ? h`<a href="${link(r.tipo, r.altro)}">${r.nome}</a> <span class="nota">${t(RELS[r.ric_predicate] || 'È collegato a').toLowerCase()} ${t('questo')}</span>` : h`<span class="nota">${t(RELS[r.ric_predicate] || 'È collegato a')}</span> <a href="${link(r.tipo, r.altro)}">${r.nome}</a>`}${[r.qualifier, r.certainty === 'probable' ? t('probabile') : r.certainty === 'uncertain' ? t('incerto') : '', [r.date_start, r.date_end].filter(Boolean).join('–'), r.source_ref].filter(Boolean).map(s => h` · ${s}`)}</div>${look ? '' : h`<button type="button" class="b ico" data-slega="${r.id}" aria-label="${t('Togli il collegamento con {n}', { n: r.nome })}">${icon('x')}</button>`}</li>`)}</ul>` : h`<p>${t('Un altro documento, una persona, un’attività o un luogo collegati a questo.')}</p>`}</section>` : '';
function wireRelations(el, k, x) {
  $('[data-lega]', el)?.addEventListener('click', async () => { if (await relate(k, x.id)) render(); });
  $$('[data-slega]', el).forEach(b => { b.onclick = () => api('DELETE', `/archives/relations/${b.dataset.slega}`).then(render, fail); });
}

export async function unit(el, m) {
  const id = +m[1], u = await get(`/archives/units/${id}`, only()), look = front();
  const pics = u.file.filter(f => /^image\/(jpeg|png|gif|webp)$/.test(f.mime)), docs = u.file.filter(f => !pics.includes(f)), size = f => f.nome || f.file;
  const dl = l => { const on = l.filter(x => x[1]); return on.length ? h`<dl>${on.map(([a, b]) => h`<dt>${a}</dt><dd>${b}</dd>`)}</dl>` : ''; };
  const roles = Object.keys(AGENT).map(r => [t(AGENT[r]), u.soggetti.filter(s => s.role === r)]).filter(x => x[1].length);
  const rows = dl([[t('Segnatura'), u.reference_code], [t('Istituto'), u.institution_code === 'PINAKES' ? '' : u.institution_code], [t('Livello'), t(LEVELS[u.level])], [t('Date'), years(u)], [t('Periodo prevalente'), u.predominant_dates], [t('Lacune'), u.date_gaps], [t('Consistenza'), u.extent],
    ...roles.map(([l, s]) => [l, s.map((x, i) => h`${i ? '; ' : ''}<a href="${link('soggetti', x.id)}">${x.nome}</a>`)]),
    [t('Materiale'), t(FORMATS[u.specific_material])], [t('Dimensioni'), u.dimensions], [t('Colore'), u.color_mode === 'bw' ? t('Bianco e nero') : u.color_mode === 'color' ? t('A colori') : u.color_mode ? t('Misto') : ''], [t('Fotografo'), u.photographer], [t('Editore'), u.publisher], [t('Collezione di provenienza'), u.collection_name], [t('Classificazione interna'), u.local_classification], [t('Lingue'), u.language_codes],
    [t('Dove si trova'), u.physical_location], [t('Stato'), look ? '' : t(STATES[u.material_status])], [t('Registrato il'), u.registration_date], ['ARK', u.ark_identifier]]);
  const texts = [['Che cosa contiene', u.scope_content], ['Storia delle carte', u.archival_history], ['Come è arrivato', u.acquisition_source], ['Che cosa si è scartato', u.appraisal], ['Com’è ordinato', u.arrangement_system], ['Chi può consultarlo', u.access_conditions], ['Riproduzione', u.reproduction_rules], ['Inventari e guide', u.finding_aids], ['Dove sono gli originali', u.originals_location], ['Dove sono le copie', u.copies_location], ['Documentazione collegata', u.related_units], ['Nota di versione', u.version_note]];
  const next = { fonds: t('Aggiungi una serie'), series: t('Aggiungi un fascicolo d’archivio'), file: t('Aggiungi un documento'), item: t('Aggiungi un documento') }[u.level];
  put(el, h`<div class="${look ? 'corpo' : ''}">${path('unita', u)}<div class="testa"><div><h1>${u.constructed_title}</h1>${u.formal_title && u.formal_title !== u.constructed_title ? h`<p>${t('Titolo originale')}: <i>${u.formal_title}</i></p>` : ''}<p>${[t(LEVELS[u.level]), u.reference_code, years(u)].filter(Boolean).join(' · ')}${hidden(u)}</p></div>
      ${look ? '' : h`<div class="azioni"><a class="b p" href="#/archivi/nuova?dentro=${id}">${icon('piu')}${next}</a><a class="b" href="#/archivi/${id}/modifica">${icon('matita')}${t('Modifica')}</a><button type="button" class="b" id="esp">${t('Esporta')}</button><button type="button" class="b d" id="via">${icon('cestino')}${t('Elimina')}</button></div>`}</div>
    <article class="dire interno archivio"><div>
      ${pics.length ? h`<section><h2 class="${look ? 'sr' : ''}">${t('Immagini')}</h2><div class="album">${pics.map((f, i) => h`<figure><button type="button" data-img="${i}" aria-label="${t('Apri')}: ${size(f)}"><img src="${fileUrl(f, true)}" alt="" loading="lazy"></button><figcaption>${size(f)}</figcaption></figure>`)}</div></section>` : ''}
      ${docs.length || !look ? h`<section id="file"><div class="testa"><h2>${t('File')}</h2>${look ? '' : h`<label class="b">${icon('piu')}${t('Aggiungi file')}<input class="sr" type="file" id="carica" multiple accept="image/*,application/pdf,audio/*,video/*"></label>`}</div>${docs.length ? h`<ul class="righe">${docs.map(f => h`<li><div>${icon('foglio')} ${size(f)}</div><div class="azioni">${native ? h`<button type="button" class="b" data-apri-file="${f.id}">${t('Apri')}</button>` : ''}<button type="button" class="b" data-salva="${f.id}">${t('Salva una copia')}</button>${look ? '' : tools(f)}</div></li>`)}</ul>` : ''}${!look && pics.length ? h`<ul class="righe">${pics.map(f => h`<li><div>${icon('foto')} ${size(f)}</div><div class="azioni">${tools(f)}</div></li>`)}</ul>` : ''}${!u.file.length ? h`<p>${t('Scansioni, PDF, registrazioni: fino a 100 MB l’uno. Entrano nella copia di sicurezza insieme al resto.')}</p>` : ''}</section>` : ''}
      ${u.figli.length ? h`<section id="dentro"><div class="testa"><h2>${t('Che cosa c’è dentro')}</h2>${!look && u.figli.length > 1 ? h`<button type="button" class="b" id="riordina">${t('Riordina')}</button>` : ''}</div>${tree(u.figli)}</section>` : ''}
      ${texts.map(([l, x]) => part(x, t(l), plain(x)))}
      ${relations('unita', u, look)}</div>
      <aside>${part(1, t('Scheda'), rows)}<div class="chips">${web(u.iiif_manifest_url, 'IIIF')}${web(u.rights_statement_url, t('Diritti d’uso'))}</div></aside></article></div>`);
  open_(el); wireRelations(el, 'unita', u);
  $$('[data-img]', el).forEach(b => { b.onclick = () => gallery(pics, +b.dataset.img); });
  $$('[data-apri-file]', el).forEach(b => { b.onclick = () => openFile(+b.dataset.apriFile).catch(fail); });
  $$('[data-salva]', el).forEach(b => { b.onclick = () => save(`/archives/files/${b.dataset.salva}`).catch(fail); });
  if (look) return;
  $('#esp', el).onclick = () => exportDialog([id]);
  $('#via', el).onclick = async () => {
    try {
      const { n } = await get(`/archives/units/${id}/under`);
      if (!await sure(t('Eliminare «{t}»?', { t: u.constructed_title }), n ? n === 1 ? t('Viene eliminato anche l’elemento contenuto, con i suoi file.') : t('Vengono eliminati anche i {n} elementi contenuti, con i loro file.', { n: count(n) }) : t('Vengono eliminati anche i suoi file.'), t('Elimina'))) return;
      await api('DELETE', `/archives/units/${id}`); toast(t('Eliminato.')); go(u.parent_id ? `/archivi/${u.parent_id}` : '/archivi');
    } catch (e) { fail(e); }
  };
  $('#riordina', el)?.addEventListener('click', () => order(u.figli));
  $('#carica', el).onchange = async e => {
    const wrong = []; let n = 0;
    for (const f of e.target.files) { try { await upload(`/archives/units/${id}/files?` + new URLSearchParams({ nome: f.name }), f); n++; } catch (x) { wrong.push(`${f.name}: ${x.message}`); } }
    if (wrong.length) toast(wrong.join(' '), true);
    if (n) { toast(n === 1 ? t('File aggiunto.') : t('File aggiunti: {n}', { n: count(n) })); render(); }
  };
  $$('[data-nome]', el).forEach(b => { const f = u.file.find(x => x.id == b.dataset.nome); b.onclick = async () => { if (await ask({ title: t('Nome del file'), body: field('nome', t('Nome'), f.nome), submit: v => api('PUT', `/archives/files/${f.id}`, v) })) render(); }; });
  $$('[data-togli]', el).forEach(b => { const f = u.file.find(x => x.id == b.dataset.togli); b.onclick = async () => { if (await sure(t('Eliminare «{t}»?', { t: size(f) }), t('Il file sparisce da questa scheda.'), t('Elimina'))) api('DELETE', `/archives/files/${f.id}`).then(render, fail); }; });
}
const tools = f => h`<button type="button" class="b ico" data-nome="${f.id}" aria-label="${t('Cambia nome')}: ${f.nome || f.file}">${icon('matita')}</button><button type="button" class="b ico" data-togli="${f.id}" aria-label="${t('Elimina')}: ${f.nome || f.file}">${icon('cestino')}</button>`;
const order = l => ask({ title: t('Riordina'), body: h`<table class="tab"><tbody>${l.map(x => h`<tr data-id="${x.id}"><td>${x.constructed_title}</td><td><div class="azioni" style="justify-content:flex-end">${arrows(x.constructed_title)}</div></td></tr>`)}</tbody></table>`, ready: d => { $$('[data-su],[data-giu]', d).forEach(b => { b.type = 'button'; }); sortable($('tbody', d), () => {}); }, submit: (_v, f) => api('PUT', '/archives/units/order', { ids: $$('tr', f).map(r => +r.dataset.id) }) }).then(o => { if (o) render(); });
/** The pictures of a unit one after the other, as leafing through them. */
function gallery(l, i) {
  const d = document.createElement('dialog'); d.className = 'vista'; document.body.append(d);
  const draw = () => {
    put(d, h`<h2 class="sr">${l[i].nome || t('Immagini')}</h2><img src="${fileUrl(l[i])}" alt="${l[i].nome}"><p>${l[i].nome}${l.length > 1 ? ` (${i + 1}/${l.length})` : ''}</p><div class="azioni">${l.length > 1 ? h`<button type="button" class="b ico" data-d="-1" aria-label="${t('Precedente')}">${icon('su')}</button><button type="button" class="b ico" data-d="1" aria-label="${t('Successivo')}">${icon('giu')}</button>` : ''}<button type="button" class="b" data-s>${t('Salva una copia')}</button><button type="button" class="b p" data-c>${t('Chiudi')}</button></div>`);
    $$('[data-d]', d).forEach(b => { b.onclick = () => turn(+b.dataset.d); });
    $('[data-s]', d).onclick = () => save(`/archives/files/${l[i].id}`).catch(fail);
    $('[data-c]', d).onclick = () => d.close();
  };
  const turn = n => { i = (i + n + l.length) % l.length; draw(); $(`[data-d="${n}"]`, d)?.focus(); };
  d.onkeydown = e => { const n = arrow(e); if (n && l.length > 1) { e.preventDefault(); turn(n); } };
  d.onclose = () => { d.remove(); };
  draw(); d.showModal();
}

// ---- writing ---------------------------------------------------------------
/** A field that names something else of the library: what is written has to be one of those suggested, or nothing. */
const pickField = (name, label, now, o = {}) => h`${field(name + '_', label, now?.nome, { sugg: 1, ...o })}<input type="hidden" name="${name}" value="${now?.id}">`;
function pickWire(f, name, kind, but) {
  const see = f.elements[name + '_'], id = f.elements[name];
  const source = kind === 'authors' ? names('authors') : async q => (await get(`/archives/${kind}`, { q, tutti: 1, per: 30 })).items.filter(x => x.id !== but).map(x => ({ label: x.constructed_title ?? x.nome, note: x.reference_code ?? t(ENTITY[x.tipo]), id: x.id }));
  see.addEventListener('input', () => { id.value = ''; });
  suggest(see, source, x => { id.value = x.id; });
}
/** The values of a form with the names chosen turned into numbers. */
function chosen(f) {
  const v = values(f);
  for (const k of Object.keys(v).filter(x => x.endsWith('_') && x.slice(0, -1) in v)) {
    const own = k.slice(0, -1);
    if (v[k].trim() && !v[own]) throw Object.assign(new Error(t('Scegli dall’elenco che si apre mentre scrivi.')), { data: { field: k } });
    v[own] = v[own] ? +v[own] : null; delete v[k];
  }
  return v;
}

export async function editUnit(el, m, q) {
  const id = m[1] ? +m[1] : null, up = !id && q.get('dentro') ? await get(`/archives/units/${+q.get('dentro')}`) : null;
  const u = id ? await get(`/archives/units/${id}`) : { level: up ? { fonds: 'series', series: 'file', file: 'item', item: 'item' }[up.level] : 'fonds', published: 1, soggetti: [], sopra: [], specific_material: up?.specific_material ?? 'text', material_status: 'unclassified', institution_code: up?.institution_code, reference_code: up ? `${up.reference_code}.${up.figli.length + 1}` : '' };
  const above = id ? u.sopra.at(-1) : up && { id: up.id, nome: up.constructed_title };
  const f = (n, l, o) => field(n, l, u[n], o), more = (title, on, body) => h`<details class="blocco" ${on.some(k => u[k]) ? h`open` : ''}><summary><h2>${title}</h2></summary>${body}</details>`;
  put(el, h`<nav class="dove"><a href="#/archivi${id ? '/' + id : up ? '/' + up.id : ''}">${icon('su')}${id ? u.constructed_title : up ? up.constructed_title : t('Archivi')}</a></nav><div class="testa"><h1>${id ? t('Modifica') : up ? t('Nuovo in «{t}»', { t: up.constructed_title }) : t('Nuovo fondo')}</h1></div>
    <form id="scheda" novalidate>
    <section class="blocco"><h2>${t('Che cos’è')}</h2>${f('constructed_title', t('Titolo'), { attrs: 'required maxlength="500"', ph: t('Lettere di Anna a Giovanni'), cls: 'alto' })}
      <div class="griglia">${field('level', t('Livello'), u.level, { options: options(LEVELS), help: t('Il fondo contiene serie, la serie fascicoli, il fascicolo documenti.') })}${f('reference_code', t('Segnatura'), { attrs: 'required maxlength="64"', ph: 'F1.2.3', help: t('Il codice con cui lo ritrovi: unico in tutto l’archivio.') })}${f('date_start', t('Dall’anno'), { attrs: 'inputmode="numeric"', help: t('Con il meno davanti se è avanti Cristo.') })}${f('date_end', t('All’anno'), { attrs: 'inputmode="numeric"' })}${f('extent', t('Consistenza'), { ph: t('3 scatole, 120 carte') })}${field('specific_material', t('Materiale'), u.specific_material, { options: options(FORMATS) })}</div>
      ${pickField('parent_id', t('Sta dentro'), above, { help: t('Vuoto se sta da solo.') })}
      ${f('scope_content', t('Che cosa contiene'), { area: 1 })}${f('physical_location', t('Dove si trova'), { ph: t('Armadio dello studio, scatola 4') })}</section>
    <section class="blocco" id="chi"><h2>${t('Persone, famiglie ed enti')}</h2><div id="ruoli"></div><button type="button" class="b" id="altro">${icon('piu')}${t('Aggiungi')}</button></section>
    ${more(t('Storia e ordinamento'), ['archival_history', 'acquisition_source', 'appraisal', 'accruals', 'arrangement_system', 'predominant_dates', 'date_gaps', 'formal_title'], h`${f('formal_title', t('Titolo originale'))}<div class="griglia">${f('predominant_dates', t('Periodo prevalente'))}${f('date_gaps', t('Lacune'))}</div>${f('archival_history', t('Storia delle carte'), { area: 1 })}${f('acquisition_source', t('Come è arrivato'), { area: 1 })}${f('appraisal', t('Che cosa si è scartato'), { area: 1 })}${field('accruals', t('Arriverà altro'), u.accruals, { options: [['', ''], ['none', t('No')], ['ongoing', t('Sì, di continuo')], ['irregular', t('Ogni tanto')], ['completed', t('È completo')]] })}${f('arrangement_system', t('Com’è ordinato'), { area: 1 })}`)}
    ${more(t('Consultazione'), ['access_conditions', 'reproduction_rules', 'language_codes', 'finding_aids', 'originals_location', 'copies_location', 'related_units'], h`${f('access_conditions', t('Chi può consultarlo'), { area: 1 })}${f('reproduction_rules', t('Riproduzione'), { area: 1 })}${f('language_codes', t('Lingue'), { ph: 'ita, fre' })}${f('finding_aids', t('Inventari e guide'), { area: 1 })}<div class="griglia">${f('originals_location', t('Dove sono gli originali'))}${f('copies_location', t('Dove sono le copie'))}</div>${f('related_units', t('Documentazione collegata'), { area: 1 })}`)}
    ${more(t('Fotografie, manifesti, registrazioni'), ['dimensions', 'color_mode', 'photographer', 'publisher', 'collection_name', 'local_classification'], h`<div class="griglia">${f('dimensions', t('Dimensioni'), { ph: '13 × 18 cm' })}${field('color_mode', t('Colore'), u.color_mode, { options: [['', ''], ['bw', t('Bianco e nero')], ['color', t('A colori')], ['mixed', t('Misto')]] })}${f('photographer', t('Fotografo'))}${f('publisher', t('Editore'))}${f('collection_name', t('Collezione di provenienza'))}${f('local_classification', t('Classificazione interna'))}</div>`)}
    ${more(t('Codici e collegamenti'), ['iiif_manifest_url', 'rights_statement_url', 'ark_identifier', 'version_note', 'registration_date'], h`<div class="griglia">${f('institution_code', t('Istituto'))}${f('registration_date', t('Registrato il'), { type: 'date' })}${f('ark_identifier', 'ARK', { ph: 'ark:/12345/abc' })}${f('rights_statement_url', t('Diritti d’uso'), { ph: 'https://rightsstatements.org/…' })}${f('iiif_manifest_url', t('Manifesto IIIF'), { ph: 'https://…/manifest.json' })}${f('version_note', t('Nota di versione'))}</div>`)}
    <section class="blocco"><div class="griglia">${field('material_status', t('Stato'), u.material_status, { options: options(STATES) })}</div>${checkbox('published', t('Visibile quando si consulta la biblioteca'), u.published)}<small>${t('Se lo togli, resta nascosto con tutto quello che contiene: anche a chi entra dalla rete di casa.')}</small></section>
    <div class="azioni"><button class="b p">${t('Salva')}</button><a class="b" href="#/archivi${id ? '/' + id : up ? '/' + up.id : ''}">${t('Annulla')}</a></div></form>`);
  const form = $('#scheda', el), who = $('#ruoli', el);
  // what is written here is asked about before the page is left, as for a book
  const touch = () => unsaved(form);
  form.addEventListener('input', touch); form.addEventListener('change', touch);
  pickWire(form, 'parent_id', 'units', id);
  const line = (s = {}) => {
    const r = document.createElement('div'); r.className = 'griglia ruolo'; if (s.id) r.dataset.id = s.id;
    put(r, h`${field('', t('Nome'), s.nome, { sugg: 1, cls: 'alto' })}${field('', t('Che c’entra'), s.role ?? 'creator', { options: options(AGENT) })}${field('', t('Tipo'), s.tipo ?? 'person', { options: ['person', 'corporate', 'family'].map(k => [k, t(ENTITY[k])]) })}<button type="button" class="b ico" aria-label="${t('Togli')}">${icon('x')}</button>`);
    who.append(r);
    const [name] = $$('input', r), kind = $$('select', r)[1];
    kind.disabled = !!s.id;
    name.addEventListener('input', () => { delete r.dataset.id; kind.disabled = false; });
    suggest(name, async q => (await get('/archives/agents', { q, per: 12 })).items.map(x => ({ label: x.nome, note: x.dates_of_existence || t(ENTITY[x.tipo]), id: x.id, tipo: x.tipo })), x => { r.dataset.id = x.id; kind.value = x.tipo; kind.disabled = true; });
    $('button', r).onclick = () => { r.remove(); touch(); };
    return name;
  };
  u.soggetti.forEach(line);
  $('#altro', el).onclick = () => line().focus();
  form.onsubmit = async e => {
    e.preventDefault();
    const b = $('.b.p', form); b.disabled = true;
    try {
      const v = chosen(form);
      v.soggetti = $$('.ruolo', who).map(r => { const [n] = $$('input', r), [role, type] = $$('select', r); return { ...(r.dataset.id ? { id: +r.dataset.id } : {}), nome: n.value.trim(), role: role.value, type: type.value }; }).filter(x => x.nome);
      const r = await api(id ? 'PUT' : 'POST', '/archives/units' + (id ? '/' + id : ''), v);
      saved(); toast(t('Salvato.')); go(`/archivi/${r.id}`);
    } catch (x) { const bad = x.data?.field && form.elements[x.data.field]?.closest?.('details'); if (bad) bad.open = true; showError(form, x); b.disabled = false; }
  };
}

/** Which fields the other three have, in the order one fills them. */
const FIELDS = {
  soggetti: x => h`${field('authorised_form', t('Nome'), x.authorised_form, { attrs: 'required maxlength="500"', ph: t('Cognome, Nome') })}<div class="griglia">${field('type', t('Tipo'), x.type ?? 'person', { options: ['person', 'corporate', 'family'].map(k => [k, t(ENTITY[k])]) })}${field('dates_of_existence', t('Date'), x.dates_of_existence, { ph: '1880–1951' })}</div>${field('history', t('Storia'), x.history, { area: 1 })}${pickField('autore_id', t('È un autore della biblioteca'), x.autore, { help: t('Così dalla sua scheda si arriva anche ai suoi libri.') })}
    <details><summary>${t('Altri dati')}</summary><div class="griglia">${field('birth_date', t('Data di nascita'), x.birth_date, { type: 'date' })}${field('death_date', t('Data di morte'), x.death_date, { type: 'date' })}${field('place_of_origin', t('Luogo di origine'), x.place_of_origin)}${field('gender', t('Genere (della persona)'), x.gender, { options: [['', ''], ['female', t('Donna')], ['male', t('Uomo')], ['other', t('Altro')], ['unknown', t('Non si sa')]] })}${field('legal_status', t('Forma giuridica'), x.legal_status)}${field('identifiers', t('Codici'), x.identifiers, { ph: 'VIAF, ISNI' })}</div>${field('parallel_forms', t('Nome in altre lingue'), x.parallel_forms, { area: 1 })}${field('other_forms', t('Altri nomi'), x.other_forms, { area: 1 })}${field('places', t('Luoghi'), x.places, { area: 1 })}${field('functions', t('Che cosa faceva'), x.functions, { area: 1 })}${field('mandates', t('Mandati'), x.mandates, { area: 1 })}${field('internal_structure', t('Struttura interna'), x.internal_structure, { area: 1 })}${field('general_context', t('Contesto'), x.general_context, { area: 1 })}${field('external_refs', t('Riferimenti esterni'), x.external_refs, { area: 1 })}</details>`,
  attivita: x => h`${field('title', t('Nome'), x.title, { attrs: 'required maxlength="500"' })}<div class="griglia">${field('activity_type', t('Tipo'), x.activity_type ?? 'activity', { options: ['function', 'activity', 'transaction', 'task', 'mandate'].map(k => [k, t(ENTITY[k])]) })}${field('date_start', t('Dal'), x.date_start)}${field('date_end', t('Al'), x.date_end)}</div>${checkbox('is_ongoing', t('Continua ancora'), x.is_ongoing)}${field('description', t('Descrizione'), x.description, { area: 1 })}${pickField('agent_id', t('Chi la svolgeva'), x.agente)}${pickField('parent_id', t('Fa parte di'), x.sopra?.at(-1))}${field('source_ref', t('Fonte'), x.source_ref)}`,
  luoghi: x => h`${field('name', t('Nome'), x.name, { attrs: 'required maxlength="500"' })}<div class="griglia">${field('place_type', t('Tipo'), x.place_type ?? 'locality', { options: ['country', 'region', 'province', 'municipality', 'locality', 'building', 'room', 'geographic_feature', 'other'].map(k => [k, t(ENTITY[k])]) })}${field('latitude', t('Latitudine'), x.latitude, { attrs: 'inputmode="decimal"' })}${field('longitude', t('Longitudine'), x.longitude, { attrs: 'inputmode="decimal"' })}</div>${pickField('parent_id', t('Fa parte di'), x.sopra?.at(-1))}${field('description', t('Descrizione'), x.description, { area: 1 })}<details><summary>${t('Altri dati')}</summary><div class="griglia">${field('geonames_id', 'GeoNames', x.geonames_id)}${field('wikidata_id', 'Wikidata', x.wikidata_id)}${field('tgn_id', 'TGN', x.tgn_id)}${field('date_start', t('Dal'), x.date_start)}${field('date_end', t('Al'), x.date_end)}</div></details>`,
};
const other = (k, x = {}) => ask({
  title: x.id ? t('Modifica') : { soggetti: t('Nuova persona o ente'), attivita: t('Nuova attività'), luoghi: t('Nuovo luogo') }[k], body: FIELDS[k](x),
  ready: d => { const f = $('form', d); if (k === 'soggetti') pickWire(f, 'autore_id', 'authors'); else pickWire(f, 'parent_id', LISTS[k][1], x.id); if (k === 'attivita') pickWire(f, 'agent_id', 'agents'); },
  submit: async (_v, f) => { const r = await api(x.id ? 'PUT' : 'POST', `/archives/${LISTS[k][1]}${x.id ? '/' + x.id : ''}`, chosen(f)); toast(t('Salvato.')); return r; },
});
const relate = (k, id) => ask({
  title: t('Collega'), ok: t('Collega'), body: h`<div class="griglia">${field('a_tipo', t('A che cosa'), 'unita', { options: [['unita', t('Un’altra carta')], ['soggetti', t('Una persona o un ente')], ['attivita', t('Un’attività')], ['luoghi', t('Un luogo')]] })}${field('ric_predicate', t('In che modo'), 'isAssociatedWith', { options: options(RELS) })}</div>${pickField('altro', t('Nome'), null, { cls: 'alto' })}<details><summary>${t('Altri dati')}</summary><div class="griglia">${field('qualifier', t('Precisazione'), '')}${field('certainty', t('Quanto è sicuro'), 'certain', { options: [['certain', t('Certo')], ['probable', t('Probabile')], ['uncertain', t('Incerto')]] })}${field('date_start', t('Dal'), '')}${field('date_end', t('Al'), '')}</div>${field('source_ref', t('Fonte'), '')}</details>`,
  ready: d => {
    const f = $('form', d), see = f.elements.altro_;
    see.addEventListener('input', () => { f.elements.altro.value = ''; });
    f.elements.a_tipo.onchange = () => { see.value = ''; f.elements.altro.value = ''; };
    suggest(see, async q => { const to = f.elements.a_tipo.value; return (await get(`/archives/${LISTS[to][1]}`, { q, tutti: 1, per: 30 })).items.filter(x => to !== k || x.id !== id).map(x => ({ label: x.constructed_title ?? x.nome, note: x.reference_code ?? t(ENTITY[x.tipo]), id: x.id })); }, x => { f.elements.altro.value = x.id; });
  },
  submit: (_v, f) => { const { altro, ...v } = chosen(f); return api('POST', '/archives/relations', { ...v, da_tipo: k, da_id: id, a_id: altro }); },
});

/** A person, an activity or a place. */
export async function around(el, m) {
  const [, k, i] = m, id = +i, x = await get(`/archives/${LISTS[k][1]}/${id}`, only()), look = front(), name = x.authorised_form ?? x.title ?? x.name, kind = t(ENTITY[x.type ?? x.activity_type ?? x.place_type]);
  const when = k === 'soggetti' ? x.dates_of_existence : [x.date_start, x.is_ongoing ? t('in corso') : x.date_end].filter(Boolean).join('–');
  const rows = (k === 'soggetti' ? [[t('Data di nascita'), x.birth_date], [t('Data di morte'), x.death_date], [t('Luogo di origine'), x.place_of_origin], [t('Forma giuridica'), x.legal_status], [t('Codici'), x.identifiers], [t('Altri nomi'), x.other_forms], [t('Nome in altre lingue'), x.parallel_forms], [t('In biblioteca'), x.autore ? h`<a href="${look ? `#/catalogo?autore=${x.autore.id}` : `#/libri?autore=${x.autore.id}`}">${x.autore.nome}</a>` : '']]
    : k === 'attivita' ? [[t('Chi la svolgeva'), x.agente ? h`<a href="${link('soggetti', x.agente.id)}">${x.agente.nome}</a>` : ''], [t('Fonte'), x.source_ref]]
    : [[t('Coordinate'), x.latitude != null && x.longitude != null ? outside(`https://www.openstreetmap.org/?mlat=${x.latitude}&mlon=${x.longitude}#map=13/${x.latitude}/${x.longitude}`, `${x.latitude}, ${x.longitude}`) : ''], ['GeoNames', x.geonames_id], ['Wikidata', x.wikidata_id], ['TGN', x.tgn_id]]).filter(r => r[1]);
  const units = [...new Map((x.unita || []).map(u => [u.id, u])).values()];
  put(el, h`<div class="${look ? 'corpo' : ''}">${path(k, x)}<div class="testa"><div><h1>${name}</h1><p>${[kind, when].filter(Boolean).join(' · ')}</p></div>${look ? '' : h`<div class="azioni"><button type="button" class="b p" id="mod">${icon('matita')}${t('Modifica')}</button><button type="button" class="b d" id="via">${icon('cestino')}${t('Elimina')}</button></div>`}</div>
    <article class="dire interno archivio ${rows.length ? '' : 'breve'}"><div>${part(x.history || x.description, k === 'soggetti' ? t('Storia') : t('Descrizione'), plain(x.history || x.description))}${k === 'soggetti' ? [[t('Che cosa faceva'), x.functions], [t('Luoghi'), x.places], [t('Mandati'), x.mandates], [t('Struttura interna'), x.internal_structure], [t('Contesto'), x.general_context], [t('Riferimenti esterni'), x.external_refs]].map(([l, s]) => part(s, l, plain(s))) : ''}
      ${units.length ? h`<section><h2>${t('Documenti')}</h2>${tree(units)}</section>` : ''}${x.figli?.length ? h`<section><h2>${t('Al suo interno')}</h2><ul class="righe">${x.figli.map(c => h`<li><a href="${link(k, c.id)}">${c.nome}</a></li>`)}</ul></section>` : ''}${relations(k, x, look)}</div>${rows.length ? h`<aside><section><h2>${t('Scheda')}</h2><dl>${rows.map(([a, b]) => h`<dt>${a}</dt><dd>${b}</dd>`)}</dl></section></aside>` : ''}</article></div>`);
  open_(el); wireRelations(el, k, x);
  if (look) return;
  $('#mod', el).onclick = async () => { if (await other(k, x)) render(); };
  $('#via', el).onclick = async () => { if (await sure(t('Eliminare «{t}»?', { t: name }), t('Le carte restano, senza questo collegamento.'), t('Elimina'))) try { await api('DELETE', `/archives/${LISTS[k][1]}/${id}`); toast(t('Eliminato.')); go(`/archivi/${k}`); } catch (e) { fail(e); } };
}
