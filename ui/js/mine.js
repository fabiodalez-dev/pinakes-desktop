// What somebody adds of their own to an item: tags, fields made at home, files.
import { $, $$, api, ask, count, day, fail, field, get, h, icon, native, openAttachment, save, sure, t, toast, upload } from './lib.js';

// ---- tags ------------------------------------------------------------------
const WORDS = { grigio: 'Grigio', rosso: 'Rosso', arancio: 'Arancio', giallo: 'Giallo', verde: 'Verde', azzurro: 'Azzurro', blu: 'Blu', viola: 'Viola', rosa: 'Rosa' };
export const tagName = x => h`<span class="tag ${x.colore}">${x.nome}</span>`;
export const tagChips = (l, to) => h`<div class="chips">${l.map(x => h`<a class="chip" href="${to(x)}">${tagName(x)}</a>`)}</div>`;
export const tagForm = x => h`${field('nome', t('Nome'), x?.nome, { attrs: 'required maxlength="60"' })}${field('colore', t('Colore'), x?.colore ?? 'grigio', { options: Object.entries(WORDS).map(([k, l]) => [k, t(l)]) })}`;
/** Under the title of an item: its tags, and the way to change them. */
export const tagLine = b => h`<div class="chips" id="tag">${b.tag.map(x => h`<a class="chip" href="#/libri?tag=${x.id}">${tagName(x)}</a>`)}<button type="button" class="link">${b.tag.length ? t('Cambia i tag') : t('Metti un tag')}</button></div>`;
/** Ticks the tags of an item (`now`: the ones it has), or puts and takes some on many items at once. */
export async function tagDialog(ids, now) {
  const { items } = await get('/tags');
  return ask({
    title: now ? t('Tag') : t('Tag degli elementi scelti'),
    body: h`${now || !items.length ? '' : field('cosa', t('Azione'), 'metti', { options: [['metti', t('Aggiungi i tag selezionati')], ['togli', t('Rimuovi i tag selezionati')]] })}${items.length ? h`<div class="spunte">${items.map(x => h`<label class="check"><input type="checkbox" name="t${x.id}" ${now?.some(y => y.id === x.id) ? h`checked` : ''}> ${tagName(x)}</label>`)}</div>` : ''}${field('nuovo', t('Un tag nuovo'), '', { attrs: 'maxlength="60"' })}`,
    submit: async v => {
      const on = items.filter(x => v['t' + x.id]).map(x => x.id), fresh = v.nuovo.trim();
      if (now) return api('PUT', `/books/${ids[0]}/tags`, { tag: [...on, ...(fresh ? [fresh] : [])] });
      if (v.cosa === 'togli' ? !on.length : !on.length && !fresh) throw new Error(t('Scegli almeno un tag.'));
      return api('POST', '/books/bulk', { ids, ...(v.cosa === 'togli' ? { togli_tag: on } : { aggiungi_tag: [...on, ...(fresh ? [fresh] : [])] }) });
    },
  });
}

// ---- fields made at home -----------------------------------------------------
const KIND = { numero: { attrs: 'inputmode="decimal"' }, data: { type: 'date' } };
const yesNo = none => [['', none], ['1', t('Sì')], ['0', t('No')]];
const said = (f, v) => f.tipo === 'data' ? day(v) : f.tipo === 'si_no' ? (+v ? t('Sì') : t('No')) : typeof v === 'number' ? count(v) : v;
/** Name and value of the fields that an item has filled in. */
export async function ownRows(b) {
  if (!b.campi || !Object.keys(b.campi).length) return [];
  return (await get('/fields')).items.filter(f => f.id in b.campi).map(f => [f.nome, f.tipo === 'testo' ? h`<span class="testo">${b.campi[f.id]}</span>` : said(f, b.campi[f.id])]);
}
/** The fields in the form of an item; which ones are seen depends on its kind. */
export const ownInputs = (own, b) => own.length ? h`<fieldset id="campi"><legend>${t('Campi personali')}</legend><div class="griglia">${own.map(f => {
  const v = b.campi?.[f.id], name = 'campo_' + f.id;
  if (f.tipo === 'si_no') return field(name, f.nome, v, { options: yesNo(t('Non detto')) });
  // a choice that is no longer in the list stays on the item that has it
  if (f.tipo === 'scelta') return field(name, f.nome, v, { options: [['', t('Nessuna')], ...[...new Set([...f.scelte, ...(v ? [v] : [])])].map(x => [x, x])] });
  return field(name, f.nome, v, KIND[f.tipo]);
})}</div></fieldset>` : '';
export function ownBox(form, own, kind) {
  if (!own.length) return;
  let any = false;
  own.forEach(f => { const i = form.elements['campo_' + f.id], on = !f.tipo_media || f.tipo_media === kind || !!i.value; i.closest('.f').hidden = !on; any ||= on; });
  $('#campi', form).hidden = !any;
}
/** Takes them out of the values of the form, as the library wants them. */
export const ownValues = (v, own) => Object.fromEntries(own.map(f => { const x = v['campo_' + f.id]; delete v['campo_' + f.id]; return [f.id, x]; }));
/** The same fields among the filters of a list: the inputs, the names in use, and how to say each one. */
export function ownFilters(own, p) {
  const l = own.flatMap(f => {
    const k = 'campo_' + f.id;
    if (f.tipo === 'numero' || f.tipo === 'data') return [[k + '_da', t('{n}, da', { n: f.nome }), f], [k + '_a', t('{n}, fino a', { n: f.nome }), f]];
    return [[k, f.nome, f]];
  });
  const inputs = l.map(([k, name, f]) => field(k, name, p[k], f.tipo === 'si_no' ? { options: yesNo(t('Tutti')) } : f.tipo === 'scelta' ? { options: [['', t('Tutti')], ...f.scelte.map(x => [x, x])] } : KIND[f.tipo]));
  return { keys: l.map(x => x[0]), inputs, said: Object.fromEntries(l.map(([k, name, f]) => [k, v => `${name}: ${said(f, v)}`])) };
}

// ---- files -------------------------------------------------------------------
const size = n => n < 1024 ? t('{n} byte', { n: count(n) }) : n < 1048576 ? `${count(Math.round(n / 1024))} KB` : `${count(Math.round(n / 104857.6) / 10)} MB`;
/** A file is opened or saved only by who asks for it, one at a time. */
export const attachments = (b, more) => !b.documenti?.length ? '' : h`<ul class="righe">${b.documenti.map(f => h`<li><div><b>${f.nome}</b><br><small>${size(f.dimensione)} · ${day(f.quando)}</small></div><div class="azioni">${native && f.apribile ? h`<button type="button" class="b" data-doc-apri="${f.id}" aria-label="${t('Apri')}: ${f.nome}">${t('Apri')}</button>` : ''}<button type="button" class="b ico" data-doc-salva="${f.id}" aria-label="${t('Salva una copia')}: ${f.nome}" title="${t('Salva una copia')}">${icon('file')}</button>${more?.(f) ?? ''}</div></li>`)}</ul>`;
const tools = f => h`<button type="button" class="b ico" data-doc-nome="${f.id}" aria-label="${t('Cambia nome')}: ${f.nome}">${icon('matita')}</button><button type="button" class="b ico" data-doc-togli="${f.id}" aria-label="${t('Elimina')}: ${f.nome}">${icon('cestino')}</button>`;
export const attachSection = b => h`<section class="blocco" id="allegati"><div class="testa"><h2>${t('Allegati')}</h2><label class="b">${icon('piu')}${t('Aggiungi un file')}<input type="file" class="sr" multiple></label></div>${b.documenti.length ? attachments(b, tools) : h`<p>${t('Scontrini, libretti, scansioni: restano nella cartella della biblioteca e nella copia completa.')}</p>`}</section>`;
export function wireAttachments(el, b, redraw) {
  const on = (k, f) => $$(`[data-doc-${k}]`, el).forEach(x => { const d = b.documenti.find(y => y.id == Object.values(x.dataset)[0]); x.onclick = () => f(d); });
  on('apri', f => openAttachment(f.id).catch(fail));
  on('salva', f => save(`/attachments/${f.id}`).catch(fail));
  on('nome', async f => { if (await ask({ title: t('Nome del file'), body: field('nome', t('Nome'), f.nome), submit: v => api('PUT', `/attachments/${f.id}`, v) })) redraw(); });
  on('togli', async f => { if (await sure(t('Eliminare «{t}»?', { t: f.nome }), t('Il file sparisce da questa scheda.'), t('Elimina'))) api('DELETE', `/attachments/${f.id}`).then(redraw, fail); });
  $('#allegati input', el)?.addEventListener('change', async e => {
    const wrong = []; let n = 0;
    for (const f of e.target.files) { try { await upload(`/books/${b.id}/attachments?` + new URLSearchParams({ nome: f.name }), f); n++; } catch (x) { wrong.push(`${f.name}: ${x.message}`); } }
    if (wrong.length) toast(wrong.join(' '), true);
    if (n) { toast(n === 1 ? t('File aggiunto.') : t('File aggiunti: {n}', { n: count(n) })); redraw(); }
  });
}
