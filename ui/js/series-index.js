// The catalogue can read a saved index offline. Only the computer requests an update.
import { $, api, ask, count, day, fail, field, h, icon, inside, openLink, put, sure, t, toast } from './lib.js';
import { render } from './app.js';

const path = x => '/series/' + x.id + '/index';
const checked = new Set();
const key = x => [x.id, x.nome, x.libri, x.volumi].join('|');
const eligible = x => !inside.is && !x.online && !x.scollegato && !x.indice_volumi && x.in_casa;
const reason = r => r.disattivato ? t('Verifica i servizi attivi nelle impostazioni.') : r.errori?.length ? t('Servizi non disponibili: {l}', { l: r.errori.join(', ') }) : t('Nessun indice numerato trovato.');
const stats = x => t('Volumi indicizzati: {n}', { n: count(x.numero) });

export function onlineInfo(x, look) {
  const o = x.online;
  let desc = x.descrizione || o?.descrizione || '';
  // An introduction can end just before a quotation omitted by the source.
  if (!x.descrizione && o?.pagina && desc.endsWith(':') && desc.includes('. ')) desc = desc.slice(0, desc.lastIndexOf('. ') + 1);
  const end = desc.length > 320 ? desc.slice(0, 320).search(/[.!?](?=\s)/u) + 1 : 0;
  const cut = desc.length <= 320 ? desc.length : end || desc.slice(0, 300).replace(/\s+\S*$/u, '').length;
  return h`${desc ? h`<p class="testo sinossi-serie">${desc.slice(0, cut)}${cut < desc.length ? h`<span data-resto hidden>${desc.slice(cut)}</span>${end ? '' : h`<span data-punti>…</span>`} <button type="button" class="link" data-sinossi aria-expanded="false">${t('Mostra tutto')}</button>` : ''}</p>` : ''}
    <div class="indice-online">
      ${o ? h`<div><button type="button" class="link" data-fonte-indice>${o.fonte} ${icon('rete')}</button> · ${stats(o)} · ${day(o.aggiornato)}
        ${!x.descrizione && o.pagina ? h` · <button type="button" class="link" data-voce>Wikipedia · CC BY-SA 4.0</button>` : ''}</div>` : ''}
      ${!look && !inside.is ? h`<div class="azioni"><button class="b" type="button" data-indice>${icon('rete')}${o ? t('Aggiorna indice') : t('Cerca indice online')}</button>
        ${o ? h`<button class="link" type="button" data-scollega>${t('Scollega indice')}</button>` : ''}</div>` : ''}
      <span role="status" hidden></span>
    </div>`;
}

function source(o) {
  return o.fonte === 'Wikidata' ? 'https://www.wikidata.org/wiki/' + o.codice : 'https://openlibrary.org/series/' + o.codice;
}

async function review(x, initial) {
  let answer = initial, generation = 0;
  const chosen = await ask({
    title: t('Indice dei volumi'), ok: t('Usa questo indice'),
    body: h`<div class="cerca-indice">${field('q', t('Nome della collana'), x.nome, { attrs: 'maxlength="200"' })}<button type="button" class="b" data-cerca>${t('Cerca')}</button></div>
      <p role="status"></p><div data-proposte></div><div data-elenco></div>`,
    ready: d => {
      const status = $('[role=status]', d), find = $('[data-cerca]', d), box = $('[data-proposte]', d), detail = $('[data-elenco]', d), save = $('.azioni .p', d);
      d.classList.add('scegli-indice');
      const display = i => {
        const { indice, coincidenze, conflitti, ambiguo, editore_diverso } = answer.items[i];
        const rows = Object.entries(indice.titoli);
        put(detail, h`<p><button class="link" type="button" data-visita>${indice.fonte} · ${indice.codice}</button> · ${t('Corrispondenze: {n}', { n: count(coincidenze.length) })}</p>
          ${indice.descrizione ? h`<p class="assaggio-indice">${indice.descrizione}</p>` : ''}
          ${conflitti.length ? h`<p class="attenzione-indice">${t('Titoli diversi ai numeri {l}.', { l: conflitti.join(', ') })}</p>` : ''}
          ${editore_diverso ? h`<p>${t('L’editore non coincide.')}</p>` : ''}
          ${ambiguo ? h`<p>${t('Numeri ambigui esclusi: {n}', { n: count(ambiguo) })}</p>` : ''}
          <ol>${rows.map(([n, title]) => h`<li><span>${n}</span><b>${title}</b>${coincidenze.includes(+n) ? h`<small>${t('In casa')}</small>` : ''}</li>`)}</ol>
          <p>${t('Le correzioni e le esclusioni manuali restano valide.')}</p>`);
        $('[data-visita]', detail).onclick = () => openLink(source(indice));
        save.disabled = false;
      };
      const search = async cached => {
        const turn = ++generation;
        save.disabled = true;
        put(box, ''); put(detail, '');
        status.textContent = t('Ricerca in corso…');
        try {
          const result = cached || await api('POST', path(x), { q: $('[name=q]', d).value });
          if (turn !== generation || !d.open) return;
          answer = result;
          status.textContent = !result.items?.length || result.errori.length ? reason(result) : '';
          if (!result.items?.length) return;
          put(box, field('scelta', t('Fonte'), '0', { options: result.items.map(({ indice }, i) => [String(i), [indice.nome, indice.fonte, stats({ numero: Object.keys(indice.titoli).length })].join(' · ')]) }));
          $('select', box).onchange = e => display(+e.target.value);
          display(0);
        } catch (e) { if (turn === generation) status.textContent = e.message; }
      };
      find.onclick = () => search();
      $('[name=q]', d).oninput = () => { generation++; save.disabled = true; put(detail, ''); put(box, ''); status.textContent = ''; };
      $('[name=q]', d).onkeydown = e => { if (e.key === 'Enter') { e.preventDefault(); search(); } };
      search(initial);
    },
    submit: v => api('PUT', path(x), { versione: answer.versione, indice: answer.items[v.scelta].indice }),
  });
  if (chosen) { toast(t('Salvato.')); await render(); }
}

export function wireIndex(el, x, look) {
  const status = $('.indice-online [role=status]', el), btn = $('[data-indice]', el);
  const expand = $('[data-sinossi]', el);
  if (expand) expand.onclick = () => {
    const rest = $('[data-resto]', el), dots = $('[data-punti]', el);
    rest.hidden = !rest.hidden;
    if (dots) dots.hidden = !rest.hidden;
    expand.setAttribute('aria-expanded', String(!rest.hidden));
    expand.textContent = rest.hidden ? t('Mostra tutto') : t('Nascondi');
  };
  let result;
  $('[data-fonte-indice]', el)?.addEventListener('click', () => openLink(source(x.online)));
  $('[data-voce]', el)?.addEventListener('click', () => openLink(x.online.pagina));
  if (btn) btn.onclick = () => review(x, result);
  $('[data-scollega]', el)?.addEventListener('click', async () => {
    if (!await sure(t('Scollega indice'), t('L’indice online verrà rimosso. I libri e le correzioni manuali resteranno nella biblioteca.'), t('Scollega indice'))) return;
    try {
      await api('PUT', path(x), { versione: [x.nome, x.volumi, x.indice_volumi, x.indice_online], scollega: true });
      await render();
    } catch (e) { fail(e); }
  });
  if (!eligible(x) || checked.has(key(x)) || !el.current()) return;
  checked.add(key(x));
  if (btn) btn.disabled = true;
  status.hidden = false;
  status.textContent = t('Ricerca dell’indice in corso…');
  api('POST', path(x), { automatico: true }).then(r => {
    if (r.disattivato || r.errori?.length) checked.delete(key(x));
    if (!el.current()) return;
    if (r.salvato) return render();
    if (r.disattivato || look && !r.items.length) { status.hidden = true; return; }
    result = r;
    if (r.items.length && btn) btn.textContent = t('Verifica indice');
    status.textContent = r.items.length ? t('Verifica la corrispondenza in Gestisci.') : reason(r);
  }).catch(e => { status.textContent = e.message; checked.delete(key(x)); }).finally(() => { if (btn) btn.disabled = false; });
}

export const batchButton = items => items.some(eligible) ? h`<button type="button" class="b" id="indici">${icon('rete')}${t('Cerca tutti gli indici')}</button>` : '';

export function wireBatch(el, items) {
  const start = $('#indici', el);
  if (!start) return;
  start.onclick = async () => {
    const queue = items.filter(eligible);
    const d = document.createElement('dialog');
    d.setAttribute('aria-labelledby', 'titolo-indici');
    put(d, h`<h2 id="titolo-indici">${t('Indici delle collane')}</h2>
      <p>${t('Verranno cercate solo le collane senza indice. Le corrispondenze dubbie richiedono una verifica.')}</p>
      <progress value="0" max="${queue.length}" aria-labelledby="titolo-indici"></progress>
      <p role="status"></p><ul class="esiti-indici"></ul><div class="azioni"><button class="b">${t('Interrompi')}</button></div>`);
    document.body.append(d);
    let countSaved = 0;
    const stop = $('button', d), status = $('[role=status]', d);
    stop.onclick = () => d.close();
    d.onclose = () => { d.remove(); if (el.current()) render(); };
    d.showModal();
    for (const [i, x] of queue.entries()) {
      if (!d.open || !el.current()) break;
      status.textContent = t('{n} di {m}', { n: i + 1, m: queue.length }) + ' · ' + x.nome;
      let state;
      try {
        const r = await api('POST', path(x), { automatico: true });
        if (r.disattivato) { status.textContent = reason(r); break; }
        if (r.salvato) countSaved++;
        else state = r.items.length ? t('Verifica indice') : reason(r);
      } catch (e) { state = e.message; }
      $('progress', d).value = i + 1;
      if (state) {
        const row = put(document.createElement('li'), h`<a href="#/serie/${x.id}">${x.nome}</a> · ${state}`);
        $('a', row).onclick = () => d.close();
        $('ul', d).append(row);
      }
      status.textContent = t('Indici salvati: {n}', { n: count(countSaved) });
    }
    stop.textContent = t('Chiudi');
  };
}
