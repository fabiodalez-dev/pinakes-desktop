'use strict';
const W = JSON.parse(document.getElementById('parole').textContent), $ = s => document.querySelector(s), KEY = 'pinakes-in-tasca';
const fold = s => s.normalize('NFD').replace(/[\u0300-\u036f]/g, '').toLowerCase().replace(/ß/g, 'ss').replace(/ø/g, 'o').replace(/æ/g, 'ae').replace(/[’`]/g, "'");
const all = [...document.querySelectorAll('#tutti li')].map(li => ({ li, k: fold(li.textContent) }));
let mine = [], keeps = true;
try { mine = JSON.parse(localStorage.getItem(KEY)) || []; } catch { keeps = false; }
const el = (n, text, o) => Object.assign(document.createElement(n), { textContent: text }, o);

function save() {
  try { localStorage.setItem(KEY, JSON.stringify(mine)); } catch { keeps = false; }
  const box = $('#trovati');
  box.hidden = !mine.length; $('#persi').hidden = keeps; $('#persi').textContent = W.lost;
  box.querySelector('ul').replaceChildren(...mine.map((x, i) => {
    const li = el('li', ''), off = el('button', W.off, { type: 'button' }), done = el('button', x.p ? W.wish : W.bought, { type: 'button' });
    off.onclick = () => { mine.splice(i, 1); save(); };
    done.onclick = () => { x.p = x.p ? 0 : 1; save(); };
    li.append(el('b', x.t || x.c), el('span', x.a || ''), el('em', x.p ? W.bought : W.wish), document.createElement('br'), ...(x.i ? [] : [done]), off);
    return li;
  }));
  // what is here goes in the part of the address that is never sent: the library at home asks before adding anything
  const to = $('#casa'); to.hidden = !W.home;
  if (W.home) to.href = W.home + '#/catalogo/tasca?d=' + encodeURIComponent(JSON.stringify(mine));
}
/** A title, or the code on the back. */
const code = q => { const c = q.replace(/[\s-]/g, ''); return /^(\d{9}[\dXx]|\d{12,13})$/.test(c) ? c : ''; };
function search() {
  const q = $('input').value.trim(), want = fold(code(q) || q).split(/\s+/).filter(Boolean);
  let n = 0;
  for (const x of all) { const yes = want.every(w => x.k.includes(w)); x.li.hidden = !yes; n += yes; }
  $('#n').textContent = !q ? '' : n ? W.found.replace('{n}', n) : W.nothing;
  const more = $('#piu'); more.hidden = !q; more.textContent = W.add.replace('{t}', q);
}
$('input').oninput = search;
$('#piu').onclick = () => { const q = $('input').value.trim().slice(0, 300), c = code(q); if (!q || mine.length >= 200) return; mine.push(c ? { c } : { t: q }); $('input').value = ''; search(); save(); };
$('#copia').onclick = async () => {
  const text = mine.map(x => [x.t || '', x.a || '', x.c || '', x.p ? W.bought : W.wish].join(' | ')).join('\n');
  try { await navigator.clipboard.writeText(text); } catch { const a = el('textarea', text); document.body.append(a); a.select(); document.execCommand('copy'); a.remove(); }
  $('#n').textContent = W.copied;
};
$('#svuota').onclick = () => { if (confirm(W.clear)) { mine = []; save(); } };
// a wanted title that has been found: one press writes it down as bought
document.querySelectorAll('#tutti li[data-d]').forEach(li => {
  const b = el('button', W.bought, { type: 'button' });
  b.onclick = () => { const i = +li.dataset.i; if (!mine.some(x => x.i === i)) mine.push({ i, t: li.querySelector('b').textContent, a: li.querySelector('span').textContent, p: 1 }); save(); scrollTo(0, 0); };
  li.append(document.createElement('br'), b);
});
$('#cerca').hidden = false; save();
