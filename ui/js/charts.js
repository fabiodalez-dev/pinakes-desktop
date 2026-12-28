// Charts drawn as plain SVG. Each says its numbers in words and in a table, tells its series apart without colour, and can be saved as a picture.
import { $, $$, count, fail, h, savePicture, t, toast } from './lib.js';

let seq = 0;
export const wide = () => Math.max(320, Math.min(760, innerWidth - 48));
const cut = (s, n) => s.length > n ? s.slice(0, n - 1).trimEnd() + '…' : s;
/** A round number not smaller than the largest one, which halves well. */
const ceiling = n => { const p = 10 ** Math.floor(Math.log10(Math.max(n, 2))); return [2, 4, 6, 10].map(k => k * p).find(k => k >= n); };
/** The words for who does not see the drawing: what it is, how much in all, where the most is. */
export const spoken = (name, cells) => { const top = cells.reduce((a, b) => b[1] > a[1] ? b : a, ['', 0]); return `${name}. ${t('In tutto {n}; il massimo è {m}, {q}.', { n: count(cells.reduce((a, b) => a + b[1], 0)), m: count(top[1]), q: top[0] })}`; };
export const frame = (name, words, W, H, body, head, rows, links) => h`<figure class="grafico" data-nome="${name}"><svg viewBox="0 0 ${W} ${H}" role="img" aria-label="${words}" direction="ltr">${body}</svg>
  <figcaption><details><summary>${t('Numeri in tabella')}</summary><div class="tabw" tabindex="0" role="group" aria-label="${name}"><table class="tab"><caption class="sr">${name}</caption><thead><tr>${head.map(x => h`<th scope="col">${x}</th>`)}</tr></thead><tbody>${rows.map(([a, ...r], i) => h`<tr><th scope="row">${links?.[i] ? h`<a href="${links[i]}">${a}</a>` : a}</th>${r.map(x => h`<td class="num">${typeof x === 'number' ? count(x) : x}</td>`)}</tr>`)}</tbody></table></div></details>
  <button type="button" class="link" data-disegno>${t('Salva l’immagine')}<span class="sr">: ${name}</span></button></figcaption></figure>`;

/** Columns. `series` is a list of [name, numbers]: the second one is striped, not only of another colour. `links`: where each column leads, from the drawing with the mouse and from the table with the keyboard. */
export function bars(name, first, labels, series, tips = labels, links) {
  const W = wide(), H = 230, L = 40, T = series.length > 1 ? 30 : 14, B = 26, id = `g${++seq}`;
  const top = ceiling(Math.max(...series.flatMap(s => s[1]))), step = (W - L) / labels.length, w = Math.min(34, step * 0.78 / series.length), y = n => H - B - n / top * (H - B - T);
  const every = Math.ceil(labels.length * (Math.max(...labels.map(l => String(l).length)) * 7 + 8) / (W - L)), few = w > 14;
  const body = h`<defs><pattern id="${id}" width="6" height="6" patternUnits="userSpaceOnUse" patternTransform="rotate(45)"><rect class="fondo" width="6" height="6"/><rect class="riga" width="3" height="6"/></pattern></defs>
    ${[0, top / 2, top].map(n => h`<line x1="${L}" x2="${W}" y1="${y(n)}" y2="${y(n)}"/><text x="${L - 8}" y="${y(n) + 4}" text-anchor="end">${count(n)}</text>`)}
    ${series.length > 1 ? series.map(([s], k) => h`<rect class="s${k}" ${k ? h`fill="url(#${id})"` : ''} x="${L + k * 130}" y="2" width="14" height="14"/><text x="${L + 20 + k * 130}" y="14">${s}</text>`) : ''}
    ${labels.map((l, i) => { const x = L + step * i + (step - w * series.length) / 2; return h`${series.map(([s, v], k) => v[i] ? h`<rect class="s${k}" ${k ? h`fill="url(#${id})"` : ''} ${links?.[i] ? h`data-vai="${links[i]}"` : ''} x="${(x + w * k).toFixed(1)}" y="${y(v[i]).toFixed(1)}" width="${(w - 1).toFixed(1)}" height="${(H - B - y(v[i])).toFixed(1)}"><title>${tips[i]}, ${s}: ${count(v[i])}</title></rect>${few ? h`<text class="n" x="${(x + w * (k + 0.5)).toFixed(1)}" y="${(y(v[i]) - 4).toFixed(1)}" text-anchor="middle">${count(v[i])}</text>` : ''}` : '')}${i % every ? '' : h`<text x="${(L + step * (i + 0.5)).toFixed(1)}" y="${H - 8}" text-anchor="middle">${l}</text>`}`; })}`;
  const cells = labels.flatMap((_, i) => series.map(([s, v]) => [series.length > 1 ? `${tips[i]}, ${s}` : tips[i], v[i]]));
  return frame(name, spoken(name, cells), W, H, body, [first, ...series.map(s => s[0])], labels.map((_, i) => [tips[i], ...series.map(s => s[1][i])]), links);
}

/** A grid of dots, each as large as its number, which is written in it. `rows` is a list of [name, numbers]. */
export function dots(name, first, cols, rows, tips = cols) {
  const W = wide(), L = W < 500 ? 104 : 170, R = 34, T = 24, H = T + rows.length * R + 4, step = (W - L) / cols.length, top = Math.max(1, ...rows.flatMap(r => r[1])), r = Math.min(15, step / 2 - 1);
  const body = h`${cols.map((c, i) => h`<text x="${L + step * (i + 0.5)}" y="14" text-anchor="middle">${c}</text>`)}
    ${rows.map(([who, v], k) => { const y = T + R * (k + 0.5); return h`<line x1="0" x2="${W}" y1="${y + R / 2}" y2="${y + R / 2}"/><text class="nome" x="0" y="${y + 4}">${cut(who, L < 150 ? 14 : 24)}<title>${who}</title></text>${v.map((n, i) => n ? h`<circle class="s0" cx="${L + step * (i + 0.5)}" cy="${y}" r="${(Math.max(9 / 15, Math.sqrt(n / top)) * r).toFixed(1)}"><title>${who}, ${tips[i]}: ${count(n)}</title></circle><text class="in" x="${L + step * (i + 0.5)}" y="${y + 4}" text-anchor="middle">${count(n)}</text>` : '')}`; })}`;
  return frame(name, spoken(name, rows.flatMap(([who, v]) => v.map((n, i) => [`${who}, ${tips[i]}`, n]))), W, H, body, [first, ...tips], rows);
}

/** The drawing as it is seen, with its title, on a page of its own. */
async function picture(fig) {
  const svg = $('svg', fig), [, , W, H] = svg.getAttribute('viewBox').split(' ').map(Number), twin = svg.cloneNode(true), all = $$('*', svg), page = getComputedStyle(document.body);
  // outside the page there is no style sheet: every shape takes its own with it
  $$('*', twin).forEach((x, i) => { const c = getComputedStyle(all[i]); for (const k of ['fill', 'stroke', 'font-size', 'font-weight']) if (!(k === 'fill' && x.getAttribute('fill'))) x.style.setProperty(k, c.getPropertyValue(k)); });
  const P = 24, ns = 'http://www.w3.org/2000/svg', put = (tag, at, text) => { const x = document.createElementNS(ns, tag); Object.entries(at).forEach(([k, v]) => x.setAttribute(k, v)); x.textContent = text ?? ''; return x; };
  twin.prepend(put('rect', { x: -P, y: -P - 34, width: W + 2 * P, height: H + 2 * P + 34, style: `fill:${page.backgroundColor}` }), put('text', { x: 0, y: -18, style: `fill:${getComputedStyle($('h1')).color};font-size:18px;font-weight:500` }, fig.dataset.nome));
  Object.entries({ xmlns: ns, viewBox: `${-P} ${-P - 34} ${W + 2 * P} ${H + 2 * P + 34}`, width: 2 * (W + 2 * P), height: 2 * (H + 2 * P + 34), style: 'font-family:system-ui,sans-serif' }).forEach(([k, v]) => twin.setAttribute(k, v));
  const img = new Image();
  img.src = 'data:image/svg+xml;charset=utf-8,' + encodeURIComponent(new XMLSerializer().serializeToString(twin));
  await img.decode();
  const k = Object.assign(document.createElement('canvas'), { width: img.width, height: img.height });
  k.getContext('2d').drawImage(img, 0, 0);
  return new Promise(ok => k.toBlob(ok, 'image/png'));
}
export const wireCharts = el => { $$('[data-vai]', el).forEach(r => { r.onclick = () => { location.hash = r.dataset.vai; }; }); $$('[data-disegno]', el).forEach(b => b.onclick = async () => {
  const fig = b.closest('figure');
  try { if (await savePicture(await picture(fig), fig.dataset.nome)) toast(t('Immagine salvata.')); } catch (e) { fail(e); }
}); };
