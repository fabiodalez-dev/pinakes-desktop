// Periodicals: mastheads with their years and issues, what is missing, the subscriptions, and the articles one by one.
// One area keeps them in order; the other is for leafing through them.
import { $, $$, api, ask, checkbox, count, day, fail, field, genreSearch, get, h, icon, issueUrl, locale, money, names, native, openPdf, pager, plural, put, ROLES, save, scanButton, shelf, showError, shown, suggest, sure, t, toast, today, undoable, upload, values, waitFocus } from './lib.js';
import { go, render } from './app.js';
import { saved, unsaved } from './books.js';
import { deweyFields, wireDewey } from './classify.js';
import { outside } from './services.js';

// what a masthead is, how often it comes out, whether it still does
const KIND = { rivista: 'Rivista', giornale: 'Giornale', magazine: 'Magazine', bollettino: 'Bollettino', fanzine: 'Fanzine' };
const SERIES = { quotidiano: 'Quotidiano', settimanale: 'Settimanale', quindicinale: 'Quindicinale', mensile: 'Mensile', bimestrale: 'Bimestrale', trimestrale: 'Trimestrale', semestrale: 'Semestrale', annuale: 'Annuale', irregolare: 'Irregolare' };
const LEVELS = { attiva: 'In corso di pubblicazione', chiusa: 'Cessata', dismessa: 'Non più seguita' };
// what an issue is, where it is, how it is kept, how it came
const FORMATS = { normale: 'Ordinario', doppio: 'Doppio', speciale: 'Speciale', supplemento: 'Supplemento' };
const STATES = { posseduto: 'Posseduto', atteso: 'Atteso', mancante: 'Mancante', reclamato: 'Reclamato', prestato: 'In prestito', smarrito: 'Smarrito', scartato: 'Scartato' };
const WEAR = { buono: 'Buona', discreto: 'Discreta', danneggiato: 'Danneggiata', in_restauro: 'In restauro' };
const SAID = { abbonamento: 'In abbonamento', acquisto: 'Comprato', dono: 'In regalo', scambio: 'Per scambio' };
const ENTITY = { articolo: 'Articolo', editoriale: 'Editoriale', recensione: 'Recensione', intervista: 'Intervista', dossier: 'Dossier', rubrica: 'Rubrica' };
const options = (o, none) => [...(none === undefined ? [] : [['', none]]), ...Object.entries(o).map(([k, l]) => [k, t(l)])];

const front = () => location.hash.startsWith('#/catalogo/'), at = () => (front() ? '#/catalogo' : '#') + '/emeroteca';
const query = o => { const u = new URLSearchParams(Object.entries(o).filter(([, v]) => v !== '' && v != null)).toString(); return u ? '?' + u : ''; };
const missing = f => f.in_ritardo || ['mancante', 'reclamato', 'smarrito'].includes(f.stato), here = f => ['posseduto', 'prestato'].includes(f.stato);

/** "1998–2004", "1998–" for what still comes out. */
const years = x => x.anno_inizio == null && x.anno_fine == null ? '' : x.anno_inizio === x.anno_fine ? String(x.anno_inizio) : `${x.anno_inizio ?? ''}–${x.anno_fine ?? ''}`;
const title_ = f => f.numero ? t('n. {n}', { n: f.numero }) : f.titolo || f.data_copertina || day(f.data_pubblicazione) || t('Senza numero');
const month = s => new Date(s + 'T12:00').toLocaleDateString(locale, { month: 'long', year: 'numeric' });
/** When an issue came out, as short as its frequency allows: of a weekly the first of April is a day, of a monthly it is April. */
const when = f => f.data_copertina || (!f.data_pubblicazione ? '' : f.data_pubblicazione.endsWith('-01') && !['quotidiano', 'settimanale', 'quindicinale'].includes(f.periodicita) ? month(f.data_pubblicazione) : day(f.data_pubblicazione));
const stateOf = f => h`<span class="stato ${here(f) ? 'letto' : missing(f) ? 'scaduto' : ''}">${f.in_ritardo ? t('In ritardo') : t(STATES[f.stato])}</span>`;

// the drawn cover lies under the picture, as for books; a logo is shown whole
const face = (id, name, note, file, eager) => h`<div class="cop k${id % 5} rivista ${file?.startsWith('et') ? 'logo' : ''}"><div class="senza"><span>${name}</span><small>${note}</small></div>${file ? h`<img src="${issueUrl(file, !eager)}" alt="" ${eager ? '' : h`loading="lazy"`}>` : ''}</div>`;
const issueFace = (f, eager) => face(f.testata_id, f.testata, h`${title_(f)}<br>${when(f) || f.anno}`, f.copertina, eager);
const issueCard = f => h`<li class="volume"><a href="${at()}/fascicolo/${f.id}">${issueFace(f)}<b>${title_(f)}</b><span class="a">${[f.numero && f.titolo, when(f)].filter(Boolean).join(' · ') || f.anno}</span>${f.tipo === 'normale' ? '' : h`<span class="a">${t(FORMATS[f.tipo])}</span>`}</a></li>`;

/** "La Lanterna, 2024, vol. 3, n. 5, pp. 10-14" */
const whence = (x, inIssue) => [...(inIssue ? [] : [x.testata, x.di_anno, x.di_volume && t('vol. {n}', { n: x.di_volume }), x.di_numero && t('n. {n}', { n: x.di_numero })]), x.pagine && (/^\w+$/.test(x.pagine) ? t('p. {n}', { n: x.pagine }) : t('pp. {n}', { n: x.pagine }))].filter(Boolean).join(', ');
const writers = x => { const l = x.autori.filter(a => ['principale', 'co-autore'].includes(a.ruolo)), n = (l.length ? l : x.autori).map(a => a.pseudonimo || a.nome); return n.length > 4 ? n.slice(0, 3).join(', ') + ' ' + t('e altri {n}', { n: n.length - 3 }) : n.join(', '); };
const articleRow = (x, inIssue) => h`<li><div><a href="${at()}/articolo/${x.id}"><b>${x.titolo}</b></a>${x.ha_pdf ? h` <span class="chip">PDF</span>` : ''}<p>${[writers(x), x.tipo === 'articolo' ? '' : t(ENTITY[x.tipo]), whence(x, inIssue)].filter(Boolean).join(' · ')}</p></div></li>`;

const TABS = s => [['', t('Testate'), s.testate], ['/articoli', t('Articoli'), s.articoli], ...(front() ? [] : [['/mancano', t('Mancano'), s.mancano], ['/abbonamenti', t('Abbonamenti'), s.abbonamenti.tutti]])];
const tabs = (s, on) => front() && !s.articoli ? '' : h`<nav class="chips" aria-label="${t('Emeroteca')}">${TABS(s).map(([p, l, n]) => h`<a class="b ${p === on ? 'p' : ''}" href="${at()}${p}" ${p === on ? h`aria-current="true"` : ''}>${l}${n ? h` (${count(n)})` : ''}</a>`)}</nav>`;
const pick = (p, name, label, list) => h`<label><span class="sr">${label}</span><select name="${name}" class="${p[name] ? 'on' : ''}">${[['', label], ...list].map(([v, l]) => h`<option value="${v}" ${String(v) === (p[name] || '') ? h`selected` : ''}>${l}</option>`)}</select></label>`;
const vuoto = (title, text, more) => h`<div class="vuoto"><h2>${title}</h2><p>${text}</p>${more ? h`<div class="azioni">${more}</div>` : ''}</div>`;
/** The search line of a list: every choice is a new address, so that going back undoes it. */
function wireSearch(el, path, p, keep = []) {
  const f = $('form.barra', el), kept = Object.fromEntries(keep.map(k => [k, p[k]])), look = () => go(at().slice(1) + path + query({ ...kept, ...Object.fromEntries(Object.entries(values(f)).filter(([, v]) => v)) }));
  if (f) { f.onsubmit = e => { e.preventDefault(); look(); }; $$('select,input[type=checkbox]', f).forEach(s => { s.onchange = () => { look(); waitFocus(`form.barra [name=${s.name}]`); }; }); }
  $$('.pagine [data-p]', el).forEach(b => { b.onclick = () => go(at().slice(1) + path + query({ ...p, page: b.dataset.p })); });
}
const params = q => Object.fromEntries([...q].filter(([, v]) => v));
const back = (l, href) => h`<nav class="dove" aria-label="${t('Dove sta')}"><a href="${at()}">${icon('su')}${t('Emeroteca')}</a>${href ? h`<a href="${href}">${l}</a>` : ''}</nav>`;
const dl = l => { const on = l.filter(x => x[1]); return on.length ? h`<dl>${on.map(([a, b]) => h`<dt>${a}</dt><dd>${b}</dd>`)}</dl>` : ''; };
const link = (path, x) => h`<a href="${at()}${path}/${x.id}">${x.titolo ?? x.nome}</a>`;
const joined = l => l.map((x, i) => h`${i ? ', ' : ''}${x}`);

// ---- mastheads -------------------------------------------------------------
const card = x => h`<li class="volume"><a href="${at()}/${x.id}">${face(x.id, x.titolo, [t(SERIES[x.periodicita] ?? KIND[x.tipo]), years(x)].filter(Boolean).join(' · '), x.immagine)}<b>${x.titolo}</b><span class="a">${[x.periodicita ? t(SERIES[x.periodicita]) : t(KIND[x.tipo]), years(x)].filter(Boolean).join(', ')}</span><span class="a">${x.fascicoli === 1 ? t('1 fascicolo') : t('{n} fascicoli', { n: count(x.fascicoli) })}</span>${!front() && x.mancano ? h`<span class="stato scaduto">${x.mancano === 1 ? t('Ne manca 1') : t('Ne mancano {n}', { n: count(x.mancano) })}</span>` : ''}</a></li>`;

/** Subscriptions about to end, or already over and not renewed. */
const ending = l => { const e = l.filter(s => s.in_scadenza); return e.length ? h`<div class="avviso" id="scadono">${e.map(s => h`<p>${left(s)} <a href="#/emeroteca/abbonamenti">${s.testata}</a></p>`)}</div>` : ''; };
const left = s => s.giorni < 0 ? t('Abbonamento scaduto il {d}:', { d: day(s.scadenza) }) : s.giorni === 0 ? t('Abbonamento che finisce oggi:') : s.giorni === 1 ? t('Abbonamento che finisce domani:') : plural(s.giorni, 'Abbonamento che finisce tra {n} giorno:', 'Abbonamento che finisce tra {n} giorni:');
/** The same warning for the first page of the program: empty when there is nothing to say. */
export const warning = async () => ending((await get('/periodicals/subscriptions')).items);

export async function mastheads(el, _m, q) {
  const look = front(), p = params(q), chosen = Object.keys(p).some(k => !['sort', 'dir', 'page'].includes(k));
  const [r, s, subs, last] = await Promise.all([get('/periodicals', { ...p, per: 48 }), get('/periodicals/summary'), look ? { items: [] } : get('/periodicals/subscriptions'), look && !chosen && !p.page ? get('/periodicals/issues', { stato: 'qui', sort: 'recenti', per: 12 }) : { items: [] }]);
  const some = s.testate > 0;
  put(el, h`<div class="${look ? 'corpo' : ''}"><div class="testa"><div><h1>${t('Emeroteca')}</h1><p>${t('Riviste, giornali e bollettini, con fascicoli e articoli.')}</p></div>
    ${look ? '' : h`<div class="azioni">${some ? h`<button type="button" class="b" id="codice">${icon('camera')}${t('Leggi un codice')}</button>` : ''}<button type="button" class="b" id="imp">${t('Importa')}</button>${some || s.articoli ? h`<button type="button" class="b" id="esp">${t('Esporta')}</button>` : ''}<a class="b p" href="#/emeroteca/nuova">${icon('piu')}${t('Nuova testata')}</a></div>`}</div>
    ${some || s.articoli ? tabs(s, '') : ''}${ending(subs.items)}
    ${last.items.length > 1 ? h`<section id="ultimi"><h2>${t('Ultimi fascicoli')}</h2><ul class="scaffale fila_">${last.items.map(f => h`<li class="volume"><a href="${at()}/fascicolo/${f.id}">${issueFace(f, true)}<b>${f.testata}</b><span class="a">${[title_(f), when(f)].filter(Boolean).join(', ')}</span></a></li>`)}</ul></section>` : ''}
    ${some ? h`<form class="barra" role="search" aria-label="${t('Emeroteca')}"><label class="cerca">${icon('cerca')}<span class="sr">${t('Cerca')}</span><input type="search" name="q" value="${p.q}" placeholder="${t('Titolo, editore, ISSN o argomento')}"></label>${look ? '' : scanButton('cerca')}
      ${pick(p, 'tipo', t('Tipo'), s.tipi.map(x => [x.id, t(KIND[x.id])]))}${pick(p, 'periodicita', t('Periodicità'), options(SERIES))}${pick(p, 'stato', t('Stato'), options(LEVELS))}${s.editori.length ? pick(p, 'editore', t('Editore'), s.editori.map(x => [x.id, x.nome])) : ''}${s.lingue.length > 1 || p.lingua ? pick(p, 'lingua', t('Lingua'), s.lingue.map(x => [x, x])) : ''}${s.generi.length ? pick(p, 'genere', t('Genere'), s.generi.map(x => [x.id, x.nome])) : ''}
      ${pick(p, 'sort', t('Ordina per titolo'), [['recenti', t('Ultimi aggiunti')], ['anno', t('Anno')], ['fascicoli', t('Quanti fascicoli')]])}
      ${!look && (s.mancano || p.mancano) ? h`<label class="check"><input type="checkbox" name="mancano" value="1" ${p.mancano ? h`checked` : ''}> ${t('Con numeri mancanti')}</label>` : ''}${chosen ? h`<a class="link" href="${at()}">${t('Rimuovi tutti i filtri')}</a>` : ''}</form>${chosen ? h`<p role="status">${t('Risultati: {n}', { n: count(r.total) })}</p>` : ''}` : ''}
    ${r.items.length ? h`<ul class="scaffale">${r.items.map(card)}</ul>${pager(r)}` : chosen ? vuoto(t('Niente corrisponde'), t('Prova con meno parole o togli qualche filtro.')) : vuoto(t('Nessuna testata'), look ? '' : t('Aggiungi una testata, poi i fascicoli posseduti, attesi e mancanti.'), look ? '' : h`<a class="b p" href="#/emeroteca/nuova">${icon('piu')}${t('Nuova testata')}</a>`)}</div>`);
  wireSearch(el, '', p);
  $('#esp', el)?.addEventListener('click', exportDialog);
  $('#imp', el)?.addEventListener('click', importDialog);
  $('#codice', el)?.addEventListener('click', codeDialog);
}

// ---- in and out ------------------------------------------------------------
const exportDialog = () => ask({ title: t('Esporta'), ok: t('Esporta'), body: field('cosa', t('Che cosa'), 'testate', { options: [['testate', t('Testate (CSV)')], ['fascicoli', t('Fascicoli (CSV)')], ['articoli', t('Articoli (CSV)')], ['ris', t('Articoli (RIS, per Zotero e simili)')], ['kbart', t('Elenco KBART, per le biblioteche')]], help: t('I file CSV si aprono con un foglio di calcolo e si possono importare di nuovo qui.') }),
  submit: async v => { if (await save(v.cosa === 'ris' ? '/periodicals/articles/ris' : `/periodicals/export?cosa=${v.cosa}`)) toast(t('Esportato.')); } });
async function importDialog() {
  let file, ready;
  const r = await ask({
    title: t('Importa'), ok: t('Importa'), body: h`${field('cosa', t('Che cosa'), 'testate', { options: [['testate', t('Testate (CSV)')], ['fascicoli', t('Fascicoli (CSV)')], ['articoli', t('Articoli (CSV)')]] })}${field('file', t('File CSV'), '', { type: 'file', attrs: 'accept=".csv,.tsv,.txt,text/csv" required', help: t('Per vedere quali colonne servono, esporta prima lo stesso elenco.') })}<div id="prova" aria-live="polite"></div>`,
    ready: d => {
      const f = $('form', d), box = $('#prova', d);
      const trial = async () => {
        ready = null; if (!file) return put(box, '');
        try {
          const x = ready = await upload(`/periodicals/import?cosa=${f.elements.cosa.value}`, file);
          put(box, h`<p>${t('Nuovi: {n}. Già presenti, da aggiornare: {m}.', { n: count(x.nuovi), m: count(x.aggiornati) })}</p><ul class="righe">${x.anteprima.slice(0, 6).map(u => h`<li>${u.titolo}</li>`)}</ul>${x.sbagliate ? h`<p class="avviso">${t('Non leggibili: {n}.', { n: count(x.sbagliate) })} ${x.errori.slice(0, 3).map(w => `${t('Riga {n}', { n: w.riga })}: ${t(w.errore)}`).join(' ')}</p>` : ''}${x.colonne_ignote.length ? h`<p class="nota">${t('Colonne non riconosciute, escluse dall’importazione: {l}.', { l: x.colonne_ignote.join(', ') })}</p>` : ''}`);
        } catch (x) { put(box, h`<p class="avviso male">${x.message}</p>`); }
      };
      $('[type=file]', d).onchange = e => { [file] = e.target.files; trial(); };
      f.elements.cosa.onchange = trial;
    },
    submit: async v => { if (!file || !ready) throw new Error(t('Scegli un file.')); return upload(`/periodicals/import?cosa=${v.cosa}&esegui=1`, file); },
  });
  if (r) { toast(t('Importati: {n}. Aggiornati: {m}.', { n: count(r.nuovi), m: count(r.aggiornati) })); render(); }
}
/** A magazine in the hand: the one awaited is marked arrived, a new one opens its form already begun. */
async function codeDialog() {
  const r = await ask({ title: t('Leggi un codice'), ok: t('Cerca'), body: field('codice', t('Codice a barre della rivista'), '', { scan: 1, attrs: 'inputmode="numeric" required', help: t('Comprese le 2 o 5 cifre accanto, se presenti: indicano il numero.') }), submit: v => get('/periodicals/code', { v: v.codice }) });
  if (!r) return;
  if (r.fascicolo && here(r.fascicolo)) { toast(t('Fascicolo già presente.')); return go(`/emeroteca/fascicolo/${r.fascicolo.id}`); }
  const f = r.fascicolo ?? r.atteso;
  if (f) {
    try { await api('PUT', `/periodicals/issues/${f.id}`, { stato: 'posseduto', codice: r.codice }); toast(t('Segnato arrivato.')); go(`/emeroteca/fascicolo/${f.id}`); } catch (e) { fail(e); }
  } else if (r.testata) go('/emeroteca/fascicolo/nuovo' + query({ testata: r.testata.id, numero: r.numero, codice: r.codice.length > 13 ? r.codice : '' }));
  else { toast(t('Testata non presente: scrivi il titolo.')); go('/emeroteca/nuova' + query({ issn: r.issn, codice: r.codice.slice(0, 13) })); }
}

// ---- one masthead ----------------------------------------------------------
/** One square of the grid. What is not here yet is a button: a click, and it has arrived. */
const cell = f => {
  const words = [title_(f), when(f), f.in_ritardo ? t('In ritardo') : t(STATES[f.stato])].filter(Boolean).join(', '), sign = f.numero || '•', cls = `${f.stato} ${f.in_ritardo ? 'tardi' : ''}`;
  return here(f) || f.stato === 'scartato' ? h`<li><a class="${cls}" href="${at()}/fascicolo/${f.id}" title="${words}" aria-label="${words}">${sign}</a></li>` : h`<li><button type="button" class="${cls}" data-arrivato="${f.id}" title="${words}. ${t('Premi quando arriva')}" aria-label="${words}. ${t('Segna arrivato')}">${sign}</button></li>`;
};
const yearName = y => [y.anno, y.volume && t('vol. {n}', { n: y.volume })].filter(Boolean).join(', ');
const yearNote = y => [y.serie, y.rilegata ? t('Rilegata') : '', y.posizione, y.consistenza].filter(Boolean).join(' · ');

async function setState(l, to, focus) {
  try {
    await api('PUT', '/periodicals/issues/state', { ids: l.map(f => f.id), stato: to });
    // each goes back to what it was
    undoable(to === 'posseduto' ? l.length === 1 ? t('{t}: segnato arrivato.', { t: title_(l[0]) }) : t('Segnati arrivati: {n}', { n: count(l.length) }) : t('Salvato.'), l.map(f => ['PUT', '/periodicals/issues/state', { ids: [f.id], stato: f.stato, annulla: 1 }]));
    if (focus) waitFocus(focus);
    render();
  } catch (e) { fail(e); }
}

export async function masthead(el, m, q) {
  const id = +m[1], look = front(), own = `${at()}/${id}`;
  const [x, all, art] = await Promise.all([get(`/periodicals/${id}`), get('/periodicals/issues', { testata: id, per: 2000 }), get('/periodicals/articles', { testata: id, per: 8 })]);
  // a bound year is here also when its numbers were never written one by one
  const list = look ? x.annate.filter(y => y.fascicoli || y.rilegata || y.consistenza) : x.annate, y = list.find(a => a.id === +q.get('annata')) ?? list.find(a => a.fascicoli) ?? list[0];
  // of a daily kept for years only the last ones come whole: the others say what they hold in words
  const of = {}; all.items.forEach(f => { (of[f.annata_id] ??= []).push(f); });
  const whole = a => (of[a.id]?.length ?? 0) === a.tutti;
  if (y && !whole(y)) of[y.id] = (await get('/periodicals/issues', { annata: y.id, per: 2000 })).items;
  const now = y ? (of[y.id] ?? []) : [], shown_ = look ? now.filter(here) : now;
  const pic = x.logo ?? all.items.filter(f => f.copertina).sort((a, b) => (b.data_pubblicazione ?? String(b.anno)).localeCompare(a.data_pubblicazione ?? String(a.anno)))[0]?.copertina;
  const facts = [t(KIND[x.tipo]), t(SERIES[x.periodicita] ?? ''), years(x), x.stato === 'attiva' || look && x.stato === 'dismessa' ? '' : t(LEVELS[x.stato])].filter(Boolean).join(' · ');
  const house = e => h`<a href="${look ? '#/catalogo/emeroteca' : '#/emeroteca'}?editore=${e.id}">${e.nome}</a>`, near = l => joined(l.map(o => h`${link('', o)}${years(o) ? ` (${years(o)})` : ''}`));
  const rows = dl([[t('Editore'), x.editori.length ? joined(x.editori.map(house)) : ''], [t('Direttore'), x.direttore], [t('Luogo'), x.luogo], [t('Lingua'), x.lingua], ['ISSN', x.issn], ['ISSN-L', x.issn_l !== x.issn && x.issn_l], [t('ISSN dell’edizione digitale'), x.e_issn], [t('Genere'), x.genere && h`<a href="${at()}?genere=${x.genere_id}">${x.genere}</a>`], [t('Dewey'), [x.classificazione_dewey, x.dewey_nome].filter(Boolean).join(' · ')], [t('Registrazione'), x.registrazione], [t('Posizione'), x.posizione], [t('Prezzo di copertina'), money(x.prezzo_copertina)],
    [t('Continua'), x.precedente && near([x.precedente])], [t('Poi diventa'), x.seguenti.length ? near(x.seguenti) : ''], [t('Supplemento di'), x.madre && near([x.madre])], [t('Supplementi'), x.figlie.length ? near(x.figlie) : '']]);
  const words = (x.parole_chiave || '').split(/[,;]/).map(w => w.trim()).filter(Boolean);
  put(el, h`<div class="${look ? 'corpo' : ''}">${back()}
    <header class="testata"><div class="figura">${face(id, x.titolo, facts, pic, true)}${look ? '' : h`<label class="b q">${icon('foto')}${x.logo ? t('Cambia immagine') : t('Aggiungi il logo')}<input class="sr" type="file" id="logo" accept="image/*"></label>${x.logo ? h`<button type="button" class="b q" id="senzalogo">${t('Togli l’immagine')}</button>` : ''}`}</div>
      <div class="dire"><h1>${x.titolo}</h1>${x.sottotitolo ? h`<p class="sotto">${x.sottotitolo}</p>` : ''}<p class="fatti">${facts}</p>${x.descrizione ? h`<p class="testo">${x.descrizione}</p>` : ''}
        ${words.length || x.sito_web ? h`<div class="chips">${words.map(w => h`<a class="chip" href="${at()}${query({ q: w })}">${w}</a>`)}${x.sito_web ? outside(x.sito_web, t('Sito web')) : ''}</div>` : ''}
        ${look ? '' : h`<div class="azioni"><a class="b p" href="#/emeroteca/fascicolo/nuovo?testata=${id}">${icon('piu')}${t('Aggiungi un fascicolo')}</a><button type="button" class="b" id="genera">${t('Prepara i numeri attesi')}</button><a class="b" href="#/emeroteca/${id}/modifica">${icon('matita')}${t('Modifica')}</a><button type="button" class="b" id="unisci">${icon('unisci')}${t('Unisci')}</button><button type="button" class="b d" id="via">${icon('cestino')}${t('Elimina')}</button></div>`}</div></header>
    <article class="dire interno archivio"><div>
      ${look ? list.length ? h`<section id="annate"><h2>${t('I numeri')}</h2>${list.length > 1 ? h`<nav class="chips" aria-label="${t('Annate')}">${list.map(a => h`<a class="chip" href="${own}?annata=${a.id}" ${a === y ? h`aria-current="true"` : ''}>${yearName(a)}${a.fascicoli ? h` <small>${count(a.fascicoli)}</small>` : ''}</a>`)}</nav>` : h`<p class="nota">${yearName(y)}</p>`}
          ${yearNote(y) ? h`<p class="nota">${yearNote(y)}</p>` : ''}<ul class="scaffale">${shown_.map(issueCard)}</ul></section>` : h`<p>${t('Nessun fascicolo per questa testata.')}</p>`
        : h`<section id="cardex"><div class="testa"><h2>${t('Numeri')}</h2><button type="button" class="b" id="nannata">${icon('piu')}${t('Aggiungi un’annata')}</button></div>
          ${list.length ? h`<p>${x.fascicoli === 1 ? t('1 fascicolo') : t('{n} fascicoli', { n: count(x.fascicoli) })}${x.mancano ? h` · <a href="#/emeroteca/mancano?testata=${id}">${x.mancano === 1 ? t('Ne manca 1') : t('Ne mancano {n}', { n: count(x.mancano) })}</a>` : ''}. ${t('Un clic su un numero atteso o mancante lo segna arrivato.')}</p>
          <ul class="legenda" aria-hidden="true">${[['posseduto', STATES.posseduto], ['atteso', STATES.atteso], ['atteso tardi', 'In ritardo'], ['mancante', STATES.mancante], ['reclamato', STATES.reclamato], ['prestato', STATES.prestato]].map(([c, l]) => h`<li><i class="${c}"></i>${t(l)}</li>`)}</ul>
          <ul class="cardex">${list.map(a => h`<li><div><a href="${own}?annata=${a.id}" ${a === y ? h`aria-current="true"` : ''}>${yearName(a)}</a><small>${yearNote(a)}</small></div>${whole(a) || a === y ? h`<ul class="numeri">${(of[a.id] ?? []).map(cell)}</ul>` : h`<p>${a.possiede}</p>`}</li>`)}</ul>` : h`<p>${t('Aggiungi i fascicoli uno alla volta, oppure prepara tutti i numeri di un anno in base alla periodicità e segnali con un clic all’arrivo.')}</p>`}</section>
        ${y ? h`<section id="annata"><div class="testa"><h2>${yearName(y)}</h2><div class="azioni"><a class="b" href="#/emeroteca/fascicolo/nuovo?testata=${id}&anno=${y.anno}&volume=${encodeURIComponent(y.volume)}">${icon('piu')}${t('Fascicolo')}</a><button type="button" class="b ico" id="mannata" aria-label="${t('Modifica annata')} ${yearName(y)}">${icon('matita')}</button><button type="button" class="b ico" id="vannata" aria-label="${t('Elimina annata')} ${yearName(y)}">${icon('cestino')}</button></div></div>
          ${y.possiede ? h`<p>${t('Consistenza')}: ${y.possiede}</p>` : ''}${y.note_private ? h`<p class="testo">${y.note_private}</p>` : ''}
          ${now.length ? h`<div class="barra" id="scelti"><label class="check"><input type="checkbox" id="tutti"> ${t('Scegli tutti')}</label><label><span class="sr">${t('Segna i scelti come')}</span><select id="segna" disabled>${options(STATES, t('Segna i scelti come…')).map(([v, l]) => h`<option value="${v}">${l}</option>`)}</select></label></div>
          <div class="tabw"><table class="tab"><thead><tr><th><span class="sr">${t('Seleziona')}</span></th><th>${t('Fascicolo')}</th><th>${t('Data')}</th><th>${t('Stato')}</th><th class="num">${t('Articoli')}</th></tr></thead><tbody>${now.map(f => h`<tr><td><input type="checkbox" value="${f.id}" aria-label="${t('Seleziona')} ${title_(f)}"></td><td><a href="#/emeroteca/fascicolo/${f.id}">${title_(f)}</a>${f.numero && f.titolo ? h`<br>${f.titolo}` : ''}${f.tipo === 'normale' ? '' : h` <span class="chip">${t(FORMATS[f.tipo])}</span>`}</td><td>${when(f)}</td><td>${stateOf(f)}</td><td class="num">${f.articoli ? count(f.articoli) : ''}</td></tr>`)}</tbody></table></div>` : h`<p>${t('Nessun fascicolo in questa annata.')}</p>`}</section>` : ''}
        <section id="abbonamenti"><div class="testa"><h2>${t('Abbonamenti')}</h2><button type="button" class="b" id="nabb">${icon('piu')}${t('Aggiungi')}</button></div>${x.abbonamenti.length ? h`<ul class="righe larghe">${x.abbonamenti.map(s => subRow(s))}</ul>` : h`<p>${t('Indica la scadenza dell’abbonamento: l’avviso compare un mese prima.')}</p>`}</section>`}
      ${art.total || !look ? h`<section id="articoli"><div class="testa"><h2>${t('Articoli')}</h2>${look ? '' : h`<a class="b" href="#/emeroteca/articolo/nuovo?testata=${id}">${icon('piu')}${t('Aggiungi un articolo')}</a>`}</div>${art.total ? h`<ul class="righe">${art.items.map(a => articleRow(a))}</ul>${art.total > art.items.length ? h`<p><a class="link" href="${at()}/articoli?testata=${id}">${t('Tutti gli articoli: {n}', { n: count(art.total) })}</a></p>` : ''}` : h`<p>${t('Ogni articolo può avere titolo, autori, pagine e PDF.')}</p>`}</section>` : ''}</div>
      <aside>${rows ? h`<section><h2>${t('Scheda')}</h2>${rows}</section>` : ''}${x.crediti ? h`<section><h2>${t('Redazione')}</h2><p class="testo">${x.crediti}</p></section>` : ''}${!look && x.note_private ? h`<section><h2>${t('Note')}</h2><p class="testo">${x.note_private}</p></section>` : ''}</aside></article></div>`);
  if (look) return;
  $$('[data-arrivato]', el).forEach(b => { const f = Object.values(of).flat().find(i => i.id === +b.dataset.arrivato); b.onclick = () => setState([f], 'posseduto', `.cardex a[href$="/fascicolo/${f.id}"]`); });
  const boxes = $$('#annata tbody input', el), chosen_ = () => now.filter(f => boxes.some(b => b.checked && +b.value === f.id)), seg = $('#segna', el);
  boxes.forEach(b => { b.onchange = () => { seg.disabled = !chosen_().length; }; });
  if (seg) { $('#tutti', el).onchange = e => { boxes.forEach(b => { b.checked = e.target.checked; }); seg.disabled = !e.target.checked; }; seg.onchange = () => { if (seg.value) setState(chosen_(), seg.value, '#tutti'); }; }
  $('#genera', el).onclick = () => generateDialog(x);
  $('#nannata', el).onclick = () => yearDialog(id);
  $('#mannata', el)?.addEventListener('click', () => yearDialog(id, y));
  $('#vannata', el)?.addEventListener('click', async () => { if (await sure(t('Eliminare «{t}»?', { t: yearName(y) }), plural(y.tutti, 'Viene eliminato anche {n} fascicolo, con copertina e PDF. Gli articoli restano, con l’indicazione della pubblicazione.', 'Vengono eliminati anche {n} fascicoli, con copertine e PDF. Gli articoli restano, con l’indicazione della pubblicazione.'), t('Elimina'))) api('DELETE', `/periodicals/years/${y.id}`).then(() => { toast(t('Eliminato.')); go(`/emeroteca/${id}`); }, fail); });
  $('#logo', el).onchange = async e => { try { await upload(`/periodicals/${id}/logo`, e.target.files[0]); render(); } catch (z) { fail(z); } };
  $('#senzalogo', el)?.addEventListener('click', () => api('DELETE', `/periodicals/${id}/logo`).then(render, fail));
  $('#nabb', el).onclick = () => subDialog({ testata_id: id });
  wireSubs(el, x.abbonamenti);
  $('#unisci', el).onclick = async () => {
    const r = await ask({ title: t('Unisci'), ok: t('Unisci'), body: h`<p>${t('Annate, fascicoli, articoli e abbonamenti dell’altra testata passano a «{t}»; l’altra testata viene eliminata.', { t: x.titolo })}</p>${pickField('altra', t('L’altra testata'))}`, ready: d => pickWire($('form', d), 'altra', id), submit: async (_v, f) => { const v = chosen(f); if (!v.altra) throw new Error(t('Scegli dall’elenco che si apre mentre scrivi.')); return api('POST', `/periodicals/${id}/merge`, { ids: [v.altra] }); } });
    if (r) { toast(t('Voci unite.')); render(); }
  };
  // the library makes its copy first: meanwhile the button does not start a second deletion
  $('#via', el).onclick = async () => { const b = $('#via', el); if (await sure(t('Eliminare «{t}»?', { t: x.titolo }), plural(x.tutti, 'Viene eliminato anche {n} fascicolo, con copertina e PDF. Gli articoli restano, con l’indicazione della pubblicazione.', 'Vengono eliminati anche {n} fascicoli, con copertine e PDF. Gli articoli restano, con l’indicazione della pubblicazione.'), t('Elimina'))) { b.disabled = true; api('DELETE', `/periodicals/${id}`).then(() => { toast(t('Eliminato.')); go('/emeroteca'); }, e => { b.disabled = false; fail(e); }); } };
}

/** The issues of a year, made from how often it comes out: the numbers are said before anything is written. */
async function generateDialog(x) {
  const y = new Date().getFullYear(), last = x.annate[0];
  const r = await ask({
    title: t('Prepara i numeri attesi'), ok: t('Prepara'), body: h`<p>${x.periodicita ? t('Vengono creati i numeri di un anno, con le date. Periodicità: {p}.', { p: t(SERIES[x.periodicita]) }) : t('Indica quanti numeri creare: la periodicità della testata non è definita.')}</p><div class="griglia">${field('anno', t('Anno'), y, { attrs: 'inputmode="numeric" required' })}${field('volume', t('Volume'), last?.anno === y ? last.volume : '')}${field('da', t('Dal numero'), 1, { attrs: 'inputmode="numeric"' })}${field('quanti', t('Quanti'), '', { attrs: 'inputmode="numeric"', help: x.periodicita ? t('Vuoto: tutti quelli dell’anno.') : '' })}${field('primo', t('Il primo esce il'), '', { type: 'date' })}${field('stato', t('Segnali come'), 'atteso', { options: ['atteso', 'posseduto', 'mancante'].map(k => [k, t(STATES[k])]) })}</div><div id="prova" aria-live="polite"></div>`,
    ready: d => {
      const f = $('form', d), box = $('#prova', d); let n = 0;
      const trial = async () => {
        const me = ++n; let out;
        try { const r_ = await api('POST', `/periodicals/${x.id}/generate`, { ...values(f), prova: 1 }); out = h`<p class="avviso">${r_.nuovi ? t('Numeri da creare: {n}, dal {a} al {z}.', { n: count(r_.nuovi), a: r_.da, z: r_.a }) : t('Tutti i numeri sono già presenti.')} ${r_.nuovi && r_.gia ? t('Già presenti: {n}.', { n: count(r_.gia) }) : ''} ${r_.primo ? t('Dal {d} al {e}.', { d: day(r_.primo), e: day(r_.ultimo) }) : ''}</p>`; }
        catch (e) { out = h`<p class="nota">${e.message}</p>`; }
        if (me === n) put(box, out);
      };
      f.addEventListener('input', trial); trial();
    },
    submit: v => api('POST', `/periodicals/${x.id}/generate`, v),
  });
  if (r) { toast(t('Numeri creati: {n}', { n: count(r.nuovi) })); go(`/emeroteca/${x.id}?annata=${r.annata_id}`); }
}
async function yearDialog(id, y = {}) {
  const { items } = await get('/shelves');
  const r = await ask({
    title: y.id ? t('Modifica annata') : t('Aggiungi un’annata'), body: h`<div class="griglia">${field('anno', t('Anno'), y.anno, { attrs: 'inputmode="numeric" required' })}${field('volume', t('Volume'), y.volume)}${field('serie', t('Serie'), y.serie, { ph: t('Nuova serie') })}${field('posizione_id', t('Posizione'), y.posizione_id, { options: [['', t('Quella della testata')], ...items.map(s => [s.id, shelf(s)])] })}</div>${checkbox('rilegata', t('Rilegata in volume'), y.rilegata)}${field('consistenza', t('Descrizione'), y.consistenza, { ph: t('2 volumi, manca la copertina') })}${field('note_private', t('Note'), y.note_private, { area: 1 })}`,
    submit: v => api(y.id ? 'PUT' : 'POST', y.id ? `/periodicals/years/${y.id}` : `/periodicals/${id}/years`, v),
  });
  if (r) { toast(t('Salvato.')); go(`/emeroteca/${id}?annata=${r.id}`); }
}

// ---- one issue -------------------------------------------------------------
export async function issue(el, m) {
  const id = +m[1], look = front(), f = await get(`/periodicals/issues/${id}`), own = `/periodicals/issues/${id}`;
  const step = (to, w, i) => to ? h`<a class="b ico" href="${at()}/fascicolo/${to}" aria-label="${w}">${icon(i)}</a>` : '';
  const name = f.numero || f.titolo ? [f.numero && t('n. {n}', { n: f.numero }), f.titolo].filter(Boolean).join(' · ') : title_(f);
  const rows = dl([[t('Annata'), h`<a href="${at()}/${f.testata_id}?annata=${f.annata_id}">${yearName(f)}</a>`], [t('Numero progressivo'), f.progressivo], [t('Uscito il'), day(f.data_pubblicazione)], [t('Tipo'), f.tipo === 'normale' ? '' : t(FORMATS[f.tipo])], [t('Supplementi'), f.supplementi], [t('Pagine'), f.pagine], [t('Codice a barre'), f.codice], [t('Condizione'), f.condizione && t(WEAR[f.condizione])], [t('Posizione'), f.posizione],
    ...(look ? [] : [[t('Come è arrivato'), f.acquisizione && t(SAID[f.acquisizione])], [t('Prezzo'), money(f.prezzo)], [t('Inventario'), f.inventario], [t('Prestato a'), f.prestato_a], [t('Reclamato il'), f.reclamato_il && `${day(f.reclamato_il)}${f.reclami > 1 ? ` (${f.reclami}×)` : ''}`]])]);
  put(el, h`<div class="${look ? 'corpo' : ''}">${back(f.testata, `${at()}/${f.testata_id}`)}
    <header class="testata grande"><div class="figura">${issueFace(f, true)}${look ? '' : h`<label class="b q">${icon('foto')}${f.copertina ? t('Cambia copertina') : t('Aggiungi la copertina')}<input class="sr" type="file" id="copertina" accept="image/*"></label>${f.copertina ? h`<button type="button" class="b q" id="senzacop">${t('Togli la copertina')}</button>` : ''}`}</div>
      <div class="dire"><p class="fatti"><a class="link" href="${at()}/${f.testata_id}">${f.testata}</a></p><h1>${name}</h1><p class="sotto">${when(f) || f.anno}</p><p>${stateOf(f)}</p>
        <div class="azioni">${f.pdf ? h`${native ? h`<button type="button" class="b p" id="apri">${icon('foglio')}${t('Apri il PDF')}</button>` : ''}<button type="button" class="b" id="pdf">${t('Salva il PDF')}</button>` : ''}${step(f.prima, t('Fascicolo precedente'), 'su')}${step(f.dopo, t('Fascicolo successivo'), 'giu')}</div>
        ${look ? '' : h`<div class="azioni">${here(f) ? '' : h`<button type="button" class="b p" id="arrivato">${icon('spunta')}${t('È arrivato')}</button>`}${['atteso', 'mancante', 'reclamato'].includes(f.stato) ? h`<button type="button" class="b" id="reclama">${f.stato === 'reclamato' ? t('Reclama di nuovo') : t('Segna reclamato')}</button>` : ''}<a class="b" href="#/emeroteca/fascicolo/${id}/modifica">${icon('matita')}${t('Modifica')}</a><label class="b">${icon('foglio')}${f.pdf ? t('Cambia il PDF') : t('Aggiungi il PDF')}<input class="sr" type="file" id="carica" accept="application/pdf"></label>${f.pdf ? h`<button type="button" class="b" id="senzapdf">${t('Togli il PDF')}</button>` : ''}<button type="button" class="b d" id="via">${icon('cestino')}${t('Elimina')}</button></div>`}</div></header>
    <article class="dire interno archivio"><div>${f.articoli.length || !look ? h`<section id="articoli"><div class="testa"><h2>${t('In questo numero')}</h2>${look ? '' : h`<a class="b" href="#/emeroteca/articolo/nuovo?fascicolo=${id}">${icon('piu')}${t('Aggiungi un articolo')}</a>`}</div>${f.articoli.length ? h`<ul class="righe">${f.articoli.map(a => articleRow(a, true))}</ul>` : h`<p>${t('Ogni articolo può avere titolo, autori, pagine e PDF.')}</p>`}</section>` : ''}
      ${!look && f.note_private ? h`<section><h2>${t('Note')}</h2><p class="testo">${f.note_private}</p></section>` : ''}</div><aside><section><h2>${t('Scheda')}</h2>${rows}</section></aside></article></div>`);
  wirePdf(el, 'p', id, own);
  if (look) return;
  const pic = $('#copertina', el);
  pic.onchange = async () => { try { await upload(`${own}/cover`, pic.files[0]); render(); } catch (e) { fail(e); } };
  $('#senzacop', el)?.addEventListener('click', () => api('DELETE', `${own}/cover`).then(render, fail));
  $('#arrivato', el)?.addEventListener('click', () => setState([f], 'posseduto'));
  $('#reclama', el)?.addEventListener('click', () => setState([f], 'reclamato'));
  $('#via', el).onclick = async () => { if (await sure(t('Eliminare «{t}»?', { t: `${f.testata}, ${name}` }), t('Gli articoli restano, con l’indicazione della pubblicazione.'), t('Elimina'))) api('DELETE', own).then(() => { toast(t('Eliminato.')); go(`/emeroteca/${f.testata_id}`); }, fail); };
}
function wirePdf(el, what, id, own) {
  $('#apri', el)?.addEventListener('click', () => openPdf(what, id).catch(fail));
  $('#pdf', el)?.addEventListener('click', () => save(`${own}/pdf`).catch(fail));
  const up = $('#carica', el);
  if (up) up.onchange = async () => { try { await upload(`${own}/pdf`, up.files[0]); toast(t('File aggiunto.')); render(); } catch (e) { fail(e); } };
  $('#senzapdf', el)?.addEventListener('click', async () => { if (await sure(t('Togliere il PDF?'), t('Il file sparisce da questa scheda.'), t('Togli'))) api('DELETE', `${own}/pdf`).then(render, fail); });
}

/** What is missing, of every masthead: the list to take to the flea market, or to write to the publisher. */
export async function gaps(el, _m, q) {
  const p = params(q), [r, s] = await Promise.all([get('/periodicals/issues', { stato: 'mancano', per: 300, ...p }), get('/periodicals/summary')]);
  const by = [...Map.groupBy ? Map.groupBy(r.items, f => f.testata_id) : r.items.reduce((g, f) => g.set(f.testata_id, [...(g.get(f.testata_id) ?? []), f]), new Map())];
  put(el, h`<div class="testa"><div><h1>${t('Mancano')}</h1><p>${t('Fascicoli in ritardo, mancanti, reclamati e smarriti.')}</p></div></div>${tabs(s, '/mancano')}${p.testata ? h`<p><a class="link" href="#/emeroteca/mancano">${t('Di tutte le testate: {n}', { n: count(s.mancano) })}</a></p>` : ''}
    ${by.length ? by.map(([id, l]) => h`<section class="blocco"><div class="testa"><h2><a href="#/emeroteca/${id}">${l[0].testata}</a></h2></div><ul class="righe larghe">${l.map(f => h`<li><div><a href="#/emeroteca/fascicolo/${f.id}">${[f.anno, title_(f)].join(', ')}</a> ${stateOf(f)}<p>${[when(f), f.reclamato_il && t('reclamato il {d}', { d: day(f.reclamato_il) })].filter(Boolean).join(' · ')}</p></div><div class="azioni"><button type="button" class="b" data-ok="${f.id}" aria-label="${t('È arrivato')}: ${title_(f)}">${icon('spunta')}${t('È arrivato')}</button><button type="button" class="b" data-re="${f.id}" aria-label="${f.stato === 'reclamato' ? t('Reclama di nuovo') : t('Segna reclamato')}: ${title_(f)}">${f.stato === 'reclamato' ? t('Reclama di nuovo') : t('Segna reclamato')}</button></div></li>`)}</ul></section>`) : vuoto(t('Nessun fascicolo mancante'), t('I numeri attesi compaiono qui quando la data di uscita è passata.'))}${pager(r)}`);
  const one = b => [r.items.find(f => f.id === +(b.dataset.ok ?? b.dataset.re))];
  $$('[data-ok]', el).forEach(b => { b.onclick = () => setState(one(b), 'posseduto'); });
  $$('[data-re]', el).forEach(b => { b.onclick = () => setState(one(b), 'reclamato'); });
  wireSearch(el, '/mancano', p);
}

// ---- subscriptions ---------------------------------------------------------
const subRow = (s, named) => h`<li><div>${named ? h`<a href="#/emeroteca/${s.testata_id}"><b>${s.testata}</b></a> ` : ''}${s.fornitore} ${s.attivo ? s.in_scadenza ? h`<span class="stato ${s.giorni < 0 ? 'scaduto' : 'fuori'}">${s.giorni < 0 ? t('Scaduto') : t('Sta per finire')}</span>` : h`<span class="stato letto">${t('Attivo')}</span>` : h`<span class="stato">${t('Concluso')}</span>`}
    <p>${[s.inizio && s.scadenza ? `${day(s.inizio)} – ${day(s.scadenza)}` : s.scadenza ? t('fino al {n}', { n: day(s.scadenza) }) : s.inizio ? t('Dal {n}', { n: day(s.inizio) }) : '', money(s.costo), s.automatico ? t('Si rinnova da solo') : ''].filter(Boolean).join(' · ')}</p>${s.note_private ? h`<p class="testo">${s.note_private}</p>` : ''}</div>
  <div class="azioni">${s.attivo && s.scadenza ? h`<button type="button" class="b" data-rinnova="${s.id}" aria-label="${t('Rinnova')}: ${s.testata}, ${s.fornitore}">${t('Rinnova')}</button>` : ''}<button type="button" class="b ico" data-abb="${s.id}" aria-label="${t('Modifica')}: ${s.testata}, ${s.fornitore}">${icon('matita')}</button><button type="button" class="b ico" data-viabb="${s.id}" aria-label="${t('Elimina')}: ${s.testata}, ${s.fornitore}">${icon('cestino')}</button></div></li>`;
function wireSubs(el, l) {
  const of = id => l.find(s => s.id === +id);
  // one renewal a click: the button waits for the answer, and comes back if it is a refusal
  $$('[data-rinnova]', el).forEach(b => { b.onclick = () => { b.disabled = true; api('POST', `/periodicals/subscriptions/${b.dataset.rinnova}/renew`).then(() => { toast(t('Rinnovato: controlla date e costo.')); render(); }, e => { b.disabled = false; fail(e); }); }; });
  $$('[data-abb]', el).forEach(b => { b.onclick = () => subDialog(of(b.dataset.abb)); });
  $$('[data-viabb]', el).forEach(b => { b.onclick = async () => { if (await sure(t('Eliminare «{t}»?', { t: of(b.dataset.viabb).fornitore }), t('I fascicoli arrivati restano.'), t('Elimina'))) api('DELETE', `/periodicals/subscriptions/${b.dataset.viabb}`).then(render, fail); }; });
}
async function subDialog(s = {}) {
  const r = await ask({
    title: s.id ? t('Modifica abbonamento') : t('Nuovo abbonamento'), body: h`${s.testata_id ? '' : pickField('testata_id', t('Testata'))}${field('fornitore', t('Fornitore'), s.fornitore, { attrs: 'required maxlength="255"', ph: t('L’editore, l’edicola, un distributore') })}<div class="griglia">${field('inizio', t('Dal'), s.inizio ?? (s.id ? '' : today()), { type: 'date' })}${field('scadenza', t('Al'), s.scadenza, { type: 'date', help: t('L’avviso compare un mese prima.') })}${field('costo', t('Costo'), s.costo, { attrs: 'inputmode="decimal"' })}</div>${checkbox('automatico', t('Si rinnova da solo'), s.automatico)}${s.id ? checkbox('attivo', t('Attivo'), s.attivo) : ''}${field('note_private', t('Note'), s.note_private, { area: 1 })}`,
    ready: d => { if (!s.testata_id) pickWire($('form', d), 'testata_id'); },
    submit: (_v, f) => api(s.id ? 'PUT' : 'POST', `/periodicals/subscriptions${s.id ? '/' + s.id : ''}`, { ...(s.testata_id ? { testata_id: s.testata_id } : {}), ...chosen(f) }),
  });
  if (r) { toast(t('Salvato.')); render(); }
}
export async function subscriptions(el) {
  const [{ items }, s] = await Promise.all([get('/periodicals/subscriptions'), get('/periodicals/summary')]);
  const year = items.filter(x => x.attivo && x.costo).reduce((n, x) => n + x.costo, 0);
  put(el, h`<div class="testa"><div><h1>${t('Abbonamenti')}</h1><p>${year ? t('Costo totale degli abbonamenti attivi: {n}.', { n: money(year) }) : t('Testate in abbonamento, fornitori e scadenze.')}</p></div><div class="azioni">${s.testate ? h`<button type="button" class="b p" id="nabb">${icon('piu')}${t('Nuovo abbonamento')}</button>` : ''}</div></div>${tabs(s, '/abbonamenti')}${ending(items)}
    ${items.length ? h`<ul class="righe larghe">${items.map(x => subRow(x, true))}</ul>` : vuoto(t('Nessun abbonamento'), s.testate ? t('Indica la scadenza dell’abbonamento: l’avviso compare un mese prima.') : t('Aggiungi prima la testata dell’abbonamento.'))}`);
  $('#nabb', el)?.addEventListener('click', () => subDialog());
  wireSubs(el, items);
}

// ---- articles --------------------------------------------------------------
export async function articles(el, _m, q) {
  const look = front(), p = params(q), chosen_ = Object.keys(p).some(k => !['sort', 'page'].includes(k));
  const [r, s, who, of] = await Promise.all([get('/periodicals/articles', { ...p, per: 40 }), get('/periodicals/summary'), p.autore ? get(`/authors/${p.autore}`).catch(() => null) : null, p.testata ? get(`/periodicals/${p.testata}`).catch(() => null) : null]);
  put(el, h`<div class="${look ? 'corpo' : ''}"><div class="testa"><div><h1>${who ? t('Articoli di {t}', { t: shown(who) }) : of ? t('Articoli di {t}', { t: of.titolo }) : t('Articoli')}</h1><p>${t('Cerca nei titoli, negli autori, nei riassunti e nelle parole chiave.')}</p></div>
    <div class="azioni">${r.total ? h`<button type="button" class="b" id="ris">${t('Esporta in RIS')}</button>` : ''}${look ? '' : h`<a class="b p" href="#/emeroteca/articolo/nuovo${query({ testata: p.testata })}">${icon('piu')}${t('Nuovo articolo')}</a>`}</div></div>${tabs(s, '/articoli')}
    ${s.articoli ? h`<form class="barra" role="search" aria-label="${t('Articoli')}"><label class="cerca">${icon('cerca')}<span class="sr">${t('Cerca')}</span><input type="search" name="q" value="${p.q}" placeholder="${t('Titolo, autore, argomento')}"></label>${pick(p, 'tipo', t('Tipo'), options(ENTITY))}${pick(p, 'sort', t('Dal più recente'), [['titolo', t('Titolo')], ['recenti', t('Ultimi aggiunti')]])}${chosen_ ? h`<a class="link" href="${at()}/articoli">${t('Rimuovi tutti i filtri')}</a>` : ''}</form>${chosen_ ? h`<p role="status">${t('Risultati: {n}', { n: count(r.total) })}</p>` : ''}` : ''}
    ${r.items.length ? h`<ul class="righe">${r.items.map(x => articleRow(x))}</ul>${pager(r)}` : chosen_ ? vuoto(t('Niente corrisponde'), t('Prova con meno parole o togli qualche filtro.')) : vuoto(t('Nessun articolo'), look ? '' : t('Ogni articolo può avere titolo, autori, pagine e PDF.'))}</div>`);
  wireSearch(el, '/articoli', p, ['autore', 'testata', 'fascicolo', 'lingua']);
  $('#ris', el)?.addEventListener('click', () => save('/periodicals/articles/ris' + query({ ...p, page: '' })).catch(fail));
}

export async function article(el, m) {
  const id = +m[1], look = front(), x = await get(`/periodicals/articles/${id}`), own = `/periodicals/articles/${id}`;
  const issue_ = x.fascicolo_id && h`<a href="${at()}/fascicolo/${x.fascicolo_id}">${[x.di_anno, x.di_volume && t('vol. {n}', { n: x.di_volume }), title_({ numero: x.di_numero, titolo: x.di_titolo, data_pubblicazione: x.uscito })].filter(Boolean).join(', ')}</a>`;
  const words = (x.parole_chiave || '').split(/[,;]/).map(w => w.trim()).filter(Boolean);
  const rows = dl([[t('Uscito su'), x.testata_id ? h`<a href="${at()}/${x.testata_id}">${x.testata}</a>` : x.testata], [t('Fascicolo'), issue_ || [x.di_anno, x.di_volume && t('vol. {n}', { n: x.di_volume }), x.di_numero && t('n. {n}', { n: x.di_numero })].filter(Boolean).join(', ')], [t('Data'), /^\d{4}-\d\d-\d\d$/.test(x.di_data ?? '') ? day(x.di_data) : x.di_data], [t('Pagine'), x.pagine], [t('Tipo'), t(ENTITY[x.tipo])], [t('Lingua'), x.lingua], ['ISSN', x.di_issn], ['DOI', x.doi && outside(`https://doi.org/${encodeURI(x.doi)}`, x.doi)]]);
  put(el, h`<div class="${look ? 'corpo' : ''}">${back(t('Articoli'), `${at()}/articoli`)}
    <article class="dire interno archivio"><div><h1 class="lungo">${x.titolo}</h1>${x.sottotitolo ? h`<p class="sotto">${x.sottotitolo}</p>` : ''}
      ${x.autori.length ? h`<p class="autori">${joined(x.autori.map(a => h`<a href="${at()}/articoli?autore=${a.id}">${shown(a)}</a>${['principale', 'co-autore'].includes(a.ruolo) ? '' : h` <small>(${t(ROLES[a.ruolo]).toLowerCase()})</small>`}`))}</p>` : ''}<p class="fatti">${whence(x)}</p>
      <div class="azioni">${x.ha_pdf ? h`${native ? h`<button type="button" class="b p" id="apri">${icon('foglio')}${t('Apri il PDF')}</button>` : ''}<button type="button" class="b" id="pdf">${t('Salva il PDF')}</button>` : ''}${x.url ? outside(x.url, t('Leggi in rete')) : ''}
        ${look ? '' : h`<a class="b" href="#/emeroteca/articolo/${id}/modifica">${icon('matita')}${t('Modifica')}</a><label class="b">${icon('foglio')}${x.ha_pdf ? t('Cambia il PDF') : t('Aggiungi il PDF')}<input class="sr" type="file" id="carica" accept="application/pdf"></label>${x.ha_pdf ? h`<button type="button" class="b" id="senzapdf">${t('Togli il PDF')}</button>` : ''}<button type="button" class="b d" id="via">${icon('cestino')}${t('Elimina')}</button>`}</div>
      ${x.abstract ? h`<section><h2>${t('Riassunto')}</h2><p class="testo">${x.abstract}</p></section>` : ''}${words.length ? h`<div class="chips">${words.map(w => h`<a class="chip" href="${at()}/articoli${query({ q: w })}">${w}</a>`)}</div>` : ''}
      <section id="cita"><div class="testa"><h2>${t('Come citarlo')}</h2><button type="button" class="b" id="ris">${t('Esporta in RIS')}</button></div><dl class="cita">${x.citazioni.map((c, i) => h`<dt>${c.stile}</dt><dd><p>${c.testo}</p><button type="button" class="b q" data-copia="${i}" aria-label="${t('Copia')} ${c.stile}">${t('Copia')}</button></dd>`)}</dl></section>
      ${!look && x.note_private ? h`<section><h2>${t('Note')}</h2><p class="testo">${x.note_private}</p></section>` : ''}
      ${x.vicini.length ? h`<section><h2>${x.fascicolo_id ? t('Nello stesso numero') : t('Degli stessi autori')}</h2><ul class="righe">${x.vicini.map(a => articleRow(a, !!x.fascicolo_id))}</ul></section>` : ''}</div>
      <aside>${x.immagine && x.testata_id ? h`<a class="piccola" href="${at()}/${x.fascicolo_id ? 'fascicolo/' + x.fascicolo_id : x.testata_id}" aria-label="${x.testata}">${face(x.testata_id, x.testata, x.di_numero, x.immagine)}</a>` : ''}<section><h2>${t('Scheda')}</h2>${rows}</section></aside></article></div>`);
  wirePdf(el, 'a', id, own);
  $('#ris', el).onclick = () => save(`${own}/ris`).catch(fail);
  // from another device of the house the browser gives no clipboard: the words can still be selected
  $$('[data-copia]', el).forEach(b => { if (!navigator.clipboard) return void b.remove(); b.onclick = () => navigator.clipboard.writeText(x.citazioni[b.dataset.copia].testo).then(() => toast(t('Citazione copiata.')), fail); });
  if (look) return;
  $('#via', el).onclick = async () => { if (await sure(t('Eliminare «{t}»?', { t: x.titolo }), x.ha_pdf ? t('Viene eliminato anche il PDF.') : t('L’operazione non si può annullare.'), t('Elimina'))) api('DELETE', own).then(() => { toast(t('Eliminato.')); go('/emeroteca/articoli'); }, fail); };
}

/** What there is here of what was searched in the books, of an author, of a publisher: a line only when there is some. */
export async function nearby(p, base) {
  if (!p.q && !p.autore && !p.editore) return '';
  const none = { total: 0 }, [m, a] = await Promise.all([p.autore || !(p.q || p.editore) ? none : get('/periodicals' + query({ q: p.q, editore: p.editore, per: 1 })), p.editore ? none : get('/periodicals/articles' + query({ q: p.q, autore: p.autore, per: 1 }))]);
  return m.total || a.total ? h`<p id="nell-emeroteca">${t('Nell’emeroteca:')} ${joined([m.total && h`<a class="link" href="#${base}/emeroteca${query({ q: p.q, editore: p.editore })}">${m.total === 1 ? t('1 testata') : t('{n} testate', { n: count(m.total) })}</a>`, a.total && h`<a class="link" href="#${base}/emeroteca/articoli${query({ q: p.q, autore: p.autore })}">${a.total === 1 ? t('1 articolo') : t('{n} articoli', { n: count(a.total) })}</a>`].filter(Boolean))}</p>` : '';
}

// ---- writing ---------------------------------------------------------------
/** A field that names another masthead: what is written has to be one of those suggested, or nothing. */
const pickField = (name, label, now, o = {}) => h`${field(name + '_', label, now?.titolo, { sugg: 1, ...o })}<input type="hidden" name="${name}" value="${now?.id}">`;
function pickWire(f, name, but, then) {
  const see = f.elements[name + '_'], id = f.elements[name];
  see.addEventListener('input', () => { if (id.value) { id.value = ''; then?.(null); } });
  suggest(see, async q => (await get('/periodicals', { q, per: 13 })).items.filter(x => x.id !== but).map(x => ({ label: x.titolo, note: years(x) || x.issn, id: x.id })), x => { id.value = x.id; then?.(x.id); });
}
function chosen(f, free = []) {
  const v = values(f);
  for (const k of Object.keys(v).filter(x => x.endsWith('_') && x.slice(0, -1) in v)) {
    const own = k.slice(0, -1);
    if (v[k].trim() && !v[own] && !free.includes(own)) throw Object.assign(new Error(t('Scegli dall’elenco che si apre mentre scrivi.')), { data: { field: k } });
    v[own] = v[own] ? +v[own] : null; if (!free.includes(own)) delete v[k];
  }
  return v;
}
/** Suggestions for the last name of a list written with semicolons. */
const listed = (input, kind) => suggest(input, async q => { const i = q.lastIndexOf(';'), head = i < 0 ? '' : q.slice(0, i + 1) + ' '; return (await names(kind)(q.slice(i + 1).trim())).map(x => ({ ...x, note: '', value: head + x.value })); });
const wireLanguage = async input => { const { lingue } = await get('/options'); suggest(input, async q => lingue.filter(x => x.toLowerCase().includes(q.toLowerCase())).map(x => ({ label: x }))); };
/** Saves a form of its own page; an error opens the part of the form it is in. */
function wireForm(el, send) {
  const form = $('#scheda', el);
  // what is written here is asked about before the page is left, as for a book
  const touch = () => unsaved(form);
  form.addEventListener('input', touch); form.addEventListener('change', touch);
  form.onsubmit = async e => {
    e.preventDefault();
    const b = $('.azioni .b.p', form); b.disabled = true;
    try { const to = await send(form); saved(); toast(t('Salvato.')); go(to); }
    catch (x) { const bad = x.data?.field && form.elements[x.data.field]?.closest?.('details'); if (bad) bad.open = true; showError(form, x); b.disabled = false; }
  };
  return form;
}
const more = (title, on, body) => h`<details class="blocco" ${on ? h`open` : ''}><summary><h2>${title}</h2></summary>${body}</details>`;
const foot = to => h`<div class="azioni"><button class="b p">${t('Salva')}</button><a class="b" href="#${to}">${t('Annulla')}</a></div>`;
const num = 'inputmode="numeric"';

export async function editMasthead(el, m, q) {
  const id = m[1] ? +m[1] : null, [genres, shelves] = await Promise.all([get('/genres'), get('/shelves')]), genre = genreSearch(genres.items);
  const x = id ? await get(`/periodicals/${id}`) : { issn: q.get('issn'), codice_base: q.get('codice'), tipo: 'rivista', stato: 'attiva', editori: [] };
  const f = (n, l, o) => field(n, l, x[n], o), some = (...l) => l.some(k => x[k]);
  put(el, h`<nav class="dove"><a href="#/emeroteca${id ? '/' + id : ''}">${icon('su')}${id ? x.titolo : t('Emeroteca')}</a></nav><div class="testa"><h1>${id ? t('Modifica') : t('Nuova testata')}</h1></div>
    <form id="scheda" novalidate>
    <section class="blocco"><h2>${t('Che cos’è')}</h2>${f('titolo', t('Titolo'), { attrs: 'required maxlength="500"' })}${f('sottotitolo', t('Sottotitolo'))}
      <div class="griglia">${field('tipo', t('Tipo'), x.tipo, { options: options(KIND) })}${field('periodicita', t('Periodicità'), x.periodicita, { options: options(SERIES, t('Non indicata')), help: t('Serve a preparare i numeri attesi.') })}${field('stato', t('Stato'), x.stato, { options: options(LEVELS) })}${f('issn', 'ISSN', { ph: '1234-5679' })}</div>
      ${field('editori', t('Editore'), x.editori.map(e => e.nome).join('; '), { sugg: 1, help: t('Più editori: separali con un punto e virgola') })}
      <div class="griglia">${f('anno_inizio', t('Primo anno'), { attrs: num })}${f('anno_fine', t('Ultimo anno'), { attrs: num, help: t('Vuoto per una testata in corso.') })}${f('luogo', t('Luogo'))}${f('lingua', t('Lingua'), { sugg: 1 })}</div>${f('direttore', t('Direttore'))}${f('descrizione', t('Descrizione'), { area: 1 })}</section>
    <section class="blocco"><h2>${t('Dove sta')}</h2><div class="griglia">${field('posizione_id', t('Posizione'), x.posizione_id, { options: [['', t('Nessuna')], ...shelves.items.map(s => [s.id, shelf(s)])] })}${field('genere', t('Genere'), genre.label(x.genere_id), { sugg: 1 })}${deweyFields(x)}</div>${f('parole_chiave', t('Parole chiave'), { help: t('Separate da virgole') })}</section>
    ${more(t('Storia'), some('precedente', 'madre'), h`<div class="griglia">${pickField('precedente_id', t('Continua'), x.precedente, { help: t('La testata che c’era prima, con un altro nome.') })}${pickField('supplemento_di', t('Supplemento di'), x.madre)}</div>`)}
    ${more(t('Altri dati'), some('crediti', 'registrazione', 'e_issn', 'issn_l', 'codice_base', 'sito_web', 'prezzo_copertina'), h`<div class="griglia">${f('codice_base', t('Codice a barre'), { scan: 1, help: t('Le 13 cifre uguali su tutti i numeri.') })}${f('e_issn', t('ISSN dell’edizione digitale'))}${f('issn_l', 'ISSN-L')}${f('prezzo_copertina', t('Prezzo di copertina'), { attrs: 'inputmode="decimal"' })}${f('registrazione', t('Registrazione'), { ph: t('Tribunale di Milano n. 12 del 1998') })}${f('sito_web', t('Sito web'), { ph: 'https://' })}</div>${f('crediti', t('Redazione'), { area: 1 })}`)}
    <section class="blocco">${f('note_private', t('Note'), { area: 1, help: t('Non visibili a chi accede dalla rete di casa in sola lettura.') })}</section>${foot(`/emeroteca${id ? '/' + id : ''}`)}</form>`);
  const form = wireForm(el, async fm => {
    const { genere, ...v } = chosen(fm);
    v.genere_id = genre.id(genere); v.editori = v.editori.split(';').map(s => s.trim()).filter(Boolean).map(nome => x.editori.find(e => e.nome === nome) ?? { nome });
    return `/emeroteca/${(await api(id ? 'PUT' : 'POST', `/periodicals${id ? '/' + id : ''}`, v)).id}`;
  });
  wireDewey(form);
  pickWire(form, 'precedente_id', id); pickWire(form, 'supplemento_di', id);
  genre.wire(form.elements.genere); listed(form.elements.editori, 'publishers'); wireLanguage(form.elements.lingua);
}

export async function editIssue(el, m, q) {
  const id = m[1] ? +m[1] : null, shelves = await get('/shelves');
  const x = id ? await get(`/periodicals/issues/${id}`) : { testata_id: +q.get('testata') || null, anno: q.get('anno') || new Date().getFullYear(), volume: q.get('volume') || '', numero: q.get('numero') || '', codice: q.get('codice'), tipo: 'normale', stato: 'posseduto' };
  if (!id && x.testata_id) { const up = await get(`/periodicals/${x.testata_id}`); x.testata = up.titolo; x.prezzo = up.prezzo_copertina; if (!q.get('volume')) x.volume = up.annate.find(y => y.anno === +x.anno)?.volume ?? ''; }
  const f = (n, l, o) => field(n, l, x[n], o), to = id ? `/emeroteca/fascicolo/${id}` : `/emeroteca${x.testata_id ? '/' + x.testata_id : ''}`;
  put(el, h`<nav class="dove"><a href="#${to}">${icon('su')}${x.testata ?? t('Emeroteca')}</a></nav><div class="testa"><h1>${id ? t('Modifica') : t('Nuovo fascicolo')}</h1></div>
    <form id="scheda" novalidate>
    <section class="blocco"><h2>${t('Che cos’è')}</h2>${id || x.testata_id ? '' : pickField('testata_id', t('Testata'))}<div class="griglia">${f('numero', t('Numero del fascicolo'), { ph: '5', attrs: 'data-primo' })}${f('anno', t('Anno'), { attrs: num + ' required' })}${f('volume', t('Volume'), { help: t('Il volume indicato in copertina, se presente.') })}${f('data_copertina', t('Data in copertina'), { ph: t('maggio 2024') })}${f('data_pubblicazione', t('Uscito il'), { type: 'date' })}${field('tipo', t('Tipo'), x.tipo, { options: options(FORMATS) })}</div>${f('titolo', t('Titolo'), { help: t('Di uno speciale o di un numero monografico.') })}
      <div class="griglia">${f('codice', t('Codice a barre'), { scan: 1, help: t('Con le 2 o 5 cifre accanto.') })}${f('pagine', t('Pagine'), { attrs: num })}${f('progressivo', t('Numero progressivo'), { attrs: num, help: t('Numerazione continua dal primo fascicolo.') })}</div>${f('supplementi', t('Supplementi'), { ph: t('CD allegato, poster') })}</section>
    <section class="blocco"><h2>${t('La tua copia')}</h2><div class="griglia">${field('stato', t('Stato'), x.stato, { options: options(STATES) })}<div id="chi" ${x.stato === 'prestato' ? '' : h`hidden`}>${f('prestato_a', t('Prestato a'))}</div>${field('condizione', t('Condizione'), x.condizione, { options: options(WEAR, '') })}${field('acquisizione', t('Come è arrivato'), x.acquisizione, { options: options(SAID, '') })}${f('prezzo', t('Prezzo'), { attrs: 'inputmode="decimal"' })}${field('posizione_id', t('Posizione'), x.posizione_id, { options: [['', t('Quella della testata')], ...shelves.items.map(s => [s.id, shelf(s)])] })}${f('inventario', t('Inventario'))}</div>${f('note_private', t('Note'), { area: 1 })}</section>
    ${foot(to)}</form>`);
  const form = wireForm(el, async fm => `/emeroteca/fascicolo/${(await api(id ? 'PUT' : 'POST', `/periodicals/issues${id ? '/' + id : ''}`, { ...(!id && x.testata_id ? { testata_id: x.testata_id } : {}), ...chosen(fm) })).id}`);
  if (form.elements.testata_id) pickWire(form, 'testata_id');
  form.elements.stato.onchange = () => { $('#chi', form).hidden = form.elements.stato.value !== 'prestato'; };
}

export async function editArticle(el, m, q) {
  const id = m[1] ? +m[1] : null, from = !id && q.get('fascicolo') ? await get(`/periodicals/issues/${+q.get('fascicolo')}`) : null, up = from ? { id: from.testata_id, titolo: from.testata } : !id && q.get('testata') ? await get(`/periodicals/${+q.get('testata')}`) : null;
  const x = id ? await get(`/periodicals/articles/${id}`) : { tipo: 'articolo', autori: [], testata_id: up?.id, testata: up?.titolo, fascicolo_id: from?.id, lingua: up?.lingua };
  const f = (n, l, o) => field(n, l, x[n], o), to = id ? `/emeroteca/articolo/${id}` : from ? `/emeroteca/fascicolo/${from.id}` : up ? `/emeroteca/${up.id}` : '/emeroteca/articoli';
  put(el, h`<nav class="dove"><a href="#${to}">${icon('su')}${id ? x.titolo : up?.titolo ?? t('Articoli')}</a></nav><div class="testa"><h1>${id ? t('Modifica') : t('Nuovo articolo')}</h1></div>
    <form id="scheda" novalidate>
    <section class="blocco"><h2>${t('Che cos’è')}</h2>${f('titolo', t('Titolo'), { attrs: 'required maxlength="500" data-primo' })}${f('sottotitolo', t('Sottotitolo'))}<div class="griglia">${field('tipo', t('Tipo'), x.tipo, { options: options(ENTITY) })}${f('lingua', t('Lingua'), { sugg: 1 })}${f('pagine', t('Pagine'), { ph: '12-15' })}</div></section>
    <section class="blocco" id="chi"><h2>${t('Autori')}</h2><div id="ruoli"></div><button type="button" class="b" id="altro">${icon('piu')}${t('Aggiungi una persona')}</button></section>
    <section class="blocco"><h2>${t('Dove è uscito')}</h2>${field('testata_id_', t('Rivista o giornale'), x.testata, { sugg: 1, help: t('Una testata presente, oppure un nome libero, ad esempio per un ritaglio.') })}<input type="hidden" name="testata_id" value="${x.testata_id}">
      <div id="numero">${field('fascicolo_id', t('Fascicolo'), '', { options: [] })}</div>
      <div class="griglia" id="sciolto">${f('anno', t('Anno'), { attrs: num })}${f('volume', t('Volume'))}${f('numero', t('Numero del fascicolo'))}${f('data', t('Data'), { ph: t('3 maggio 2024') })}<div id="issn_">${f('issn', 'ISSN')}</div></div></section>
    <section class="blocco"><h2>${t('Contenuto')}</h2>${f('abstract', t('Riassunto'), { area: 1 })}${f('parole_chiave', t('Parole chiave'), { help: t('Separate da virgole') })}<div class="griglia">${f('doi', 'DOI', { ph: '10.1000/182' })}${f('url', t('Indirizzo in rete'), { ph: 'https://' })}</div>${f('note_private', t('Note'), { area: 1 })}</section>${foot(to)}</form>`);
  const who = $('#ruoli', el), form = wireForm(el, async fm => {
    const { testata_id_: name, ...v } = chosen(fm, ['testata_id']);
    // what the issue already says is not asked, and does not go
    if (v.fascicolo_id) ['anno', 'volume', 'numero', 'data'].forEach(k => delete v[k]);
    v.contenitore = v.testata_id ? '' : name; v.fascicolo_id ||= null;
    v.autori = $$('.ruolo', who).map(r => { const n = $('input', r), ruolo = $('select', r).value; return r.dataset.id ? { id: +r.dataset.id, ruolo } : { nome: n.value.trim(), ruolo }; }).filter(a => a.id || a.nome);
    return `/emeroteca/articolo/${(await api(id ? 'PUT' : 'POST', `/periodicals/articles${id ? '/' + id : ''}`, v)).id}`;
  });
  const line = (a = {}, i = who.children.length) => {
    const r = document.createElement('div'); r.className = 'griglia ruolo due_'; if (a.id) r.dataset.id = a.id;
    put(r, h`${field('', t('Nome'), a.nome, { sugg: 1, cls: 'alto' })}${field('', t('Ruolo'), a.ruolo ?? (i ? 'co-autore' : 'principale'), { options: ['principale', 'co-autore', 'traduttore', 'illustratore', 'curatore'].map(k => [k, t(ROLES[k])]) })}<button type="button" class="b ico" aria-label="${t('Togli')}">${icon('x')}</button>`);
    who.append(r);
    const name = $('input', r);
    name.addEventListener('input', () => { delete r.dataset.id; });
    suggest(name, names('authors'), z => { r.dataset.id = z.id; });
    $('button', r).onclick = () => { r.remove(); unsaved(form); };
    return name;
  };
  x.autori.forEach(line); if (!x.autori.length) line();
  $('#altro', el).onclick = () => line().focus();
  const F = form.elements, sel = F.fascicolo_id;
  const see = () => { $('#numero', form).hidden = !F.testata_id.value; $('#sciolto', form).hidden = !!F.testata_id.value && !!sel.value; $('#issn_', form).hidden = !!F.testata_id.value; };
  const fill = async (of, on) => {
    const l = of ? (await get('/periodicals/issues', { testata: of, per: 2000 })).items : [];
    put(sel, h`<option value="">${t('Nessun fascicolo collegato')}</option>${l.map(i => h`<option value="${i.id}" ${i.id === on ? h`selected` : ''}>${[i.anno, title_(i), when(i)].filter(Boolean).join(' · ')}</option>`)}`);
    see();
  };
  sel.onchange = see;
  pickWire(form, 'testata_id', null, of => fill(of).catch(fail));
  await fill(x.testata_id, x.fascicolo_id);
  wireLanguage(F.lingua);
}
