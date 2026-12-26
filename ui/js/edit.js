// Correcting an EPUB: a part at a time as it is written, beside what comes out of it. Nothing is in the file until it is saved.
import { $, $$, api, count, fail, field, get, h, icon, put, sure, t, toast } from './lib.js';
import { saved, unsaved } from './books.js';
import { frameOf } from './reader.js';

const SAYS = {
  xml: x => t('Riga {n}: il testo non è XHTML valido. Un elemento non è chiuso o un carattere non è ammesso.', { n: count(x.riga) }),
  nome: x => t('Riga {n}: il nome {che} non è ammesso. Scrivi il carattere al suo posto.', { n: count(x.riga), che: x.che }),
  manca: x => t('Il collegamento «{che}» porta a un file che non esiste.', x), ancora: x => t('Il collegamento «{che}» porta a un punto che non esiste.', x),
  assente: x => t('Il file «{che}» è elencato ma non esiste.', x), indice: x => t('La voce dell’indice «{che}» porta a un file che non esiste.', x),
  graffe: () => t('Le parentesi graffe aperte e chiuse non sono in numero uguale.'), vuoto: () => t('Il libro non ha capitoli.'),
  dato: x => x.che === 'titolo' ? t('Manca il titolo.') : t('Manca la lingua.'), troppo: () => t('Il libro è molto grande: solo una parte è stata controllata.'),
};
const last = p => p.split('/').pop();
const problems = list => list.length ? h`<ul class="righe">${list.map(x => h`<li><div>${SAYS[x.cosa](x)}${x.percorso ? h`<br><small>${last(x.percorso)}</small>` : ''}</div>${x.percorso ? h`<button type="button" class="b" data-apri="${x.percorso}" data-riga="${x.riga ?? ''}" aria-label="${t('Apri')}: ${last(x.percorso)}">${t('Apri')}</button>` : ''}</li>`)}</ul>` : h`<p>${t('Nessun problema trovato.')}</p>`;

export async function editBook(el, m) {
  const [, book, id] = m;
  let S = await get(`/digital/${id}/source`);
  const drafts = {}, had = {}; let contents = null, now = S.parti[0]?.percorso, turn = 0, later;
  const kinds = { testo: t('Testo'), stile: t('Stile') };
  const named = p => (p.titolo ? p.titolo + ' · ' : '') + last(p.percorso);
  put(el, h`<div data-sopra="/libro/${book}/file/${id}" class="testa"><div><h1>${t('Modifica EPUB')}</h1><p>${S.nome}<br>${t('Le modifiche vengono scritte in un file nuovo. L’originale viene conservato.')}<br>${t('La copertina si cambia nella scheda e si scrive nel file dalla pagina «Dati e strumenti».')}</p></div>
      <div class="azioni"><button type="button" class="b" id="controlla">${t('Controlla')}</button><button type="button" class="b p" id="salva" disabled>${t('Salva')}</button></div></div>
    <section class="sez officina"><div><div class="f"><label for="parte">${t('Parte del libro')}</label><select id="parte">${Object.entries(kinds).map(([k, l]) => h`<optgroup label="${l}">${S.parti.filter(p => p.tipo === k).map(p => h`<option value="${p.percorso}">${named(p)}</option>`)}</optgroup>`)}</select></div>
        <div class="f"><label for="sorgente">${t('Testo della parte')}</label><textarea id="sorgente" spellcheck="false" autocapitalize="off" autocomplete="off" wrap="soft"></textarea></div></div>
      <div><h2>${t('Anteprima')}</h2><div class="bozza"></div></div></section>
    <section class="sez"><h2>${t('Cerca e sostituisci')}</h2><form id="cambia" class="griglia">${field('cerca', t('Cerca'), '', { attrs: 'autocomplete="off" required' })}${field('nuovo', t('Sostituisci con'), '', { attrs: 'autocomplete="off"' })}
      <div class="azioni"><button class="b" value="qui">${t('Sostituisci in questa parte')}</button><button class="b" value="tutto">${t('Sostituisci in tutto il testo')}</button></div></form><p><small>${t('La ricerca distingue maiuscole e minuscole e riguarda solo le parole, non i comandi.')}</small></p></section>
    <section class="sez" id="voci"><h2>${t('Indice')}</h2></section>
    <section class="sez" id="problemi"><h2>${t('Controllo del libro')}</h2><div role="status"></div></section>`);
  const text = $('#sorgente', el), pick = $('#parte', el), box = $('.bozza', el);
  const body = () => ({ parti: drafts, ...contents ? { indice: contents } : {} });
  const touch = () => { const any = Object.keys(drafts).length || contents; $('#salva', el).disabled = !any; if (any) unsaved(el); else saved(); };
  const set = (p, s) => { if (s === had[p]) delete drafts[p]; else drafts[p] = s; touch(); };
  const say = list => put($('#problemi [role=status]', el), problems(list));
  const load = async p => had[p] ??= (await get(`/digital/${id}/source`, { p })).testo.replaceAll('\r\n', '\n').replaceAll('\r', '\n');
  // a style is seen on the last chapter that was open
  let chapter = S.parti.find(p => p.tipo === 'testo')?.percorso;
  const look = async () => {
    const me = ++turn;
    if (!chapter) return;
    try { const d = await api('POST', `/digital/${id}/preview`, { ...body(), percorso: chapter }); if (me === turn) await frameOf(box, id, d, '', t('Anteprima')); } catch (e) { if (me === turn) put(box, h`<p>${e.message}</p>`); }
  };
  const open = async (p, line) => {
    await load(p);
    now = p; pick.value = p; text.value = drafts[p] ?? had[p];
    if (S.parti.find(x => x.percorso === p).tipo === 'testo') chapter = p;
    if (line) { const at = text.value.split('\n').slice(0, line - 1).join('\n').length + (line > 1 ? 1 : 0), end = text.value.indexOf('\n', at); text.focus(); text.setSelectionRange(at, end < 0 ? text.value.length : end); text.scrollTop = (line - 3) * parseFloat(getComputedStyle(text).lineHeight); }
    await look();
  };
  pick.onchange = () => open(pick.value).catch(fail);
  text.oninput = () => { set(now, text.value); clearTimeout(later); later = setTimeout(look, 500); };

  // ---- the contents
  const list = () => contents ?? S.indice;
  const edit = f => { contents = structuredClone(list()); f(contents); touch(); };
  const index = () => {
    const chapters = S.parti.filter(p => p.capitolo);
    put($('#voci', el), h`<h2>${t('Indice')}</h2>${!S.con_indice ? h`<p>${t('Questo EPUB non contiene un indice da modificare.')}</p>` : h`<ul class="righe">${list().map((x, i) => h`<li data-i="${i}"><input value="${x.titolo}" aria-label="${t('Voce {n}', { n: count(i + 1) })}" style="margin-inline-start:${Math.min(x.livello, 4) * 24}px"><small>${x.percorso ? last(x.percorso) : t('Senza collegamento')}</small>
        <div class="azioni">${[['su', 'sopra', t('Sposta su'), i === 0], ['giu', 'sotto', t('Sposta giù'), i === list().length - 1], ['via', 'x', t('Togli'), false]].map(([k, ic, l, off]) => h`<button type="button" class="b q ico" data-v="${k}" aria-label="${l}: ${x.titolo}" title="${l}" ${off ? 'disabled' : ''}>${icon(ic)}</button>`)}</div></li>`)}</ul>
      <form id="aggiungi" class="griglia">${field('titolo', t('Titolo della voce'), '', { attrs: 'required autocomplete="off"' })}${field('percorso', t('Capitolo'), '', { options: chapters.map(p => [p.percorso, named(p)]) })}<div class="azioni"><button class="b">${t('Aggiungi una voce')}</button></div></form>`}`);
    $$('#voci input[aria-label]', el).forEach((x, i) => { x.onchange = () => { const v = x.value.trim(); if (!v) { x.value = list()[i].titolo; return; } edit(l => { l[i].titolo = v; }); }; });
    $$('[data-v]', el).forEach(b => { b.onclick = () => {
      const i = +b.closest('li').dataset.i, k = b.dataset.v, to = k === 'su' ? i - 1 : i + 1;
      edit(l => { if (k === 'via') l.splice(i, 1); else [l[i], l[to]] = [l[to], l[i]]; });
      index(); ($(`#voci [data-i="${k === 'via' ? Math.min(i, list().length - 1) : to}"] [data-v=${k}]:not(:disabled)`, el) ?? $('#voci input', el))?.focus();
    }; });
    $('#aggiungi', el)?.addEventListener('submit', e => { e.preventDefault(); const f = e.target; edit(l => l.push({ titolo: f.titolo.value.trim(), percorso: f.percorso.value, ancora: '', livello: 0 })); index(); $('#aggiungi input', el).focus(); });
  };

  // ---- everywhere at once: only between one command and the next, never inside one
  $('#cambia', el).onsubmit = async e => {
    e.preventDefault();
    const f = e.target, esc = s => s.replaceAll('&', '&amp;').replaceAll('<', '&lt;').replaceAll('>', '&gt;'), from = esc(f.cerca.value), to = esc(f.nuovo.value);
    const all = e.submitter?.value === 'tutto', where = all ? S.parti.filter(p => p.tipo === 'testo').map(p => p.percorso) : [now];
    if (all && !await sure(t('Sostituire in tutto il testo?'), t('Le modifiche si vedono qui prima di essere salvate.'), t('Sostituisci'))) return;
    let n = 0;
    try {
      for (const p of where) {
        const s = drafts[p] ?? await load(p), css = p !== now ? false : S.parti.find(x => x.percorso === p).tipo === 'stile';
        const swap = x => { const v = x.split(from); n += v.length - 1; return v.join(to); };
        const at = css ? 0 : Math.max(0, s.search(/<body[\s>]/i));
        set(p, css ? swap(s) : s.slice(0, at) + s.slice(at).split(/(<!--[^]*?-->|<(?:script|style)\b[^]*?<\/(?:script|style)\s*>|<(?:"[^"]*"|'[^']*'|[^'">])*>)/i).map((x, i) => i % 2 ? x : swap(x)).join(''));
      }
      text.value = drafts[now] ?? had[now];
      toast(n ? t('Sostituzioni: {n}', { n: count(n) }) : t('Nessun risultato.')); if (n) await look();
    } catch (x) { fail(x); }
  };
  el.onclick = e => { const b = e.target.closest('[data-apri]'); if (b && S.parti.some(p => p.percorso === b.dataset.apri)) open(b.dataset.apri, +b.dataset.riga).catch(fail); };
  $('#controlla', el).onclick = async () => { try { say((await api('POST', `/digital/${id}/check`, body())).problemi); $('#problemi', el).scrollIntoView({ block: 'nearest' }); } catch (e) { fail(e); } };
  $('#salva', el).onclick = async e => {
    const b = e.currentTarget, sent = { ...drafts }, listed = contents; b.disabled = true;
    try {
      S = await api('POST', `/digital/${id}/source`, { ...body(), impronta: S.impronta });
      // what was written while it was being saved is still to be saved
      for (const p in sent) { had[p] = sent[p]; if (drafts[p] === sent[p]) delete drafts[p]; }
      if (contents === listed) contents = null;
      touch(); say(S.problemi); index();
      toast(t('Salvato.'));
    } catch (x) {
      b.disabled = false; toast(x.message, true);
      if (x.data?.percorso) { say([{ percorso: x.data.percorso, ...x.data.problema }]); await open(x.data.percorso, x.data.problema.riga).catch(fail); }
    }
  };
  index(); say(S.problemi);
  // a frame opens only once the page is in its place
  if (now) setTimeout(() => open(now).catch(fail)); else $('.officina', el).hidden = true;
}
