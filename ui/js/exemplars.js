// The single copies of an item: shown one by one only when there is more than one, or something to say of it.
import { $, $$, api, ask, day, fail, field, get, h, icon, money, shelf, sure, t, toast } from './lib.js';
import { render } from './app.js';
import { labelDialog } from './books.js';
import { lendDialog } from './rest.js';
import { suggestCondition } from './diary.js';

// where a copy stands: the names of the shelf come with it
const place = k => shelf(k.scaffale_ || {});
const WEAR = { danneggiata: 'Danneggiata', persa: 'Persa' };
export const copyName = k => t('Copia {n}', { n: k.numero });
export const copyState = k => k.prestito ? h`<span class="stato fuori">${k.persona ? t('Da {p}', { p: k.persona }) : t('In prestito')}</span>` : k.stato ? h`<span class="stato ${k.stato === 'persa' ? 'scaduto' : 'fuori'}">${t(WEAR[k.stato])}</span>` : h`<span class="stato letto">${t('In casa')}</span>`;
/** The copies of an item as rows; the one with nothing of its own says where the first one is. */
export function copySection(b) {
  if (b.is_desiderata) return '';
  const l = b.esemplari, many = l.length > 1 || l[0]?.etichetta || l[0]?.nota || l[0]?.stato;
  return h`<section class="blocco" id="copie-mie"><div class="testa"><h2>${t('Le mie copie')}</h2><button type="button" class="b" data-nuova-copia>${icon('piu')}${t('Aggiungi una copia')}</button></div>
    ${many ? h`<ul class="righe">${l.map(k => h`<li><div><b>${copyName(k)}</b> ${copyState(k)}<br><small>${[k.etichetta || k.codice, place(k), k.condizione, k.proprietario && t('di {p}', { p: k.proprietario }), money(k.prezzo), day(k.data_acquisizione)].filter(Boolean).join(' · ')}</small>${k.nota ? h`<p class="testo">${k.nota}</p>` : ''}</div>
      <div class="azioni">${k.prestito || k.stato === 'persa' || b.non_prestare ? '' : h`<button type="button" class="b ico" data-presta-copia="${k.id}" aria-label="${t('Presta')}: ${copyName(k)}">${icon('mano')}</button>`}<button type="button" class="b ico" data-etic-copia="${k.id}" aria-label="${t('Etichetta')}: ${copyName(k)}">${icon('tag')}</button><button type="button" class="b ico" data-mod-copia="${k.id}" aria-label="${t('Modifica')}: ${copyName(k)}">${icon('matita')}</button>${l.length > 1 ? h`<button type="button" class="b ico" data-del-copia="${k.id}" aria-label="${t('Elimina')}: ${copyName(k)}">${icon('cestino')}</button>` : ''}</div></li>`)}</ul>`
    : h`<p>${t('Ne hai una sola.')} <button type="button" class="link" data-mod-copia="${l[0]?.id}">${t('Segnala danneggiata o persa, o dalle un codice')}</button></p>`}</section>`;
}
async function copyDialog(b, k) {
  const { items } = await get('/shelves'), first = k?.prima;
  return ask({
    title: k ? copyName(k) : t('Aggiungi una copia'),
    body: h`${field('stato', t('Com’è'), k?.stato, { options: [['', t('A posto')], ...Object.entries(WEAR).map(([v, l]) => [v, t(l)])] })}${field('posizione_id', t('Posizione'), first ? k.posizione_id : k?.propria ? k.posizione_id : '', { options: [['', first ? t('Nessuna') : t('Insieme alla prima')], ...items.map(s => [s.id, shelf(s)])] })}
      <div class="griglia">${field('condizione', t('Condizioni'), k?.condizione, { sugg: 1 })}${field('proprietario', t('Di chi è'), k?.proprietario)}${field('prezzo', t('Prezzo'), k?.prezzo, { attrs: 'inputmode="decimal"' })}${field('data_acquisizione', t('Acquistato il'), k?.data_acquisizione, { type: 'date' })}</div>
      ${field('etichetta', t('Codice scritto sulla copia'), k?.etichetta, { scan: 1, attrs: 'maxlength="40" spellcheck="false"', help: t('Codice già presente sull’oggetto: è usato nella ricerca e stampato sull’etichetta.') })}${field('nota', t('Nota'), k?.nota, { area: 1 })}`,
    ready: d => suggestCondition($('[name=condizione]', d)),
    submit: v => { v.posizione_id = v.posizione_id ? +v.posizione_id : null; return api(k ? 'PUT' : 'POST', k ? `/exemplars/${k.id}` : `/books/${b.id}/exemplars`, v); },
  });
}
export function wireCopies(el, b) {
  const of = (k, f) => $$(`[data-${k}-copia]`, el).forEach(x => x.onclick = async () => { try { if (await f(b.esemplari.find(e => e.id == x.getAttribute(`data-${k}-copia`)))) render(); } catch (e) { fail(e); } });
  $('[data-nuova-copia]', el)?.addEventListener('click', async () => { try { if (await copyDialog(b)) { toast(t('Copia aggiunta.')); render(); } } catch (e) { fail(e); } });
  of('mod', async k => { const r = await copyDialog(b, k); if (r) toast(t('Salvato.')); return r; });
  of('presta', k => lendDialog(b, k.id));
  of('etic', k => { labelDialog({ ids: [b.id], copia: k.id }); });
  of('del', async k => { if (!await sure(t('Eliminare questa copia?'), t('Le altre restano, con il loro numero.'), t('Elimina'))) return false; await api('DELETE', `/exemplars/${k.id}`); toast(t('Eliminato.')); return true; });
}
/** The choice of the copy to lend, only when there is a choice. */
export const copyChoice = (b, chosen) => {
  const free = b.esemplari?.filter(k => !k.prestito && k.stato !== 'persa') ?? [];
  return b.esemplari?.length > 1 ? field('copia_id', t('Quale copia'), chosen ?? '', { options: [['', t('Una qualsiasi')], ...free.map(k => [k.id, [copyName(k), k.stato && t(WEAR[k.stato]), k.condizione, place(k)].filter(Boolean).join(' · ')])] }) : '';
};
