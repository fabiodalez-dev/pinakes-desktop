// The kinds of items and the fields made at home: one page for both, reached from the settings.
import { $, $$, api, ask, checkbox, count, fail, field, get, h, icon, kindName, kindOptions, loadTypes, put, sure, t, toast, TYPES } from './lib.js';
import { render } from './app.js';

const WORDS = { scatola: 'Scatola', libri: 'Libri', foglio: 'Foglio', fumetto: 'Fumetto', disco: 'Disco', film: 'Film', cuffie: 'Cuffie', foto: 'Foto', pad: 'Videogioco', dado: 'Dado', bollo: 'Francobollo', moneta: 'Moneta', mappa: 'Mappa', attrezzo: 'Attrezzo', carte: 'Scatola d’archivio', pila: 'Pila', tag: 'Cartellino', cuore: 'Cuore', casa: 'Casa', matita: 'Matita' };
const SAID = { alta: 'Alta, come un libro', quadra: 'Quadrata, come un disco', larga: 'Larga, come una cartolina' };
const FAM = { isbn: 'ISBN', numero_pagine: 'Pagine', numero_catalogo: 'Numero di catalogo', paese: 'Paese', durata_minuti: 'Durata', interpreti: 'Interpreti', tracce: 'Tracce', sottotitoli: 'Sottotitoli', classificazione_eta: 'Età consigliata', codice_regione: 'Codice regione', piattaforma: 'Piattaforma', giocatori: 'Giocatori', personaggi: 'Personaggi', arco: 'Arco narrativo' };
const KIND = { testo: 'Testo', numero: 'Numero', data: 'Data', si_no: 'Sì o no', scelta: 'Scelta da un elenco' };
const options = l => Object.entries(l).map(([k, x]) => [k, t(x)]);

const kindDialog = x => ask({
  title: x ? t('Modifica') : t('Nuovo tipo'),
  body: h`${field('nome', t('Nome'), x?.nome, { attrs: 'required maxlength="60"', ph: t('Francobollo') })}<div class="griglia"><div>${field('icona', t('Disegno'), x?.icona ?? 'scatola', { options: options(WORDS) })}<span class="disegno"></span></div>${field('forma', t('Forma della copertina'), x?.forma ?? 'alta', { options: options(SAID) })}</div>
    <div role="group" aria-label="${t('Campi in più da mostrare')}"><p>${t('Campi in più da mostrare')}</p><div class="spunte">${Object.entries(FAM).map(([k, l]) => checkbox('m_' + k, t(l), x?.mostra.includes(k)))}</div></div>`,
  ready: d => { const s = $('[name=icona]', d), see = () => put($('.disegno', d), icon(s.value)); s.onchange = see; see(); },
  submit: v => api(x ? 'PUT' : 'POST', '/types' + (x ? '/' + x.codice : ''), { nome: v.nome, icona: v.icona, forma: v.forma, mostra: Object.keys(FAM).filter(k => v['m_' + k]) }),
});
const fieldDialog = x => ask({
  title: x ? t('Modifica') : t('Nuovo campo'),
  body: h`${field('nome', t('Nome'), x?.nome, { attrs: 'required maxlength="60"' })}<div class="griglia">${field('tipo', t('Che cosa contiene'), x?.tipo ?? 'testo', { options: options(KIND) })}${field('tipo_media', t('Per quali elementi'), x?.tipo_media, { options: [['', t('Tutti')], ...kindOptions()] })}</div>${field('scelte', t('Le scelte'), x?.scelte.join('\n'), { area: 1, help: t('Una per riga.') })}`,
  ready: d => { const s = $('[name=tipo]', d), see = () => { $('[name=scelte]', d).closest('.f').hidden = s.value !== 'scelta'; }; s.onchange = see; see(); },
  submit: v => api(x ? 'PUT' : 'POST', '/fields' + (x ? '/' + x.id : ''), { ...v, scelte: v.scelte.split('\n') }),
});
/** A kind with something in it goes only when its items have another one. */
async function removeKind(x) {
  const to = kindOptions().filter(([k]) => k !== x.codice), go = q => api('DELETE', `/types/${x.codice}${q}`);
  if (!await sure(t('Eliminare «{t}»?', { t: x.nome }), x.n ? t('Prima di eliminarlo occorre scegliere dove spostare i suoi elementi: {n}.', { n: count(x.n) }) : t('Non ha elementi.'), t('Elimina'))) return null;
  // the ones in the bin count too, and only the library knows them
  try { if (!x.n) return await go(''); } catch (e) { if (e.status !== 409) throw e; }
  return ask({ title: t('Dove spostare gli elementi?'), ok: t('Sposta ed elimina'), body: h`<p>${t('Contano anche quelli nel cestino. Quello che hai scritto resta.')}</p>${field('sposta', t('Nuovo tipo'), 'altro', { options: to })}`, submit: v => go('?sposta=' + encodeURIComponent(v.sposta)) });
}
export async function kinds(el) {
  const [{ items: all }, { items: own }] = await Promise.all([get('/types'), get('/fields')]);
  const tools = (k, x, name, more = '') => h`<div class="azioni" style="justify-content:flex-end">${more}<button type="button" class="b ico" data-${k}-mod="${x}" aria-label="${t('Modifica')}: ${name}">${icon('matita')}</button><button type="button" class="b ico" data-${k}-via="${x}" aria-label="${t('Elimina')}: ${name}">${icon('cestino')}</button></div>`;
  put(el, h`<div class="testa"><div><h1>${t('Tipi e campi')}</h1><p>${t('I tipi personalizzati funzionano come quelli predefiniti: filtri, etichette, prestiti ed esportazione.')}</p></div></div>
    <section id="tipi"><div class="testa"><h2>${t('Tipi di elementi')}</h2><button type="button" class="b p">${icon('piu')}${t('Nuovo tipo')}</button></div>
      <div class="tabw"><table class="tab"><thead><tr><th>${t('Nome')}</th><th class="num">${t('Elementi')}</th><th><span class="sr">${t('Azioni')}</span></th></tr></thead><tbody>${all.map(x => h`<tr><td><a href="#/libri?media=${x.codice}">${icon(x.icona)} ${kindName(x.codice)}</a></td><td class="num">${count(x.n)}</td><td>${x.di_serie ? '' : tools('tipo', x.codice, x.nome)}</td></tr>`)}</tbody></table></div></section>
    <section class="sez" id="miei"><div class="testa"><h2>${t('Campi')}</h2><button type="button" class="b p">${icon('piu')}${t('Nuovo campo')}</button></div>
      ${own.length ? h`<div class="tabw"><table class="tab"><thead><tr><th>${t('Nome')}</th><th>${t('Che cosa contiene')}</th><th>${t('Per quali elementi')}</th><th class="num">${t('Compilati')}</th><th><span class="sr">${t('Azioni')}</span></th></tr></thead><tbody>${own.map((x, i) => h`<tr><td>${x.nome}</td><td>${t(KIND[x.tipo])}${x.scelte.length ? h`<br><small>${x.scelte.slice(0, 8).join(', ')}${x.scelte.length > 8 ? '…' : ''}</small>` : ''}</td><td>${x.tipo_media ? kindName(x.tipo_media) : t('Tutti')}</td><td class="num">${count(x.n)}</td><td>${tools('campo', x.id, x.nome, i ? h`<button type="button" class="b ico" data-sopra="${i}" aria-label="${t('Sposta su')}: ${x.nome}">${icon('sopra')}</button>` : '')}</td></tr>`)}</tbody></table></div>` : h`<p>${t('Nessun campo personalizzato. I campi aggiunti si possono compilare, filtrare, ordinare ed esportare.')}</p>`}</section>`);
  const after = async r => { if (!r) return; await loadTypes(); toast(t('Salvato.')); render(); };
  const run = f => () => Promise.resolve(f()).then(after).catch(fail);
  $('#tipi .testa button', el).onclick = run(() => kindDialog());
  $('#miei .testa button', el).onclick = run(() => fieldDialog());
  $$('[data-tipo-mod]', el).forEach(b => { b.onclick = run(() => kindDialog(TYPES[b.dataset.tipoMod])); });
  $$('[data-tipo-via]', el).forEach(b => { b.onclick = run(() => removeKind(all.find(x => x.codice === b.dataset.tipoVia))); });
  $$('[data-campo-mod]', el).forEach(b => { b.onclick = run(() => fieldDialog(own.find(x => x.id == b.dataset.campoMod))); });
  $$('[data-campo-via]', el).forEach(b => {
    const x = own.find(y => y.id == b.dataset.campoVia);
    b.onclick = run(async () => await sure(t('Eliminare «{t}»?', { t: x.nome }), x.n ? t('Vengono eliminati anche i dati inseriti nel campo. Elementi interessati: {n}.', { n: count(x.n) }) : t('Non ci hai ancora scritto niente.'), t('Elimina')) && api('DELETE', `/fields/${x.id}`));
  });
  $$('[data-sopra]', el).forEach(b => { const i = +b.dataset.sopra; b.onclick = run(() => { const ids = own.map(x => x.id); [ids[i - 1], ids[i]] = [ids[i], ids[i - 1]]; return api('PUT', '/fields/order', { ids }); }); });
}
