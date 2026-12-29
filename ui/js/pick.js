// A box with the choices of one filter and how many items each would give: short lists come with the page, long ones when it is opened.
import { $, $$, count, fail, get, h, icon, put, rtl, t } from './lib.js';

const rows = (k, list, on) => list.map(([id, label, n, over]) => h`<li><button type="button" data-k="${k}" data-v="${id}" aria-pressed="${String(String(id) === on)}"><span>${over ? h`<small>${over}</small>` : ''}${label}</span>${n == null ? '' : h`<b>${count(n)}</b>`}</button></li>`);
export const pickBox = (k, label, on, list) => h`<details class="tendina" data-f="${k}"><summary class="${on ? 'on' : ''}">${label}${on ? h`<span class="sr">, ${t('Filtro attivo')}</span>` : ''}${icon('sotto')}</summary><div>${list ? '' : h`<label class="cerca">${icon('cerca')}<span class="sr">${t('Cerca nell’elenco')}</span><input type="search" placeholder="${t('Cerca nell’elenco')}"></label>`}<ul>${list ? rows(k, list, on) : ''}</ul></div></details>`;

/** `asked`: the filters of the page; `now`: the ones in the address, which may already be others; `choose` gets '' for a choice taken back. */
export function wirePicks(el, { asked, now, choose }) {
  const boxes = $$('.tendina', el), fill = async (d, nome) => {
    const k = d.dataset.f, r = await get('/overview/' + k, { ...asked, nome });
    if (!d.isConnected || $('input', d).value.trim() !== nome) return;
    put($('ul', d), r.items.length ? h`${rows(k, r.items.map(x => [x.id, x.pseudonimo ? `${x.pseudonimo} (${x.nome})` : x.nome, x.n, x.sopra]), asked[k])}${r.total > r.items.length ? h`<li class="nota">${t('Altri {n}: scrivi per trovarli.', { n: count(r.total - r.items.length) })}</li>` : ''}` : h`<li class="nota">${t('Nessuna voce.')}</li>`);
  };
  // one box open at a time; Esc or a click elsewhere closes it
  const shut = () => boxes.forEach(b => { b.open = false; });
  boxes.forEach(d => {
    const input = $('input', d);
    d.ontoggle = () => {
      if (!d.open) return;
      boxes.forEach(b => { if (b !== d) b.open = false; });
      // it never goes past the edge of the window
      const panel = $('summary + div', d);
      const r = d.getBoundingClientRect(), wide = document.documentElement.clientWidth;
      panel.style.insetInlineStart = Math.min(0, wide - 16 - (rtl() ? wide - r.right : r.left) - panel.offsetWidth) + 'px';
      // the arrows may already have gone into the list; one already there is still right: any choice draws the page again
      if (input) { if (!$('ul', d).contains(document.activeElement)) input.focus(); if (!$('li', d)) fill(d, input.value.trim()).catch(fail); }
    };
    let wait;
    if (input) input.oninput = () => { clearTimeout(wait); wait = setTimeout(() => fill(d, input.value.trim()).catch(fail), 150); };
    d.onkeydown = e => {
      if (e.key === 'Escape') { e.preventDefault(); d.open = false; $('summary', d).focus(); }
      const list = $$('li button', d), i = list.indexOf(document.activeElement);
      if (e.key === 'ArrowDown' || e.key === 'ArrowUp') { e.preventDefault(); d.open = true; const n = i + (e.key === 'ArrowDown' ? 1 : -1); (n < 0 ? input ?? $('summary', d) : list[Math.min(n, list.length - 1)])?.focus(); }
    };
    d.onclick = e => {
      const b = e.target.closest('[data-k]');
      if (!b) return;
      d.open = false;
      choose(b.dataset.k, b.dataset.v === now()[b.dataset.k] ? '' : b.dataset.v);
    };
  });
  el.addEventListener('click', e => { if (!e.target.closest('.tendina')) shut(); });
}
