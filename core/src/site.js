'use strict';
const $ = s => document.querySelector(s);
const fold = s => s.normalize('NFD').replace(/[\u0300-\u036f]/g, '').toLowerCase().replace(/ß/g, 'ss').replace(/ø/g, 'o').replace(/æ/g, 'ae').replace(/[’`]/g, "'");
const all = [...document.querySelectorAll('#titoli li')].map(li => ({ li, k: fold(li.textContent) + ' ' + (li.dataset.c || '') })), n = $('#n');
function search() {
  const q = $('input').value.trim(), code = q.replace(/[\s-]/g, ''), want = /^[\dXx]{10,13}$/.test(code) ? [code.toLowerCase()] : fold(q).split(/\s+/).filter(Boolean);
  const kind = $('#tipo')?.value, genre = $('#genere')?.value;
  let left = 0;
  for (const x of all) {
    const yes = want.every(w => x.k.includes(w)) && (!kind || x.li.dataset.t === kind) && (!genre || x.li.dataset.g === genre);
    x.li.hidden = !yes; left += yes;
  }
  n.textContent = n.dataset.n.replace('{n}', left);
}
$('input').oninput = search;
document.querySelectorAll('select').forEach(s => { s.onchange = search; });
$('#cerca').hidden = false; search();
