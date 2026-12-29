// One item to look at, and what is done with it while looking: its reading, the heart, the vote, a loan (marks.js). What it is changes in the other area, behind the switch.
import { $, $$, arrow, count, cover, coverUrl, day, get, h, HOUSE, icon, inside, kindName, money, people, photoUrl, place, plural, put, rating, ROLES, shelf, shown, state, t, waitFocus } from './lib.js';
import { point } from './sessions.js';
import { specificRows } from './special.js';
import { detailRows } from './classify.js';
import { go, render } from './app.js';
import { lendDialog } from './rest.js';
import { length, shelfGrid, special, track } from './books.js';
import { copyName, copyState } from './exemplars.js';
import { photoMoment, span } from './diary.js';
import { neighbours } from './catalogue.js';
import { handle, paint } from './motion.js';
import { libraryThing, links, votes, wireLibraryThing } from './services.js';
import { files, wireDigital } from './digital.js';
import { mineBox, wireMine } from './readers.js';
import { collect, marks, mayMark, personal, wireMarks } from './marks.js';
import { attachments, ownRows, tagChips, wireAttachments } from './mine.js';
import { follow } from './sections.js';
import { editionList, readElsewhere } from './works.js';

const to = q => '#/catalogo?' + new URLSearchParams(q);
const DIARY = { disco: 'Diario di ascolto', audiolibro: 'Diario di ascolto', dvd: 'Diario di visione', videogioco: 'Diario di gioco', gioco: 'Diario di gioco' };

export async function view(el, m) {
  const id = +m[1], [b, d, loans, works] = await Promise.all([get(`/books/${id}`), get(`/books/${id}/diary`), get('/loans', { libro: id }), get(`/books/${id}/editions`).catch(() => ({ items: [] }))]), own = await ownRows(b);
  const kind = b.tipo_media, media = kind === 'libro' ? {} : { media: kind }, first = people(b, 'principale'), author = first[0];
  const none = { items: [] }, [same, series, around, lists] = await Promise.all([
    author ? get('/books', { autore: author.id, desiderata: 0, per: 13 }) : none,
    b.collana_id ? get('/books', { collana: b.collana_id, sort: 'collana', desiderata: 0, per: 13 }) : none,
    neighbours(id),
    mayMark(b) && personal() ? get('/browse').catch(() => null) : null,
  ]);
  const inSeries = series.items.filter(x => x.id !== id).slice(0, 12), already = new Set(inSeries.map(x => x.id));
  const others = same.items.filter(x => x.id !== id && !already.has(x.id)).slice(0, 12);
  const who = a => h`<a href="#/catalogo?autore=${a.id}">${shown(a)}</a>`, join = l => l.map((x, i) => h`${i ? ', ' : ''}${x}`);
  const out = loans.items.find(l => !l.data_restituzione);
  const facts = [b.anno_pubblicazione, b.editori.map(e => e.nome).join(', '), b.numero_pagine && plural(b.numero_pagine, '{n} pagina', '{n} pagine'), b.durata_minuti && length(b.durata_minuti)].filter(Boolean);
  const tracks = (b.tracce || '').split('\n').filter(Boolean), quotes = d.appunti.filter(x => x.citazione), notes = d.appunti.filter(x => !x.citazione);
  const rows = [
    ...Object.keys(ROLES).filter(r => r !== 'principale').map(r => [t(ROLES[r]), people(b, r).length ? join(people(b, r).map(who)) : null]),
    [t(HOUSE[kind] || 'Editore'), b.editori.length ? join(b.editori.map(e => h`<a href="#/catalogo?editore=${e.id}">${e.nome}</a>`)) : null],
    [t('Anno'), b.anno_pubblicazione], [t('Luogo di pubblicazione'), b.luogo_pubblicazione], [t('Edizione'), b.edizione], [t('Paese'), b.paese],
    [t('Collana'), b.collana ? join([{ id: b.collana_id, nome: b.collana, numero_serie: b.numero_serie }, ...b.altre_collane].map(s => h`<a href="#/catalogo/serie/${s.id}">${s.nome}</a>${s.numero_serie ? ` · ${s.numero_serie}` : ''}`)) : null],
    [t('Raccolte'), b.raccolte.length ? join(b.raccolte.map(r => h`<a href="#/catalogo/raccolta/${r.id}">${r.nome}</a>`)) : null],
    [t('Copie'), !b.is_desiderata && b.esemplari.length > 1 ? b.esemplari.map(k => h`<div>${copyName(k)} ${copyState(k)}${k.scaffale_ ? ` ${shelf(k.scaffale_)}` : ''}</div>`) : null],
    [t('Lingua'), b.lingua], [t('Lingua originale'), b.original_languages], [t('Pagine'), b.numero_pagine], [t('Durata'), b.durata_minuti ? length(b.durata_minuti) : null], [t('Formato'), b.formato],
    [kind === 'disco' ? t('Musicisti e crediti') : kind === 'audiolibro' ? t('Voce narrante') : t('Interpreti'), b.interpreti], [t('Numero di catalogo'), b.numero_catalogo], ...special(b),
    [t('Dimensioni'), b.dimensioni], [t('Peso (kg)'), b.peso], [t('Sottotitoli'), b.sottotitoli], [t('Codice regione'), b.codice_regione], [t('Età consigliata'), b.classificazione_eta],
    ['ISBN-13', b.isbn13], ['ISBN-10', b.isbn10], ['ISSN', b.issn], ['EAN', b.ean === b.isbn13 ? null : b.ean], [t('Dewey'), [b.classificazione_dewey, b.dewey_nome].filter(Boolean).join(' · ')],
    ...own,
  ].filter(r => r[1]);
  const words = (b.parole_chiave || '').split(',').map(x => x.trim()).filter(Boolean), past = d.letture.filter(r => r.fine || r.nota || r.abbandonata), said = f => f.didascalia || photoMoment(f);
  // a part with an id has its name in the row that follows the page
  const part = (on, title, body, id) => on ? h`<section ${id ? h`id="s-${id}"` : ''}><h2>${title}</h2>${body}</section>` : '';
  const plain = s => h`<p class="testo">${s}</p>`;
  const shelfOf = (title, list, id) => list.length ? h`<section class="vicini" id="s-${id}"><h2>${title}</h2>${shelfGrid(list, null, 'scheda')}</section>` : '';
  const step = (x, name, i) => x ? h`<a class="b ico" href="#/scheda/${x}" data-passo="${i}" aria-label="${name}" title="${name}">${icon(i)}</a>` : '';
  const data = (title, pairs, id) => {
    const filled = pairs.filter(([, v]) => v != null && v !== '');
    return part(filled.length, title, h`<dl class="dati-opera">${filled.map(([label, value]) => h`<div><dt>${label}</dt><dd>${value}</dd></div>`)}</dl>`, id);
  };
  const copy = inside.is ? [] : [
    [t('Posizione'), b.posizione], [t('Posto sulla mensola'), b.posizione_progressiva],
    [t('Condizioni'), b.condition_lt], [t('Di chi è'), b.proprietario], [t('Come è arrivato'), b.tipo_acquisizione],
    [t('Acquistato il'), day(b.data_acquisizione)], [t('Provenienza'), b.from_where],
    [t('Iniziato il'), day(b.date_started)], [t('Finito il'), day(b.date_read)],
    [t('Prezzo'), money(b.prezzo)], [t('Valore'), money(b.value)], [t('Dedica'), b.dedica],
    [t('Copia firmata'), b.firmata ? t('Sì') : null], [t('Prestito'), b.non_prestare ? t('Da non prestare') : null],
  ];
  const more = [data(t('Questa copia'), copy, 'copia'), data(t('Altri dati di catalogo'), detailRows(b), 'catalogo')].filter(Boolean);
  const [unit, total] = point(b);
  const marker = b.pagina_corrente > 0 && b.stato_lettura === 'in_lettura' ? h`<section class="punto-lettura">
    <span>${unit} ${count(b.pagina_corrente)}${b.avanzamento_in === 'percento' ? '%' : total ? ' / ' + count(total) : ''}
    ${total ? h`<progress max="${total}" value="${b.pagina_corrente}" aria-label="${t('Avanzamento')}"></progress>` : ''}</span></section>` : '';
  const story = [
    b.descrizione ? h`<section class="racconto" id="s-descrizione"><h2 class="sr">${t('Descrizione')}</h2>${plain(b.descrizione)}</section>` : '',
    marker,
    data(t('Dati specifici'), specificRows(b), 'specifici'),
    part(tracks.length, t('Tracce'), h`<ol class="tracce">${tracks.map(track)}</ol>`, 'tracce'),
    part(quotes.length, t('Citazioni'), quotes.map(x => h`<blockquote>${plain(x.testo)}${x.pagina ? h`<footer>${kind === 'libro' && /^\d/.test(x.pagina) ? t('p. {n}', { n: x.pagina }) : x.pagina}</footer>` : ''}</blockquote>`), 'citazioni'),
    part(b.review, t('Recensione'), plain(b.review), 'recensione'),
    part(notes.length || b.private_comment, t('Note'), h`${b.private_comment ? plain(b.private_comment) : ''}${notes.map(x => plain(x.testo))}`, 'note'),
    part(d.foto.length, t('Foto'), h`<div class="album">${d.foto.map((f, i) => h`<figure><button type="button" data-foto="${i}" aria-label="${t('Apri la foto')}: ${said(f) || i + 1}"><img src="${photoUrl(f, true)}" alt="" loading="lazy"></button>${said(f) ? h`<figcaption>${said(f)}</figcaption>` : ''}</figure>`)}</div>`, 'foto'),
    part(past.length, t(DIARY[kind] ?? 'Diario di lettura'), h`<ul class="letture">${past.map(r => h`<li><b>${span(r)}</b> ${rating(r.voto)}${r.nota ? plain(r.nota) : ''}</li>`)}</ul>`, 'diario'),
  ].filter(Boolean);
  // a book has its pages, a record comes out of its sleeve
  const disc = kind === 'disco' && !/cass|mc\b|tape|file|digital/i.test(b.formato || '') ? (/\bcd\b|compact/i.test(b.formato || '') ? 'cd' : 'vinile') : '';
  // who marks the item sees its state, its vote and the heart on the buttons that change them
  const mine = mayMark(b), signs = [
    mine && !b.prestate ? '' : h`<li>${state(b)}${out?.persona ? h` ${t('a {n}, dal {d}', { n: out.persona, d: day(out.data_prestito) })}` : ''}</li>`,
    works.letta ? h`<li>${readElsewhere(b, works, 'scheda')}</li>` : '', !mine && b.rating ? h`<li>${rating(b.rating)}</li>` : '', !mine && b.preferito ? h`<li>${icon('cuore')}${t('Nei preferiti')}</li>` : '',
    b.posizione ? h`<li>${icon('luogo')}<a href="${to({ posizione: b.posizione_id })}">${place(b)}</a></li>` : '',
  ].filter(Boolean);
  const lend = inside.looks || b.is_desiderata || b.non_prestare || b.prestate >= b.copie_presenti ? '' : h`<button type="button" class="b" id="presta">${icon('mano')}${t('Presta')}</button>`;
  put(el, h`<section class="palco opera ${kind}"><nav class="vista-testa" aria-label="${t('Catalogo')}"><a class="b q" href="#/catalogo${around.at ? '?' + around.at : ''}">${icon('su')}${t('Catalogo')}</a><div class="azioni">${step(around.before, t('Precedente'), 'su')}${step(around.after, t('Successivo'), 'giu')}</div></nav>
      <div class="dentro"><div class="fronte"><div class="tomo ${kind}" data-id="${id}">${disc ? h`<div class="giro ${disc}" aria-hidden="true"><i ${b.copertina ? h`style="background-image:url('${coverUrl(b, true)}')"` : ''}></i></div>` : ''}${cover(b, true)}</div></div>
      <div class="dire">${kind !== 'libro' || b.genere_percorso.length ? h`<p class="ramo">${join([...(kind === 'libro' ? [] : [h`<a href="${to(media)}">${kindName(kind)}</a>`]), ...b.genere_percorso.map(g => h`<a href="${to({ ...media, genere: g.id })}">${g.nome}</a>`)])}</p>` : ''}
        <h1>${b.titolo}</h1>${b.sottotitolo ? h`<p class="sotto">${b.sottotitolo}</p>` : ''}
        ${first.length ? h`<p class="firme autori">${join(first.map(who))}</p>` : ''}
        ${facts.length ? h`<p class="fatti">${facts.join(', ')}</p>` : ''}${votes(b)}
        ${signs.length ? h`<ul class="segni">${signs}</ul>` : ''}${mine ? marks(b, lists, h`${inside.looks ? '' : collect()}${lend}`) : ''}${out && !inside.looks ? h`<p><a class="link" href="#/prestiti/${out.id}">${t('Dettagli del prestito')}</a></p>` : ''}</div></div></section>
    <div class="corpo"><nav class="indice tappe" aria-label="${t('Indice')}" hidden><div></div></nav>${mineBox(b)}<article class="dire interno ${story.length ? '' : 'breve'}">${story.length ? h`<div>${story}</div>` : ''}
      <aside>${part(rows.length, t('Edizione'), h`<dl>${rows.map(([k, v]) => h`<div><dt>${k}</dt><dd>${v}</dd></div>`)}</dl>`, 'edizione')}${part(works.items.length, t('Altre edizioni'), editionList(works, 'scheda'), 'altre-edizioni')}${words.length ? h`<div class="chips">${words.map(k => h`<a class="chip" href="${to({ q: `"${k}"` })}">${k}</a>`)}</div>` : ''}${b.tag?.length ? h`<h2 class="sr">${t('Tag')}</h2>${tagChips(b.tag, x => to({ tag: x.id }))}` : ''}${part(b.digitali?.length, t('File da leggere e ascoltare'), files(b))}${part(b.documenti?.length, t('Allegati'), attachments(b))}${part(b.collegamenti.length, t('Su altri siti'), links(b))}${libraryThing(b)}</aside>
      ${more.length ? h`<div class="dati-copia">${more}</div>` : ''}</article>
    ${shelfOf(t('Nella collana {n}', { n: b.collana }), inSeries, 'collana')}${author ? shelfOf(t('Altro di {n}', { n: author.pseudonimo || author.nome }), others, 'autore') : ''}</div>`);
  // a long page has the names of its parts in a row that stays in view: it only leads to them, nothing here opens or closes
  const parts = $$('.corpo section[id^="s-"]', el), nav = $('.tappe', el);
  if (parts.length > 3) {
    nav.hidden = false;
    put($('div', nav), parts.map(x => h`<button type="button" data-sezione="${x.id}"><span>${$('h2', x).textContent}</span></button>`));
    const main = $('#main'), spy = follow(nav, { ids: parts.map(x => x.id), sec: x => parts.find(p => p.id === x), beside: nav, one: true }), row = $('div', nav);
    // the name of the place the page is at stays in sight, in a row that is longer than the window
    const seen = () => { spy.active(); const on = $('[aria-current]', row); if (!on || row.scrollWidth <= row.clientWidth) return; const r = on.getBoundingClientRect(), o = row.getBoundingClientRect(); if (r.left < o.left + 12 || r.right > o.right - 12) row.scrollLeft += r.left - o.left - (o.width - r.width) / 2; };
    $$('button', row).forEach(x => x.onclick = () => { spy.reach(x.dataset.sezione); seen(); });
    // in a row the arrows to the sides move among the names, and here they do not turn the page
    row.addEventListener('keydown', e => { const d = arrow(e), l = $$('button', row); if (!d) return; e.preventDefault(); l[l.indexOf(document.activeElement) + d]?.focus(); });
    main.addEventListener('scroll', seen);
    el.dispose = () => { spy.stop(); main.removeEventListener('scroll', seen); };
    let tries = 0;
    const placed = () => { if (el.isConnected) seen(); else if (el.current() && tries++ < 240) requestAnimationFrame(placed); };
    requestAnimationFrame(placed);
  }
  wireLibraryThing(el, b, render);
  paint(b);
  handle(el); if (b.digitali) wireDigital(el, b); wireAttachments(el, b); wireMine(el, b);
  wireMarks(el, b, from => { waitFocus(from); render(); });
  $('#presta', el)?.addEventListener('click', async () => { if (await lendDialog(b)) render(); });
  $$('[data-foto]', el).forEach(x => x.onclick = () => {
    const f = d.foto[x.dataset.foto], w = put(document.createElement('dialog'), h`<h2 class="sr">${said(f) || t('Foto')}</h2><img src="${photoUrl(f)}" alt="${said(f)}">${said(f) ? h`<p>${said(f)}</p>` : ''}<div class="azioni"><button class="b p">${t('Chiudi')}</button></div>`);
    w.className = 'vista';
    document.body.append(w);
    w.showModal();
    w.onclose = () => { w.parentNode.removeChild(w); };
    $('button', w).onclick = () => w.close();
  });
}
/**
 * The arrows of the keyboard turn the page, as the ones on the screen do, and Esc closes the book: back to the catalogue, where it was left.
 * Never under who is writing or choosing, where the same keys move the cursor, nor while something is open in front: Esc closes that first.
 */
document.addEventListener('keydown', e => {
  const way = e.key === 'Escape' ? 'fuori' : { [-1]: 'su', 1: 'giu' }[arrow(e)], on = e.target;
  if (!way || e.defaultPrevented || e.metaKey || e.ctrlKey || e.altKey || e.shiftKey || !location.hash.startsWith('#/scheda/') || on.isContentEditable || on.closest?.('input,textarea,select,audio,video') || $('dialog[open]')) return;
  // the menu of the library and the bar of what is playing, outside the page, close by themselves
  if (way === 'fuori' && ($('#biblioteca:not([hidden])') || on !== document.body && !$('#main').contains(on))) return;
  const a = way === 'fuori' ? $('#main .vista-testa a') : $(`[data-passo="${way}"]`);
  if (a) { e.preventDefault(); go(a.getAttribute('href').slice(1)); }
});
